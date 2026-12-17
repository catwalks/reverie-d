//! One foreground process group per cooperating writer. On Linux also adopt
//! orphaned grandchildren, including ones that left the original group.
use super::LaunchFailure;
use nix::errno::Errno;
use nix::sys::signal::{SigSet, SigmaskHow, Signal, killpg};
use nix::unistd::{Pid, getpgrp, tcgetpgrp, tcsetpgrp};
use std::io::{self, IsTerminal};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus};

pub(in crate::observer::delivery) struct Tree {
    leader: Child,
    group: Pid,
    foreground: bool,
}

// The wrapper, now in the background, must be able to take the terminal back.
// Change the signal mask only on this thread and only after spawn.
fn foreground(group: Pid) -> nix::Result<()> {
    let mut set = SigSet::empty();
    set.add(Signal::SIGTTOU);
    let previous = set.thread_swap_mask(SigmaskHow::SIG_BLOCK)?;
    let result = tcsetpgrp(io::stdin(), group);
    previous.thread_set_mask()?;
    result
}

impl Tree {
    pub(in crate::observer::delivery) fn spawn(
        mut command: Command,
        interactive: bool,
    ) -> Result<Self, LaunchFailure> {
        #[cfg(target_os = "linux")]
        nix::sys::prctl::set_child_subreaper(true).map_err(|_| LaunchFailure::Stopped)?;
        let terminal =
            interactive && io::stdin().is_terminal() && tcgetpgrp(io::stdin()) == Ok(getpgrp());
        let leader = command
            .process_group(0)
            .spawn()
            .map_err(|_| LaunchFailure::Stopped)?;
        let group = Pid::from_raw(leader.id() as i32);
        let mut tree = Self {
            leader,
            group,
            foreground: false,
        };
        if terminal {
            // A fast reader may already have been stopped by SIGTTIN.
            if foreground(group).is_ok() {
                tree.foreground = true;
                let _ = killpg(group, Signal::SIGCONT);
            } else if tree.leader.try_wait().ok().flatten().is_none() {
                tree.kill();
                return Err(LaunchFailure::Uncertain);
            }
        }
        Ok(tree)
    }

    pub(in crate::observer::delivery) fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        let Some(status) = self.leader.try_wait()? else {
            return Ok(None);
        };
        #[cfg(target_os = "linux")]
        loop {
            use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
            match waitpid(None, Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::StillAlive) => return Ok(None),
                Ok(_) | Err(Errno::EINTR) => continue,
                Err(Errno::ECHILD) => break,
                Err(error) => return Err(error.into()),
            }
        }
        #[cfg(not(target_os = "linux"))]
        match killpg(self.group, None) {
            Ok(()) => return Ok(None),
            Err(Errno::ESRCH) => (),
            Err(error) => return Err(error.into()),
        }
        Ok(Some(status))
    }

    pub(in crate::observer::delivery) fn kill(&mut self) {
        let _ = killpg(self.group, Signal::SIGKILL);
        let _ = self.leader.kill();
        let _ = self.leader.wait();
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if self.foreground {
            let _ = foreground(getpgrp());
        }
    }
}
