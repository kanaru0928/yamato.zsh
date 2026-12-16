use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The dummy item has one context per session. The plugin changes its
/// identifier whenever PWD, PATH or VIRTUAL_ENV changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub context: u64,
    pub command: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub value: u64,
    pub expires_ms: u128,
}

pub struct Dummy {
    delay: Duration,
    ttl_ms: u64,
    count: u64,
    cache: Cache,
}

impl Dummy {
    pub fn new(delay_ms: u64, ttl_ms: u64) -> Self {
        Self {
            delay: Duration::from_millis(delay_ms),
            ttl_ms,
            count: 0,
            cache: Cache::default(),
        }
    }

    pub fn resolve(&mut self, request: Request) -> Reading {
        self.cache.resolve(request, self.ttl_ms, now_ms, || {
            thread::sleep(self.delay);
            self.count += 1;
            self.count
        })
    }
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[derive(Default)]
struct Cache {
    latest: Option<(Request, Reading)>,
}

impl Cache {
    // The caller serializes fetches. Expiration is checked only on demand,
    // and the old reading survives until the replacement is ready.
    fn resolve(
        &mut self,
        request: Request,
        ttl_ms: u64,
        now_ms: impl Fn() -> u128,
        fetch: impl FnOnce() -> u64,
    ) -> Reading {
        if let Some((previous, reading)) = self.latest
            && request == previous
            && now_ms() < reading.expires_ms
        {
            return reading;
        }

        let reading = Reading {
            value: fetch(),
            expires_ms: now_ms() + u128::from(ttl_ms),
        };
        self.latest = Some((request, reading));
        reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const FIRST: Request = Request {
        context: 1,
        command: 0,
    };

    #[test]
    fn ttl_starts_at_completion_and_only_the_next_request_refreshes() {
        let mut cache = Cache::default();
        let clock = Cell::new(0);
        let now = || clock.get();
        let first = cache.resolve(FIRST, 10, now, || {
            clock.set(100);
            1
        });
        assert_eq!(first.expires_ms, 110);
        clock.set(109);
        assert_eq!(cache.resolve(FIRST, 10, now, || panic!()), first);
        clock.set(110);
        assert_eq!(cache.latest, Some((FIRST, first)));
        assert_eq!(cache.resolve(FIRST, 10, now, || 2).value, 2);
    }

    #[test]
    fn command_or_context_change_requires_another_fetch() {
        let mut cache = Cache::default();
        let next = Request {
            command: 1,
            ..FIRST
        };
        let other = Request { context: 2, ..next };
        for (request, value) in [(FIRST, 1), (next, 2), (other, 3)] {
            assert_eq!(cache.resolve(request, 100, || 0, || value).value, value);
        }
    }
}
