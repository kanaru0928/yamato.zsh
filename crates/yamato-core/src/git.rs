use crate::{
    Context,
    probe::{Capture, run},
};
use std::{io, os::unix::ffi::OsStringExt, path::PathBuf, time::Instant};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub head: String,
    pub changes: Changes,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub ahead: bool,
    pub behind: bool,
    pub untracked: bool,
    pub staged: bool,
    pub modified: bool,
    pub renamed: bool,
    pub deleted: bool,
    pub conflict: bool,
    pub stashed: bool,
}

pub(crate) fn root(context: &Context, deadline: Instant) -> io::Result<Option<PathBuf>> {
    let Some(mut root) = context.command("git") else {
        return Ok(None);
    };
    let (status, mut path) = run(
        root.args(["rev-parse", "--show-toplevel"]),
        Capture::Stdout(16384),
        deadline,
    )?;
    if !status.success() {
        return Ok(None);
    }
    if path.last() == Some(&b'\n') {
        path.pop();
    }
    Ok(Some(PathBuf::from(std::ffi::OsString::from_vec(path))))
}

pub(crate) fn status(context: &Context, deadline: Instant) -> io::Result<Status> {
    let mut command = context.command("git").ok_or(io::ErrorKind::NotFound)?;
    let (status, output) = run(
        command.args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain=v2",
            "--branch",
            "--show-stash",
            "--untracked-files=normal",
        ]),
        Capture::Stdout(8 * 1024 * 1024),
        deadline,
    )?;
    if !status.success() {
        return Err(io::Error::other("git status failed"));
    }

    parse(&output)
}

fn parse(output: &[u8]) -> io::Result<Status> {
    let mut changes = Changes::default();
    let mut head = "";
    let mut oid = "";
    let output = String::from_utf8_lossy(output);
    for line in output.lines() {
        if let Some(value) = line.strip_prefix("# branch.head ") {
            head = value;
        } else if let Some(value) = line.strip_prefix("# branch.oid ") {
            oid = value;
        } else if let Some((ahead, behind)) = line
            .strip_prefix("# branch.ab ")
            .and_then(|s| s.split_once(' '))
        {
            changes.ahead = ahead != "+0";
            changes.behind = behind != "-0";
        } else if line.starts_with("# stash ") {
            changes.stashed = true;
        } else {
            match line.as_bytes() {
                [b'?', ..] => changes.untracked = true,
                [b'u', ..] => changes.conflict = true,
                [b'1' | b'2', b' ', index, tree, ..] => {
                    changes.staged |= *index != b'.';
                    changes.modified |= matches!(tree, b'M' | b'T');
                    changes.renamed |= [*index, *tree].contains(&b'R');
                    changes.deleted |= [*index, *tree].contains(&b'D');
                }
                _ => {}
            }
        }
    }
    if head == "(detached)" {
        head = oid.get(..7).unwrap_or(oid);
    }
    if head.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Status {
        head: head.into(),
        changes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_status_without_interpreting_filenames() {
        let repo = parse(b"# branch.oid 0123456789\n# branch.head (detached)\n# branch.ab +2 -1\n# stash 1\n1 AM file\n2 R. file\n1 .D file\nu UU file\n? x\n").unwrap();
        assert_eq!(repo.head, "0123456");
        assert_eq!(
            repo.changes,
            Changes {
                ahead: true,
                behind: true,
                untracked: true,
                staged: true,
                modified: true,
                renamed: true,
                deleted: true,
                conflict: true,
                stashed: true
            }
        );
        let repo =
            parse(b"# branch.oid (initial)\n# branch.head new\n# branch.ab +0 -0\n").unwrap();
        assert_eq!(repo.head, "new");
        assert_eq!(repo.changes, Changes::default());
    }
}
