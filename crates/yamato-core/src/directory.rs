//! Filesystem permissions and Git enrich the shell's logical path off the
//! input path. Failure of one probe does not invalidate the others.
use crate::{Context, Sources, git};
use rustix::fs::{Access, access};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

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
