//! TOR-MON-181 through 184: fixtures.

mod support;

use std::sync::OnceLock;

use serde_json::Value;
use support::{FIXTURE, Run, run};

fn fx_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run(FIXTURE, &["--filter", "fixture::fx::"]))
}

fn test(name: &str) -> Value {
    fx_run().test(&format!("fixture::fx::{name}"))
}

fn stdout(name: &str) -> String {
    test(name)["stdout"]["text"].as_str().unwrap().to_owned()
}

#[test]
fn set_up_before_body() {
    assert_eq!(
        stdout("passes"),
        "set_up\nbody start=41\ntear_down value=42\n"
    );
}

#[test]
fn tear_down_after_pass() {
    assert_eq!(test("passes")["status"], "pass");
    assert!(stdout("passes").ends_with("tear_down value=42\n"));
}

#[test]
fn tear_down_after_verify_failure() {
    assert_eq!(test("verify_fails")["status"], "fail");
    assert_eq!(
        stdout("verify_fails"),
        "set_up\ntear_down value=41\n",
        "the statement after the failed verify! did not run; tear-down did"
    );
}

#[test]
fn tear_down_after_panic() {
    assert_eq!(test("panics")["status"], "panic");
    assert_eq!(stdout("panics"), "set_up\ntear_down value=43\n");
}

#[test]
fn fresh_per_case() {
    for case in ["one", "two"] {
        assert!(
            stdout(&format!("per_case::{case}")).starts_with("set_up\ncase start=41\n"),
            "case {case} starts from a fresh fixture"
        );
    }
    assert!(stdout("per_case::two").ends_with("tear_down value=43\n"));
}

#[test]
fn fresh_per_section() {
    assert!(stdout("per_section::x").starts_with("set_up\nx start=42\n"));
    assert!(
        stdout("per_section::y").starts_with("set_up\ny start=42\n"),
        "y does not see x's change to the fixture"
    );
}

#[test]
fn checks_in_set_up_and_tear_down() {
    let checks: Vec<String> = test("passes")["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["expression"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(checks, ["1 + 1 == 2", "c.value == 42", "self.value >= 41"]);
}

#[test]
fn default_tear_down() {
    let r = run(FIXTURE, &["--filter", "fixture::robust::default_tear_down"]);
    let t = r.test("fixture::robust::default_tear_down");
    assert_eq!(t["status"], "pass");
    assert_eq!(
        t["stdout"]["text"], "quiet set_up\n",
        "the default tear_down does nothing"
    );
}
