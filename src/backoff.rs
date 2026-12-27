use std::time::{Duration, Instant};

const EARLY: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Retry {
    Early,
    Scheduled,
}

pub struct Backoff {
    failures: usize,
    next: Option<Instant>,
}

impl Backoff {
    pub fn after(previous: Option<&Self>, retry: Retry, now: Instant) -> Self {
        let failures = previous.map_or(0, |wait| wait.failures);
        Self {
            failures: failures + 1,
            next: match retry {
                Retry::Early => EARLY.get(failures).map(|&delay| now + delay),
                Retry::Scheduled => None,
            },
        }
    }

    pub fn wake(&mut self, now: Instant) {
        self.next = Some(now);
    }

    pub fn due(&self, now: Instant) -> bool {
        self.next.is_some_and(|next| now >= next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delays(retry: Retry) -> [Option<u64>; 5] {
        let now = Instant::now();
        let mut wait = None;
        [(); 5].map(|()| {
            let mut next = Backoff::after(wait.as_ref(), retry, now);
            let delay = (0..3600).find(|&s| next.due(now + Duration::from_secs(s)));
            next.wake(now);
            assert!(next.due(now));
            wait = Some(next);
            delay
        })
    }

    #[test]
    fn dropped_requests_get_three_early_retries_and_refused_ones_get_none() {
        assert_eq!(
            delays(Retry::Early),
            [Some(5), Some(10), Some(20), None, None]
        );
        assert_eq!(delays(Retry::Scheduled), [None; 5]);
    }
}
