//! Real deadlines are independent of all virtual readings. A pause simply
//! consumes real time. Redistribute the remaining interval after each pause.
use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::timeline::SCANS;

pub(super) const HOUR: Duration = Duration::from_secs(3600);
pub(super) const INVOCATION: Duration = Duration::from_secs(180);
const SHUTDOWN: Duration = Duration::from_secs(10);
pub(super) const HEARTBEAT: Duration = Duration::from_millis(40);

pub(super) struct Timer {
    started: Instant,
    calendar: SystemTime,
    end: Instant,
    pace_end: Option<Instant>,
    expires: Option<u64>,
}

pub(super) fn unix_now() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| io::Error::other("invalid_real_clock"))
}

impl Timer {
    pub fn new(pace: Option<Duration>, expires: Option<u64>) -> Self {
        let started = Instant::now();
        let end = started + HOUR;
        Self {
            started,
            calendar: SystemTime::now(),
            end,
            pace_end: pace.map(|p| (started + p).min(end - SHUTDOWN - Duration::from_secs(2))),
            expires,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn check(&self) -> io::Result<()> {
        // A suspend or adjustment cannot enlarge either window. Require a
        // fresh experiment after an unexplained discontinuity in real time.
        let wall = self
            .calendar
            .elapsed()
            .map_err(|_| io::Error::other("real_clock_changed"))?;
        if wall.abs_diff(self.elapsed()) > Duration::from_secs(2) {
            return Err(io::Error::other("real_clock_changed"));
        }
        if let Some(expires) = self.expires
            && unix_now()? >= expires
        {
            return Err(io::Error::other("authorization_expired"));
        }
        if Instant::now() >= self.end - SHUTDOWN {
            return Err(io::Error::other("run_deadline"));
        }
        Ok(())
    }

    pub fn can_dispatch(&self) -> io::Result<bool> {
        self.check()?;
        let reserve = INVOCATION + SHUTDOWN;
        Ok(Instant::now() + reserve <= self.end
            && match self.expires {
                Some(expires) => unix_now()?.saturating_add(reserve.as_secs()) < expires,
                None => true,
            })
    }

    pub fn pace(
        &self,
        completed: u64,
        mut control: impl FnMut() -> io::Result<()>,
    ) -> io::Result<()> {
        let Some(end) = self.pace_end else {
            return Ok(());
        };
        let now = Instant::now();
        // Include the final minute even though the end itself has no scan.
        let next = now + end.saturating_duration_since(now) / (SCANS + 1 - completed) as u32;
        loop {
            self.check()?;
            control()?;
            let left = next.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            std::thread::sleep(HEARTBEAT.min(left));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_real_deadlines_and_stop_during_pause() {
        let mut fast = Timer::new(Some(Duration::from_secs(1)), None);
        let slow = Timer::new(Some(HOUR), None);
        assert!(fast.can_dispatch().unwrap() && slow.can_dispatch().unwrap());
        let expired = Timer::new(None, Some(unix_now().unwrap()));
        assert!(expired.check().is_err());
        let late = Timer::new(None, Some(unix_now().unwrap() + 180));
        assert!(!late.can_dispatch().unwrap());
        fast.end = Instant::now() + INVOCATION;
        assert!(!fast.can_dispatch().unwrap());
        fast.end = Instant::now() + SHUTDOWN;
        assert!(fast.check().is_err());
        let mut count = 0;
        let result = slow.pace(SCANS, || {
            count += 1;
            if count == 2 {
                return Err(io::Error::other("operator_stop"));
            }
            Ok(())
        });
        assert_eq!(result.unwrap_err().to_string(), "operator_stop");
    }
}
