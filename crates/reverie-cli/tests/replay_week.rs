//! The complete reference week uses only embedded data and in-memory ledgers.
use serde_json::Value;
use std::process::Command;

fn replay(flags: &[&str]) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_reverie"))
        .current_dir(dir.path())
        .env("REVERIE_HOME", dir.path().join("never-create"))
        .args(["replay", "check"])
        .args(flags)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.path().read_dir().unwrap().next().is_none());
    assert!(String::from_utf8_lossy(&out.stderr).contains("elapsed"));
    out.stdout
}

#[test]
#[cfg_attr(debug_assertions, ignore = "four complete weeks, run in release mode")]
fn full_horizon_permissions_and_normalized_reports() {
    let first = replay(&["--mixed"]);
    assert!(first == replay(&["--mixed"]));
    let summary: Value = serde_json::from_slice(&first).unwrap();
    let memory: Value = serde_json::from_slice(&replay(&[])).unwrap();
    assert_eq!(
        memory["mixed"]["blocked"],
        "synthetic_mixed_permission_required"
    );
    assert_eq!(memory["memory"], summary["memory"]);
    assert_eq!(memory["paired"], summary["paired"]);
    let raw = replay(&["--mixed", "--trace"]);
    let text = std::str::from_utf8(&raw).unwrap();
    for forbidden in [
        "proof_hash",
        "lease_id",
        "example.invalid",
        "Orchestra waits",
        "w09",
        "interrupted draft.",
    ] {
        assert!(!text.contains(forbidden), "{forbidden}");
    }
    let mut full: Value = serde_json::from_str(text).unwrap();
    for arm in ["paired", "memory", "mixed"] {
        let rows = full[arm]["trace"].as_array().unwrap();
        assert_eq!(rows.len(), 10080);
        assert!(rows.iter().enumerate().all(|(i, r)| r["at"] == i * 60));
        full[arm]["trace"] = summary[arm]["trace"].clone();
    }
    assert_eq!(full, summary);
    let paired = &summary["paired"]["observation"];
    assert_eq!(paired["polls"], 10080);
    assert_eq!(paired["arms"]["memory_only"]["proposals"], 75);
    let feeds = &paired["arms"]["memory_feed"];
    for (key, count) in [
        ("proposals", 177),
        ("added", 102),
        ("changed", 12),
        ("lost", 0),
        ("repeated", 167),
        ("pruned_polls", 0),
    ] {
        assert_eq!(feeds[key], count);
    }
    let labels = summary["paired"]["labels"].as_array().unwrap();
    for (name, supported) in [("misleading", true), ("paraphrase_miss", false)] {
        let row = labels.iter().find(|r| r["label"] == name).unwrap();
        assert_eq!(row["topic_supported"], supported);
    }
    for (arm, count) in [("memory", 3), ("mixed", 7)] {
        let report = &summary[arm];
        assert_eq!(report["virtual_seconds"], 604800);
        for key in ["grants", "receipts", "accepted_feedback"] {
            assert_eq!(report[key], count);
        }
        let mut days = [0; 7];
        let mut mixed = 0;
        for (index, wake) in report["wakes"].as_array().unwrap().iter().enumerate() {
            let day = wake["at"].as_u64().unwrap() as usize / 86400;
            days[day] += 1;
            assert_eq!(wake["generation"], index + 1);
            assert_eq!(wake["generation"], wake["receipt"]["generation"]);
            assert_eq!(
                wake["envelope"]["emitted_at"],
                wake["receipt"]["completed_at"]
            );
            assert_eq!(wake["debit"], 1);
            assert_eq!(wake["duplicate_receipt"], true);
            assert_eq!(wake["spent_today"], days[day]);
            let refs = wake["envelope"]["refs"].as_array().unwrap();
            assert!(refs.iter().all(|r| r["fresh"] == false));
            assert!(refs.iter().any(|r| r["channel"] == "memory"));
            if refs.iter().any(|r| r["channel"] == "external") {
                mixed += 1;
            }
        }
        assert!(days.iter().all(|n| *n <= 2));
        if arm == "memory" {
            assert_eq!(mixed, 0);
            assert_eq!(days, [2, 0, 0, 0, 1, 0, 0]);
        } else {
            assert_eq!(mixed, 5);
            assert_eq!(days, [2, 2, 0, 0, 1, 0, 2]);
        }
    }
}
