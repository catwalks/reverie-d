use super::{Action, Command, Job, Native, conflict, io, unavailable};
use crate::files::{self, Location};

fn invoke(program: &str, args: &[&str]) -> io::Result<String> {
    let result = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|_| unavailable())?;
    if !result.status.success() {
        return Err(unavailable());
    }
    String::from_utf8(result.stdout).map_err(|_| unavailable())
}

fn uid() -> io::Result<String> {
    let user = invoke("/usr/bin/id", &["-u"])?;
    user.trim()
        .parse::<u32>()
        .map(|id| id.to_string())
        .map_err(|_| unavailable())
}

#[cfg(target_os = "macos")]
pub(in crate::observer::service) fn session() -> io::Result<()> {
    invoke("/bin/launchctl", &["print", &format!("gui/{}", uid()?)]).map(|_| ())
}

#[cfg(not(target_os = "macos"))]
pub(in crate::observer::service) fn session() -> io::Result<()> {
    let info = invoke(
        "/usr/bin/loginctl",
        &["show-user", &uid()?, "-p", "Sessions", "-p", "Linger"],
    )?;
    if !logged_in(&info) {
        return Err(io::Error::other("user_session_required"));
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn logged_in(info: &str) -> bool {
    info.lines().any(|l| l == "Linger=no")
        && info.lines().any(|l| {
            l.strip_prefix("Sessions=")
                .is_some_and(|s| !s.trim().is_empty())
        })
}

#[cfg(all(test, not(target_os = "macos")))]
#[test]
fn login_requires_a_session_and_no_lingering() {
    assert!(logged_in("Linger=no\nSessions=3 5\n"));
    assert!(!logged_in("Linger=yes\nSessions=3\n"));
    assert!(!logged_in("Sessions=\nLinger=no\n"));
    assert!(!logged_in(""));
}

fn definition(dir: &Location, name: &str) -> io::Result<Option<String>> {
    match files::read(&dir.dir, name.as_ref(), super::super::LIMIT) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(conflict()),
    }
}

fn create(dir: &Location, name: &str, text: &str) -> io::Result<()> {
    if !files::create_new(&dir.dir, name.as_ref(), text.as_bytes()).map_err(|_| conflict())? {
        return Err(conflict());
    }
    dir.sync_home().map_err(|_| unavailable())
}

#[cfg(test)]
#[test]
fn never_replace_an_edited_definition_or_switch_config_directories() {
    let temp = tempfile::tempdir().unwrap();
    let dir = Location::absolute(temp.path(), false).unwrap();
    let job = Job {
        id: super::super::nonce().unwrap(),
        home: "/home/test".into(),
        directory: temp.path().to_str().unwrap().into(),
        exe: "/usr/bin/reverie".into(),
        approval: None,
    };
    #[cfg(target_os = "macos")]
    let name = format!("org.reverie-d.observer-{}.plist", job.id);
    #[cfg(not(target_os = "macos"))]
    let name = format!("reverie-observer-{}.service", job.id);
    create(&dir, &name, "edited").unwrap();
    for action in [
        Action::Status,
        Action::Install,
        Action::Disable,
        Action::Remove,
    ] {
        assert!(apply(&job, action).is_err());
        assert!(manage(&dir, &job, action).is_err());
        assert_eq!(definition(&dir, &name).unwrap().unwrap(), "edited");
    }
}

pub(in crate::observer::service) fn directory() -> io::Result<String> {
    let base = directories::BaseDirs::new().ok_or_else(unavailable)?;
    #[cfg(target_os = "macos")]
    let path = base.home_dir().join("Library/LaunchAgents");
    #[cfg(not(target_os = "macos"))]
    let path = base.config_dir().join("systemd/user");
    super::super::path_text(&path)
}

pub(in crate::observer::service) fn apply(job: &Job, action: Action) -> io::Result<Native> {
    // An invocation with a different HOME or XDG_CONFIG_HOME must not
    // forget the real registration when removing the local receipt.
    let path = directory()?;
    if job.directory != path {
        return Err(conflict());
    }
    match Location::absolute(path.as_ref(), action == Action::Install) {
        Ok(dir) => manage(&dir, job, action),
        Err(e) if e.kind() == io::ErrorKind::NotFound && action != Action::Install => {
            Ok(Native::Missing)
        }
        Err(_) => Err(unavailable()),
    }
}

#[cfg(not(target_os = "macos"))]
fn manage(dir: &Location, job: &Job, action: Action) -> io::Result<Native> {
    let ctl = |args: &[&str]| {
        let mut command = vec!["--user"];
        command.extend_from_slice(args);
        invoke("/usr/bin/systemctl", &command)
    };
    if job.home.ends_with([' ', '\\']) {
        return Err(io::Error::other("unsupported_service_path"));
    }
    let name = format!("reverie-observer-{}.service", job.id);
    let path = dir.path().join(&name);
    let text = super::unit(job);
    let existing = definition(dir, &name)?;
    if existing.as_ref().is_some_and(|s| s != &text) {
        return Err(conflict());
    }
    let inspect = || -> io::Result<Native> {
        let info = ctl(&[
            "show",
            "-p",
            "FragmentPath,DropInPaths,UnitFileState",
            &name,
        ])?;
        let prop = |key: &str| {
            info.lines()
                .find_map(|l| l.strip_prefix(key))
                .ok_or_else(unavailable)
        };
        let fragment = prop("FragmentPath=")?;
        if !prop("DropInPaths=")?.is_empty()
            || (!fragment.is_empty() && Some(fragment) != path.to_str())
        {
            return Err(conflict());
        }
        match prop("UnitFileState=")? {
            "enabled" => Ok(Native::Enabled),
            "disabled" => Ok(Native::Disabled),
            "" => Ok(Native::Missing),
            _ => Err(conflict()),
        }
    };
    let current = inspect()?;
    if action == Action::Status {
        return Ok(current);
    }
    if action == Action::Install {
        if existing.is_none() {
            create(dir, &name, &text)?;
        }
        ctl(&["daemon-reload"])?;
        if inspect()? == Native::Missing {
            return Err(unavailable());
        }
        ctl(&["enable", "--now", &name])?;
        return Ok(Native::Enabled);
    }
    if existing.is_none() {
        return if current == Native::Missing {
            Ok(Native::Missing)
        } else {
            Err(conflict())
        };
    }
    ctl(&["disable", "--now", &name])?;
    if action == Action::Remove {
        dir.dir.remove_file(&name).map_err(|_| unavailable())?;
        ctl(&["daemon-reload"])?;
        return Ok(Native::Missing);
    }
    Ok(Native::Disabled)
}

#[cfg(target_os = "macos")]
fn manage(dir: &Location, job: &Job, action: Action) -> io::Result<Native> {
    let domain = format!("gui/{}", uid()?);
    let label = format!("org.reverie-d.observer-{}", job.id);
    let target = format!("{domain}/{label}");
    let name = format!("{label}.plist");
    let path = dir.path().join(&name);
    let path = path.to_str().ok_or_else(unavailable)?;
    let enabled = super::plist(job, true);
    let disabled = super::plist(job, false);
    let current = match definition(dir, &name)? {
        None => Native::Missing,
        Some(s) if s == enabled => Native::Enabled,
        Some(s) if s == disabled => Native::Disabled,
        _ => return Err(conflict()),
    };
    if action == Action::Status {
        return Ok(current);
    }
    session()?;
    let ctl = |args: &[&str]| invoke("/bin/launchctl", args);
    let info = Command::new("/bin/launchctl")
        .args(["print", &target])
        .output()
        .map_err(|_| unavailable())?;
    if info.status.success() {
        let listing = String::from_utf8_lossy(&info.stdout);
        if current == Native::Missing
            || !listing
                .lines()
                .any(|s| s.trim() == format!("path = {path}"))
        {
            return Err(conflict());
        }
        ctl(&["bootout", &target])?;
    } else if info.status.code() != Some(113) {
        return Err(unavailable());
    }
    if action == Action::Remove {
        if current != Native::Missing {
            dir.dir.remove_file(&name).map_err(|_| unavailable())?;
        }
        return Ok(Native::Missing);
    }
    let install = action == Action::Install;
    if current == Native::Missing {
        if !install {
            return Ok(Native::Missing);
        }
        create(dir, &name, &enabled)?;
    } else {
        let text = if install { &enabled } else { &disabled };
        files::export(&dir.dir, &name, Some(text.as_bytes())).map_err(|_| unavailable())?;
        dir.sync_home().map_err(|_| unavailable())?;
    }
    if install {
        ctl(&["bootstrap", &domain, path])?;
        Ok(Native::Enabled)
    } else {
        Ok(Native::Disabled)
    }
}
