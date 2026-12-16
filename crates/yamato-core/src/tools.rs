use crate::{
    Context,
    probe::{Capture, run},
};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub name: &'static str,
    pub value: String,
}

/// Marker files apply to descendants. Extensions apply only to the current
/// directory so an unrelated source file in a parent does not enable a tool.
#[derive(Debug)]
pub struct Tool {
    pub name: &'static str,
    pub programs: &'static [&'static str],
    pub command: VersionCommand,
    pub activation_env: Option<&'static str>,
    pub markers: &'static [&'static str],
    pub extensions: &'static [&'static str],
}

impl Tool {
    pub(crate) const fn activated_by(mut self, key: &'static str) -> Self {
        self.activation_env = Some(key);
        self
    }
}

/// A version probe couples the invocation to the corresponding output format.
#[derive(Debug, Clone, Copy)]
pub enum VersionCommand {
    Simple(&'static str),
    Rust,
    Go,
    Swift,
    Elixir,
    Perl,
    Erlang,
}

impl VersionCommand {
    fn prepare(self, context: &Context, command: &mut std::process::Command) {
        match self {
            Self::Simple(arg) => command.arg(arg),
            Self::Rust => command.env("RUSTUP_AUTO_INSTALL", "0").arg("--version"),
            Self::Go => {
                // Prefer the selected toolchain, but do not download it.
                let requested = context
                    .var("GOTOOLCHAIN")
                    .and_then(OsStr::to_str)
                    .unwrap_or("auto");
                let local = match requested {
                    "auto" | "" => "path".to_owned(),
                    s if s.ends_with("+auto") => s.replace("+auto", "+path"),
                    s => s.to_owned(),
                };
                command.env("GOTOOLCHAIN", local).arg("version")
            }
            Self::Swift => command.arg("--version"),
            Self::Elixir | Self::Perl => command.arg("-v"),
            Self::Erlang => command.args([
                "-noshell",
                "-eval",
                "io:put_chars(erlang:system_info(otp_release)), halt().",
            ]),
        };
    }

    fn version(self, output: &str) -> Option<String> {
        let line = match self {
            Self::Swift => output.split_once("Swift version ")?.1,
            Self::Elixir => output.lines().find(|s| s.starts_with("Elixir "))?,
            Self::Perl => output.split_once("(v")?.1,
            _ => output.lines().find(|s| !s.trim().is_empty())?,
        };
        line.split_whitespace().find_map(|part| {
            let part = part
                .trim_matches(['"', ')', ','])
                .trim_start_matches("go")
                .trim_start_matches('v');
            (part.starts_with(|c: char| c.is_ascii_digit())
                && part.len() <= 64
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-+_".contains(&c)))
            .then(|| part.to_owned())
        })
    }
}

fn detect<'a>(context: &Context, tools: &[&'a Tool], deadline: Instant) -> Vec<&'a Tool> {
    if tools.is_empty() {
        return Vec::new();
    }
    // Retain only known extensions. Never enumerate parent directories
    // (a checkout may sit directly under a large shared directory).
    let extensions: HashSet<_> = tools
        .iter()
        .flat_map(|tool| tool.extensions.iter().map(OsStr::new))
        .collect();
    let mut present = HashSet::new();
    // Lack of listing permission must not disable explicit marker probes.
    let entries = fs::read_dir(&context.cwd).into_iter().flatten().take(5000);
    for entry in entries.flatten() {
        if Instant::now() >= deadline {
            break;
        }
        let name = entry.file_name();
        if let Some(ext) = Path::new(&name).extension()
            && let Some(known) = extensions.get(ext)
        {
            present.insert(*known);
        }
    }
    let mut roots = Vec::new();
    for dir in context.cwd.ancestors() {
        if dir != context.cwd && context.var("HOME").is_some_and(|home| dir == home) {
            break;
        }
        roots.push(dir);
        if dir.join(".git").exists() {
            break;
        }
    }
    tools
        .iter()
        .copied()
        .filter(|tool| {
            tool.activation_env
                .and_then(|key| context.var(key))
                .is_some_and(|v| !v.is_empty())
                || tool
                    .extensions
                    .iter()
                    .any(|s| present.contains(OsStr::new(s)))
                || roots
                    .iter()
                    .any(|dir| tool.markers.iter().any(|s| dir.join(s).exists()))
        })
        .collect()
}

fn probe(context: &Context, tool: &Tool, deadline: Instant) -> io::Result<Option<Version>> {
    let Some(mut command) = tool
        .programs
        .iter()
        .find_map(|program| context.command(program))
    else {
        return Ok(None);
    };
    if Instant::now() >= deadline {
        return Err(io::ErrorKind::TimedOut.into());
    }
    tool.command.prepare(context, &mut command);
    let timeout = deadline.min(Instant::now() + Duration::from_millis(800));
    let (status, output) = run(&mut command, Capture::Version, timeout)?;
    if !status.success() {
        return Err(io::Error::other("version command failed"));
    }
    let value = tool
        .command
        .version(&String::from_utf8_lossy(&output))
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(Some(Version {
        name: tool.name,
        value,
    }))
}

pub fn fetch(context: &Context, tools: &[&Tool], previous: &[Version]) -> Vec<Version> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut versions = Vec::new();
    for tool in detect(context, tools, deadline) {
        // A missing executable or marker removes that version. A transient
        // failure only retains this tool's last result in the same context.
        match probe(context, tool, deadline) {
            Ok(Some(current)) => versions.push(current),
            Ok(None) => {}
            Err(_) => {
                if let Some(old) = previous.iter().find(|v| v.name == tool.name) {
                    versions.push(old.clone());
                }
            }
        }
    }
    versions
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extracts_versions_without_build_metadata_or_control_sequences() {
        for (tool, output, want) in [
            ("node", "v23.1.0", "23.1.0"),
            ("rust", "rustc 1.90.0-nightly (hash date)", "1.90.0-nightly"),
            ("go", "go version go1.24.2 darwin/arm64", "1.24.2"),
            ("java", "openjdk version \"21.0.1\" 2025-01-01", "21.0.1"),
            ("elixir", "Erlang/OTP 26\nElixir 1.17.0", "1.17.0"),
            ("python", "Python 3.13.2", "3.13.2"),
            (
                "swift",
                "swift-driver version: 1.168.6 Apple Swift version 6.4.2 (build)",
                "6.4.2",
            ),
            ("perl", "This is perl 5, version 38 (v5.38.1)", "5.38.1"),
            ("erlang", "29", "29"),
        ] {
            let spec = crate::DEFAULTS
                .iter()
                .find(|spec| spec.name == tool)
                .unwrap();
            assert_eq!(spec.command.version(output).as_deref(), Some(want));
        }
        assert_eq!(
            VersionCommand::Simple("--version").version("v1.2\x1b[2J"),
            None
        );
    }
}
