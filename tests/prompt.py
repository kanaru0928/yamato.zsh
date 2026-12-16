"""Run after cargo build with python3 tests/prompt.py (no third-party modules)."""

import os
from pathlib import Path
import pty
import select
import signal
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
ARROW = "❯ ".encode()
RC = r"""
bindkey -e
source ./yamato.plugin.zsh
_snapshot() {
  zle -M "[$_yamato_id,$_yamato_context,$_yamato_state,$_yamato_value,$CURSOR,$BUFFER]"
}
zle -N _snapshot
bindkey '^]' _snapshot
"""


class Prompt(unittest.TestCase):
    def start(self, delay=300, ttl=5000, child=None, after_plugin=""):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        home = Path(directory.name)
        (home / ".zshrc").write_text(RC + after_plugin)
        binary = ROOT / "target/debug/yamato"
        if child:
            binary = home / "child"
            binary.write_text("#!/bin/zsh -f\n" + child)
            binary.chmod(0o700)

        self.pending = b""
        self.start_time = time.monotonic()
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(ROOT)
            os.environ.update(
                TERM="xterm-256color", ZDOTDIR=str(home), YAMATO_BIN=str(binary),
                YAMATO_DUMMY_DELAY_MS=str(delay), YAMATO_DUMMY_TTL_MS=str(ttl),
            )
            os.execvp("zsh", ["zsh", "-di"])
        self.addCleanup(self.stop)
        first = self.expect(ARROW)
        self.assertNotIn(b"dummy:", first)
        return time.monotonic() - self.start_time

    def stop(self):
        os.close(self.fd)
        for _ in range(100):
            if os.waitpid(self.pid, os.WNOHANG)[0]:
                return
            time.sleep(0.01)
        os.kill(self.pid, signal.SIGKILL)
        os.waitpid(self.pid, 0)
        self.fail("zsh did not exit on PTY close")

    def send(self, keys):
        os.write(self.fd, keys)

    def expect(self, marker, timeout=3):
        deadline = time.monotonic() + timeout
        while marker not in self.pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([self.fd], [], [], remaining)[0]:
                self.fail(f"missing {marker!r} in {self.pending!r}")
            chunk = os.read(self.fd, 8192)
            self.assertTrue(chunk, "zsh exited")
            self.pending += chunk
        before, _, self.pending = self.pending.partition(marker)
        return before

    def snapshot(self, expected):
        self.send(b"\x1d")
        return self.expect(b"[" + expected + b"]")

    def test_cold_start_and_edit(self):
        arrow = self.start(delay=700)
        self.send(b"e")
        self.assertNotIn(b"dummy:", self.expect(b"e"))
        key = time.monotonic() - self.start_time
        self.send(b"cho ac\x02")
        self.expect(b"dummy:1 " + ARROW)
        result = time.monotonic() - self.start_time
        print(f"arrow {arrow:.3f}s, first key {key:.3f}s, result {result:.3f}s")
        self.assertLess(arrow, key)
        self.assertLess(key, 0.7)
        self.assertGreaterEqual(result, 0.7)
        self.snapshot(b"1,1,final,1,6,echo ac")
        self.send(b"b\r")
        self.expect(b"abc\r\n")
        self.expect(b"dummy:1 " + ARROW)
        self.snapshot(b"2,1,stale,1,0,")
        self.expect(b"dummy:2 " + ARROW)
        self.snapshot(b"2,1,final,2,0,")

    def test_expiration_is_lazy(self):
        self.start(ttl=400)
        self.expect(b"dummy:1 " + ARROW)
        self.send(b"\r")
        self.expect(b"dummy:1 " + ARROW)
        self.snapshot(b"1,1,final,1,0,")
        time.sleep(1)
        idle = self.snapshot(b"1,1,final,1,0,")
        self.assertNotIn(b"dummy:2", idle)
        self.send(b"\r")
        self.expect(b"dummy:1 " + ARROW)
        self.snapshot(b"2,1,stale,1,0,")
        self.expect(b"dummy:2 " + ARROW)
        self.snapshot(b"2,1,final,2,0,")

    def test_empty_enter_burst(self):
        self.start(delay=600)
        for expected in (b"1,1,empty,,0,", b"1,1,final,1,0,"):
            self.send(b"\r" * 100)
            for _ in range(100):
                self.expect(ARROW)
            self.snapshot(expected)
            if b"empty" in expected:
                self.expect(b"dummy:1 " + ARROW)

    def test_only_latest_context_is_fetched(self):
        self.start(delay=400)
        for cmd in (b"cd /", b"PATH=/bin:/usr/bin", b"VIRTUAL_ENV=test"):
            self.send(cmd + b"\r")
            self.assertNotIn(b"dummy:", self.expect(ARROW))
        self.snapshot(b"1,4,empty,,0,")
        self.assertNotIn(b"dummy:1", self.expect(b"dummy:2 " + ARROW))
        self.snapshot(b"2,4,final,2,0,")
        self.send(b"unset VIRTUAL_ENV\r")
        self.assertNotIn(b"dummy:", self.expect(ARROW))
        self.snapshot(b"3,5,empty,,0,")

    def test_noop_precmd_does_not_flash_an_empty_prompt(self):
        self.start(after_plugin="""
_noop() { : }
add-zsh-hook precmd _noop
""")
        self.expect(b"dummy:1 " + ARROW)
        self.send(b"\r")
        self.assertNotIn(ARROW, self.expect(b"dummy:1 " + ARROW))
        self.assertNotIn(ARROW, self.snapshot(b"1,1,final,1,0,"))

    def test_precmd_decoration_survives_refresh(self):
        self.start(after_plugin="""
_mark() { PROMPT="[M]${PROMPT}[R]" }
add-zsh-hook precmd _mark
""")
        decorated = b"[M]dummy:1 " + ARROW + b"[R]"
        self.expect(decorated)
        self.send(b"\r")
        self.assertNotIn(ARROW, self.expect(decorated))
        self.assertNotIn(ARROW, self.snapshot(b"1,1,final,1,0,"))
        self.send(b":\r")
        self.assertNotIn(ARROW, self.expect(decorated))
        self.expect(b"[M]dummy:2 " + ARROW + b"[R]")
        self.snapshot(b"2,1,final,2,0,")

    def test_precmd_replacement_owns_its_arrow(self):
        self.start(delay=100, after_plugin="""
_replace() { PROMPT="[custom]❯ " }
add-zsh-hook precmd _replace
""")
        time.sleep(0.6)
        self.assertNotIn(ARROW, self.snapshot(b"1,1,final,1,0,"))
        self.send(b"\r")
        self.expect(b"[custom]" + ARROW)
        self.assertNotIn(ARROW, self.snapshot(b"1,1,final,1,0,"))

    def test_promptpercent_off_preserves_later_replacement(self):
        self.start(delay=100, after_plugin="""
unsetopt prompt_percent
_replace() { PROMPT="[custom]❯ " }
add-zsh-hook precmd _replace
""")
        time.sleep(0.6)
        self.assertNotIn(ARROW, self.snapshot(b"1,1,final,1,0,"))
        self.send(b"\r")
        self.expect(b"[custom]" + ARROW)
        self.assertNotIn(ARROW, self.snapshot(b"1,1,final,1,0,"))

    def test_promptpercent_off_allows_delayed_value_without_replacement(self):
        self.start(delay=100, after_plugin="unsetopt prompt_percent\n")
        self.expect(b"dummy:1 " + ARROW)
        self.snapshot(b"1,1,final,1,0,")

    def test_promptpercent_off_refreshes_after_command(self):
        self.start(delay=100, after_plugin="unsetopt prompt_percent\n")
        self.expect(b"dummy:1 " + ARROW)
        self.send(b":\r")
        self.expect(b"dummy:1 " + ARROW)
        self.expect(b"dummy:2 " + ARROW)
        self.snapshot(b"2,1,final,2,0,")

    def test_precmd_added_after_startup(self):
        self.start(after_plugin="""
_later() {
  VIRTUAL_ENV=/yamato-test
  PROMPT="[M]$PROMPT"
}
""")
        self.expect(b"dummy:1 " + ARROW)
        self.send(b"add-zsh-hook precmd _later\r")
        self.assertNotIn(b"dummy:", self.expect(b"[M]" + ARROW))
        decorated = b"[M]dummy:2 " + ARROW
        self.expect(decorated)
        self.send(b"\r")
        self.assertNotIn(ARROW, self.expect(decorated))
        self.assertNotIn(ARROW, self.snapshot(b"2,2,final,2,0,"))

    def test_later_precmd_changes_path_after_cd(self):
        self.start(after_plugin="""
_update_path() {
  if [[ $PWD == / ]]; then
    PATH=/yamato-test:$PATH
  fi
}
add-zsh-hook precmd _update_path
""")
        self.expect(b"dummy:1 " + ARROW)
        self.send(b"cd /\r")
        self.assertNotIn(b"dummy:", self.expect(ARROW))
        self.send(b"x")
        self.assertNotIn(b"dummy:", self.expect(b"x"))
        self.assertNotIn(b"dummy:", self.expect(b"dummy:2 " + ARROW))
        self.snapshot(b"2,2,final,2,1,x")

    def test_later_precmd_replaces_fresh_context_on_empty_enter(self):
        self.start(after_plugin="""
_update_venv() {
  if (( ++prompts == 2 )); then
    VIRTUAL_ENV=/yamato-test
  fi
}
add-zsh-hook precmd _update_venv
""")
        self.expect(b"dummy:1 " + ARROW)
        self.send(b"\r")
        self.assertNotIn(b"dummy:", self.expect(ARROW))
        self.expect(b"dummy:2 " + ARROW)
        self.snapshot(b"2,2,final,2,0,")
        self.send(b"\r")
        self.expect(b"dummy:2 " + ARROW)
        self.snapshot(b"2,2,final,2,0,")

    def test_later_precmd_coalesces_changes_while_busy(self):
        self.start(delay=500, after_plugin="""
_update_venv() {
  VIRTUAL_ENV=/yamato-test/$PWD
}
add-zsh-hook precmd _update_venv
""")
        self.send(b"cd /\rcd /tmp\r" + b"\r" * 10)
        for _ in range(12):
            self.assertNotIn(b"dummy:", self.expect(ARROW))
        self.snapshot(b"1,3,empty,,0,")
        self.assertNotIn(b"dummy:1", self.expect(b"dummy:2 " + ARROW))
        self.snapshot(b"2,3,final,2,0,")

    def test_commands_during_refresh_need_only_one_more_fetch(self):
        self.start(delay=400)
        self.expect(b"dummy:1 " + ARROW)
        for _ in range(10):
            self.send(b":\r")
            self.expect(b"dummy:1 " + ARROW)
        self.snapshot(b"2,1,stale,1,0,")
        self.assertNotIn(b"dummy:2", self.expect(b"dummy:3 " + ARROW))
        self.snapshot(b"3,1,final,3,0,")

    def test_stalled_child_does_not_block_input(self):
        self.start(child="exec sleep 30")
        self.send(b"\r" * 100 + b"echo alive\r")
        self.expect(b"alive\r\n", timeout=1)
        self.snapshot(b"1,1,empty,,0,")

    def test_same_value_and_late_replies_do_not_redraw(self):
        self.start(child="""
read first
print '1 9999999999999 7'
read second
print -n '2 99999'
sleep 0.1
print '99999999 7'
print '2 9999999999999 8'
read third
print '3 9999999999999 8'
print '3 9999999999999 9'
read fourth
""")
        self.expect(b"dummy:7 " + ARROW)
        self.send(b":\r")
        self.expect(b"dummy:7 " + ARROW)
        time.sleep(0.3)
        self.assertNotIn(ARROW, self.snapshot(b"2,1,final,7,0,"))
        self.send(b":\r")
        self.expect(b"dummy:7 " + ARROW)
        self.expect(b"dummy:8 " + ARROW)
        time.sleep(0.1)
        self.assertNotIn(ARROW, self.snapshot(b"3,1,final,8,0,"))

    def test_disconnect_keeps_provisional_value_and_input(self):
        self.start(child="""
read first
print '1 9999999999999 9'
read second
print -n '2 99'
""")
        self.expect(b"dummy:9 " + ARROW)
        self.send(b":\r")
        self.expect(b"dummy:9 " + ARROW)
        time.sleep(0.1)
        self.send(b"echo ok")
        self.snapshot(b"2,1,stale,9,7,echo ok")
        self.send(b"\r")
        self.expect(b"ok\r\n")
        self.expect(b"dummy:9 " + ARROW)


if __name__ == "__main__":
    unittest.main()
