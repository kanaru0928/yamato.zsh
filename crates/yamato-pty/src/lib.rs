#![cfg(unix)]

use portable_pty::{Child, CommandBuilder, PtySize, native_pty_system};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::{fd::BorrowedFd, unix::fs::PermissionsExt},
    path::{Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant},
};
use tempfile::TempDir;

pub enum Backend<'a> {
    Binary(&'a Path),
    Fixture {
        script: &'a str,
        delay: u64,
        ttl: u64,
    },
}

pub struct Session {
    master: Option<File>,
    child: Box<dyn Child + Send + Sync>,
    pending: Vec<u8>,
    pub timeout: Duration,
    finished: bool,
    home: TempDir,
    pub started: Instant,
}

impl Session {
    pub fn spawn(backend: Backend<'_>, rc: &str, config: Option<&Path>, instant: bool) -> Self {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".zshrc"), rc).unwrap();
        let (binary, delay, ttl) = match backend {
            Backend::Fixture { script, delay, ttl } => {
                let path = home.path().join("child");
                fs::write(
                    &path,
                    format!("#!/bin/zsh -f\n{}\n{script}\n", include_str!("fixture.zsh")),
                )
                .unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
                (path, delay, ttl)
            }
            Backend::Binary(path) => (path.to_owned(), 0, 0),
        };
        let mut command = CommandBuilder::new("zsh");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"YAMATO_") {
                command.env_remove(name);
            }
        }
        command.args(["-di"]);
        command.cwd(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
        command.env("TERM", "xterm-256color");
        // The prompt is multibyte, so do not depend on the runner's locale.
        command.env("LC_ALL", "C.UTF-8");
        command.env("ZDOTDIR", home.path());
        command.env("YAMATO_BIN", binary);
        // Never read the configuration of the real user or replace its
        // script. rustup still finds the real toolchains.
        if let Some(real) = std::env::var_os("HOME").map(PathBuf::from) {
            for (name, dir) in [("RUSTUP_HOME", ".rustup"), ("CARGO_HOME", ".cargo")] {
                if std::env::var_os(name).is_none() {
                    command.env(name, real.join(dir));
                }
            }
        }
        let config = config.unwrap_or(home.path());
        command.env("HOME", config);
        for name in [
            "XDG_CONFIG_HOME",
            "AWS_PROFILE",
            "AWS_REGION",
            "AWS_DEFAULT_REGION",
            "CLOUDSDK_CORE_PROJECT",
            "GOOGLE_CLOUD_PROJECT",
            "AZURE_SUBSCRIPTION_ID",
            "KUBECONFIG",
        ] {
            command.env_remove(name);
        }
        command.env("YAMATO_CACHE_DIR", config.join("cache"));
        command.env("YAMATO_DUMMY_DELAY_MS", delay.to_string());
        command.env("YAMATO_DUMMY_TTL_MS", ttl.to_string());
        if instant {
            command.env("YAMATO_INSTANT", "1");
        }
        let started = Instant::now();
        let pair = native_pty_system()
            .openpty(PtySize {
                cols: 80,
                rows: 24,
                ..PtySize::default()
            })
            .unwrap();
        let child = pair.slave.spawn_command(command).unwrap();
        drop(pair.slave);
        // The master stays open while this borrowed descriptor is duplicated.
        let fd = unsafe { BorrowedFd::borrow_raw(pair.master.as_raw_fd().unwrap()) };
        let master = File::from(fd.try_clone_to_owned().unwrap());
        drop(pair.master);
        Self {
            master: Some(master),
            child,
            pending: Vec::new(),
            timeout: Duration::from_secs(3),
            finished: false,
            home,
            started,
        }
    }

    pub fn send(&mut self, input: &str) {
        self.master
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }

    pub fn expect(&mut self, marker: &str) -> String {
        let deadline = Instant::now() + self.timeout;
        loop {
            if let Some(pos) = self
                .pending
                .windows(marker.len())
                .position(|w| w == marker.as_bytes())
            {
                let matched: Vec<_> = self.pending.drain(..pos + marker.len()).collect();
                return String::from_utf8_lossy(&matched[..pos]).into_owned();
            }
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or_default();
            assert!(
                !remaining.is_zero(),
                "missing {marker:?} in {:?}",
                String::from_utf8_lossy(&self.pending)
            );
            let timeout = Timespec {
                tv_sec: remaining.as_secs() as _,
                tv_nsec: remaining.subsec_nanos() as _,
            };
            let master = self.master.as_mut().unwrap();
            let mut fds = [PollFd::new(&*master, PollFlags::IN)];
            match poll(&mut fds, Some(&timeout)) {
                Err(rustix::io::Errno::INTR) => continue,
                Err(e) => panic!("poll: {e}"),
                Ok(0) => continue,
                Ok(_) => {}
            }
            let mut buf = [0; 8192];
            let n = master.read(&mut buf).expect("reading PTY");
            assert!(n > 0, "zsh exited while waiting for {marker:?}");
            self.pending.extend_from_slice(&buf[..n]);
        }
    }

    pub fn resize(&self, cols: u16) {
        rustix::termios::tcsetwinsize(
            self.master.as_ref().unwrap(),
            rustix::termios::Winsize {
                ws_row: 24,
                ws_col: cols,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )
        .unwrap();
    }

    pub fn close(&mut self) -> Result<(), String> {
        if self.finished {
            return Ok(());
        }
        drop(self.master.take());
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => {
                    self.finished = true;
                    return Ok(());
                }
                Ok(None) if Instant::now() < deadline => sleep(Duration::from_millis(10)),
                result => {
                    let killed = self.child.kill();
                    let reaped = self.child.wait();
                    self.finished = true;
                    return Err(format!(
                        "zsh did not exit after PTY close: {result:?}; kill: {killed:?}; wait: {reaped:?}"
                    ));
                }
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            if !std::thread::panicking() {
                panic!("{error}");
            }
            eprintln!("{error}");
        }
    }
}

// ZLE clears to the end of the screen before painting a complete prompt.
// A resize may also repaint the previous layout before yamato recalculates it.
fn frame(output: &str, marker: &str) -> String {
    let (_, body) = output.rsplit_once("\x1b[J").expect("missing ZLE redraw");
    body.replace('\r', "") + marker
}

pub type Screen = (&'static str, u16, String);

fn tool_fields(tools: &[String]) -> std::io::Result<String> {
    if tools.is_empty() {
        return Ok("rust=1.82.0".into());
    }
    for field in tools {
        let (name, version) = field.split_once('=').unwrap_or_default();
        if name.is_empty()
            || version.is_empty()
            || version.contains('=')
            || version.contains(char::is_whitespace)
            || field.contains(char::is_control)
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("expected --tool NAME=VERSION, got {field:?}"),
            ));
        }
        if !yamato_core::DEFAULTS.iter().any(|tool| tool.name == name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("unknown tool: {name}"),
            ));
        }
    }
    Ok(tools.join("\t"))
}

pub fn capture(theme: Option<&Path>, tools: &[String]) -> std::io::Result<[Screen; 3]> {
    let home = tempfile::tempdir()?;
    fs::write(home.path().join("tools"), tool_fields(tools)?)?;
    if let Some(theme) = theme {
        let dir = home.path();
        fs::copy(theme, dir.join("yamato.toml"))?;
        yamato_core::config::sync(dir, dir, &dir.join("cache/config.zsh"))?;
    }
    let mut p = Session::spawn(
        Backend::Fixture {
            delay: 0,
            ttl: 5000,
            script: r#"
request || exit 1
until [[ -e "$ZDOTDIR/show" ]]; do zselect -t 1; done
tools=$(<"$HOME/tools")
print -r -- "$id directory 9999999999999"$'\thead=main\tmodified\n'"$id tools 9999999999999"$'\t'"$tools"$'\n'"$id done"
request
"#,
        },
        r#"
bindkey -e
unsetopt prompt_sp
YAMATO_LEFT=(dir git)
YAMATO_RIGHT=(tools)
YAMATO_INPUT=(arrow)
YAMATO_DIR_DEPTH=2
source ./yamato.plugin.zsh
mkdir -p "$ZDOTDIR/project/src"
cd "$ZDOTDIR/project/src"
"#,
        Some(home.path()),
        false,
    );

    // The arrow itself can be styled or replaced by the theme.
    let initial = frame(&p.expect("\x1b[K"), "");
    p.send("echo hello");
    p.expect("hello");
    fs::write(p.home.path().join("show"), "")?;
    let edited = frame(&p.expect("echo hello"), "echo hello");
    p.resize(30);
    p.send("x");
    let narrow = frame(&p.expect("x"), "x");
    Ok([
        ("initial", 80, initial),
        ("redraw", 80, edited),
        ("narrow", 30, narrow),
    ])
}
