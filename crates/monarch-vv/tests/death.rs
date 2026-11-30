//! TOR-MON-221 and 222: tests that expect to end abnormally.

mod support;

use std::sync::OnceLock;

use serde_json::Value;
use support::{FIXTURE, Run, path_str, run, run_plain, tmp};

fn death_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run(FIXTURE, &["--filter", "fixture::death::*"]))
}

fn outcome(name: &str) -> (String, String) {
    let r = death_run().test(&format!("fixture::death::{name}"));
    (
        r["status"].as_str().unwrap().to_owned(),
        r["message"].as_str().unwrap_or("").to_owned(),
    )
}

#[test]
fn timeout_is_timeout() {
    assert_eq!(
        outcome("hangs").0,
        "timeout",
        "row 1 before the expected-crash rows"
    );
}

#[test]
fn normal_completion_fails() {
    let (status, message) = outcome("completes");
    assert_eq!(status, "fail");
    assert!(message.contains("delivered a complete result"), "{message}");
}

#[test]
fn panic_fails() {
    let (status, message) = outcome("panics");
    assert_eq!(status, "fail", "an unwinding panic is not an abnormal end");
    assert!(message.contains("(panic)"), "{message}");
}

#[test]
fn stderr_mismatch_fails() {
    let (status, message) = outcome("stderr_mismatch");
    assert_eq!(status, "fail");
    assert!(
        message.contains("does not contain `other text`"),
        "{message}"
    );
}

#[test]
fn abort_passes() {
    let (status, message) = outcome("aborts");
    assert_eq!(status, "pass");
    assert!(
        message.starts_with("ended abnormally as expected") && message.contains("SIGABRT"),
        "{message}"
    );
}

#[test]
fn signal_passes() {
    assert_eq!(outcome("segfaults").0, "pass");
}

#[test]
fn exit_without_result_passes() {
    let (status, message) = outcome("exits");
    assert_eq!(status, "pass");
    assert!(message.contains("exited with status 7"), "{message}");
}

#[test]
fn stderr_match_passes() {
    assert_eq!(outcome("stderr_match").0, "pass");
}

#[test]
fn recorded_fields() {
    let t = death_run().test("fixture::death::stderr_match");
    assert_eq!(t["expect_crash"], true);
    assert_eq!(t["expect_stderr"], "fatal: limit");
    let plain = run(FIXTURE, &["--filter", "fixture::status::row6_pass"]);
    let p: Value = plain.test("fixture::status::row6_pass");
    assert_eq!(p["expect_crash"], false);
    assert!(p.get("expect_stderr").is_none());

    let inv = tmp("inv.jsonl");
    run_plain(FIXTURE, &["--inventory", path_str(&inv)]);
    let text = std::fs::read_to_string(&inv).unwrap();
    let line = text
        .lines()
        .find(|l| l.contains("\"fixture::death::stderr_match\""))
        .unwrap();
    let r: Value = serde_json::from_str(line).unwrap();
    assert_eq!(
        (r["expect_crash"].clone(), r["expect_stderr"].clone()),
        (Value::Bool(true), Value::from("fatal: limit"))
    );

    let junit = tmp("death.xml");
    run(
        FIXTURE,
        &[
            "--filter",
            "fixture::death::stderr_match",
            "--junit",
            path_str(&junit),
        ],
    );
    let xml = std::fs::read_to_string(&junit).unwrap();
    assert!(xml.contains(r#"<property name="expect_crash" value="true"/>"#));
    assert!(xml.contains(r#"<property name="expect_stderr" value="fatal: limit"/>"#));
}
