use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::SystemTime;

use reverie_core::projection::revision;
use serde_json::Value;
use tempfile::TempDir;

pub const MARKER: &str = "CANARY";
pub const PINS: &str = "lexicon/approved.toml";
pub const POLICY: &str = "consent.toml";
pub const TASK: &str = "- [ ] Investigate the nightly backup failure.";
pub const RESUME: &str = "The scheduler lost a timer at the resume boundary.";
pub const BACKUP_CARD: &str = "---\nid: loops/backup\nkind: open_loop\naliases: [nightly backup]\nrelated: [jobs/resume]\n---\nApproved question?";
pub const RESUME_CARD: &str = "---\nid: jobs/resume\nkind: concept\naliases: [resume boundary, 休眠恢复]\n---\nApproved explanation.";

type Tree = BTreeMap<PathBuf, (SystemTime, Vec<u8>)>;

pub fn snapshot(dir: &Path) -> Tree {
    let mut tree = Tree::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let meta = path.symlink_metadata().unwrap();
        // Windows denies reads on the daemon's locked, empty lease file.
        // Its length already tells us the contents. Still record its mtime.
        let bytes = if meta.is_file() && meta.len() != 0 {
            fs::read(&path).unwrap()
        } else {
            vec![]
        };
        if meta.is_dir() {
            tree.extend(snapshot(&path));
        }
        tree.insert(path, (meta.modified().unwrap(), bytes));
    }
    tree
}

pub struct Home(pub TempDir);

impl Home {
    pub fn empty() -> Self {
        Self(tempfile::Builder::new().prefix("CANARY").tempdir().unwrap())
    }

    pub fn initialized() -> Self {
        let h = Self::empty();
        h.ok(&["init", "--seed", "42"]);
        h
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    pub fn write(&self, name: &str, text: &str) {
        let p = self.path(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }

    pub fn invoke(&self, args: &[&str], success: bool) -> String {
        let before = (args[0] == "dry-run").then(|| snapshot(self.0.path()));
        let result = Command::new(env!("CARGO_BIN_EXE_reverie"))
            .env("REVERIE_HOME", self.0.path())
            .args(args)
            .output()
            .unwrap();
        let out = String::from_utf8(result.stdout).unwrap();
        let err = String::from_utf8(result.stderr).unwrap();
        assert!(
            !out.contains(MARKER) && !err.contains(MARKER),
            "{args:?}: {out} {err}"
        );
        assert_eq!(result.status.success(), success, "{args:?}: {out} {err}");
        if let Some(before) = before {
            assert_eq!(before, snapshot(self.0.path()), "dry-run wrote to the home");
        }
        if success {
            if args[0] == "daemon" {
                assert!(
                    err.starts_with("cost observation: ") && err.contains("B peak Rust heap"),
                    "{err}"
                );
            } else {
                assert!(err.is_empty(), "{err}");
            }
            out
        } else {
            assert!(out.is_empty(), "{out}");
            err
        }
    }

    pub fn ok(&self, args: &[&str]) -> String {
        self.invoke(args, true)
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.ok(&["dry-run", "--json"])).unwrap()
    }

    pub fn error(&self, code: &str) {
        let error = self.invoke(&["dry-run", "--json"], false);
        assert!(error.contains(code), "{error}");
    }

    pub fn roots(&self, roots: &str) {
        let policy = self
            .read(POLICY)
            .lines()
            .map(|line| {
                if line.starts_with("roots =") {
                    format!("roots = {roots}")
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        self.write(POLICY, &policy);
    }

    pub fn approve(&self, id: &str, card: &str) {
        self.write(&format!("lexicon/{id}.md"), card);
        let mut pins: toml::Table = toml::from_str(&self.read(PINS)).unwrap();
        pins["approved"]
            .as_table_mut()
            .unwrap()
            .insert(id.into(), revision(card).into());
        self.write(PINS, &toml::to_string(&pins).unwrap());
    }

    pub fn pair() -> Self {
        let h = Self::initialized();
        h.approve("loops/backup", BACKUP_CARD);
        h.approve("jobs/resume", RESUME_CARD);
        h.write("notes/a.md", TASK);
        h.write("notes/b.md", RESUME);
        h.roots(r#"["notes"]"#);
        h
    }
}

pub struct Running(pub Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        self.0.wait().unwrap();
    }
}

impl Home {
    pub fn actors() -> Self {
        let h = Home::pair();
        h.write(
            "notes/b.md",
            &format!("{RESUME} CANARY https://example.invalid/private"),
        );
        h.enable();
        h
    }

    pub fn enable(&self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(self.0.path(), fs::Permissions::from_mode(0o700)).unwrap();
        }
        self.write(
            POLICY,
            &self
                .read(POLICY)
                .replace("grace_s = 30", "grace_s = 0")
                .replace("fake_writers = false", "fake_writers = true")
                .replace("hook_delay_s = 10", "hook_delay_s = 0")
                .replace("cooldown_s = 300", "cooldown_s = 0"),
        );
    }

    pub fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_reverie"));
        c.env("REVERIE_HOME", self.0.path());
        c
    }

    pub fn start(&self, args: &[&str]) -> Running {
        let mut running = Running(
            self.command()
                .args(args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut first = String::new();
        BufReader::new(running.0.stdout.as_mut().unwrap())
            .read_line(&mut first)
            .unwrap();
        assert!(
            !first.contains(MARKER) && !first.contains("lease_id") && !first.is_empty(),
            "{first}"
        );
        running
    }

    pub fn daemon(&self) -> Running {
        self.start(&["daemon", "--json"])
    }
    pub fn delivery(&self) -> Value {
        let s = self.ok(&["status", "--json"]);
        assert!(!s.contains("lease_id") && !s.contains("card_text") && !s.contains("proof_hash"));
        serde_json::from_str::<Value>(&s).unwrap()["delivery"].clone()
    }
}
