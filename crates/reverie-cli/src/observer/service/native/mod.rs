//! User registrations only. Never run a shell command assembled from paths.
//! Capture all manager diagnostics, which can include private pathnames.
use super::Job;
use serde::Serialize;
use std::io;
use std::process::Command;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(super) use unix::{apply, directory, session};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(super) use windows::{apply, session};

#[derive(Clone, Copy, PartialEq)]
pub(in crate::observer::service) enum Action {
    Status,
    Install,
    Disable,
    Remove,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::observer::service) enum Native {
    Missing,
    Disabled,
    Enabled,
    Unavailable,
    Conflict,
}

fn unavailable() -> io::Error {
    io::Error::other("service_manager_unavailable")
}

fn conflict() -> io::Error {
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        "service_registration_conflict",
    )
}

pub(super) fn manager() -> &'static str {
    if cfg!(windows) {
        "task_scheduler"
    } else if cfg!(target_os = "macos") {
        "launchd"
    } else if std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .is_ok_and(|s| s.to_lowercase().contains("microsoft"))
    {
        "systemd_user_wsl"
    } else {
        "systemd_user"
    }
}

#[cfg(any(target_os = "macos", test))]
fn plist(job: &Job, enabled: bool) -> String {
    fn xml(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    let load = if enabled { "true" } else { "false" };
    let disabled = if enabled { "false" } else { "true" };
    let id = &job.id;
    let exe = xml(&job.exe);
    let home = xml(&job.home);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>org.reverie-d.observer-{id}</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>service</string><string>run</string><string>{id}</string></array>
<key>WorkingDirectory</key><string>{home}</string>
<key>Disabled</key><{disabled}/>
<key>RunAtLoad</key><{load}/>
<key>KeepAlive</key><false/>
<key>StandardOutPath</key><string>/dev/null</string>
<key>StandardErrorPath</key><string>/dev/null</string>
</dict></plist>
"#
    )
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn unit(job: &Job) -> String {
    // ':' disables environment substitution in ExecStart. Both settings
    // still interpret systemd specifiers. WorkingDirectory takes a raw path.
    let exe = job
        .exe
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    let home = job.home.replace('%', "%%");
    let id = &job.id;
    format!(
        r#"[Unit]
Description=Reverie observation

[Service]
Type=exec
WorkingDirectory={home}
ExecStart=:"{exe}" service run {id}
Restart=no
StandardOutput=null
StandardError=null

[Install]
WantedBy=default.target
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_arguments_preserve_data_and_do_not_delegate_retries() {
        let job = Job {
            id: "1".repeat(32),
            exe: "/a $d/%n/\"&<>é".into(),
            home: "/data & %h/李's home".into(),
            #[cfg(unix)]
            directory: "/test".into(),
            approval: None,
        };
        let text = plist(&job, true);
        let xml = roxmltree::Document::parse_with_options(
            &text,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .unwrap();
        let strings: Vec<_> = xml
            .descendants()
            .filter(|n| n.has_tag_name("string"))
            .map(|n| n.text().unwrap())
            .collect();
        assert_eq!(
            strings[1..6],
            [job.exe.as_str(), "service", "run", &job.id, &job.home]
        );
        assert!(text.contains("<key>KeepAlive</key><false/>"));
        assert!(plist(&job, false).contains("<key>RunAtLoad</key><false/>"));
        let text = unit(&job);
        assert!(text.contains("WorkingDirectory=/data & %%h/李's home\n"));
        assert!(text.contains(r#"ExecStart=:"/a $d/%%n/\"&<>é" service run "#));
        assert!(text.contains("\nRestart=no\n"));
    }
}
