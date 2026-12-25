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

mod sections;

const ARROW: &str = "❯ ";
const RC: &str = r#"
bindkey -e
YAMATO_DIR_FORMAT='$path$lock'
YAMATO_DIR_LOCK_FORMAT=$' \ue0a2'
: ${YAMATO_GIT_FORMAT='git:$branch$status'}
YAMATO_GIT_STATUS_FORMAT=' [$flags]'
YAMATO_TOOL_FORMAT='$name v$version'
YAMATO_VENV_FORMAT='$name'
YAMATO_ARROW_FORMAT='❯'
YAMATO_ARROW_ERROR_FORMAT='❯'
unset VIRTUAL_ENV GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
source ./yamato.plugin.zsh
_snapshot() {
  zle -M "[$_yamato_id,$_yamato_context,$_yamato_state[directory],${_yamato_value[directory]#head=},$CURSOR,$BUFFER]"
}
zle -N _snapshot
bindkey '^]' _snapshot
"#;

struct Prompt {
    master: Option<File>,
    child: Box<dyn Child + Send + Sync>,
    pending: Vec<u8>,
    timeout: Duration,
    finished: bool,
    _home: TempDir,
    started: Instant,
    initial: String,
}

impl Prompt {
    fn start(delay: u64, ttl: u64, child: Option<&str>, extra: &str) -> Self {
        Self::launch(
            delay,
            ttl,
            Some(child.unwrap_or("dummy")),
            extra,
            None,
            false,
        )
    }

    /// Paints the prompt while the rest of the startup files run.
    fn instant(delay: u64, extra: &str) -> Self {
        Self::launch(delay, 5000, Some("dummy"), extra, None, true)
    }

    fn real(extra: &str) -> Self {
        Self::launch(0, 0, None, extra, None, false)
    }

    /// Uses `home` as HOME, where yamato.toml and the generated script live.
    fn configured(home: &Path, extra: &str) -> Self {
        Self::launch(0, 0, None, extra, Some(home), false)
    }

    fn launch(
        delay: u64,
        ttl: u64,
        child: Option<&str>,
        extra: &str,
        config: Option<&Path>,
        instant: bool,
    ) -> Self {
        let layout = if child.is_some() {
            "YAMATO_LEFT=()\nYAMATO_RIGHT=()\nYAMATO_INPUT=(git arrow)\nYAMATO_GIT_FORMAT='dummy:$branch'\n"
        } else {
            ""
        };
        let mut prompt = Self::spawn(
            delay,
            ttl,
            child,
            &format!("{layout}{RC}{extra}"),
            config,
            instant,
        );
        prompt.initial = prompt.expect(ARROW);
        assert!(!prompt.initial.contains("dummy:"));
        prompt
    }

    fn spawn(
        delay: u64,
        ttl: u64,
        child: Option<&str>,
        rc: &str,
        config: Option<&Path>,
        instant: bool,
    ) -> Self {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".zshrc"), rc).unwrap();
        let binary = if let Some(script) = child {
            let path = home.path().join("child");
            fs::write(
                &path,
                format!("#!/bin/zsh -f\n{}\n{script}\n", include_str!("fixture.zsh")),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            path
        } else {
            env!("CARGO_BIN_EXE_yamato").into()
        };
        let mut command = CommandBuilder::new("zsh");
        // Keep exported user settings out of the test layouts.
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"YAMATO_") {
                command.env_remove(name);
            }
        }
        command.args(["-di"]);
        command.cwd(env!("CARGO_MANIFEST_DIR"));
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
            _home: home,
            started,
            initial: String::new(),
        }
    }
    fn send(&mut self, input: &str) {
        self.master
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    fn expect(&mut self, marker: &str) -> String {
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
    fn snapshot(&mut self, expected: &str) -> String {
        self.send("\x1d");
        self.expect(&format!("[{expected}]"))
    }
    fn delay(ms: u64) {
        sleep(Duration::from_millis(ms));
    }

    fn close(&mut self) -> Result<(), String> {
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

impl Drop for Prompt {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            if !std::thread::panicking() {
                panic!("{error}");
            }
            eprintln!("{error}");
        }
    }
}

#[test]
fn pty_read_preserves_unmatched_output() {
    let mut p = Prompt::start(300, 5000, None, "");
    p.send("print -rn -- 'first''-marker''second''-marker'\r");
    p.expect("first-marker");
    p.expect("second-marker");
}

#[test]
fn pty_read_times_out_and_can_resume() {
    let mut p = Prompt::start(3000, 5000, None, "");
    p.timeout = Duration::from_millis(100);
    let start = Instant::now();
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.expect("never-arrives")));
    assert!(result.is_err());
    assert!(start.elapsed() >= p.timeout);
    p.timeout = Duration::from_secs(3);
    p.snapshot("1,1,empty,,0,");
}

#[test]
fn pty_close_reaps_unresponsive_shell() {
    let mut p = Prompt::start(300, 5000, None, "");
    p.send("trap '' HUP; zmodload zsh/zselect; print -r -- REA''DY; while true; do zselect -t 50; done\r");
    p.expect("READY");
    let started = Instant::now();
    assert!(p.close().is_err());
    assert!(started.elapsed() >= Duration::from_secs(1));
}

#[test]
fn cold_start_and_edit() {
    let mut p = Prompt::start(700, 5000, None, "");
    let arrow = p.started.elapsed();
    p.send("e");
    assert!(!p.expect("e").contains("dummy:"));
    let key = p.started.elapsed();
    p.send("cho ac\x02");
    p.expect(&format!("dummy:1 {ARROW}"));
    let result = p.started.elapsed();
    assert!(
        arrow <= key && key < Duration::from_millis(700) && result >= Duration::from_millis(700)
    );
    p.snapshot("1,1,final,1,6,echo ac");
    p.send("b\r");
    p.expect("abc\r\n");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.snapshot("2,1,stale,1,0,");
    p.expect(&format!("dummy:2 {ARROW}"));
    p.snapshot("2,1,final,2,0,");
}

#[test]
fn instant_prompt_paints_before_startup_files_finish() {
    let mut p = Prompt::instant(100, "\nsleep 0.5\nprint init-out\nprint init-err >&2\n");
    assert!(p.started.elapsed() < Duration::from_millis(500));
    // Keys typed before the line editor starts become its input.
    p.send("ec");
    // The paint and the partial-line mark after it are erased first.
    assert!(p.expect("init-out\r\n").ends_with("\x1b[2A\r\x1b[J"));
    p.expect("init-err\r\n");
    // The dummy backend may miss the 10ms wait for "ready" during startup,
    // so the value may also arrive after the first paint.
    p.expect(&format!("dummy:1 {ARROW}"));
    p.snapshot("1,1,final,1,2,ec");
    p.send("\x15zsh -dic 'print -r -- nested-''ok'\r");
    p.expect("nested-ok\r\n");
}

#[test]
fn instant_prompt_paints_quick_reply_after_startup_changes_path() {
    let mut p = Prompt::instant(0, "\nsleep 0.3\nPATH=/yamato-test:$PATH\n");
    let first = p.expect(ARROW);
    assert!(first.ends_with("dummy:2 "), "{first:?}");
    assert!(!first.contains("dummy:1"));
    assert!(!p.snapshot("2,2,final,2,0,").contains(ARROW));
}

#[test]
fn instant_prompt_paints_git_without_waiting_for_slow_tools() {
    let mut p = Prompt::launch(
        0,
        5000,
        Some(
            r#"
request
reply 1
request
print -r -- "$id directory 9999999999999"$'\t'head=2
zselect -t 30
print -r -- "$id tools 9999999999999"$'\t\n'"$id done"
request
"#,
        ),
        r#"
sleep 0.3
_tools_state() { zle -M "[tools:$_yamato_state[tools]]" }
zle -N _tools_state
bindkey '^T' _tools_state
_change_path() { PATH=/yamato-test:$PATH }
precmd_functions=(_yamato_precmd _change_path _yamato_finish_precmd)
"#,
        None,
        true,
    );
    assert!(p.expect(ARROW).ends_with("dummy:2 "));
    p.send("\x14");
    assert!(!p.expect("[tools:empty]").contains(ARROW));
    Prompt::delay(400);
    p.send("\x14");
    assert!(!p.expect("[tools:final]").contains(ARROW));
}

#[test]
fn instant_prompt_accepts_input_while_refetching_after_path_change() {
    let mut p = Prompt::instant(100, "\nsleep 0.3\nPATH=/yamato-test:$PATH\n");
    assert!(!p.expect(ARROW).contains("dummy:"));
    p.send("x");
    assert!(!p.expect("x").contains("dummy:"));
    assert!(!p.expect(&format!("dummy:2 {ARROW}")).contains("dummy:1"));
    p.snapshot("2,2,final,2,1,x");
}

#[test]
fn expiration_is_lazy() {
    let mut p = Prompt::start(300, 400, None, "");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("\r");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.snapshot("1,1,final,1,0,");
    Prompt::delay(1000);
    assert!(!p.snapshot("1,1,final,1,0,").contains("dummy:2"));
    p.send("\r");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.snapshot("2,1,stale,1,0,");
    p.expect(&format!("dummy:2 {ARROW}"));
    p.snapshot("2,1,final,2,0,");
}

#[test]
fn empty_enter_burst() {
    let mut p = Prompt::start(600, 5000, None, "");
    for expected in ["1,1,empty,,0,", "1,1,final,1,0,"] {
        p.send(&"\r".repeat(100));
        for _ in 0..100 {
            p.expect(ARROW);
        }
        p.snapshot(expected);
        if expected.contains("empty") {
            p.expect(&format!("dummy:1 {ARROW}"));
        }
    }
}

#[test]
fn only_latest_context_is_fetched() {
    let mut p = Prompt::start(400, 5000, None, "");
    for cmd in ["cd /", "PATH=/bin:/usr/bin", "VIRTUAL_ENV=test"] {
        p.send(&format!("{cmd}\r"));
        assert!(!p.expect(ARROW).contains("dummy:"));
    }
    p.snapshot("1,4,empty,,0,");
    assert!(!p.expect(&format!("dummy:2 {ARROW}")).contains("dummy:1"));
    p.snapshot("2,4,final,2,0,");
    p.send("unset VIRTUAL_ENV\r");
    assert!(!p.expect(ARROW).contains("dummy:"));
    p.snapshot("3,5,empty,,0,");
}

#[test]
fn noop_precmd_does_not_flash() {
    let mut p = Prompt::start(
        300,
        5000,
        None,
        "\n_noop() { : }\nadd-zsh-hook precmd _noop\n",
    );
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("\r");
    assert!(!p.expect(&format!("dummy:1 {ARROW}")).contains(ARROW));
    assert!(!p.snapshot("1,1,final,1,0,").contains(ARROW));
}

#[test]
fn precmd_decoration_survives_refresh() {
    let mut p = Prompt::start(
        300,
        5000,
        None,
        "\n_mark() { PROMPT=\"[M]${PROMPT}[R]\" }\nadd-zsh-hook precmd _mark\n",
    );
    // The blank line at the start of yamato's prompt follows the prefix.
    let decorated = format!("[M]\r\ndummy:1 {ARROW}[R]");
    p.expect(&decorated);
    p.send("\r");
    assert!(!p.expect(&decorated).contains(ARROW));
    assert!(!p.snapshot("1,1,final,1,0,").contains(ARROW));
    p.send(":\r");
    assert!(!p.expect(&decorated).contains(ARROW));
    p.expect(&format!("[M]\r\ndummy:2 {ARROW}[R]"));
    p.snapshot("2,1,final,2,0,");
}

fn replacement(extra: &str) {
    let mut p = Prompt::start(
        100,
        5000,
        None,
        &format!(
            "\n{extra}\n_replace() {{ PROMPT=\"[custom]❯ \" }}\nadd-zsh-hook precmd _replace\n"
        ),
    );
    Prompt::delay(600);
    assert!(!p.snapshot("1,1,final,1,0,").contains(ARROW));
    p.send("\r");
    p.expect(&format!("[custom]{ARROW}"));
    assert!(!p.snapshot("1,1,final,1,0,").contains(ARROW));
}
#[test]
fn precmd_replacement_owns_arrow() {
    replacement("");
}
#[test]
fn promptpercent_off_preserves_replacement() {
    replacement("unsetopt prompt_percent");
}

#[test]
fn promptpercent_off_allows_delayed_value() {
    let mut p = Prompt::start(100, 5000, None, "unsetopt prompt_percent\n");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.snapshot("1,1,final,1,0,");
}
#[test]
fn promptpercent_off_refreshes_after_command() {
    let mut p = Prompt::start(100, 5000, None, "unsetopt prompt_percent\n");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send(":\r");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.expect(&format!("dummy:2 {ARROW}"));
    p.snapshot("2,1,final,2,0,");
}

#[test]
fn promptpercent_off_drops_text_attributes() {
    let mut p = Prompt::start(
        100,
        5000,
        None,
        "unsetopt prompt_percent\nYAMATO_GIT_FORMAT='%F{red}dummy:$branch%f%%'\n",
    );
    let line = p.expect(&format!("dummy:1% {ARROW}"));
    assert!(!line.contains("%F") && !line.contains("\x1b[31m"));
}

#[test]
fn arrow_shows_last_command_status() {
    let mut p = Prompt::start(100, 5000, None, "YAMATO_ARROW_ERROR_FORMAT='ERR>'\n");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("false\r");
    p.expect("dummy:1 ERR> ");
    p.send("\r");
    p.expect("dummy:1 ERR> ");
    p.send(":\r");
    p.expect(&format!("dummy:1 {ARROW}"));
}

#[test]
fn format_changes_apply_to_next_prompt() {
    let mut p = Prompt::start(100, 5000, None, "");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("\r");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("YAMATO_ARROW_FORMAT='A>'\r");
    p.expect("dummy:1 A> ");
    p.send("YAMATO_INPUT=(arrow)\r");
    assert!(!p.expect("A> ").contains("dummy:"));
}

#[test]
fn precmd_added_after_startup() {
    let mut p = Prompt::start(
        300,
        5000,
        None,
        "\n_later() { VIRTUAL_ENV=/yamato-test; PROMPT=\"[M]$PROMPT\" }\n",
    );
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("add-zsh-hook precmd _later\r");
    assert!(!p.expect(&format!("[M]\r\n{ARROW}")).contains("dummy:"));
    let decorated = format!("[M]\r\ndummy:2 {ARROW}");
    p.expect(&decorated);
    p.send("\r");
    assert!(!p.expect(&decorated).contains(ARROW));
    assert!(!p.snapshot("2,2,final,2,0,").contains(ARROW));
}

#[test]
fn later_precmd_changes_path_after_cd() {
    let mut p = Prompt::start(
        300,
        5000,
        None,
        "\n_update_path() { if [[ $PWD == / ]]; then PATH=/yamato-test:$PATH; fi }\nadd-zsh-hook precmd _update_path\n",
    );
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("cd /\r");
    assert!(!p.expect(ARROW).contains("dummy:"));
    p.send("x");
    assert!(!p.expect("x").contains("dummy:"));
    assert!(!p.expect(&format!("dummy:2 {ARROW}")).contains("dummy:"));
    p.snapshot("2,2,final,2,1,x");
}

#[test]
fn later_precmd_replaces_fresh_context() {
    let mut p = Prompt::start(
        300,
        5000,
        None,
        "\n_update_venv() { if (( ++prompts == 2 )); then VIRTUAL_ENV=/yamato-test; fi }\nadd-zsh-hook precmd _update_venv\n",
    );
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send("\r");
    assert!(!p.expect(ARROW).contains("dummy:"));
    p.expect(&format!("dummy:2 {ARROW}"));
    p.snapshot("2,2,final,2,0,");
    p.send("\r");
    p.expect(&format!("dummy:2 {ARROW}"));
    p.snapshot("2,2,final,2,0,");
}

#[test]
fn later_precmd_coalesces_changes_while_busy() {
    let mut p = Prompt::start(
        500,
        5000,
        None,
        "\n_update_venv() { VIRTUAL_ENV=/yamato-test/$PWD }\nadd-zsh-hook precmd _update_venv\n",
    );
    p.send(&format!("cd /\rcd /tmp\r{}", "\r".repeat(10)));
    for _ in 0..12 {
        assert!(!p.expect(ARROW).contains("dummy:"));
    }
    p.snapshot("1,3,empty,,0,");
    assert!(!p.expect(&format!("dummy:2 {ARROW}")).contains("dummy:1"));
    p.snapshot("2,3,final,2,0,");
}

#[test]
fn commands_during_refresh_need_one_more_fetch() {
    let mut p = Prompt::start(400, 5000, None, "");
    p.expect(&format!("dummy:1 {ARROW}"));
    for _ in 0..10 {
        p.send(":\r");
        p.expect(&format!("dummy:1 {ARROW}"));
    }
    p.snapshot("2,1,stale,1,0,");
    assert!(!p.expect(&format!("dummy:3 {ARROW}")).contains("dummy:2"));
    p.snapshot("3,1,final,3,0,");
}

#[test]
fn stalled_child_does_not_block_input() {
    let mut p = Prompt::start(300, 5000, Some("zselect -t 3000"), "");
    p.timeout = Duration::from_secs(1);
    p.send(&format!("{}echo alive\r", "\r".repeat(100)));
    p.expect("alive\r\n");
    p.snapshot("1,1,empty,,0,");
}

#[test]
fn same_value_and_late_replies_do_not_redraw() {
    let mut p = Prompt::start(
        300,
        5000,
        Some(
            r#"
request
reply 7
request
print -n '2 directory 99999'
zselect -t 10
print '99999999\thead=7'
reply 8
request
reply 8
reply 9
request
"#,
        ),
        "",
    );
    p.expect(&format!("dummy:7 {ARROW}"));
    p.send(":\r");
    p.expect(&format!("dummy:7 {ARROW}"));
    Prompt::delay(300);
    assert!(!p.snapshot("2,1,final,7,0,").contains(ARROW));
    p.send(":\r");
    // The revalidated value arrives before ZLE paints the stale one.
    assert!(!p.expect(&format!("dummy:8 {ARROW}")).contains("dummy:7"));
    Prompt::delay(100);
    assert!(!p.snapshot("3,1,final,8,0,").contains(ARROW));
}

#[test]
fn quick_revalidation_replaces_stale_value_before_painting() {
    let mut p = Prompt::start(0, 0, None, "");
    p.expect(&format!("dummy:1 {ARROW}"));
    p.send(":\r");
    assert!(!p.expect(&format!("dummy:2 {ARROW}")).contains("dummy:1"));
    p.snapshot("2,1,final,2,0,");
}

#[test]
fn disconnect_keeps_provisional_value_and_input() {
    let mut p = Prompt::start(
        300,
        5000,
        Some("request\nreply 9\nrequest\nprint -n '2 directory 99'"),
        "",
    );
    p.expect(&format!("dummy:9 {ARROW}"));
    p.send(":\r");
    p.expect(&format!("dummy:9 {ARROW}"));
    Prompt::delay(100);
    p.send("echo ok");
    p.snapshot("2,1,stale,9,7,echo ok");
    p.send("\r");
    p.expect("ok\r\n");
    p.expect(&format!("dummy:9 {ARROW}"));
}

/// Starts a shell so that its backend writes the configuration script.
fn generate_config(home: &Path) {
    let script = home.join("cache/config.zsh");
    let _ = fs::remove_file(&script);
    let _p = Prompt::configured(home, "");
    let deadline = Instant::now() + Duration::from_secs(3);
    while !script.exists() {
        assert!(
            Instant::now() < deadline,
            "the backend did not write {script:?}"
        );
        sleep(Duration::from_millis(10));
    }
}

#[test]
fn config_file_applies_from_next_shell() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join(".config/yamato")).unwrap();
    fs::write(
        home.path().join(".config/yamato/yamato.toml"),
        "left = []\nright = []\ninput = [\"dir\", \"arrow\"]\nseparator = \"<cfg>\"\n",
    )
    .unwrap();
    generate_config(home.path());
    let p = Prompt::configured(home.path(), "");
    assert!(p.initial.ends_with("<cfg>"), "{:?}", p.initial);
}

#[test]
fn new_config_applies_from_next_prompt() {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join("yamato.toml"),
        "input = [\"dir\", \"arrow\"]\nseparator = \"<cfg>\"\n",
    )
    .unwrap();
    // A variable set after loading the plugin also wins over the file.
    let mut p = Prompt::configured(home.path(), "YAMATO_SEPARATOR='<var>'\n");
    assert!(
        !p.initial.ends_with("<var>") && !p.initial.contains("<cfg>"),
        "{:?}",
        p.initial
    );
    let script = home.path().join("cache/config.zsh");
    let deadline = Instant::now() + Duration::from_secs(3);
    while !script.exists() {
        assert!(
            Instant::now() < deadline,
            "the backend did not write {script:?}"
        );
        sleep(Duration::from_millis(10));
    }
    Prompt::delay(100);
    p.send("\r");
    // Redraws of the first prompt may come first. A missing prompt times out.
    while !p.expect(ARROW).ends_with("<var>") {}
    // Removing the file restores the defaults from the next prompt.
    drop(p);
    fs::remove_file(home.path().join("yamato.toml")).unwrap();
    let mut p = Prompt::configured(home.path(), "");
    assert!(p.initial.ends_with("<cfg>"), "{:?}", p.initial);
    let deadline = Instant::now() + Duration::from_secs(3);
    while script.exists() {
        assert!(
            Instant::now() < deadline,
            "the backend did not remove {script:?}"
        );
        sleep(Duration::from_millis(10));
    }
    Prompt::delay(100);
    p.send("\r");
    while p.expect(ARROW).ends_with("<cfg>") {}
}

#[test]
fn config_script_keeps_text_and_yields_to_variables() {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join("yamato.toml"),
        r#"
left = ["a'b", "''", "$(x)"]
separator = "file"
[git.symbols]
modified = "'"
"#,
    )
    .unwrap();
    generate_config(home.path());
    // A variable set before loading the plugin wins over the file.
    let script = r#"YAMATO_SEPARATOR=var; source cache/config.zsh
print -r -- "${#YAMATO_LEFT}|${(j:,:)YAMATO_LEFT}|$YAMATO_SEPARATOR|$YAMATO_GIT_SYMBOLS[modified]""#;
    for options in ["", "setopt rcquotes;"] {
        let output = std::process::Command::new("zsh")
            .args(["-fc", &format!("{options} {script}")])
            .current_dir(home.path())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "3|a'b,'',$(x)|var|'\n",
            "{options} {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
#[ignore = "release benchmark of startup with and without yamato.toml"]
fn benchmark_config() {
    const CONFIG: &str = r#"
left = ["dir", "git"]
right = ["tools"]
input = ["arrow"]
separator = " "
left_divider = "\ue0b0"
right_divider = "\ue0b2"
[dir]
depth = 3
repo = true
format = " %F{black}$path%f$lock "
lock_format = " \ue0a2"
bg = "blue"
[git]
format = " %F{black}\ue0a0 $branch%f$status "
status_format = " %F{black}$flags%f"
bg = "green"
[git.symbols]
modified = "*"
untracked = "…"
[tool]
format = " %F{black}$name $version%f "
bg = "yellow"
[rust]
format = "%F{red}\ue7a8 $version%f"
[arrow]
format = "%B%F{green}❯%f%b"
error_format = "%B%F{red}❯%f%b"
"#;
    let home = tempfile::tempdir().unwrap();
    let mut samples = [const { Vec::new() }; 2];
    for (i, samples) in samples.iter_mut().enumerate() {
        if i == 1 {
            fs::write(home.path().join("yamato.toml"), CONFIG).unwrap();
            generate_config(home.path());
        }
        for _ in 0..30 {
            let p = Prompt::configured(home.path(), "");
            samples.push(p.started.elapsed());
        }
    }
    for (name, mut data) in ["first arrow without config", "first arrow with config"]
        .into_iter()
        .zip(samples)
    {
        data.sort_unstable();
        println!(
            "{name}: p50={:.3} ms p95={:.3} ms",
            data[14].as_secs_f64() * 1000.,
            data[28].as_secs_f64() * 1000.
        );
    }
}

#[test]
#[ignore = "release benchmark in a Git checkout with rustc on PATH"]
fn benchmark_prompt() {
    let mut samples = [const { Vec::new() }; 4];
    for _ in 0..30 {
        // Leave room for the right side even in a worktree named after the branch.
        let mut p = Prompt::real("YAMATO_DIR_FORMAT='.'\n");
        samples[0].push(p.started.elapsed());
        let sent = Instant::now();
        p.send("@");
        p.expect("@");
        samples[1].push(sent.elapsed());
        loop {
            let header = p.expect(ARROW);
            if header.contains("git:") && header.contains("rust v") {
                break;
            }
        }
        samples[2].push(p.started.elapsed());
        p.send("\x15");
        let start = Instant::now();
        p.send(&"\r".repeat(100));
        for _ in 0..100 {
            p.expect(ARROW);
        }
        samples[3].push(start.elapsed());
    }
    for (name, mut data) in ["first arrow", "key echo", "git + rust", "100 empty enters"]
        .into_iter()
        .zip(samples)
    {
        data.sort_unstable();
        println!(
            "{name}: p50={:.3} ms p95={:.3} ms",
            data[14].as_secs_f64() * 1000.,
            data[28].as_secs_f64() * 1000.
        );
    }
}
