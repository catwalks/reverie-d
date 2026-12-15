pub mod common;

use common::*;
use serde_json::Value;
use std::time::{Duration, Instant};

const INSTALL: &[&str] = &["service", "install"];
const DISABLE: &[&str] = &["service", "disable"];
const REMOVE: &[&str] = &["service", "remove"];
const STATUS: &[&str] = &["service", "status", "--json"];
const ARM: &[&str] = &["lifecycle", "arm"];

fn policy(home: &Home, text: &str) {
    home.write(
        POLICY,
        &format!("{}\n[recovery]\n{text}\n", home.read(POLICY)),
    );
}

fn status(home: &Home) -> Value {
    let text = home.ok(STATUS);
    for private in [
        "approval", "ticket", "scope", "exe", "home", "roots", "decision", "lease",
    ] {
        assert!(!text.contains(private), "{text}");
    }
    serde_json::from_str(&text).unwrap()
}

#[test]
fn status_is_read_only_and_install_does_not_grant_recovery() {
    let home = Home::initialized();
    let before = snapshot(home.0.path());
    assert_eq!(status(&home)["registered"], false);
    assert!(home.ok(&["service", "status"]).contains("native=missing"));
    assert_eq!(snapshot(home.0.path()), before);
    assert!(home.invoke(INSTALL, false).contains("recovery_disabled"));
    policy(&home, "mode='resume'");
    assert!(home.invoke(INSTALL, false).contains("not_armed"));
    assert!(!home.path("state.db").exists());
    home.ok(ARM);
    home.ok(&["lifecycle", "stop"]);
    assert!(home.invoke(INSTALL, false).contains("stop_requested"));
    home.ok(DISABLE);
    home.ok(REMOVE);
    assert!(home.path("STOPPED").is_file());
    assert!(!home.path("service.json").exists());
    assert!(!home.path("service-run.json").exists());
}

#[test]
fn no_registration_after_exhaustion_or_reconfiguration() {
    let home = Home::initialized();
    policy(
        &home,
        "mode='bounded'\nstart_at=1\nend_at=4102444800\nmax_polls=1",
    );
    home.ok(ARM);
    home.ok(&["daemon", "--recover", "--once"]);
    assert!(home.invoke(INSTALL, false).contains("poll_limit"));
    home.write(
        POLICY,
        &home.read(POLICY).replace("max_polls=1", "max_polls=2"),
    );
    assert!(home.invoke(INSTALL, false).contains("authority_changed"));
    assert!(!home.path("service.json").exists());
    let other = Home::initialized();
    other.write(
        POLICY,
        &other
            .read(POLICY)
            .replace("fake_writers = false", "fake_writers = true"),
    );
    policy(&other, "mode='resume'");
    assert!(other.invoke(INSTALL, false).contains("invalid_consent"));
    assert!(!other.path("service.json").exists());
}

#[test]
fn malformed_receipt_cannot_select_a_job_or_affect_foreground_observation() {
    let home = Home::initialized();
    home.write(
        "service.json",
        r#"{"id":"../CANARY","exe":"/bin/test","home":"/","approval":null}"#,
    );
    for cmd in [STATUS, INSTALL, DISABLE, REMOVE] {
        assert!(home.invoke(cmd, false).contains("invalid_service_state"));
    }
    home.ok(&["daemon", "--once"]);
    assert!(home.path("service.json").exists());
}

fn wait_running(home: &Home) -> Value {
    let start = Instant::now();
    loop {
        let health: Value = serde_json::from_str(&home.ok(&["health", "--json"])).unwrap();
        if health["state"] == "running" && health["lock_held"] == true {
            return health;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "{health}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "temporarily registers a job in the current user's real login manager"]
fn native_login_manager() {
    let home = Home::initialized();
    policy(&home, "mode='resume'");
    home.ok(ARM);
    // Attempt cleanup on a failed assertion too. Only ever use this home.
    let check = std::panic::catch_unwind(|| {
        home.ok(INSTALL);
        let first = wait_running(&home);
        assert_eq!(first["last_timing"], "startup");
        let running = status(&home);
        assert_eq!(running["native"], "enabled");
        assert_eq!(running["supervisor_running"], true);
        assert!(
            home.invoke(INSTALL, false)
                .contains("daemon_already_running")
        );
        home.ok(DISABLE);
        let disabled = status(&home);
        assert_eq!(disabled["native"], "disabled");
        assert_eq!(disabled["supervisor_running"], false);
        assert_eq!(disabled["enabled"], false);
        home.ok(INSTALL);
        let start = Instant::now();
        while wait_running(&home)["last_timing"] != "restart" {
            assert!(start.elapsed() < Duration::from_secs(15));
            std::thread::sleep(Duration::from_millis(100));
        }
        home.ok(&["lifecycle", "stop"]);
        home.write(POLICY, "invalid");
    });
    home.ok(REMOVE);
    if let Err(error) = check {
        std::panic::resume_unwind(error)
    }
    assert_eq!(status(&home)["registered"], false);
    assert!(home.path("STOPPED").is_file());
    assert!(home.path("state.db").is_file());
    assert!(home.path("recovery.id").is_file());
    assert!(!home.path("service.json").exists());
    assert!(!home.path("service-run.json").exists());
}

#[test]
#[ignore = "temporarily registers a disposable study with the current login manager"]
fn native_cleanup_after_last_poll() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let home = Home::pair();
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let deadline = now() + 12;
    policy(
        &home,
        &format!(
            "mode='bounded'\nstart_at=1\nend_at={deadline}\nmax_polls=1\n[experiment]\nretention_s=604800\nmax_polls=10\nreview_every=1"
        ),
    );
    home.ok(ARM);
    home.ok(&["lifecycle", "upgrade", "--delete-at", &deadline.to_string()]);
    let check = std::panic::catch_unwind(|| {
        home.ok(INSTALL);
        let timeout = Instant::now();
        loop {
            if status(&home)["last_state"] == "maintaining" {
                break;
            }
            assert!(timeout.elapsed() < Duration::from_secs(15));
            std::thread::sleep(Duration::from_millis(100));
        }
        let count = || {
            rusqlite::Connection::open(home.path("state.db"))
                .unwrap()
                .query_row("SELECT count(*) FROM experiment_polls", [], |r| {
                    r.get::<_, u64>(0)
                })
                .unwrap()
        };
        assert_eq!(count(), 1);
        home.ok(&["lifecycle", "stop"]);
        home.write(POLICY, "invalid");
        // No CLI command should need to initiate the deletion.
        while count() != 0 {
            assert!(timeout.elapsed() < Duration::from_secs(25));
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(now() >= deadline);
        assert!(home.path("WITHDRAWN").is_file());
        assert_eq!(home.read("notes/a.md"), TASK);
    });
    home.ok(REMOVE);
    if let Err(e) = check {
        std::panic::resume_unwind(e);
    }
}
