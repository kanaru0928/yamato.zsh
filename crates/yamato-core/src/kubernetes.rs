//! Read only display data. Never run credential plugins or contact a cluster.
use crate::Context;
use serde::Deserialize;
use std::{
    env,
    fs::File,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Config {
    #[serde(rename = "current-context")]
    current: Option<String>,
    contexts: Option<Vec<NamedContext>>,
}

#[derive(Deserialize)]
struct NamedContext {
    name: String,
    context: Details,
}

#[derive(Deserialize)]
struct Details {
    namespace: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub context: String,
    pub namespace: Option<String>,
}

fn paths(context: &Context) -> Vec<PathBuf> {
    if let Some(list) = context.var("KUBECONFIG").filter(|v| !v.is_empty()) {
        env::split_paths(list)
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| context.cwd.join(p))
            .collect()
    } else {
        context
            .var("HOME")
            .filter(|v| !v.is_empty())
            .map(|home| context.cwd.join(home).join(".kube/config"))
            .into_iter()
            .collect()
    }
}

fn read(path: &Path) -> io::Result<Option<Config>> {
    // A FIFO must not block subsequent prompt requests.
    let file = match File::options()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)
    {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    const LIMIT: u64 = 4 * 1024 * 1024;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = String::new();
    file.take(LIMIT + 1).read_to_string(&mut data)?;
    if data.len() as u64 > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if data.trim().is_empty() {
        return Ok(None);
    }
    serde_saphyr::from_str(&data).map_err(|_| io::ErrorKind::InvalidData.into())
}

pub fn fetch(context: &Context) -> io::Result<Option<Selection>> {
    let mut current = None;
    let mut contexts = Vec::new();
    for path in paths(context) {
        if let Some(config) = read(&path)? {
            // The first file to set each key wins, including a context
            // whose namespace is absent.
            current = current.or(config.current.filter(|name| !name.is_empty()));
            contexts.extend(config.contexts.unwrap_or_default());
        }
    }
    Ok(current.map(|context| {
        let namespace = contexts
            .into_iter()
            .find(|item| item.name == context)
            .and_then(|item| item.context.namespace)
            .filter(|ns| !ns.is_empty());
        Selection { context, namespace }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn merges_in_order_and_resolves_relative_paths() {
        let dir = tempfile::tempdir().unwrap();
        let mut ctx = Context {
            cwd: dir.path().into(),
            environment: Default::default(),
        };
        ctx.environment
            .insert("KUBECONFIG".into(), Some("missing::a:b".into()));
        fs::write(
            dir.path().join("a"),
            "contexts:\n- name: dev\n  context: {namespace: first}\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("b"),
            "current-context: dev\ncontexts:\n- name: dev\n  context: {namespace: second}\n",
        )
        .unwrap();
        let value = fetch(&ctx).unwrap().unwrap();
        assert_eq!(value.context, "dev");
        assert_eq!(value.namespace.as_deref(), Some("first"));
        fs::write(
            dir.path().join("a"),
            "current-context: other\ncontexts: null\n",
        )
        .unwrap();
        assert_eq!(
            fetch(&ctx).unwrap(),
            Some(Selection {
                context: "other".into(),
                namespace: None
            })
        );
        fs::write(dir.path().join("a"), "contexts: [").unwrap();
        assert!(fetch(&ctx).is_err());
    }
}
