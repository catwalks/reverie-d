//! Permission to observe. No scheduling, delivery or wall-clock access here.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Policy {
    Manual {},
    Resume {},
    Bounded {
        start_at: u64,
        end_at: u64,
        max_polls: u64,
    },
}

impl Default for Policy {
    fn default() -> Self {
        Self::Manual {}
    }
}

impl Policy {
    pub fn valid(self) -> bool {
        match self {
            Self::Bounded {
                start_at,
                end_at,
                max_polls,
            } => {
                start_at < end_at
                    && end_at <= i64::MAX as u64
                    && (1..=i64::MAX as u64).contains(&max_polls)
            }
            _ => true,
        }
    }

    pub fn managed(self) -> bool {
        !matches!(self, Self::Manual {})
    }

    pub fn mode(self) -> &'static str {
        match self {
            Self::Manual {} => "manual",
            Self::Resume {} => "resume",
            Self::Bounded { .. } => "bounded",
        }
    }

    pub fn remaining(self, committed: u64) -> Option<u64> {
        match self {
            Self::Bounded { max_polls, .. } => Some(max_polls.saturating_sub(committed)),
            _ => None,
        }
    }

    /// Check the absolute bounds even if storage cannot supply the ledger.
    pub fn window(self, now: u64) -> Result<(), &'static str> {
        if let Self::Bounded {
            start_at, end_at, ..
        } = self
        {
            if now < start_at {
                return Err("before_window");
            }
            if now >= end_at {
                return Err("window_closed");
            }
        }
        Ok(())
    }

    /// Use at admission and immediately before commit. A clock rollback
    /// cannot extend a bounded run by moving it behind a recorded reading.
    pub fn check(self, now: u64, last: u64, committed: u64) -> Result<(), &'static str> {
        if matches!(self, Self::Bounded { .. }) && now < last {
            return Err("clock_rollback");
        }
        self.window(now)?;
        if self.remaining(committed) == Some(0) {
            return Err("poll_limit");
        }
        Ok(())
    }

    pub fn ended(self, now: u64) -> bool {
        matches!(self, Self::Bounded { end_at, .. } if now >= end_at)
    }
}

pub fn stale(now: u64, last: u64, interval_s: u64) -> bool {
    now < last || now - last > interval_s.saturating_mul(2).saturating_add(2)
}

/// A suspended host can stop the monotonic timer. Wake once on a clock
/// discontinuity and let the observation clock determine grace and decay.
pub fn poll_due(interval: u64, start_wall: u64, now: u64, elapsed: u64) -> bool {
    elapsed >= interval || now < start_wall || (now - start_wall).abs_diff(elapsed) > 2
}

/// Consecutive unsuccessful attempts, including a process lost mid-poll.
/// This policy only applies to managed observation. A grant has its own
/// protocol and must never be retried on the strength of this decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    Interrupted,
    InputUnavailable,
    StorageBusy,
    StorageUnavailable,
    StorageFull,
    InvalidInput,
    InvalidState,
}

impl Fault {
    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::Interrupted
                | Self::InputUnavailable
                | Self::StorageBusy
                | Self::StorageUnavailable
        )
    }
}

const DELAYS: [u64; 3] = [1, 2, 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailureRun {
    pub kind: Fault,
    pub consecutive: u8,
    pub at: u64,
}

impl FailureRun {
    pub fn valid(self) -> bool {
        (1..=DELAYS.len() + 1).contains(&usize::from(self.consecutive))
            && self.at <= i64::MAX as u64
    }

    pub fn next(previous: Option<Self>, kind: Fault, at: u64) -> Self {
        Self {
            kind,
            at,
            consecutive: previous.map_or(1, |f| f.consecutive.saturating_add(1)),
        }
    }

    pub fn retry_at(self) -> Option<u64> {
        if !self.kind.retryable() {
            return None;
        }
        let delay = DELAYS.get(usize::from(self.consecutive).checked_sub(1)?)?;
        self.at.checked_add(*delay)
    }

    /// An unstable wall clock must not create an unbounded wait or allow
    /// callers to spend another attempt early after restarting.
    pub fn wait(self, now: u64) -> Result<u64, &'static str> {
        if !self.kind.retryable() {
            return Err("repair_required");
        }
        let due = self.retry_at().ok_or("retry_exhausted")?;
        if now < self.at {
            return Err("clock_rollback");
        }
        Ok(due.saturating_sub(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclusive_deadline_and_independent_commit_limit() {
        let p = Policy::Bounded {
            start_at: 10,
            end_at: 20,
            max_polls: 2,
        };
        assert!(p.valid());
        assert_eq!(p.check(9, 0, 0), Err("before_window"));
        assert_eq!(p.check(10, 0, 0), Ok(()));
        assert_eq!(p.check(19, 10, 1), Ok(()));
        assert_eq!(p.check(20, 10, 1), Err("window_closed"));
        assert_eq!(p.check(15, 16, 1), Err("clock_rollback"));
        assert_eq!(p.check(11, 10, 2), Err("poll_limit"));
        assert_eq!(p.remaining(u64::MAX), Some(0));
        assert!(!Policy::default().managed());
        assert_eq!(Policy::Resume {}.check(1, 2, 50), Ok(()));
    }

    #[test]
    fn stale_uses_the_observation_gap_boundary() {
        assert!(!stale(122, 0, 60));
        assert!(stale(123, 0, 60));
        assert!(stale(1, 2, 60));
    }

    #[test]
    fn interrupted_and_transient_attempts_share_one_finite_budget() {
        let mut last = None;
        for (kind, delay) in [
            (Fault::Interrupted, 1),
            (Fault::InputUnavailable, 2),
            (Fault::StorageBusy, 4),
        ] {
            let run = FailureRun::next(last, kind, 100);
            assert_eq!(run.wait(99), Err("clock_rollback"));
            assert_eq!(run.wait(100), Ok(delay));
            assert_eq!(run.wait(100 + delay), Ok(0));
            last = Some(run);
        }
        let final_attempt = FailureRun::next(last, Fault::StorageUnavailable, 200);
        assert!(final_attempt.valid());
        assert_eq!(final_attempt.wait(1000), Err("retry_exhausted"));
        for fault in [Fault::InvalidInput, Fault::StorageFull, Fault::InvalidState] {
            let run = FailureRun::next(None, fault, 100);
            assert_eq!(run.wait(1000), Err("repair_required"));
        }
    }

    #[test]
    fn sleep_or_clock_step_ends_one_wait_without_extra_ticks() {
        assert!(!poll_due(60, 100, 161, 59));
        assert!(poll_due(60, 100, 160, 60));
        assert!(poll_due(60, 100, 3600, 1));
        assert!(poll_due(60, 100, 99, 1));
        assert!(poll_due(60, 100, 101, 5));
        assert!(!poll_due(60, 3600, 3600, 0));
    }
}
