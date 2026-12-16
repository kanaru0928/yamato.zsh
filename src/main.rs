mod core;

use crate::core::{Dummy, Request};
use std::env;
use std::io::{self, BufRead, Write};

fn setting(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

// Only numeric identifiers cross the PTY. The request ID distinguishes
// successive refreshes even when neither context nor command has changed.
fn parse(line: &str) -> Option<(u64, Request)> {
    let mut fields = line.split_ascii_whitespace();
    let id = fields.next()?.parse().ok()?;
    let context = fields.next()?.parse().ok()?;
    let command = fields.next()?.parse().ok()?;
    fields
        .next()
        .is_none()
        .then_some((id, Request { context, command }))
}

fn main() -> io::Result<()> {
    let mut dummy = Dummy::new(
        setting("YAMATO_DUMMY_DELAY_MS", 300),
        setting("YAMATO_DUMMY_TTL_MS", 5_000),
    );
    let mut output = io::stdout().lock();

    for line in io::stdin().lock().lines() {
        let (id, request) = parse(&line?).ok_or(io::ErrorKind::InvalidData)?;
        let reading = dummy.resolve(request);
        writeln!(output, "{id} {} {}", reading.expires_ms, reading.value)?;
        output.flush()?;
    }
    Ok(())
}
