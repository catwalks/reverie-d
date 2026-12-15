//! Open one component at a time relative to pinned directories. Never re-open
//! checked file contents by their ambient path, including for card approval.
use std::ffi::OsStr;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};

use cap_fs_ext::{DirExt, FollowSymlinks, MetadataExt, OpenOptionsFollowExt};
use cap_std::fs::{Dir, DirBuilder, Metadata, OpenOptions};
#[cfg(unix)]
use cap_std::fs::{DirBuilderExt, OpenOptionsExt};

fn unsafe_path() -> io::Error {
    io::Error::other("unsafe_path")
}

fn check_link(meta: &Metadata) -> io::Result<()> {
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt as _;
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return Err(unsafe_path());
        }
    }
    if meta.is_symlink() {
        return Err(unsafe_path());
    }
    Ok(())
}

fn check_name(name: &OsStr) -> io::Result<()> {
    let mut parts = Path::new(name).components();
    if parts.next() != Some(Component::Normal(name)) || parts.next().is_some() {
        return Err(unsafe_path());
    }
    #[cfg(windows)]
    if name.to_string_lossy().contains(':') || name.to_string_lossy().ends_with(['.', ' ']) {
        return Err(unsafe_path());
    }
    Ok(())
}

pub fn child(dir: &Dir, name: &OsStr, create: bool) -> io::Result<Dir> {
    check_name(name)?;
    match dir.symlink_metadata(name) {
        Ok(m) => check_link(&m)?,
        Err(e) if create && e.kind() == ErrorKind::NotFound => {
            let mut builder = DirBuilder::new();
            #[cfg(unix)]
            builder.mode(0o700);
            // Concurrent first start and stop can both need leases/. Open
            // and validate the winner's directory without following links.
            if let Err(e) = dir.create_dir_with(name, builder.recursive(false))
                && e.kind() != ErrorKind::AlreadyExists
            {
                return Err(e);
            }
        }
        Err(e) => return Err(e),
    }
    let child = dir.open_dir_nofollow(name)?;
    check_link(&child.dir_metadata()?)?;
    Ok(child)
}

pub fn read(dir: &Dir, name: &OsStr, limit: usize) -> io::Result<String> {
    check_name(name)?;
    let meta = dir.symlink_metadata(name)?;
    check_link(&meta)?;
    if !meta.is_file() {
        return Err(unsafe_path());
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.custom_flags(libc::O_NONBLOCK);
    let file = dir.open_with(name, &options)?;
    let meta = file.metadata()?;
    check_link(&meta)?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > limit as u64 {
        return Err(unsafe_path());
    }
    let mut text = String::new();
    file.take((limit as u64).saturating_add(1))
        .read_to_string(&mut text)?;
    if text.len() > limit || text.len() as u64 != meta.len() {
        return Err(io::Error::other("incomplete_read"));
    }
    Ok(text)
}

pub fn create_new(dir: &Dir, name: &OsStr, bytes: &[u8]) -> io::Result<bool> {
    check_name(name)?;
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.mode(0o600);
    match dir.open_with(name, &options) {
        Ok(mut f) => {
            f.write_all(bytes)?;
            f.sync_all()?;
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

type FileId = (u64, u64);

pub struct Location {
    pub dir: Dir,
    // Set only on a supervised observer's pinned home.
    pub service_ticket: Option<String>,
    path: PathBuf,
    ancestors: Vec<FileId>,
}

fn file_id(dir: &Dir) -> io::Result<FileId> {
    let m = dir.dir_metadata()?;
    Ok((m.dev(), m.ino()))
}

const RESERVED: &[&str] = &[
    "consent.toml",
    "temperament.toml",
    "lexicon",
    "state.db",
    "sparks.jsonl",
    "reverie.sock",
    "inbox",
    "outbox",
    "leases",
    "logs",
    "paused",
    "stopped",
    "recovery.id",
    ".recovery.id.pending",
    "WITHDRAWN",
    "service.json",
    ".service.json.pending",
    "service-run.json",
    ".service-run.json.pending",
    "state",
    "config",
    "output",
];

impl Location {
    pub fn socket_path(&self) -> PathBuf {
        self.path.join("reverie.sock")
    }

    #[cfg(unix)]
    pub fn prepare_socket(&self) -> io::Result<()> {
        use cap_std::fs::PermissionsExt;
        use std::os::unix::fs::FileTypeExt;
        if self.dir.dir_metadata()?.permissions().mode() & 0o077 != 0 {
            return Err(unsafe_path());
        }
        // The caller holds the identity lock. A killed coordinator can leave
        // a socket behind. Never unlink an arbitrary object in its place.
        let socket = self.socket_path();
        match std::fs::symlink_metadata(&socket) {
            Ok(m) if m.file_type().is_socket() => self.dir.remove_file("reverie.sock"),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            _ => Err(unsafe_path()),
        }
    }
    fn id(&self) -> FileId {
        *self.ancestors.last().expect("directory has an identity")
    }

    fn walk(path: &Path, home: Option<&Self>, create: bool) -> io::Result<Self> {
        if path.as_os_str().is_empty() {
            return Err(unsafe_path());
        }
        // macOS exposes these system directories as symlinks, including TMPDIR.
        #[cfg(target_os = "macos")]
        let system_path = ["/var", "/tmp"].iter().find_map(|prefix| {
            path.strip_prefix(prefix)
                .ok()
                .map(|tail| Path::new("/private").join(&prefix[1..]).join(tail))
        });
        #[cfg(target_os = "macos")]
        let path = system_path.as_deref().unwrap_or(path);

        let mut parts = path.components();
        let mut location = if path.is_absolute() {
            let mut anchor = PathBuf::new();
            #[cfg(windows)]
            {
                use std::path::Prefix;
                let Some(Component::Prefix(prefix)) = parts.next() else {
                    return Err(unsafe_path());
                };
                if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                    return Err(unsafe_path());
                }
                anchor.push(prefix.as_os_str());
            }
            let Some(root @ Component::RootDir) = parts.next() else {
                return Err(unsafe_path());
            };
            anchor.push(root);
            let dir = Dir::open_ambient_dir(&anchor, cap_std::ambient_authority())?;
            Self {
                path: anchor,
                service_ticket: None,
                ancestors: vec![file_id(&dir)?],
                dir,
            }
        } else {
            let home = home.ok_or_else(unsafe_path)?;
            Self {
                dir: home.dir.try_clone()?,
                service_ticket: None,
                path: home.path.clone(),
                ancestors: home.ancestors.clone(),
            }
        };
        for part in parts {
            let name = match part {
                Component::Normal(name) => name,
                Component::CurDir => continue,
                _ => return Err(unsafe_path()),
            };
            if home.is_some_and(|h| h.id() == location.id())
                && RESERVED.iter().any(|s| name.eq_ignore_ascii_case(s))
            {
                return Err(unsafe_path());
            }
            location.dir = child(&location.dir, name, create)?;
            location.path.push(name);
            location.ancestors.push(file_id(&location.dir)?);
        }
        Ok(location)
    }

    pub fn absolute(path: &Path, create: bool) -> io::Result<Self> {
        Self::walk(path, None, create)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn home(create: bool) -> io::Result<Self> {
        let path = match std::env::var_os("REVERIE_HOME") {
            Some(s) if s.is_empty() => return Err(unsafe_path()),
            Some(s) => PathBuf::from(s),
            None => directories::BaseDirs::new()
                .ok_or_else(unsafe_path)?
                .data_local_dir()
                .join("reverie-d"),
        };
        Self::walk(&std::env::current_dir()?.join(path), None, create)
    }

    pub fn workspace(&self, path: &Path) -> io::Result<PathBuf> {
        let workspace = Self::walk(path, None, false)?;
        if workspace.ancestors.contains(&self.id())
            || self.ancestors.contains(&workspace.id())
            || Self::home(false)?.id() != self.id()
        {
            return Err(unsafe_path());
        }
        Ok(workspace.path)
    }

    pub fn scratch(&self) -> io::Result<tempfile::TempDir> {
        if Self::home(false)?.id() != self.id() {
            return Err(unsafe_path());
        }
        tempfile::Builder::new()
            .prefix(".codex-")
            .tempdir_in(&self.path)
    }

    pub fn roots(&self, paths: &[PathBuf]) -> io::Result<Vec<Dir>> {
        let mut roots: Vec<Location> = Vec::new();
        for path in paths {
            let location = Self::walk(path, Some(self), false)?;
            if self.ancestors.contains(&location.id())
                || roots.iter().any(|other| {
                    other.ancestors.contains(&location.id())
                        || location.ancestors.contains(&other.id())
                })
            {
                return Err(unsafe_path());
            }
            roots.push(location);
        }
        Ok(roots.into_iter().map(|r| r.dir).collect())
    }

    /// SQLite opens by path. Check the home identity and reserved siblings
    /// before also asking SQLite for a no-follow open.
    pub fn database(&self, create: bool) -> io::Result<Option<PathBuf>> {
        if Self::home(false)?.id() != self.id() {
            return Err(unsafe_path());
        }
        self.checked_database(create)
    }

    // The login supervisor pins its working directory independently of
    // the inherited REVERIE_HOME. Never create a database for maintenance.
    pub fn maintenance_database(&self) -> io::Result<Option<PathBuf>> {
        if Self::absolute(&self.path, false)?.id() != self.id() {
            return Err(unsafe_path());
        }
        self.checked_database(false)
    }

    fn checked_database(&self, create: bool) -> io::Result<Option<PathBuf>> {
        // A concurrent SQLite commit can unlink the rollback journal while
        // we check it. Windows can report zero links on the open handle.
        // Accept a failed check only if a fresh no-follow lookup confirms
        // the journal has disappeared.
        const JOURNAL: &str = "state.db-journal";
        if let Err(error) = private_file(&self.dir, JOURNAL, false)
            && !matches!(self.dir.symlink_metadata(JOURNAL), Err(e) if e.kind() == ErrorKind::NotFound)
        {
            return Err(error);
        }
        for name in ["state.db-wal", "state.db-shm"] {
            if private_file(&self.dir, name, false)?.is_some() {
                return Err(unsafe_path());
            }
        }
        if private_file(&self.dir, "state.db", create)?.is_none() {
            return Ok(None);
        }
        Ok(Some(self.path.join("state.db")))
    }

    pub fn daemon_lock(&self, create: bool) -> io::Result<Option<std::fs::File>> {
        self.lease("active.lock", create)
    }

    pub fn lease(&self, name: &str, create: bool) -> io::Result<Option<std::fs::File>> {
        let leases = match child(&self.dir, "leases".as_ref(), create) {
            Err(e) if !create && e.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        private_file(&leases, name, create)
    }

    /// Serialize stop requests with arming and the final poll/grant commit.
    /// This lock is never held while waiting for the next poll.
    pub fn control_lock(&self) -> io::Result<std::fs::File> {
        let leases = child(&self.dir, "leases".as_ref(), true)?;
        let lock = private_file(&leases, "control.lock", true)?.ok_or_else(unsafe_path)?;
        lock.lock()?;
        Ok(lock)
    }

    pub fn sync_home(&self) -> io::Result<()> {
        #[cfg(unix)]
        self.dir.open(".")?.sync_all()?;
        Ok(())
    }

    pub fn recovery_id(&self, salt: &[u8; 32]) -> String {
        // A copy into a different directory needs an independent enrollment.
        let path = self.path.as_os_str().as_encoded_bytes();
        reverie_core::projection::revision(&format!("reverie/recovery/v1/{salt:x?}/{path:x?}"))
    }
}

/// Replace only reserved, regular export files. Never open a destination for
/// truncation. The coordinator owns these names while it holds the home lock.
pub fn export(dir: &Dir, name: &str, contents: Option<&[u8]>) -> io::Result<()> {
    let pending = format!(".{name}.pending");
    if private_file(dir, &pending, false)?.is_some() {
        dir.remove_file(&pending)?;
    }
    let exists = private_file(dir, name, false)?.is_some();
    if let Some(bytes) = contents {
        if !create_new(dir, pending.as_ref(), bytes)? {
            return Err(unsafe_path());
        }
        dir.rename(&pending, dir, name)?;
    } else if exists {
        dir.remove_file(name)?;
    }
    Ok(())
}

fn private_file(dir: &Dir, name: &str, create: bool) -> io::Result<Option<std::fs::File>> {
    match dir.symlink_metadata(name) {
        Ok(m) => {
            check_link(&m)?;
            if !m.is_file() {
                return Err(unsafe_path());
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            if !create {
                return Ok(None);
            }
            create_new(dir, name.as_ref(), &[])?;
        }
        Err(e) => return Err(e),
    }
    let mut options = OpenOptions::new();
    options.read(true).write(create).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.custom_flags(libc::O_NONBLOCK);
    let file = dir.open_with(name, &options)?;
    let meta = file.metadata()?;
    check_link(&meta)?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(unsafe_path());
    }
    Ok(Some(file.into_std()))
}
