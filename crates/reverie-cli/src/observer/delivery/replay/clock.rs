//! Real deadlines are independent of all virtual readings. A pause simply
//! consumes real time. Redistribute the remaining interval after each pause.
use std::cell::Cell;
use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::timeline::SCANS;

pub(super) const HOUR: Duration = Duration::from_secs(3600);
pub(super) const INVOCATION: Duration = Duration::from_secs(180);
const SHUTDOWN: Duration = Duration::from_secs(10);
pub(super) const HEARTBEAT: Duration = Duration::from_millis(40);

pub(super) struct Timer {
    started: Instant,
    calendar: Cell<SystemTime>,
    #[cfg(target_os = "linux")]
    boot: Option<Duration>,
    end: Instant,
    pace_end: Option<Instant>,
    due: Cell<Instant>,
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
            calendar: Cell::new(SystemTime::now()),
            due: Cell::new(started),
            #[cfg(target_os = "linux")]
            boot: nix::time::ClockId::CLOCK_BOOTTIME
                .now()
                .ok()
                .map(Duration::from),
            end,
            pace_end: pace.map(|p| (started + p).min(end - SHUTDOWN - Duration::from_secs(2))),
            expires,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    // Charge elapsed time even across a backwards UTC adjustment. A forward
    // adjustment can shorten permission permanently but never advances replay.
    fn calendar_at(&self, wall: SystemTime, elapsed: Duration) -> io::Result<u64> {
        let time = wall.max(self.calendar.get() + elapsed);
        self.calendar.set(time - elapsed);
        time.duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .map_err(|_| io::Error::other("invalid_real_clock"))
    }

    pub fn check(&self) -> io::Result<()> {
        // Use a second elapsed clock to detect suspension. UTC can be stepped
        // by the host even when both elapsed clocks and every lease are sound.
        #[cfg(target_os = "linux")]
        {
            let now = Duration::from(
                nix::time::ClockId::CLOCK_BOOTTIME
                    .now()
                    .map_err(io::Error::other)?,
            );
            let boot_elapsed = self
                .boot
                .and_then(|start| now.checked_sub(start))
                .ok_or_else(|| io::Error::other("invalid_elapsed_clock"))?;
            if boot_elapsed.abs_diff(self.elapsed()) > Duration::from_secs(1) {
                return Err(io::Error::other("elapsed_clock_gap"));
            }
        }
        if let Some(expires) = self.expires
            && self.calendar_at(SystemTime::now(), self.elapsed())? >= expires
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
                Some(expires) => {
                    self.calendar_at(SystemTime::now(), self.elapsed())?
                        .saturating_add(reserve.as_secs())
                        < expires
                }
                None => true,
            })
    }

    // Advance the prior absolute deadline only for intentional freezes.
    // Charging scan costs again as sleep would accumulate lateness.
    pub fn pause(&self, elapsed: Duration) {
        self.due.set(self.due.get() + elapsed);
    }

    fn next(&self, completed: u64, end: Instant) -> Instant {
        let prior = self.due.get().min(end);
        let target = prior + end.duration_since(prior) / (SCANS + 1 - completed) as u32;
        self.due.set(target);
        target
    }

    pub fn pace(
        &self,
        completed: u64,
        mut control: impl FnMut() -> io::Result<()>,
    ) -> io::Result<()> {
        let Some(end) = self.pace_end else {
            return Ok(());
        };
        // Include the final minute even though the end itself has no scan.
        let next = self.next(completed, end);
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
    fn only_pauses_redistribute_pacing_and_the_last_deadline_stays_fixed() {
        let t = Timer::new(Some(Duration::from_secs(180)), None);
        let end = t.pace_end.unwrap();
        let start = t.started;
        t.pause(Duration::from_secs(12));
        let first = t.next(1, end);
        assert_eq!(
            first,
            start + Duration::from_secs(12) + Duration::from_secs(168) / (SCANS as u32)
        );
        // Deadlines follow prior targets, not when the previous scan ended.
        let mut last = first;
        for i in 2..=SCANS {
            if i == 5041 {
                t.pause(Duration::from_secs(40));
            }
            let next = t.next(i, end);
            assert!(next > last && next <= end);
            last = next;
        }
        assert_eq!(last, end);
        let overrun = Timer::new(Some(Duration::from_secs(1)), None);
        overrun.pause(Duration::from_secs(2));
        assert_eq!(
            overrun.next(1, overrun.pace_end.unwrap()),
            overrun.pace_end.unwrap()
        );
    }

    #[test]
    fn calendar_corrections_only_shorten_authority() {
        let timer = Timer::new(None, None);
        let anchor = UNIX_EPOCH + Duration::from_secs(1000);
        timer.calendar.set(anchor);
        assert_eq!(
            timer
                .calendar_at(anchor - Duration::from_secs(10), Duration::from_secs(30))
                .unwrap(),
            1030
        );
        assert_eq!(
            timer
                .calendar_at(anchor + Duration::from_secs(42), Duration::from_secs(32))
                .unwrap(),
            1042
        );
        assert_eq!(
            timer.calendar_at(anchor, Duration::from_secs(35)).unwrap(),
            1045
        );
        #[cfg(target_os = "linux")]
        {
            let mut timer = timer;
            timer.boot = Some(Duration::ZERO);
            assert!(timer.check().is_err());
        }
    }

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
