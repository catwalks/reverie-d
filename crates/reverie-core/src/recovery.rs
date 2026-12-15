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

    /// Use at admission and immediately before commit. A clock rollback
    /// cannot extend a bounded run by moving it behind a recorded reading.
    pub fn check(self, now: u64, last: u64, committed: u64) -> Result<(), &'static str> {
        if let Self::Bounded {
            start_at, end_at, ..
        } = self
        {
            if now < last {
                return Err("clock_rollback");
            }
            if now < start_at {
                return Err("before_window");
            }
            if now >= end_at {
                return Err("window_closed");
            }
            if self.remaining(committed) == Some(0) {
                return Err("poll_limit");
            }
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
}
