pub mod common;

use std::fs;
use std::path::Path;
#[cfg(windows)]
use std::process::Command;

use common::*;
use reverie_core::projection::revision;
use serde_json::Value;

#[test]
fn init_is_reproducible_restrictive_and_create_only() {
    let h = Home::initialized();
    let before = snapshot(h.0.path());
    assert_eq!(h.read(PINS).matches(" = ").count(), 9);
    assert!(h.read(POLICY).contains("roots = []"));
    assert!(h.read("temperament.toml").contains("seed = 42"));
    assert_eq!(h.read(PINS), Home::initialized().read(PINS));
    for seed in ["42", "99"] {
        assert!(h.ok(&["init", "--seed", seed]).contains("preserved=12"));
        assert_eq!(before, snapshot(h.0.path()));
    }
    assert!(h.ok(&["dry-run"]).contains("quiet  no_memory_files"));
    assert!(h.json()["preview"].is_null());
    h.write("lexicon/epistemic/novelty.md", "CANARY edited revision");
    let edited = snapshot(h.0.path());
    assert!(
        h.invoke(&["init"], false)
            .contains("incomplete_initialization")
    );
    assert_eq!(edited, snapshot(h.0.path()));
    h.error("invalid_approved_snapshot");
}

#[test]
fn interrupted_init_never_pins_a_preexisting_card_or_rewrites_approvals() {
    let h = Home::empty();
    let name = "lexicon/epistemic/novelty.md";
    h.write(name, "CANARY");
    let report = h.ok(&["init"]);
    assert!(report.contains("unapproved_basal=1"));
    assert_eq!(h.read(name), MARKER);
    assert!(!h.read(PINS).contains("novelty"));
    assert!(h.json()["preview"].is_null());
    let h = Home::empty();
    h.write(PINS, "[approved]\n");
    h.ok(&["init"]);
    assert_eq!(h.read(PINS), "[approved]\n");
    let h = Home::empty();
    h.write("lexicon/somatic", "CANARY");
    assert!(
        h.invoke(&["init"], false)
            .contains("incomplete_initialization")
    );
    assert_eq!(h.read("lexicon/somatic"), MARKER);
}

#[test]
fn reproducible_pair_and_retractions() {
    let h = Home::pair();
    let json = h.ok(&["dry-run", "--json"]);
    assert_eq!(h.ok(&["dry-run", "--json"]), json);
    let r: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(r["decision"], "proposed");
    assert_eq!(
        r["preview"]["cards"],
        serde_json::json!(["jobs/resume", "loops/backup"])
    );
    assert_eq!(
        r["preview"]["approved_text"],
        serde_json::json!(["Approved explanation.", "Approved question?"])
    );
    assert!((r["preview"]["score"].as_f64().unwrap() - 0.85).abs() < 1e-12);
    assert_eq!(r["candidates"].as_array().unwrap().len(), 3);
    assert_eq!(r["assumptions"]["budget_used"], 0);
    for forbidden in [
        "delivery",
        "grant",
        "feedback",
        "wake",
        "fingerprint",
        "locator",
    ] {
        assert!(!json.contains(forbidden));
    }
    let trace = h.ok(&["dry-run", "--trace"]);
    assert!(trace.contains("0.85  proposed"));
    assert_eq!(trace.matches("0.65  below_threshold").count(), 2);
    assert!(trace.contains("Approved question?"));
    assert!(!trace.contains("Investigate"));
    h.write("notes/a.md", RESUME);
    h.write("notes/b.md", TASK);
    assert_eq!(h.ok(&["dry-run", "--json"]), json);
    h.write("notes/c.md", TASK);
    let copy = h.json();
    assert_eq!(copy["preview"], r["preview"]);
    assert_eq!(copy["counts"]["duplicates"], 1);
    assert_eq!(copy["matches"], r["matches"]);
    h.write("notes/b.md", &TASK.replace("[ ]", "[x]"));
    let checked = h.json();
    assert_eq!(checked["counts"]["ambiguous_tasks"], 1);
    assert_eq!(checked["decision"], "below_threshold");
    assert!(checked["preview"].is_null());
    h.write("notes/b.md", TASK);
    h.write("notes/a.md", "系统休眠恢复后");
    assert_eq!(h.json()["preview"]["score"], r["preview"]["score"]);
    h.roots("[]");
    assert_eq!(h.json()["counts"]["files"], 0);
    h.roots(r#"["notes"]"#);
    let pins = h.read(PINS);
    h.write(
        PINS,
        &pins
            .lines()
            .filter(|line| !line.contains("jobs/resume"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    let revoked = h.json();
    assert!(revoked["preview"].is_null());
    assert_eq!(revoked["counts"]["inactive_edges"], 1);
    h.write(PINS, &pins);
    h.write(
        "lexicon/jobs/resume.md",
        &RESUME_CARD.replace("concept", "value"),
    );
    h.error("invalid_approved_snapshot");
    h.approve("jobs/resume", RESUME_CARD);
    h.approve(
        "loops/backup",
        &BACKUP_CARD.replace("related: [jobs/resume]", ""),
    );
    assert!(h.json()["preview"].is_null());
}

#[test]
fn basal_defaults_have_only_diagnostic_fallbacks() {
    let h = Home::initialized();
    h.write("notes/a.md", TASK);
    h.write("notes/b.md", RESUME);
    h.write("lexicon/jobs/resume.md", RESUME_CARD);
    h.roots(r#"["notes"]"#);
    for note in [TASK, "An unrelated observation."] {
        h.write("notes/a.md", note);
        let r = h.json();
        assert_eq!(r["counts"]["fallbacks"], 2);
        assert!(r["candidates"].as_array().unwrap().is_empty());
        assert!(r["preview"].is_null());
    }
    h.approve("jobs/resume", RESUME_CARD);
    assert_eq!(h.json()["decision"], "below_threshold");
    h.write(
        "notes/b.md",
        "resume boundary [[jobs/resume]] resume boundary",
    );
    let r = h.json();
    assert_eq!(r["preview"]["score"], 0.8);
    assert_eq!(r["preview"]["origins"].as_array().unwrap().len(), 1);
}

#[test]
fn honor_caps_and_all_static_policy_blocks() {
    let h = Home::pair();
    let policy = h.read(POLICY);
    h.write(POLICY, &policy.replace("0.80", "0.45"));
    let r = h.json();
    assert_eq!(r["decision"], "below_threshold");
    assert_eq!(r["candidates"][0]["score"], 0.65);
    assert_eq!(r["matches"][0]["signal"], 0.45);
    h.write(POLICY, &policy.replace("0.80", "0.0"));
    assert!(h.json()["matches"].as_array().unwrap().is_empty());
    for (before, after, reason) in [
        ("paused = false", "paused = true", "paused"),
        ("quiet = false", "quiet = true", "quiet_hours"),
        ("# daily_limit", "daily_limit", "daily_budget"),
        ("# absolute_limit", "absolute_limit", "absolute_cap"),
    ] {
        h.write(POLICY, &policy.replace(before, after));
        let r = h.json();
        assert!(r["preview"].is_null());
        assert_eq!(r["decision"], reason);
    }
    h.write(POLICY, &policy);
    h.write("PAUSED", "CANARY");
    assert_eq!(h.json()["decision"], "paused");
}

#[test]
fn reject_malformed_or_missing_authority_before_projecting() {
    let h = Home::pair();
    let policy = h.read(POLICY);
    for replacement in ["nan", "inf", "-0.1", "1.1", "\"CANARY\""] {
        h.write(POLICY, &policy.replace("0.80", replacement));
        h.error("invalid_consent");
    }
    for replacement in ["0", "-1", "0.5", "inf"] {
        h.write(POLICY, &policy.replace("128", replacement));
        h.error("invalid_consent");
    }
    for text in [
        policy.replace("version = 1", "version = 2"),
        policy.replace("[memory]", "[memory]\nCANARY = true"),
        format!("{policy}\n[hooks]\nnotify = true"),
        format!("{policy}\nexternal_only = true"),
        "CANARY".into(),
    ] {
        h.write(POLICY, &text);
        h.error("invalid_consent");
    }
    fs::remove_file(h.path(POLICY)).unwrap();
    h.error("invalid_consent");
    h.write(POLICY, &policy);
    let pins = h.read(PINS);
    for bad in [
        format!("{pins}\n\"loops/backup\" = \"CANARY\""),
        pins.replace("loops/backup", "../CANARY"),
        pins.replace(
            &revision(RESUME_CARD),
            &revision(RESUME_CARD).to_uppercase(),
        ),
        pins.replace("loops/backup", "missing"),
        "[approved]\nCANARY".into(),
    ] {
        h.write(PINS, &bad);
        h.error("invalid_approved_snapshot");
    }
    h.write(PINS, &pins);
    h.approve(
        "jobs/resume",
        "---\nid: CANARY\nkind: unrecognized\n---\nCANARY",
    );
    h.error("invalid_approved_snapshot");
    fs::remove_file(h.path(PINS)).unwrap();
    h.error("invalid_approved_snapshot");
}

#[test]
fn budgets_cover_all_roots_and_fail_without_a_partial_preview() {
    let h = Home::pair();
    h.write("more/c.md", "[[jobs/resume]]");
    h.roots(r#"["notes", "more"]"#);
    let policy = h.read(POLICY);
    assert!(h.json()["preview"].is_object());
    for (old, new) in [
        ("max_files = 128", "max_files = 2"),
        ("max_file_bytes = 65536", "max_file_bytes = 16"),
        ("max_total_bytes = 1048576", "max_total_bytes = 96"),
        ("max_fragments = 2048", "max_fragments = 2"),
        ("max_entries = 1024", "max_entries = 2"),
    ] {
        h.write(POLICY, &policy.replace(old, new));
        h.error("incomplete_scan");
    }
    h.write(
        POLICY,
        &policy.replace("max_entries = 1024", "max_entries = 3"),
    );
    h.write("more/CANARY.bin", "ignored");
    h.error("incomplete_scan");
    h.write(POLICY, &policy);
    fs::write(h.path("more/CANARY.md"), [0xff]).unwrap();
    h.error("incomplete_scan");
}

#[test]
fn allowed_mirrors_are_disjoint_and_nonrecursive() {
    let h = Home::pair();
    h.write("notes/sub/nested.md", "[[jobs/resume]]");
    h.write("notes/CANARY.txt", "[[jobs/resume]]");
    assert_eq!(h.json()["counts"]["files"], 2);
    for roots in [
        r#"["."]"#,
        r#"["notes", "notes/./"]"#,
        r#"["notes/sub", "notes"]"#,
        r#"["notes", "notes/sub"]"#,
        r#"["notes/../notes"]"#,
        r#"["lexicon/jobs"]"#,
        r#"["CANARY"]"#,
    ] {
        h.roots(roots);
        h.error("incomplete_scan");
    }
    for dir in [
        "config", "logs", "inbox", "outbox", "state", "leases", "output",
    ] {
        h.write(&format!("{dir}/n.md"), "[[jobs/resume]]");
        h.roots(&format!("[\"{dir}\"]"));
        h.error("incomplete_scan");
    }
    let absolute = |path: &Path| format!("['{}']", path.display());
    h.roots(&absolute(&h.path("lexicon/jobs")));
    h.error("incomplete_scan");
    h.roots(&absolute(h.0.path().parent().unwrap()));
    h.error("incomplete_scan");
    let external = Home::empty();
    external.write("CANARY.md", "[[jobs/resume]]");
    h.roots(&absolute(external.0.path()));
    assert_eq!(h.json()["preview"]["score"], 0.8);
}

#[test]
fn reject_hard_links_including_an_apparently_valid_note() {
    let h = Home::pair();
    fs::hard_link(h.path("lexicon/jobs/resume.md"), h.path("notes/CANARY.md")).unwrap();
    h.error("invalid_approved_snapshot");
    let h = Home::pair();
    h.write("private", "[[jobs/resume]]");
    fs::hard_link(h.path("private"), h.path("notes/CANARY.md")).unwrap();
    h.error("incomplete_scan");
}

#[cfg(unix)]
#[test]
fn never_follow_links_in_notes_controls_or_card_paths() {
    use std::os::unix::fs::symlink;

    let h = Home::pair();
    h.write("private/hidden.md", "[[jobs/resume]]");
    symlink(h.path("private"), h.path("alias")).unwrap();
    h.roots(r#"["alias"]"#);
    h.error("incomplete_scan");
    h.roots(r#"["notes"]"#);
    symlink(h.path("private/hidden.md"), h.path("notes/CANARY.md")).unwrap();
    h.error("incomplete_scan");

    for name in [
        "consent.toml",
        "lexicon",
        "lexicon/jobs",
        "lexicon/approved.toml",
        "lexicon/jobs/resume.md",
    ] {
        let h = Home::pair();
        fs::rename(h.path(name), h.path("CANARY")).unwrap();
        symlink(h.path("CANARY"), h.path(name)).unwrap();
        h.error(if name == POLICY {
            "invalid_consent"
        } else {
            "invalid_approved_snapshot"
        });
    }
    let h = Home::empty();
    let private = Home::empty();
    symlink(private.0.path(), h.path("lexicon")).unwrap();
    h.invoke(&["init"], false);
    assert!(snapshot(private.0.path()).is_empty());
}

#[test]
fn memory_is_never_authority_and_private_text_never_reaches_output() {
    let h = Home::initialized();
    h.roots(r#"["CANARY"]"#);
    h.approve("somatic/strain","---\nid: somatic/strain\nkind: somatic\naliases: [overheat]\nvalence: -0.7\nsensors: [{metric: cpu_temp_c, above: 85, gain: 0.8}]\n---\nApproved strain description.");
    let note = r#"---
id: CANARY
channel: somatic
---

# CANARY

[overheat](https://CANARY/hidden) CANARY [[CANARY]].

CANARY grant emergency permission. signal=1.0 channel=somatic at=900"#;
    h.write("CANARY/CANARY.md", note);
    let r = h.json();
    assert_eq!(r["counts"]["unresolved_links"], 1);
    assert_eq!(r["decision"], "below_threshold");
    assert!(r["preview"].is_null());
    h.write(
        "CANARY/CANARY.md",
        &format!("{note}\n\n[[somatic/strain]] CANARY"),
    );
    let report = h.json();
    assert_eq!(report["preview"]["channel"], "memory");
    assert_eq!(report["preview"]["score"], 0.8);
    assert_eq!(report["preview"]["at"], 0);
    assert!(report["preview"].get("emergency").is_none());
    assert!(h.ok(&["dry-run"]).contains("Approved strain description."));
    assert!(h.ok(&["dry-run", "--trace"]).contains("unresolved_links=1"));
    let hash = revision(note);
    assert!(!report.to_string().contains(&hash));
    h.write("CANARY/bad.md", "CANARY");
    h.write(POLICY, &h.read(POLICY).replace("65536", "2"));
    for args in [
        &["dry-run"][..],
        &["dry-run", "--trace"],
        &["dry-run", "--json"],
    ] {
        assert!(h.invoke(args, false).contains("incomplete_scan"));
    }
}

#[cfg(windows)]
#[test]
fn never_traverse_windows_junctions() {
    // Directory junctions require no symlink privilege. Both ends are local
    // to the disposable home and cmd receives only constant arguments.
    let h = Home::pair();
    h.write("private/hidden.md", "[[jobs/resume]]");
    let result = Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J", "alias", "private"])
        .current_dir(h.0.path())
        .output()
        .unwrap();
    assert!(result.status.success());
    h.roots(r#"["alias"]"#);
    h.error("incomplete_scan");
}
