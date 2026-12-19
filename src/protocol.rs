//! The plugin keeps at most one request in flight. A short PTY write can
//! resume when the reader acknowledges the byte offset. Raw mode preserves control bytes in paths.
use rustix::termios::{self, OptionalActions};
use std::{
    ffi::OsString,
    io::{self, IsTerminal, Read, Write},
    os::unix::ffi::OsStringExt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use yamato_core::{Context, DEFAULTS, Generation, Sources, directory::Directory, tools::Version};

pub struct Request {
    pub id: u64,
    pub generation: Generation,
    pub context: Context,
    pub sources: Sources,
}

pub fn start() -> io::Result<()> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        let mut attrs = termios::tcgetattr(&stdin)?;
        attrs.make_raw();
        termios::tcsetattr(&stdin, OptionalActions::Now, &attrs)?;
    }
    send("ready")
}

pub fn send(message: &str) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{message}")?;
    output.flush()
}

pub fn receive(input: &mut impl Read) -> io::Result<Option<Request>> {
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 && bytes.is_empty() {
            return Ok(None);
        }
        if n == 0 || bytes.len() + n > 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        bytes.extend_from_slice(&buf[..n]);
        if bytes.ends_with(b"\0\0") {
            return parse(&bytes)
                .map(Some)
                .ok_or(io::ErrorKind::InvalidData.into());
        }
        send(&format!("+{}", bytes.len()))?;
    }
}

fn parse(bytes: &[u8]) -> Option<Request> {
    let mut fields = bytes.strip_suffix(b"\0\0")?.split(|&b| b == 0);
    let mut header = std::str::from_utf8(fields.next()?)
        .ok()?
        .split_ascii_whitespace();
    let id = header.next()?.parse().ok()?;
    let context = header.next()?.parse().ok()?;
    let command = header.next()?.parse().ok()?;
    let cwd = OsString::from_vec(fields.next()?.to_vec()).into();
    let mut environment = std::collections::BTreeMap::new();
    for field in fields {
        let mut parts = field.splitn(2, |&b| b == b'=');
        let name = std::str::from_utf8(parts.next()?).ok()?;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_') {
            return None;
        }
        let value = parts.next().map(|v| OsString::from_vec(v.to_vec()));
        if environment.insert(name.to_owned(), value).is_some() {
            return None;
        }
    }
    let sources = select(&header.collect::<Vec<_>>());
    environment.contains_key("PATH").then_some(Request {
        sources,
        id,
        generation: Generation { context, command },
        context: Context { cwd, environment },
    })
}

fn select(items: &[&str]) -> Sources {
    Sources {
        directory: items.contains(&"dir"),
        git: items.contains(&"git"),
        kubernetes: items.contains(&"kubernetes"),
        tools: DEFAULTS
            .iter()
            .filter(|tool| items.contains(&"tools") || items.contains(&tool.name))
            .collect(),
    }
}

fn clean(text: &str) -> String {
    text.replace(char::is_control, "?")
}

pub fn directory_fields(value: &Directory) -> Vec<String> {
    let mut fields = Vec::new();
    if value.read_only {
        fields.push("lock".to_owned());
    }
    if let Some(relative) = &value.from_root {
        fields.push(format!("dir={}", clean(&relative.to_string_lossy())));
    }
    let Some(repo) = &value.status else {
        return fields;
    };
    fields.push(format!("head={}", clean(&repo.head)));
    let c = &repo.changes;
    let flags = [
        (c.ahead, "ahead"),
        (c.behind, "behind"),
        (c.stashed, "stash"),
        (c.conflict, "conflict"),
        (c.deleted, "deleted"),
        (c.renamed, "renamed"),
        (c.modified, "modified"),
        (c.staged, "staged"),
        (c.untracked, "untracked"),
    ];
    fields.extend(
        flags
            .into_iter()
            .filter(|(set, _)| *set)
            .map(|(_, name)| name.to_owned()),
    );
    fields
}

pub fn kubernetes_fields(value: Option<&yamato_core::kubernetes::Selection>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let mut fields = vec![clean(&value.context)];
    if let Some(namespace) = &value.namespace {
        fields.push(clean(namespace));
    }
    if fields.iter().map(String::len).sum::<usize>() > 8192 {
        return Vec::new();
    }
    fields
}

pub fn tool_fields(versions: &[Version]) -> Vec<String> {
    versions
        .iter()
        .map(|v| format!("{}={}", v.name, v.value))
        .collect()
}

pub fn reply(id: u64, source: &str, fields: Vec<String>, ttl: Duration) -> io::Result<()> {
    let expires = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        + ttl;
    send(&format!(
        "{id} {source} {}\t{}",
        expires.as_millis(),
        fields.join("\t")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_preserves_bytes_and_distinguishes_unset_and_empty() {
        let request =
            parse(b"1 2 3 git node\0/a\nb\t\xff\0PATH=/bin:/b c\0VIRTUAL_ENV\0JAVA_HOME=\0\0")
                .unwrap();
        assert_eq!(
            request.context.cwd.as_os_str().as_encoded_bytes(),
            b"/a\nb\t\xff"
        );
        assert_eq!(request.context.environment["VIRTUAL_ENV"], None);
        assert_eq!(
            request.context.var("JAVA_HOME"),
            Some(std::ffi::OsStr::new(""))
        );
        assert!(request.sources.git);
        assert_eq!(request.sources.tools.len(), 1);
        assert_eq!(request.sources.tools[0].name, "node");
        assert_eq!(request.generation.command, 3);
        assert!(parse(b"1 2 3\0/\0/bin\0").is_none());
        assert!(parse(b"1 2 3\0/\0/bin\0\0extra\0").is_none());
        assert_eq!(clean("a\x1b\nb\t"), "a??b?");
    }
}
