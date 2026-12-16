//! Linux-only disposable process boundary. The same command, input, answer
//! validation and supervised tree serve the rehearsal and the approved peer.
use std::fs;
use std::io::{self, Read, Seek, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};

use reverie_core::delivery::Completion;
use reverie_core::projection::Envelope;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::super::harness::codex;
use super::timeline;
use crate::files::{self, Location};

pub(super) const STAND_IN: &str = include_str!("standin.sh");

pub(super) struct Invocation {
    scratch: TempDir,
    pub command: Command,
}

pub(super) fn digest(path: &Path, mut dest: impl Write) -> io::Result<String> {
    if !path.is_absolute() {
        return Err(io::Error::other("absolute_executable_required"));
    }
    let mut input = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let metadata = input.metadata()?;
    if !metadata.is_file()
        || metadata.permissions().mode() & 0o111 == 0
        || metadata.len() > 512 * 1024 * 1024
    {
        return Err(io::Error::other("invalid_executable"));
    }
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        dest.write_all(&buffer[..count])?;
    }
    Ok(format!("{:x}", hash.finalize()))
}

pub(super) enum Adapter<'a> {
    Offline(&'a str),
    Approved {
        path: &'a Path,
        sha256: &'a str,
        socket: &'a Path,
        limit: u64,
        expires: u64,
        from: u64,
        socket_id: (u64, u64),
        approval: &'a str,
    },
}

impl Invocation {
    pub fn prepare(
        root: &Path,
        adapter: Adapter<'_>,
        model: &str,
        effort: &str,
        envelope: Option<&Envelope>,
    ) -> io::Result<Self> {
        let scratch = tempfile::Builder::new()
            .prefix("session-")
            .tempdir_in(root)?;
        let base = scratch.path();
        fs::create_dir(base.join("root"))?;
        fs::create_dir(base.join("reply"))?;
        let program = base.join("adapter");
        let mut file = fs::File::create_new(&program)?;
        let provider = match adapter {
            Adapter::Offline(script) => {
                file.write_all(script.as_bytes())?;
                serde_json::json!({"model":model,"effort":effort,"socket":null})
            }
            Adapter::Approved {
                path,
                sha256,
                socket,
                limit,
                expires,
                from,
                socket_id,
                approval,
            } => {
                if digest(path, &mut file)? != sha256 {
                    return Err(io::Error::other("executable_changed"));
                }
                serde_json::json!({"model":model,"effort":effort,"socket":socket,"limit":limit,"from":from,
                    "expires":expires,"socket_id":socket_id,"approval":approval})
            }
        };
        fs::write(base.join("provider.json"), serde_json::to_vec(&provider)?)?;
        fs::write(base.join("provider.py"), include_str!("provider.py"))?;
        fs::write(base.join("sandbox.sh"), include_str!("sandbox.sh"))?;
        file.set_permissions(fs::Permissions::from_mode(0o500))?;
        fs::write(base.join("choice.json"), codex::SCHEMA)?;
        let mut input = tempfile::tempfile_in(base)?;
        if let Some(env) = envelope {
            codex::spark_input(&mut input, env)?;
        } else {
            input.write_all(timeline::BRIEF.as_bytes())?;
        }
        input.rewind()?;
        // If the controlling process itself dies, the namespace owner must
        // also exit. --kill-child then tears down both PID namespaces. The
        // original debit remains uncertain until explicit reconciliation.
        let mut command = Command::new("/usr/bin/setpriv");
        command
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/bin")
            .current_dir(base)
            .args([
                "--pdeathsig",
                "KILL",
                "/usr/bin/unshare",
                "--user",
                "--map-root-user",
                "--mount",
                "--ipc",
                "--net",
                "--pid",
                "--fork",
                "--kill-child=KILL",
                "/bin/sh",
                "-ec",
                include_str!("namespace.sh"),
                "replay",
            ])
            .arg(base)
            .arg(root.join("workspace"));
        codex::arguments(&mut command, true, Some(model), Some(effort));
        command.args(["-c",r#"model_provider="m7""#,"-c",
            r#"model_providers.m7={name="M7",base_url="http://127.0.0.1:8715/v1",wire_api="responses",request_max_retries=0,stream_max_retries=0}"#]);
        if envelope.is_some() {
            command.args(["--output-schema", "/choice.json"]);
        }
        let answer = if envelope.is_some() {
            "/reply/answer.json"
        } else {
            "/dev/null"
        };
        command
            .args(["--output-last-message", answer, "-"])
            .stdin(input)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(Self { scratch, command })
    }

    // The watchdog in the outer namespace also expires while the Rust
    // supervisor is stalled. Publish only a successfully renewed lease.
    pub fn now() -> io::Result<std::time::Duration> {
        nix::time::ClockId::CLOCK_BOOTTIME
            .now()
            .map(Into::into)
            .map_err(io::Error::other)
    }

    pub fn pulse(
        scratch: &TempDir,
        end: std::time::Duration,
        renewed: std::time::Duration,
    ) -> io::Result<()> {
        let lease = renewed + std::time::Duration::from_secs(super::ledger::LEASE_S);
        let root = Location::absolute(scratch.path(), false)?;
        let ns = lease.min(end).as_nanos().to_string();
        files::export(&root.dir, "deadline", Some(ns.as_bytes()))
    }

    pub fn started(scratch: &TempDir) -> io::Result<bool> {
        match fs::read(scratch.path().join("started")) {
            Ok(data) => Ok(data == b"1"),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub fn answer(scratch: &TempDir) -> io::Result<Completion> {
        let root = Location::absolute(scratch.path(), false)?;
        let reply = files::child(&root.dir, "reply".as_ref(), false)?;
        let text = files::read(&reply, "answer.json".as_ref(), 4096)?;
        codex::parse_answer(&text)
    }

    pub fn into_parts(self) -> (Command, TempDir) {
        (self.command, self.scratch)
    }
}
