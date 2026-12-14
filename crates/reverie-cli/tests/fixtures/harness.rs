//! Synthetic executable for both interactive and codex exec protocols.
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn wait_for_stop() {
    fs::write("running", "ready").unwrap();
    for _ in 0..500 {
        if Path::new("stop").exists() {
            fs::write("stopped", "done").unwrap();
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::process::exit(2);
}

fn main() {
    assert!(std::env::var_os("REVERIE_HOME").is_none());
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        "args" => {
            assert_eq!(args[1..], ["two words", "--flag", "$not_a_variable", ""]);
            println!("interactive");
            std::process::exit(23);
        }
        "launch" => {
            // Deliberately outlive the launcher.
            let _child = Command::new(std::env::current_exe().unwrap())
                .arg("hold")
                .spawn()
                .unwrap();
        }
        "hold" => wait_for_stop(),
        "exec" => {
            assert!(std::env::var_os("TEST_CREDENTIAL").is_none());
            let flag = |key| &args[args.iter().position(|s| s == key).unwrap() + 1];
            assert_eq!(
                flag("--sandbox"),
                if Path::new("write").exists() {
                    "workspace-write"
                } else {
                    "read-only"
                }
            );
            assert_eq!(flag("--model"), "test-model");
            assert!(
                args.iter()
                    .any(|s| s == r#"model_reasoning_effort="medium""#)
            );
            assert!(args.iter().any(|s| s == "--ephemeral"));
            assert!(args.iter().any(|s| s == "--ignore-user-config"));
            assert_eq!(args.last().unwrap(), "-");
            let schema = fs::read_to_string(flag("--output-schema")).unwrap();
            assert!(schema.contains("reach_out"));
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            assert!(input.contains("Approved question?") && input.contains("\"spark_id\""));
            for forbidden in [
                "CANARY",
                "example.invalid",
                "lease_id",
                "proof_hash",
                "Investigate the nightly",
            ] {
                assert!(!input.contains(forbidden));
            }
            fs::File::create_new("launched").unwrap();
            if Path::new("hold").exists() {
                wait_for_stop();
            }
            let answer = fs::read("choice").unwrap();
            fs::write(flag("--output-last-message"), answer).unwrap();
            println!("CANARY");
            eprintln!("CANARY");
            if Path::new("fail").exists() {
                std::process::exit(12);
            }
        }
        _ => panic!("unexpected command"),
    }
}
