use serde_json::Value;
use std::process::{Command, Output};

fn sim(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_reverie"))
        .arg("sim")
        .args(args)
        .output()
        .unwrap()
}

fn json(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn full_comparison_is_reproducible_and_costs_are_separate() {
    let args = ["--json", "--model", "both", "--seed", "42"];
    let first = sim(&args);
    let second = sim(&args);
    let data = json(&first);
    assert_eq!(first.stdout, second.stdout);
    let costs = String::from_utf8(first.stderr).unwrap();
    assert_eq!(costs.lines().count(), 16);
    assert!(costs.contains("us, ") && costs.contains("peak heap"));
    assert_eq!(data["coverage"], "full comparison passed");
    let runs = data["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 20);
    for pair in runs.as_chunks::<2>().0 {
        assert_eq!(pair[0]["scenario"], pair[1]["scenario"]);
        assert_eq!(pair[0]["variant"], pair[1]["variant"]);
        assert_eq!(pair[0]["opportunities"], pair[1]["opportunities"]);
        assert_eq!(pair[0]["model"], "decay");
        assert_eq!(pair[1]["model"], "kalman");
        assert_eq!(pair[0]["seed"], 42);
        assert_eq!(pair[1]["complete"], true);
    }
}

#[test]
fn worked_example_has_a_real_miss_and_no_phantom_feedback() {
    let data = json(&sim(&[
        "--scenario",
        "resume",
        "--seed",
        "42",
        "--model",
        "both",
        "--json",
    ]));
    let runs = data["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 6);
    let decay = &runs[0]["trace"][1];
    assert_eq!(decay["at"], 3600);
    assert_eq!(decay["winner"]["score"], 0.75);
    assert_eq!(decay["winner"]["refs"][0]["fresh"], true);
    assert_eq!(decay["winner"]["refs"][1]["fresh"], false);
    assert_eq!(decay["candidates"][0]["reason"], "external_only");
    assert_eq!(runs[0]["metrics"]["dismissals"], 1);
    assert_eq!(runs[1]["metrics"]["missed"], 1);
    assert_eq!(runs[1]["metrics"]["deliveries"], 0);
    assert!(
        runs[1]["trace"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["feedback"].as_array().unwrap().is_empty())
    );
    for local in &runs[2..4] {
        assert_eq!(local["metrics"]["useful"], 1);
    }
    for generic in &runs[4..] {
        assert_eq!(generic["metrics"]["missed"], 1);
    }
}

#[test]
fn defaults_silence_and_partial_coverage() {
    let default = json(&sim(&["--json"]));
    let runs = default["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 10);
    assert!(runs.iter().all(|r| r["model"] == "decay"));
    let silence = json(&sim(&["--scenario", "silence", "--days", "30", "--json"]));
    let s = &silence["runs"][0];
    assert_eq!(s["metrics"]["deliveries"], 0);
    assert_eq!(s["metrics"]["idle_seconds"], 30 * 86400);
    assert!(s["metrics"]["dismissals_per_delivery"].is_null());
    let partial = json(&sim(&["--days", "1", "--model", "both", "--json"]));
    assert_eq!(partial["coverage"], "partial horizon");
    for r in partial["runs"].as_array().unwrap() {
        assert_eq!(r["horizon_s"], 86400);
        if r["scenario"] == "feedback" {
            assert_eq!(r["complete"], false);
            assert_eq!(r["metrics"]["missed"], 0);
            assert_eq!(r["metrics"]["deliveries"], 2);
        }
    }
}

#[test]
fn trace_is_explanatory_and_ignores_real_home() {
    let home = std::env::temp_dir().join(format!("reverie-absent-{}", std::process::id()));
    assert!(!home.exists());
    let output = Command::new(env!("CARGO_BIN_EXE_reverie"))
        .env("REVERIE_HOME", &home)
        .args(["sim", "--trace", "--scenario", "resume", "--model", "both"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!home.exists());
    let text = String::from_utf8(output.stdout).unwrap();
    for s in [
        "0.750",
        "0.640",
        "ExternalOnly",
        "BelowThreshold",
        "Duplicate",
        "Dismiss Applied",
    ] {
        assert!(text.contains(s), "{s} missing");
    }
}

#[test]
fn invalid_arguments_are_errors() {
    for pair in [
        ["--days", "0"],
        ["--days", "-1"],
        ["--days", "18446744073709551615"],
        ["--scenario", "unknown"],
        ["--model", "random"],
        ["--json", "--trace"],
    ] {
        assert!(!sim(&pair).status.success(), "{pair:?}");
    }
}

#[test]
fn mixed_controls_change_only_the_optional_observations() {
    let args = [
        "--scenario",
        "mixed",
        "--model",
        "both",
        "--seed",
        "42",
        "--json",
    ];
    let first = sim(&args);
    let report = json(&first);
    assert_eq!(first.stdout, sim(&args).stdout);
    let runs = report["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 8);
    let full = runs[6]["trace"].as_array().unwrap();
    for (index, run) in runs.iter().enumerate() {
        let (variant, feed, ram, useful, unmatched) = match index {
            0 | 1 => ("memory_only", false, false, 1, 0),
            2 | 3 => ("memory_feed", true, false, 2, 0),
            4 | 5 => ("memory_ram", false, true, 2, 0),
            6 => ("combined", true, true, 2, 1),
            _ => ("combined", true, true, 3, 0),
        };
        assert_eq!(run["variant"], variant);
        assert_eq!(
            run["model"],
            if index % 2 == 0 { "decay" } else { "kalman" }
        );
        assert_eq!(run["opportunities"], runs[0]["opportunities"]);
        assert_eq!(run["metrics"]["idle_seconds"], 86400);
        assert_eq!(run["metrics"]["useful"], useful);
        assert_eq!(run["metrics"]["missed"], 3 - useful);
        assert_eq!(run["metrics"]["unmatched"], unmatched);
        assert_eq!(run["metrics"]["notifications"], 0);
        let trace = run["trace"].as_array().unwrap();
        assert_eq!(trace.len(), full.len());
        for (step, all) in trace.iter().zip(full) {
            for key in ["at", "policy", "edits", "feedback"] {
                assert_eq!(step[key], all[key]);
            }
            let inputs = all["inputs"].as_array().unwrap().iter().filter(|i| {
                match i["channel"].as_str().unwrap() {
                    "memory" => true,
                    "external" | "replay" => feed,
                    "somatic" => ram,
                    channel => panic!("unexpected channel {channel}"),
                }
            });
            assert!(step["inputs"].as_array().unwrap().iter().eq(inputs));
        }
    }
    assert_eq!(runs[6]["unmatched_delivery_times"], serde_json::json!([8]));
    assert_eq!(runs[6]["missed"][0]["start"], 160);
    assert_eq!(runs[6]["missed"][0]["emergency"], false);
    assert_eq!(runs[2]["missed"][0]["emergency"], true);
}
