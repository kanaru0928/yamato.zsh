//! Filesystem permissions and Git enrich the shell's logical path off the
//! input path. Failure of one probe does not invalidate the others.
use crate::{Context, Sources, git};
use rustix::fs::{Access, access};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Variables that can change a directory reading. PATH is left out so a
/// reading survives startup files that prepend another git; the TTL and the
/// next command bound how long a different git's reading is reused.
const ENVIRONMENT: [&str; 4] = ["HOME", "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];

/// Identifies when a directory reading can be reused, independent of the
/// toolchain context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    cwd: PathBuf,
    environment: [Option<Option<OsString>>; 4],
    directory: bool,
    git: bool,
}

pub fn key(context: &Context, sources: &Sources) -> Key {
    Key {
        cwd: context.cwd.clone(),
        environment: ENVIRONMENT.map(|name| context.environment.get(name).cloned()),
        directory: sources.directory,
        git: sources.git,
    }
}

#[derive(Debug, Default)]
pub struct Directory {
    pub read_only: bool,
    pub from_root: Option<PathBuf>,
    pub status: Option<git::Status>,
}

fn from_root(cwd: &Path, root: &Path) -> Option<PathBuf> {
    let cwd = cwd.canonicalize().ok()?;
    let suffix = cwd.strip_prefix(root).ok()?;
    let mut path = PathBuf::from(root.file_name()?);
    if !suffix.as_os_str().is_empty() {
        path.push(suffix);
    }
    Some(path)
}

pub fn fetch(context: &Context, sources: &Sources, previous: Option<&Directory>) -> Directory {
    let mut value = Directory {
        read_only: sources.directory && access(&context.cwd, Access::WRITE_OK).is_err(),
        ..Directory::default()
    };
    if !sources.git {
        return value;
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    match git::root(context, deadline) {
        Ok(None) => return value,
        Ok(Some(root)) => {
            value.from_root = from_root(&context.cwd, &root);
            value.status = git::status(context, deadline).ok();
        }
        Err(_) => value.from_root = previous.and_then(|old| old.from_root.clone()),
    }
    if value.status.is_none()
        && let Some(old) = previous
        && old.from_root == value.from_root
    {
        value.status.clone_from(&old.status);
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cache, Generation};
    use std::collections::BTreeMap;

    fn context(cwd: &str, vars: &[(&str, &str)]) -> Context {
        Context {
            cwd: cwd.into(),
            environment: vars
                .iter()
                .map(|(k, v)| ((*k).to_owned(), Some(OsString::from(v))))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    #[test]
    fn reading_is_reused_when_only_path_changes() {
        let sources = Sources {
            directory: true,
            git: true,
            tools: Vec::new(),
        };
        let generation = |context: &Context| Generation {
            context: key(context, &sources),
            command: 0,
        };
        let before = context("/repo", &[("PATH", "/usr/bin"), ("HOME", "/home")]);
        let after = context("/repo", &[("PATH", "/opt/bin:/usr/bin"), ("HOME", "/home")]);
        let mut cache = Cache::new(Duration::from_secs(10));
        cache.resolve(generation(&before), |_| 1);
        assert_eq!(*cache.resolve(generation(&after), |_| panic!()).0, 1);

        for other in [
            context("/other", &[("PATH", "/usr/bin"), ("HOME", "/home")]),
            context("/repo", &[("PATH", "/usr/bin"), ("HOME", "/other")]),
            context(
                "/repo",
                &[("PATH", "/usr/bin"), ("HOME", "/home"), ("GIT_DIR", "/g")],
            ),
        ] {
            assert_ne!(generation(&other), generation(&before));
        }
        let mut unset = before;
        unset.environment.insert("GIT_DIR".to_owned(), None);
        assert_ne!(generation(&unset), generation(&after));
    }
}
