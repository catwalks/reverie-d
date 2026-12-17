//! Linux-only disposable process boundary. The same command, input, answer
//! validation and supervised tree serve the rehearsal and the approved peer.
use std::fs;
use std::io::{self, Read, Seek, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};

use super::{Grant, m9};
use reverie_core::delivery::Completion;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::super::harness::codex;
use super::timeline;
use crate::files::{self, Location};

pub(super) const STAND_IN: &str = include_str!("standin.sh");

pub(super) struct Invocation {
    scratch: TempDir,
    pub command: Command,
    pub input: String,
}

// These are the three helpers needed by the standalone Linux distribution.
// Never make the installation tree or the host's Codex home visible.
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Helpers {
    bwrap: String,
    rg: String,
    code_mode_host: String,
}

impl Helpers {
    pub fn check(&self, program: &Path, destination: Option<&Path>) -> io::Result<()> {
        let package = program
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| io::Error::other("invalid_codex_package"))?;
        for (name, pin) in [
            ("codex-resources/bwrap", &self.bwrap),
            ("codex-path/rg", &self.rg),
            ("bin/codex-code-mode-host", &self.code_mode_host),
        ] {
            let source = package.join(name);
            let actual = if let Some(base) = destination {
                let mut out = fs::File::create_new(base.join(source.file_name().unwrap()))?;
                let actual = digest(&source, &mut out)?;
                out.set_permissions(fs::Permissions::from_mode(0o500))?;
                actual
            } else {
                digest(&source, io::sink())?
            };
            if actual != *pin {
                return Err(io::Error::other("codex_helper_changed"));
            }
        }
        Ok(())
    }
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
        helpers: Option<&'a Helpers>,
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
        brief: timeline::Brief,
        grant: Option<&Grant>,
        record: Option<u64>,
    ) -> io::Result<Self> {
        let envelope = grant.map(|g| &g.envelope);
        let scratch = tempfile::Builder::new()
            .prefix("session-")
            .tempdir_in(root)?;
        let base = scratch.path();
        fs::create_dir(base.join("root"))?;
        fs::create_dir(base.join("reply"))?;
        let program = base.join("adapter");
        let mut file = fs::File::create_new(&program)?;
        let standalone = matches!(
            &adapter,
            Adapter::Approved {
                helpers: Some(_),
                ..
            }
        );
        let mut provider = match adapter {
            Adapter::Offline(script) => {
                file.write_all(script.as_bytes())?;
                serde_json::json!({"model":model,"effort":effort,"socket":null})
            }
            Adapter::Approved {
                path,
                sha256,
                helpers,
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
                if let Some(helpers) = helpers {
                    helpers.check(path, Some(base))?;
                }
                serde_json::json!({"model":model,"effort":effort,"socket":socket,"limit":limit,"from":from,
                    "expires":expires,"socket_id":socket_id,"approval":approval})
            }
        };
        if let Some(generation) = record {
            provider["record_generation"] = generation.into();
        }
        fs::write(base.join("provider.json"), serde_json::to_vec(&provider)?)?;
        fs::write(base.join("provider.py"), include_str!("provider.py"))?;
        fs::write(base.join("sandbox.sh"), include_str!("sandbox.sh"))?;
        file.set_permissions(fs::Permissions::from_mode(0o500))?;
        fs::write(base.join("choice.json"), codex::SCHEMA)?;
        let mut bytes = Vec::new();
        let sparks = matches!(brief, timeline::Brief::Sparks);
        if sparks {
            fs::create_dir(base.join("results"))?;
            fs::write(base.join("spark"), m9::CLIENT)?;
            fs::set_permissions(base.join("spark"), fs::Permissions::from_mode(0o500))?;
        }
        if let Some(g) = grant
            && sparks
        {
            if g.row["envelope"]["spark"]["messages"]
                .as_array()
                .is_some_and(|items| items.iter().any(|m| m["view"] == "paired-transfer-v1"))
            {
                bytes.extend_from_slice(m9::CHECK.as_bytes());
            }
            bytes.extend_from_slice(codex::INSTRUCTION.as_bytes());
            serde_json::to_writer(&mut bytes, &g.row["envelope"])?;
        } else if let Some(env) = envelope {
            codex::spark_input(&mut bytes, env)?;
        } else {
            bytes.extend_from_slice(brief.text().as_bytes());
        }
        let text = String::from_utf8(bytes).map_err(|_| io::Error::other("invalid_instruction"))?;
        let mut input = tempfile::tempfile_in(base)?;
        input.write_all(text.as_bytes())?;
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
        if standalone {
            codex::base_arguments(&mut command, Some(model), Some(effort));
            // A writable /work would include all released inputs. Restrict
            // the CLI and its nested sandbox to the two dedicated mounts.
            command.args([
                "-c", r#"default_permissions="notebook""#,
                "-c", r#"permissions.notebook.filesystem={":root"="read","/work/notes"="write","/work/drafts"="write","/reply"="deny"}"#,
                "-c", r#"approval_policy="never""#,
                "-c", "agents.max_depth=0","--disable","multi_agent",
            ]);
        } else {
            codex::arguments(&mut command, true, Some(model), Some(effort));
        }
        command.args(["-c",r#"model_provider="m7""#,"-c",
            r#"model_providers.m7={name="M7",base_url="http://127.0.0.1:8715/v1",wire_api="responses",request_max_retries=0,stream_max_retries=0}"#]);
        if envelope.is_some() {
            command.args(["--output-schema", "/choice.json"]);
        }
        if record.is_some() {
            command.arg("--json");
        }
        let answer = if envelope.is_some() || record.is_some() {
            "/reply/answer.json"
        } else {
            "/dev/null"
        };
        command
            .args(["--output-last-message", answer, "-"])
            .stdin(input)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(Self {
            scratch,
            command,
            input: text,
        })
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

    pub fn message(scratch: &TempDir, limit: usize) -> io::Result<String> {
        let root = Location::absolute(scratch.path(), false)?;
        let reply = files::child(&root.dir, "reply".as_ref(), false)?;
        files::read(&reply, "answer.json".as_ref(), limit)
    }

    pub fn answer(scratch: &TempDir) -> io::Result<Completion> {
        codex::parse_answer(&Self::message(scratch, 4096)?)
    }

    pub fn into_parts(self) -> (Command, TempDir) {
        (self.command, self.scratch)
    }
}
