//! TOR-MON-240 through 246: compatibility with cargo test arguments and cargo-nextest.

mod support;

use std::path::Path;
use std::process::Command;

use serde_json::Value;
use support::{FIXTURE, Run, config_error, run, run_plain};

fn ids(args: &[&str]) -> Vec<String> {
    let r = run(FIXTURE, args);
    assert_eq!(r.code, 0, "{}", r.stderr);
    r.test_ids()
}

#[test]
fn positional_filter() {
    assert_eq!(ids(&["fixture::sel::alpha"]), ["fixture::sel::alpha"]);
    assert_eq!(
        ids(&["fixture::sel::alpha", "fixture::sel::gamma"]),
        ["fixture::sel::alpha", "fixture::sel::gamma"]
    );
}

#[test]
fn exact() {
    assert_eq!(
        ids(&["--exact", "fixture::order::a2"]),
        ["fixture::order::a2"]
    );
    assert_eq!(
        ids(&["--exact", "--filter", "fixture::order::a2"]),
        ["fixture::order::a2"]
    );
    config_error(
        &run(FIXTURE, &["--exact", "fixture::order::a"]),
        "TOR-MON-103",
    );
    assert_eq!(
        ids(&["fixture::order::a"]).len(),
        4,
        "without --exact the same pattern is a substring"
    );
}

#[test]
fn list_terse() {
    let terse = run_plain(FIXTURE, &["--list", "--format", "terse"]);
    let plain = run_plain(FIXTURE, &["--list"]);
    assert_eq!(terse.code, 0);
    let expected: Vec<String> = plain.stdout.lines().map(|l| format!("{l}: test")).collect();
    assert_eq!(terse.stdout.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn list_ignored() {
    let r = run_plain(FIXTURE, &["--list", "--format", "terse", "--ignored"]);
    assert_eq!(r.code, 0);
    assert!(r.stdout.is_empty(), "{}", r.stdout);
}

/// TOR-MON-247: `--ignored` without `--list` selects only ignored tests,
/// and there are none, so nothing runs and no results file is written.
#[test]
fn ignored_runs_nothing() {
    let results = support::tmp("ignored.jsonl");
    let r = run_plain(
        FIXTURE,
        &["--ignored", "--results", support::path_str(&results)],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(
        r.stdout.contains("0 executed") && r.stdout.contains("TOR-MON-247"),
        "{}",
        r.stdout
    );
    assert!(!r.stdout.contains("pass "), "no test ran: {}", r.stdout);
    assert!(!results.exists(), "no results file");
}

#[test]
fn test_threads() {
    let r = run(
        FIXTURE,
        &["--filter", "fixture::par::*", "--test-threads", "4"],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let mut events: Vec<(u128, i32)> = Vec::new();
    for t in r.kind("test") {
        let out = t["stdout"]["text"].as_str().unwrap();
        for (name, d) in [("start=", 1), ("end=", -1)] {
            let v: u128 = out
                .split_whitespace()
                .find_map(|w| w.strip_prefix(name))
                .unwrap()
                .parse()
                .unwrap();
            events.push((v, d));
        }
    }
    events.sort();
    let (mut now, mut max) = (0, 0);
    for (_, d) in events {
        now += d;
        max = max.max(now);
    }
    assert_eq!(max, 4, "--test-threads 4 runs four tests at once");
    config_error(&run_plain(FIXTURE, &["--test-threads", "0"]), "TOR-MON-193");
}

fn masked(r: &Run) -> Vec<Value> {
    r.records()
        .into_iter()
        .map(|mut v| {
            let o = v.as_object_mut().unwrap();
            for f in ["started_utc", "finished_utc", "duration_ms"] {
                o.remove(f);
            }
            v
        })
        .collect()
}

#[test]
fn accepted_without_effect() {
    let base = ["--filter", "fixture::det::*"];
    let plain = run(FIXTURE, &base);
    let mut args = base.to_vec();
    args.extend([
        "--nocapture",
        "--show-output",
        "--quiet",
        "-q",
        "--include-ignored",
        "--color",
        "never",
    ]);
    let with = run(FIXTURE, &args);
    assert_eq!(plain.code, with.code);
    assert_eq!(masked(&plain), masked(&with));
    for c in ["auto", "always"] {
        assert_eq!(
            run(FIXTURE, &["--filter", "fixture::sel::alpha", "--color", c]).code,
            0
        );
    }
}

#[test]
fn invalid_combinations() {
    for args in [
        vec!["--list", "--format", "json"],
        vec!["--format", "terse"],
        vec!["--color", "purple"],
        vec!["--jobs", "2", "--test-threads", "2"],
    ] {
        config_error(&run_plain(FIXTURE, &args), "TOR-MON-104");
    }
}

/// Runs cargo-nextest on a minimal user project whose test target uses Monarch.
#[test]
fn nextest_end_to_end() {
    let version = Command::new("cargo")
        .args(["nextest", "--version"])
        .output();
    assert!(
        version.as_ref().is_ok_and(|o| o.status.success()),
        "cargo-nextest is required for this verification case and is not installed"
    );
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("nextest-sample");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("nextest-sample");
    let out = Command::new("cargo")
        .current_dir(&sample)
        .env("CARGO_TARGET_DIR", &target)
        .env("RUST_BACKTRACE", "0")
        .args(["nextest", "run", "--no-fail-fast", "--color", "never"])
        .output()
        .unwrap();
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let outcome = |name: &str| -> &str {
        log.lines()
            .find(|l| l.trim_end().ends_with(&format!(" sample::{name}")))
            .and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("nextest did not report sample::{name}:\n{log}"))
    };
    assert_eq!(outcome("passes"), "PASS");
    assert_eq!(outcome("aborts"), "PASS", "an expected abnormal end passes");
    assert_eq!(outcome("fails"), "FAIL");
    assert!(log.contains("3 tests run: 2 passed, 1 failed"), "{log}");
    assert!(!out.status.success(), "nextest reports the run as failed");
}
