//! Assignment while suspended avoids a race with a short-lived launcher.
use super::LaunchFailure;
use process_wrap::std::{ChildWrapper, CommandWrap, JobObject, KillOnDrop};
use std::io;
use std::process::{Command, ExitStatus};

pub(super) struct Tree(Box<dyn ChildWrapper>);

impl Tree {
    pub(super) fn spawn(command: Command, _: bool) -> Result<Self, LaunchFailure> {
        let mut command = CommandWrap::from(command);
        command.wrap(JobObject).wrap(KillOnDrop);
        // Job setup can fail after the suspended process was created.
        command.spawn().map(Self).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => LaunchFailure::Stopped,
            _ => LaunchFailure::Uncertain,
        })
    }

    pub(super) fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        self.0.try_wait()
    }

    pub(super) fn kill(&mut self) {
        let _ = self.0.start_kill();
    }
}
