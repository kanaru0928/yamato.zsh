use crate::Context;
use rustix::process::{Pid, Signal, kill_process_group};
use std::{
    env,
    io::{self, Read},
    os::unix::process::CommandExt,
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

impl Context {
    /// Resolve only absolute PATH entries. Entering a directory must never
    /// implicitly turn ./git or ./node into a prompt helper.
    pub(crate) fn command(&self, name: &str) -> Option<Command> {
        let executable = env::split_paths(self.var("PATH")?)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(name))
            .find(|p| p.is_file() && rustix::fs::access(p, rustix::fs::Access::EXEC_OK).is_ok())?;
        let mut command = Command::new(executable);
        command.current_dir(&self.cwd).env("PWD", &self.cwd);
        for (key, value) in &self.environment {
            if let Some(value) = value {
                command.env(key, value);
            } else {
                command.env_remove(key);
            }
        }
        Some(command)
    }
}

pub enum Capture {
    Stdout(usize),
    Version,
}

/// Read while the process runs so a full pipe cannot deadlock a large git
/// status. Never wait for EOF from a grandchild that inherited stdout.
pub(crate) fn run(
    command: &mut Command,
    capture: Capture,
    deadline: Instant,
) -> io::Result<(ExitStatus, Vec<u8>)> {
    let (mut stdout, writer) = io::pipe()?;
    // Several compilers report their version on stderr. Keep Git diagnostics
    // separate from its machine-readable output.
    let (limit, stderr) = match capture {
        Capture::Stdout(limit) => (limit, Stdio::null()),
        Capture::Version => (8192, Stdio::from(writer.try_clone()?)),
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(stderr)
        .process_group(0)
        .spawn()?;
    let result = (|| {
        rustix::io::ioctl_fionbio(&stdout, true)?;
        let mut output = Vec::new();
        let mut buf = [0; 16384];
        let mut status = None;
        loop {
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match stdout.read(&mut buf) {
                Ok(0) => {}
                Ok(n) => {
                    if output.len() + n > limit {
                        return Err(io::ErrorKind::FileTooLarge.into());
                    }
                    output.extend_from_slice(&buf[..n]);
                    continue;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
            if let Some(code) = status {
                return Ok((code, output));
            }
            status = child.try_wait()?;
            if status.is_none() {
                thread::sleep(Duration::from_millis(2));
            }
        }
    })();
    if result.is_err() && !matches!(child.try_wait(), Ok(Some(_))) {
        if let Some(pid) = Pid::from_raw(child.id() as i32) {
            let _ = kill_process_group(pid, Signal::KILL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_time_and_output() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "sleep 10"]);
        assert_eq!(
            run(
                &mut command,
                Capture::Stdout(1024),
                Instant::now() + Duration::from_millis(50)
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::TimedOut
        );
        let mut command = Command::new("/bin/echo");
        command.arg("hello");
        assert_eq!(
            run(
                &mut command,
                Capture::Stdout(3),
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::FileTooLarge
        );
    }
}
