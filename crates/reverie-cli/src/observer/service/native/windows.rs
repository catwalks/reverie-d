use super::{Action, Command, Job, Native, conflict, io, unavailable};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;

pub(in crate::observer::service) fn session() -> io::Result<()> {
    // Task Scheduler itself enforces the interactive user token.
    Ok(())
}

pub(in crate::observer::service) fn apply(job: &Job, action: Action) -> io::Result<Native> {
    // Task Scheduler expands environment references and task variables.
    if [&job.exe, &job.home]
        .iter()
        .any(|s| s.contains('%') || s.contains("$(") || s.contains('"'))
    {
        return Err(io::Error::other("unsupported_service_path"));
    }
    let root = PathBuf::from(std::env::var_os("SystemRoot").ok_or_else(unavailable)?);
    let ps = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let operation = match action {
        Action::Status => "status",
        Action::Install => "install",
        Action::Disable => "disable",
        Action::Remove => "remove",
    };
    let result = Command::new(ps)
        .creation_flags(0x08000000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("task.ps1"),
        ])
        .env("REVERIE_JOB_ID", &job.id)
        .env("REVERIE_JOB_EXE", &job.exe)
        .env("REVERIE_JOB_HOME", &job.home)
        .env("REVERIE_JOB_OPERATION", operation)
        .output()
        .map_err(|_| unavailable())?;
    match result.status.code() {
        Some(10) => Ok(Native::Missing),
        Some(11) => Ok(Native::Disabled),
        Some(12) => Ok(Native::Enabled),
        Some(13) => Err(conflict()),
        _ => Err(unavailable()),
    }
}
