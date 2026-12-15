//! Real workers and production locks in a temporary home. The test parent
//! stands in for the login manager. No job is registered by these tests.
use super::*;
use crate::observer::lifecycle::Lifecycle;
use crate::observer::service::{RECEIPT, authorized};
use rusqlite::Connection;
use std::time::Instant;

const STEP: &str = "REVERIE_TEST_SERVICE_STEP";

fn command(step: &str) -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env(STEP, step).args([
        "--exact",
        "observer::service::supervisor::tests::process",
        "--nocapture",
    ]);
    cmd
}

fn committed() -> i64 {
    Connection::open("state.db")
        .unwrap()
        .query_row("SELECT committed FROM recovery", [], |r| r.get(0))
        .unwrap()
}

fn wait_for_poll(child: &mut std::process::Child, count: i64) {
    let start = Instant::now();
    while committed() < count || std::fs::read("recovery.id").unwrap().len() != 64 {
        assert!(child.try_wait().unwrap().is_none());
        if start.elapsed() > Duration::from_secs(8) {
            let _ = child.kill();
            panic!("worker did not commit");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn process() {
    let Ok(step) = std::env::var(STEP) else {
        return;
    };
    if step != "parent" {
        std::process::exit(if worker(step) == ExitCode::SUCCESS {
            0
        } else {
            REFUSED.into()
        });
    }
    home::init(42).unwrap();
    let policy = std::fs::read_to_string("consent.toml").unwrap() + "\n[recovery]\nmode='resume'\n";
    std::fs::write("consent.toml", &policy).unwrap();
    Lifecycle::Arm.run().unwrap();
    let home = location().unwrap();
    let approval = lifecycle::check_install(&home).unwrap();
    let mut job = Job {
        id: nonce().unwrap(),
        exe: executable().unwrap(),
        home: super::super::path_text(home.path()).unwrap(),
        #[cfg(unix)]
        directory: "/test".into(),
        approval: Some(approval.clone()),
    };
    save(&home, RECEIPT, &job).unwrap();
    let lease = lock(&home, LOCK).unwrap();
    let mut state = Run::ready();
    save(&home, RUN, &state).unwrap();
    assert_eq!(run(&job.id).unwrap_err().to_string(), "service_busy");
    assert_eq!(command("forged").status().unwrap().code(), Some(75));
    assert_eq!(committed(), 0);

    // Interrupt four distinct sleeping workers, after the corresponding
    // transaction and intent cleanup. Poll recovery alone sees no fault.
    let mut count = 0;
    let result = supervise(&home, &approval, &mut state, |_, ticket| {
        count += 1;
        let mut child = command(ticket).spawn()?;
        wait_for_poll(&mut child, count);
        child.kill()?;
        child.wait()
    })
    .unwrap();
    assert!(result == State::Exhausted);
    state.record(&home, result).unwrap();
    assert_eq!(Run::load(&home).unwrap().crashes, 4);
    assert_eq!(committed(), 4);
    drop(lease);
    assert_eq!(
        run(&job.id).unwrap_err().to_string(),
        "service_retry_exhausted"
    );

    let lease = lock(&home, LOCK).unwrap();
    // A normal refusal due to an existing observer is never retried.
    let other = crate::observer::acquire(&home).unwrap();
    let mut state = Run::ready();
    let result = supervise(&home, &approval, &mut state, |_, ticket| {
        command(ticket).status()
    })
    .unwrap();
    assert!(result == State::Blocked);
    assert_eq!(state.crashes, 0);
    drop(other);

    // Losing the supervisor terminates a surviving worker. A replacement
    // supervisor's lease alone cannot authorize the previous ticket.
    state.ticket = nonce().unwrap();
    state.record(&home, State::Observing).unwrap();
    let mut child = command(&state.ticket).spawn().unwrap();
    wait_for_poll(&mut child, 5);
    drop(lease);
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            panic!("orphan worker kept running");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _lease = lock(&home, LOCK).unwrap();
    let mut stale = location().unwrap();
    stale.service_ticket = Some(state.ticket.clone());
    state.ticket = nonce().unwrap();
    state.record(&home, State::Observing).unwrap();
    assert!(!authorized(&stale));

    std::fs::write(
        "consent.toml",
        policy.replace("quiet = false", "quiet = true"),
    )
    .unwrap();
    Lifecycle::Arm.run().unwrap();
    let result = supervise(&home, &approval, &mut state, |_, _| {
        panic!("stale approval")
    })
    .unwrap();
    assert!(result == State::Blocked);
    assert_eq!(command(&state.ticket).status().unwrap().code(), Some(75));
    job.revoke(&home).unwrap();
    assert_eq!(command(&state.ticket).status().unwrap().code(), Some(75));
    assert_eq!(committed(), 5);

    // Registering ahead of time never authorizes an early worker, and
    // waiting for the window must not mask a persistent stop.
    std::fs::write(
        "consent.toml",
        policy.replace(
            "mode='resume'",
            "mode='bounded'\nstart_at=4102444800\nend_at=4102444900\nmax_polls=6",
        ),
    )
    .unwrap();
    Lifecycle::Arm.run().unwrap();
    let approval = lifecycle::check_install(&home).unwrap();
    job.approval = Some(approval.clone());
    save(&home, RECEIPT, &job).unwrap();
    let stop = std::thread::spawn(|| {
        let start = Instant::now();
        let h = location().unwrap();
        while !Run::load(&h).is_ok_and(|r| r.state == State::Waiting) {
            if start.elapsed() > Duration::from_secs(5) {
                Lifecycle::Stop.run().unwrap();
                panic!("supervisor did not wait");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Lifecycle::Stop.run().unwrap();
    });
    let result = supervise(&home, &approval, &mut state, |_, _| panic!("early start")).unwrap();
    stop.join().unwrap();
    assert!(result == State::Stopped);
    assert_eq!(committed(), 5);
}

#[test]
fn sleeping_worker_loss_is_bounded_and_authority_is_rechecked() {
    let dir = tempfile::tempdir().unwrap();
    let output = command("parent")
        .current_dir(dir.path())
        .env("REVERIE_HOME", dir.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
