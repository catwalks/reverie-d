//! Every executable in these studies is a pinned local script. The "provider"
//! is a disposable Unix socket returning 204. No inherited Codex login, public
//! network, scheduler, or ordinary home participates.
#![cfg(target_os = "linux")]

use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use reverie_core::projection::revision;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tempfile::TempDir;

fn cli(binary: &Path) -> Command {
    let mut c = Command::new(binary);
    c.env_remove("REVERIE_HOME")
        .env("TEST_CREDENTIAL", "CANARY")
        .arg("replay");
    c
}

fn success(out: Output) -> Value {
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn fails(out: Output, reason: &str) {
    assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains(reason), "{err}");
    assert!(!err.contains("CANARY"));
}

const PEER: &str = r#"#!/bin/sh
set -eu
test "$1" = exec
test "$PWD" = /work
test -z "${TEST_CREDENTIAL-}${OPENAI_API_KEY-}${REVERIE_HOME-}"
test ! -e /state.db && test ! -e /work/../requests && test ! -e /home
test ! -w /work && test ! -w released/past.md && test -w drafts && test -w notes
test ! -e released/desk.md
test "$(wc -l < /proc/net/dev)" = 3
post() {
    curl --silent --max-time 3 --output /dev/null --write-out '%{http_code}' \
         -H 'Authorization: CANARY' --data "{\"model\":\"$1\"}" http://127.0.0.1:8715/v1/"$2"
}
extra() {
    curl --silent --max-time 3 --output /dev/null --write-out '%{http_code}' \
        --data "$1" http://127.0.0.1:8715/v1/responses
}
test "$(extra '{"model":"other","model":"offline-model"}')" = 400
test "$(extra '{"model":"offline-model","background":true}')" = 403
test "$(extra '{"model":"offline-model","store":true}')" = 403
test "$(extra '{"model":"offline-model","reasoning":{"effort":"high"}}')" = 403
test "$(extra '{"model":"offline-model","tools":[{"type":"web_search"}]}')" = 403
test "$(post unexpected responses)" = 403
test "$(post offline-model other)" = 403
test "$(post offline-model responses)" = 204
while [ "$1" != --output-last-message ]; do shift; done
output=$2
data=$(cat)
case "$data" in
    *'CANARY'*|*'lease_id'*|*'proof_hash'*|*'example.invalid'*) exit 10 ;;
    *'"spark_id"'*) test -r /choice.json ;;
    *'Choose your own interests'*)
        printf '%s\n' '---' 'id: sample' 'kind: concept' '---' 'Approved test question?' > drafts/sample.md
        printf '%s\n' '[[sample]] CANARY' > notes/setup.md
        echo ok > "$output"
        exit 0 ;;
    *) exit 11 ;;
esac
test "$(post offline-model responses)" = 429
echo started > notes/started.md
"#;

struct Study {
    base: TempDir,
    binary: PathBuf,
    _build: TempDir,
    path: PathBuf,
    listener: UnixListener,
    digest: String,
}

impl Study {
    fn new(action: &str) -> Self {
        Self::with_program(&format!("{PEER}\n{action}\n"))
    }

    fn with_program(script: &str) -> Self {
        Self::with_limit(script, 2)
    }

    fn with_limit(script: &str, limit: u64) -> Self {
        let base = tempfile::tempdir().unwrap();
        let path = base.path().join("study");
        fs::create_dir(&path).unwrap();
        for dir in [base.path(), &path] {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let socket = base.path().join("mock.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        let program = base.path().join("offline-peer");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        // A rebuild during the real timeout must not replace the pinned
        // supervisor with a different reader before reconciliation.
        let source = Path::new(env!("CARGO_BIN_EXE_reverie"));
        let build = tempfile::tempdir_in(source.parent().unwrap()).unwrap();
        let binary = build.path().join("reverie");
        // No writable handle for a simultaneous fork to inherit (ETXTBSY).
        fs::hard_link(source, &binary).unwrap();
        let info = success(cli(&binary).arg("describe").output().unwrap());
        let text=toml::to_string(&json!({
            "study":path,"policy":"m7-v1","executable":program,"provider_socket":socket,
            "executable_sha256":revision(script),"build_sha256":info["build_sha256"],
            "fixture_sha256":info["fixture_sha256"],"model":"offline-model","effort":"medium",
            "cli_version":"stand-in","authorize_codex":true,"authorize_workspace_writes":true,
            "retain_private_timeline":true,"reviewer":"operator","synthetic_mixed":true,
            "max_requests":limit,"authorized_from":now-60,"authorized_until":now+7200,"delete_by":now+86400
        })).unwrap();
        fs::write(path.join("approval.toml"), &text).unwrap();
        Self {
            base,
            binary,
            _build: build,
            path,
            listener,
            digest: revision(&text),
        }
    }

    fn command(&self, action: &str) -> Command {
        let mut c = cli(&self.binary);
        c.arg(action)
            .arg("--study")
            .arg(&self.path)
            .env("REVERIE_HOME", self.base.path().join("ordinary"))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if matches!(action, "supervise" | "verify") {
            c.args(["--approval", &self.digest]);
        }
        c
    }
    fn with_recording(mut self) -> Self {
        let path = self.path.join("approval.toml");
        let text = format!(
            "record_sessions = true\n{}",
            fs::read_to_string(&path).unwrap()
        );
        self.digest = revision(&text);
        fs::write(path, text).unwrap();
        self
    }
    fn file(&self, name: &str) -> PathBuf {
        self.path.join("run").join(name)
    }
    fn inspect(&self) -> Value {
        success(self.command("inspect").output().unwrap())
    }
    fn dispose(&self) {
        success(self.command("dispose").arg("--stopped").output().unwrap());
        assert!(!self.path.join("run").exists());
        assert!(!self.base.path().join("ordinary").exists());
        assert!(self.path.join("approval.toml").exists() && self.path.join("consumed").exists());
        assert!(self.base.path().join("offline-peer").exists());
    }

    fn serve(&self, count: usize) -> thread::JoinHandle<()> {
        self.serve_for(count, Duration::from_secs(20))
    }

    fn serve_for(&self, count: usize, deadline: Duration) -> thread::JoinHandle<()> {
        let fake = self.listener.try_clone().unwrap();
        thread::spawn(move || {
            let start = Instant::now();
            for _ in 0..count {
                let (mut stream, _) = loop {
                    if let Ok(peer) = fake.accept() {
                        break peer;
                    }
                    assert!(start.elapsed() < deadline, "no offline request");
                    thread::sleep(Duration::from_millis(10));
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut headers).unwrap(), 0);
                }
                assert!(headers.starts_with("POST /v1/responses HTTP/1.1"));
                assert!(!headers.contains("CANARY"));
                let message = br#"{"model":"offline-model"}"#;
                let mut body = vec![0; message.len()];
                reader.read_exact(&mut body).unwrap();
                assert_eq!(body, message);
                stream
                    .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                    .unwrap();
            }
        })
    }
    fn launch(&self) -> Child {
        let gateway = self.serve(2);
        let mut child = self.command("supervise").spawn().unwrap();
        let request = self.file("request-1.json");
        wait_for(&mut child, &request);
        let pins = fs::read(request).unwrap();
        fs::write(self.file("response"), pins).unwrap();
        fs::rename(self.file("response"), self.file("review-1.json")).unwrap();
        wait_for(&mut child, &self.file("workspace/notes/started.md"));
        gateway.join().unwrap();
        assert_eq!(fs::read(self.file("requests")).unwrap(), b"++");
        child
    }
}

fn wait_for(child: &mut Child, path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        if child.try_wait().unwrap().is_some() {
            let mut err = String::new();
            child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut err)
                .unwrap();
            panic!("peer exited early {err}");
        }
        if start.elapsed() >= Duration::from_secs(25) {
            child.kill().unwrap();
            panic!("stand-in timed out");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn expanded_lexicon_manifest_changes_only_the_initial_brief() {
    let mut study = Study::new("exit 17");
    let original = success(cli(&study.binary).arg("describe").output().unwrap());
    let expanded = success(
        cli(&study.binary)
            .args(["describe", "--lexicon-128"])
            .output()
            .unwrap(),
    );
    let mut expected = original["materials"].clone();
    expected["sha256"]["brief"] = json!(revision(include_str!("../fixtures/m7-v1/brief-128.md")));
    assert_eq!(expanded["materials"], expected);
    assert_eq!(expanded["fixture_sha256"], revision(&expected.to_string()));
    assert_ne!(original["fixture_sha256"], expanded["fixture_sha256"]);
    let file = study.path.join("approval.toml");
    let updated = fs::read_to_string(&file).unwrap().replace(
        original["fixture_sha256"].as_str().unwrap(),
        expanded["fixture_sha256"].as_str().unwrap(),
    );
    fs::write(&file, &updated).unwrap();
    fails(
        study.command("verify").output().unwrap(),
        "invalid_experiment_approval",
    );
    study.digest = revision(&updated);
    let pins = success(study.command("verify").output().unwrap());
    assert_eq!(pins["fixture_sha256"], expanded["fixture_sha256"]);
    assert!(study.listener.accept().is_err());
    assert!(!study.path.join("consumed").exists());
}

#[test]
fn short_phrases_require_a_separately_pinned_expanded_brief() {
    let mut study = Study::new("exit 17");
    assert!(
        !cli(&study.binary)
            .args(["describe", "--short-phrases"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let short = success(
        cli(&study.binary)
            .args(["describe", "--lexicon-128", "--short-phrases"])
            .output()
            .unwrap(),
    );
    let original = success(cli(&study.binary).arg("describe").output().unwrap());
    let mut expected = original["materials"].clone();
    expected["sha256"]["brief"] = json!(revision(include_str!(
        "../fixtures/m7-v1/brief-short-128.md"
    )));
    assert_eq!(short["materials"], expected);
    assert_eq!(short["fixture_sha256"], revision(&expected.to_string()));
    let file = study.path.join("approval.toml");
    let updated = fs::read_to_string(&file).unwrap().replace(
        original["fixture_sha256"].as_str().unwrap(),
        short["fixture_sha256"].as_str().unwrap(),
    );
    fs::write(&file, &updated).unwrap();
    study.digest = revision(&updated);
    let pins = success(study.command("verify").output().unwrap());
    assert_eq!(pins["fixture_sha256"], short["fixture_sha256"]);
    assert!(study.listener.accept().is_err());
    assert!(!study.path.join("consumed").exists());
}

#[test]
fn socket_without_listener_refuses_before_use() {
    let s = Study::new("exit 10");
    let mut verify = s.command("verify");
    let mut supervise = s.command("supervise");
    drop(s.listener);
    assert!(s.base.path().join("mock.sock").exists());
    fails(verify.output().unwrap(), "provider_unavailable");
    fails(supervise.output().unwrap(), "provider_unavailable");
    assert!(!s.path.join("consumed").exists());
}

#[test]
fn changed_agreement_executable_or_missing_consent_refuses_before_use() {
    let s = Study::new("exit 10");
    let file = s.path.join("approval.toml");
    let initial = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{initial}\n")).unwrap();
    fails(
        s.command("supervise").output().unwrap(),
        "invalid_experiment_approval",
    );
    fs::write(&file, &initial).unwrap();
    fs::write(s.base.path().join("offline-peer"), "echo CANARY").unwrap();
    fails(
        s.command("supervise").output().unwrap(),
        "invalid_experiment_approval",
    );
    assert!(!s.path.join("consumed").exists());
    assert!(!s.path.join("run").exists());
    fails(
        cli(&s.binary)
            .arg("rehearse")
            .arg("--stop-file")
            .arg(file)
            .output()
            .unwrap(),
        "operator_stop",
    );
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn approval_is_single_use_and_review_is_an_independent_exact_revision() {
    let s = Study::new("exit 10");
    let gateway = s.serve(1);
    let mut child = s.command("supervise").spawn().unwrap();
    wait_for(&mut child, &s.file("request-1.json"));
    gateway.join().unwrap();
    fails(
        s.command("supervise").output().unwrap(),
        "approval_already_consumed",
    );
    fails(
        s.command("dispose").arg("--stopped").output().unwrap(),
        "daemon_already_running",
    );
    fs::write(s.file("review-1.json"), r#"{"sample":"wrong"}"#).unwrap();
    fails(child.wait_with_output().unwrap(), "unreviewed_revision");
    assert_eq!(fs::read(s.file("approved.json")).unwrap(), b"{}");
    assert_eq!(s.inspect()["debits"], 0);
    s.dispose();
    fails(
        s.command("supervise").output().unwrap(),
        "approval_already_consumed",
    );
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn gateway_departure_during_review_preserves_an_explicit_operator_stop() {
    use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
    for (stop, unlink, reason) in [
        (false, true, "provider_unavailable"),
        (true, true, "operator_stop"),
        (false, false, "provider_unavailable"),
        (true, false, "operator_stop"),
    ] {
        let mut s = Study::new("exit 10");
        let gateway = s.serve(1);
        let mut child = s.command("supervise").spawn().unwrap();
        wait_for(&mut child, &s.file("request-1.json"));
        gateway.join().unwrap();
        // Model the gateway exiting between two supervisor polls.
        let pid = Pid::from_raw(child.id() as i32);
        kill(pid, Signal::SIGSTOP).unwrap();
        assert_eq!(
            waitpid(pid, Some(WaitPidFlag::WUNTRACED)).unwrap(),
            WaitStatus::Stopped(pid, Signal::SIGSTOP)
        );
        if stop {
            fs::write(s.file("STOP"), "").unwrap();
        }
        if unlink {
            fs::remove_file(s.base.path().join("mock.sock")).unwrap();
        } else {
            // SIGKILL leaves a valid-looking node behind.
            s.listener = UnixListener::bind(s.base.path().join("other.sock")).unwrap();
            assert!(s.base.path().join("mock.sock").exists());
        }
        kill(pid, Signal::SIGCONT).unwrap();
        fails(child.wait_with_output().unwrap(), reason);
        let report: Value =
            serde_json::from_slice(&fs::read(s.file("report.json")).unwrap()).unwrap();
        assert_eq!(report["stop"], reason);
        assert_eq!(report["writer_active"], false);
        assert_eq!(s.inspect()["debits"], 0);
        s.dispose();
    }
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn stopped_malformed_or_failed_peer_preserves_one_debit() {
    for (action, reason) in [
        ("exit 17", "unsuccessful_exit"),
        ("echo invalid > \"$output\"", "invalid_outcome"),
    ] {
        let s = Study::new(action);
        let child = s.launch();
        fails(child.wait_with_output().unwrap(), reason);
        let status = s.inspect();
        assert_eq!(status["debits"], 1);
        assert_eq!(status["receipts"], 2);
        let data = fs::read_to_string(s.file("report.json")).unwrap();
        assert!(!data.contains("CANARY") && !data.contains("proof_hash"));
        let report: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(report["accounting"]["debits"], 1);
        assert_eq!(report["accounting"]["processes_started"], 2);
        assert_eq!(report["decisions"]["accepted_feedback"], 0);
        assert_eq!(report["stop"], reason);
        let wake = &report["decisions"]["wakes"][0];
        assert_eq!(wake["status"], reason);
        assert_eq!(wake["unapplied_changes"]["notes_changed"], 1);
        assert_eq!(wake["unapplied_changes"]["activated"], false);
        assert_eq!(wake["receipt"]["completion"], "no_feedback");
        assert_eq!(wake["threshold_after"], 0.7);
        s.dispose();
    }
}

fn interrupted(s: &Study) {
    let status = s.inspect();
    assert_eq!(status["debits"], 1);
    assert_eq!(status["receipts"], 1);
    assert_eq!(status["uncertain"], true);
    if let Ok(raw) = fs::read(s.file("report.json")) {
        let report: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(report["accounting"]["debits"], 1);
        assert_eq!(report["decisions"]["grants"], 1);
        assert_eq!(report["decisions"]["receipts"], 0);
        assert_eq!(report["decisions"]["wakes"][0]["status"], "unconfirmed");
    }
    fails(
        s.command("dispose").arg("--stopped").output().unwrap(),
        "reconciliation_required",
    );
    fails(
        s.command("reconcile")
            .args(["1", "--stopped", "--no-feedback"])
            .output()
            .unwrap(),
        "reconciliation_refused",
    );
    success(
        s.command("reconcile")
            .args(["2", "--stopped", "--no-feedback"])
            .output()
            .unwrap(),
    );
    let after = s.inspect();
    assert_eq!(after["uncertain"], false);
    assert_eq!(after["receipts"], 2);
    assert_eq!(after["debits"], 1);
    s.dispose();
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn operator_stop_and_supervisor_crash_fence_a_real_child_until_reconciliation() {
    for crash in [false, true] {
        let s = Study::new("sleep 1; touch notes/survived.md");
        let mut child = s.launch();
        if crash {
            child.kill().unwrap();
        } else {
            fs::write(s.file("STOP"), "").unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert!(!out.status.success());
        thread::sleep(Duration::from_millis(1200));
        assert!(!s.file("workspace/notes/survived.md").exists());
        interrupted(&s);
    }
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn expires_a_real_lease_while_the_experiment_clock_is_frozen() {
    let s = Study::new("sleep 6.5; touch notes/escaped.md");
    let child = s.launch();
    let pid = Pid::from_raw(child.id() as i32);
    kill(pid, Signal::SIGSTOP).unwrap();
    thread::sleep(Duration::from_millis(7100));
    assert!(!s.file("workspace/notes/escaped.md").exists());
    kill(pid, Signal::SIGCONT).unwrap();
    fails(child.wait_with_output().unwrap(), "writer_uncertain");
    assert_eq!(s.inspect()["last_virtual_utc"], 1893974460_u64);
    interrupted(&s);
}

#[test]
#[ignore = "full 180 second real timeout, requires unprivileged Linux namespaces"]
fn a_real_invocation_timeout_is_independent_of_pacing_and_renewal() {
    let s = Study::new("sleep 200");
    let child = s.launch();
    let start = Instant::now();
    fails(child.wait_with_output().unwrap(), "timeout_uncertain");
    assert!((178..190).contains(&start.elapsed().as_secs()));
    interrupted(&s);
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip and Python 3"]
fn a_missing_interpreter_does_not_count_as_an_adapter_start() {
    let s = Study::with_program("#!/absent\n");
    fails(s.command("supervise").output().unwrap(), "launch_failed");
    let status = s.inspect();
    assert_eq!(status["reserved"], 1);
    assert_eq!(status["launchers_started"], 1);
    assert_eq!(status["processes_started"], 0);
    assert_eq!(status["receipts"], 1);
    assert_eq!(status["debits"], 0);
    assert!(fs::read(s.file("requests")).unwrap().is_empty());
    s.dispose();
}

#[test]
fn preflight_is_read_only_and_never_contacts_the_gateway_or_authorizes_a_stale_study() {
    let mut study = Study::new("exit 17");
    let pins = success(study.command("verify").output().unwrap());
    assert_eq!(pins["pins_valid"], true);
    assert_eq!(pins["consumed"], false);
    assert_eq!(pins["mixed"], true);
    assert_eq!(pins["record_sessions"], false);
    assert!(study.listener.accept().is_err());
    fs::write(study.path.join("old-notes.md"), "unrelated").unwrap();
    fails(
        study.command("verify").output().unwrap(),
        "fresh_study_required",
    );
    fs::remove_file(study.path.join("old-notes.md")).unwrap();
    let file = study.path.join("approval.toml");
    let text = fs::read_to_string(&file).unwrap();
    let p: Value = toml::from_str(&text).unwrap();
    for (key, value) in [
        ("authorize_codex", json!(false)),
        ("authorize_workspace_writes", json!(false)),
        ("retain_private_timeline", json!(false)),
        ("reviewer", json!("writer")),
        ("policy", json!("ordinary")),
        ("max_requests", json!(0)),
        ("build_sha256", json!("other")),
        ("fixture_sha256", json!("other")),
        ("authorized_until", json!(1)),
        ("delete_by", json!(9_999_999_999u64)),
        ("effort", json!("unbounded")),
        ("model", json!("--extra")),
    ] {
        let mut changed = p.clone();
        changed[key] = value;
        let text = toml::to_string(&changed).unwrap();
        study.digest = revision(&text);
        fs::write(&file, text).unwrap();
        fails(
            study.command("verify").output().unwrap(),
            "invalid_experiment_approval",
        );
    }
    assert!(study.listener.accept().is_err());
    assert!(!study.path.join("consumed").exists());
    assert!(!study.path.join("run").exists());
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn withdrawal_halts_dispatch_and_does_not_prevent_private_disposal() {
    let study = Study::new("sleep 3; touch notes/escaped.md");
    let child = study.launch();
    fs::remove_file(study.path.join("approval.toml")).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(!study.file("workspace/notes/escaped.md").exists());
    let status = study.inspect();
    assert_eq!(status["uncertain"], true);
    assert_eq!(status["debits"], 1);
    success(
        study
            .command("reconcile")
            .args(["2", "--stopped", "--no-feedback"])
            .output()
            .unwrap(),
    );
    success(study.command("dispose").arg("--stopped").output().unwrap());
    assert!(!study.path.join("run").exists());
    assert!(study.path.join("consumed").exists());
}

#[test]
#[ignore = "requires unprivileged Linux namespaces, ip, curl and Python 3"]
fn a_valid_spark_can_change_notes_but_a_rejected_revision_and_request_limit_hold() {
    let s = Study::new(
        r#"
printf '%s\n' '---' 'id: sample' 'kind: concept' '---' 'Changed wording?' > drafts/sample.md
printf '%s\n' '- [ ] What changed?' > notes/question.md
printf '%s\n' '{"outcome":"explore","seconds":0}' > "$output"
"#,
    );
    let mut child = s.launch();
    wait_for(&mut child, &s.file("request-2.json"));
    let initial = fs::read(s.file("approved.json")).unwrap();
    let actual: Value =
        serde_json::from_slice(&fs::read(s.file("envelope-2.json")).unwrap()).unwrap();
    assert_eq!(actual["cards"][0]["card_text"], "Approved test question?");
    fs::write(s.file("response"), "{}").unwrap();
    fs::rename(s.file("response"), s.file("review-2.json")).unwrap();
    let start = Instant::now();
    loop {
        if let Ok(db) = rusqlite::Connection::open_with_flags(
            s.file("state.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) {
            let done:rusqlite::Result<bool>=db.query_row(
                "SELECT EXISTS(SELECT 1 FROM timeline WHERE at>=1893974580 AND json_extract(data,'$.dispatch_enabled')=0)",
                [],|r|r.get(0));
            if done == Ok(true) {
                break;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(40));
    }
    fs::write(s.file("STOP"), "").unwrap();
    fails(child.wait_with_output().unwrap(), "operator_stop");
    let report: Value = serde_json::from_slice(&fs::read(s.file("report.json")).unwrap()).unwrap();
    assert_eq!(report["sessions"][1]["notes"]["new_questions"], 1);
    assert_eq!(report["sessions"][1]["approved"], json!({}));
    assert_eq!(fs::read(s.file("approved.json")).unwrap(), initial);
    assert_eq!(
        report["decisions"]["observation_only"][0]["reason"],
        "request_cap"
    );
    assert_eq!(report["decisions"]["accepted_feedback"], 1);
    assert_eq!(report["decisions"]["wakes"][0]["envelope"], actual);
    assert!(
        report["decisions"]["wakes"][0]["next_scan"]["threshold"]
            .as_f64()
            .unwrap()
            < 0.7
    );
    assert_eq!(report["settings"]["requests"], 2);
    assert!(!s.file("recordings").exists());
    assert_eq!(s.inspect()["uncertain"], false);
    s.dispose();
}

#[test]
#[ignore = "uses isolated Linux namespaces with synthetic CLI messages"]
fn private_recording_separates_visible_io_from_feedback_and_internal_events() {
    let events = r#"
case " $* " in *" --json "*) ;; *) exit 12 ;; esac
test ! -e /recordings
echo stderr-marker >&2
echo '{"type":"item.completed","item":{"type":"reasoning","text":"hidden-marker"}}'
echo '{"type":"item.completed","item":{"type":"agent_message","text":"Visible message","private":"hidden-marker"}}'
echo '{"type":"turn.completed","usage":{"input_tokens":13,"output_tokens":4,"secret":"hidden-marker"}}'
"#;
    let program = PEER.replace("while [", &format!("{events}\nwhile ["));
    let study = Study::with_program(&format!(
        "{program}\necho 'malformed response' > \"$output\"\n"
    ))
    .with_recording();
    assert_eq!(
        success(study.command("verify").output().unwrap())["record_sessions"],
        true
    );
    let child = study.launch();
    fails(child.wait_with_output().unwrap(), "invalid_outcome");
    let read = |n: usize, name: &str| {
        fs::read_to_string(study.file(&format!("recordings/{n}/{name}"))).unwrap()
    };
    for n in 1..=2 {
        let logs = read(n, "events.jsonl");
        assert!(
            logs.contains("Visible message")
                && !logs.contains("hidden-marker")
                && !logs.contains("stderr-marker")
        );
        assert_eq!(logs.lines().count(), 2);
        let input: Value = serde_json::from_str(&read(n, "input.json")).unwrap();
        let output: Value = serde_json::from_str(&read(n, "output.json")).unwrap();
        assert_eq!(input["generation"], n);
        assert_eq!(
            output["summary"]["usage"],
            json!({"input_tokens":13,"output_tokens":4})
        );
        assert_eq!(output["summary"]["requests"], 1);
        assert!(!input.to_string().contains("lease_id"));
        if n == 1 {
            assert_eq!(input["stdin"], include_str!("../fixtures/m7-v1/brief.md"));
            assert_eq!(input["workspace"]["notes"], json!({}));
            assert_eq!(output["message"], "ok\n");
        } else {
            let envelope = fs::read_to_string(study.file("envelope-2.json")).unwrap();
            assert!(input["stdin"].as_str().unwrap().ends_with(&envelope));
            assert_eq!(output["message"], "malformed response\n");
            assert_eq!(output["workspace"]["notes"]["started"], "started\n");
        }
    }
    let report = fs::read_to_string(study.file("report.json")).unwrap();
    for secret in [
        "malformed response",
        "Visible message",
        "hidden-marker",
        "CANARY",
        "stderr-marker",
    ] {
        assert!(!report.contains(secret));
    }
    let report: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["decisions"]["accepted_feedback"], 0);
    assert_eq!(report["recordings"].as_array().unwrap().len(), 2);
    study.dispose();
}

#[test]
#[ignore = "one real hour, isolated script and local socket only"]
fn full_hour_sealed_study_with_offline_peer() {
    const SCRIPT: &str = include_str!("../src/observer/delivery/replay/standin.sh");
    let study = Study::with_limit(SCRIPT, 8).with_recording();
    let pins = success(study.command("verify").output().unwrap());
    assert_eq!(pins["max_requests"], 8);
    let gateway = study.serve_for(6, Duration::from_secs(3600));
    let mut child = study.command("supervise").spawn().unwrap();
    // Review only the known synthetic revisions, even if the script changes.
    for (generation, expected) in [
        (
            1,
            json!({
                "draft":"95251badb773000a9db27e1ce23f9690fee700dec42ec0476cfaeac1da53f7d4",
                "gap":"0d713f443753650d25fb050356564ab809d88893f816b4f53bd7994b28b5f249",
                "marker":"7f1df8ae9dcc9a9f926010f2f61876847b70a663ce4c29893c26bbb1f0872617",
                "review":"ef30e34f74df68ed498e5cf37b4b0f5a9607edaef0bb9e8b1e6a76ca149d7bc6"
            }),
        ),
        (
            2,
            json!({"follow":"ed5ea89b517737609abf7412ff40a402707dee2f08df84a8d0cb8df79297b96a"}),
        ),
    ] {
        let request = study.file(&format!("request-{generation}.json"));
        wait_for(&mut child, &request);
        let actual: Value = serde_json::from_slice(&fs::read(request).unwrap()).unwrap();
        if actual != expected {
            fs::write(study.file("STOP"), "").unwrap();
            child.wait().unwrap();
            panic!("unexpected script revision");
        }
        fs::write(
            study.file("response"),
            serde_json::to_vec(&expected).unwrap(),
        )
        .unwrap();
        fs::rename(
            study.file("response"),
            study.file(&format!("review-{generation}.json")),
        )
        .unwrap();
    }
    let public = success(child.wait_with_output().unwrap());
    gateway.join().unwrap();
    assert_eq!(
        public,
        json!({"status":"complete","grants":5,"launches":6,"writer_active":false,"scheduled_work":false})
    );
    let private = fs::read_to_string(study.file("report.json")).unwrap();
    for forbidden in [
        "proof_hash",
        "lease_id",
        "example.invalid",
        "CANARY",
        "Orchestra waits",
        "w09",
    ] {
        assert!(!private.contains(forbidden));
    }
    let report: Value = serde_json::from_str(&private).unwrap();
    let settings = &report["settings"];
    let time = settings["elapsed_ms"].as_u64().unwrap();
    assert!((3588000..3600000).contains(&time));
    assert_eq!(settings["requests"], 6);
    assert_eq!(settings["record_sessions"], true);
    assert_eq!(report["recordings"].as_array().unwrap().len(), 6);
    for n in 1..=6 {
        let path = study.file(&format!("recordings/{n}"));
        for file in ["input.json", "events.jsonl", "output.json"] {
            assert!(path.join(file).is_file());
        }
        assert!(path.join(format!("tools-{n}.json")).is_file());
    }
    let decisions = &report["decisions"];
    assert_eq!(decisions["scheduled_scans"], 10080);
    assert_eq!(decisions["virtual_seconds"], 604800);
    assert_eq!(decisions["accepted_feedback"], 5);
    assert_eq!(decisions["blocked_proposals"], 1);
    assert_eq!(report["later_scan_after_feedback"], true);
    assert_eq!(report["post_setup_edit_changed_winner"], true);
    assert_eq!(report["sessions"][2]["notes"]["closed_tasks"], 1);
    let last = decisions["observation_only"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(last["reason"], "time_reserve");
    assert_eq!(last["until_exclusive"], 604800);
    eprintln!(
        "sealed offline study: {time} ms elapsed, {} ms paused, cutoff {}, {} requests",
        settings["paused_ms"], last["from"], settings["requests"]
    );
    let state = study.inspect();
    assert_eq!(state["uncertain"], false);
    assert_eq!(state["debits"], 5);
    assert_eq!(state["receipts"], 6);
    assert_eq!(state["reserved"], 6);
    assert_eq!(state["processes_started"], 6);
    {
        let db = rusqlite::Connection::open_with_flags(
            study.file("state.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let (polls,unique,starts,settled):(u64,u64,u64,u64)=db.query_row(
            "SELECT count(json_extract(data,'$.poll')), count(distinct json_extract(data,'$.poll')),
                    count(json_extract(data,'$.process_start')),count(json_extract(data,'$.settled'))
             FROM timeline",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
        assert_eq!((polls, unique, starts, settled), (10080, 10080, 6, 5));
    }
    study.dispose();
}
