use std::time::{Duration, Instant};

/// The plugin increments context on environment changes, command on preexec.
/// A source may instead key context by the inputs that affect its reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generation<C = u64> {
    pub context: C,
    pub command: u64,
}

/// One entry per source. A refresh can retain individual fields on failure
/// only if they came from this same context. The TTL also bounds retries.
pub struct Cache<T, C = u64> {
    ttl: Duration,
    latest: Option<(Generation<C>, Instant, T)>,
}

impl<T, C: PartialEq> Cache<T, C> {
    pub fn new(ttl: Duration) -> Self {
        Self { ttl, latest: None }
    }

    pub fn resolve(
        &mut self,
        key: Generation<C>,
        fetch: impl FnOnce(Option<&T>) -> T,
    ) -> (&T, Duration) {
        let fresh = self
            .latest
            .as_ref()
            .is_some_and(|(previous, expires, _)| *previous == key && Instant::now() < *expires);
        if !fresh {
            let previous = self
                .latest
                .as_ref()
                .filter(|(old, _, _)| old.context == key.context)
                .map(|(_, _, value)| value);
            let value = fetch(previous);
            self.latest = Some((key, Instant::now() + self.ttl, value));
        }
        let (_, expires, value) = self.latest.as_ref().unwrap();
        (value, expires.saturating_duration_since(Instant::now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_reading_is_available_only_in_the_same_context() {
        let first = Generation {
            context: 1,
            command: 0,
        };
        let next = Generation {
            command: 1,
            ..first
        };
        let other = Generation { context: 2, ..next };
        let mut cache = Cache::new(Duration::from_secs(10));
        cache.resolve(first, |_| 1);
        assert_eq!(*cache.resolve(first, |_| panic!()).0, 1);
        assert_eq!(*cache.resolve(next, |old| old.unwrap() + 1).0, 2);
        assert_eq!(*cache.resolve(other, |old| old.copied().unwrap_or(0)).0, 0);
    }

    #[test]
    fn expiration_is_lazy() {
        let key = Generation {
            context: 1,
            command: 0,
        };
        let mut cache = Cache::new(Duration::ZERO);
        cache.resolve(key, |_| 1);
        assert_eq!(*cache.resolve(key, |old| old.unwrap() + 1).0, 2);
    }
}
