//! TOR-MON-150 through 156: dispositions (reviewer explanations of discrepancies).

mod support;

use serde_json::json;
use support::{FIXTURE, Run, config_error, path_str, requirements_file, run, tmp};

const TWO: &str = r#"{"test": "fixture::cov::two", "explanation": "Expected: the fixture fails on purpose.", "reviewer": "A. Reviewer", "date": "2026-11-27", "problem_report": "PR-7"}"#;

fn with_dispositions(lines: &[&str], filter: &str) -> Run {
    let path = requirements_file(&(lines.join("\n") + "\n"));
    run(
        FIXTURE,
        &["--filter", filter, "--dispositions", path_str(&path)],
    )
}

fn rejected(line: &str, requirement: &str, needle: &str) {
    let run = with_dispositions(&[line], "fixture::cov::");
    config_error(&run, requirement);
    assert!(
        run.stderr.contains(needle),
        "expected `{needle}` in {}",
        run.stderr
    );
}

#[test]
fn file_parsed() {
    let minimal = r#"{"test": "fixture::status::row4_failed_check", "explanation": "x", "reviewer": "r", "date": "2024-02-29"}"#;
    let run = with_dispositions(&[TWO, minimal], "fixture::cov::");
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.test("fixture::cov::two")["disposition"],
        json!({
            "explanation": "Expected: the fixture fails on purpose.",
            "reviewer": "A. Reviewer",
            "date": "2026-11-27",
            "problem_report": "PR-7"
        })
    );
}

#[test]
fn unreadable() {
    let dir = tmp("dispositions-dir");
    std::fs::create_dir_all(&dir).unwrap();
    config_error(
        &run(FIXTURE, &["--dispositions", path_str(&dir)]),
        "TOR-MON-151",
    );
}

#[test]
fn malformed_line() {
    rejected("not json", "TOR-MON-151", "not a JSON object");
    rejected("[1, 2]", "TOR-MON-151", "not a JSON object");
    rejected("", "TOR-MON-151", "not a JSON object");
}

#[test]
fn missing_field() {
    rejected(
        r#"{"test": "fixture::cov::two", "explanation": "x", "date": "2026-11-27"}"#,
        "TOR-MON-151",
        "missing field `reviewer`",
    );
}

#[test]
fn unknown_field() {
    rejected(
        r#"{"test": "fixture::cov::two", "explanation": "x", "reviewer": "r", "date": "2026-11-27", "severity": "low"}"#,
        "TOR-MON-151",
        "unknown field `severity`",
    );
}

/// a key given twice would otherwise have its last value taken,
/// replacing the first unnoticed.
#[test]
fn repeated_key() {
    for (line, key) in [
        (
            r#"{"test": "fixture::cov::two", "test": "fixture::cov::one", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#,
            "test",
        ),
        (
            r#"{"test": "fixture::cov::two", "explanation": "x", "reviewer": "r", "reviewer": "s", "date": "2026-11-27"}"#,
            "reviewer",
        ),
    ] {
        rejected(
            line,
            "TOR-MON-151",
            &format!("field `{key}` is given more than once"),
        );
    }
}

#[test]
fn blank_field() {
    rejected(
        r#"{"test": "fixture::cov::two", "explanation": "  ", "reviewer": "r", "date": "2026-11-27"}"#,
        "TOR-MON-151",
        "field `explanation` is empty or whitespace-only",
    );
    rejected(
        r#"{"test": "fixture::cov::two", "explanation": "x", "reviewer": 7, "date": "2026-11-27"}"#,
        "TOR-MON-151",
        "field `reviewer` is not a string",
    );
}

#[test]
fn invalid_date() {
    for date in [
        "2026-02-29",
        "2026-13-01",
        "2026/11/27",
        "27-11-2026",
        "2026-11-27T10:00",
    ] {
        rejected(
            &format!(
                r#"{{"test": "fixture::cov::two", "explanation": "x", "reviewer": "r", "date": "{date}"}}"#
            ),
            "TOR-MON-151",
            "is not a calendar date",
        );
    }
}

#[test]
fn duplicate_test() {
    let run = with_dispositions(&[TWO, TWO], "fixture::cov::");
    config_error(&run, "TOR-MON-152");
    assert!(run.stderr.contains("more than one disposition"));
}

#[test]
fn unknown_test() {
    rejected(
        r#"{"test": "fixture::nope", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#,
        "TOR-MON-152",
        "is not registered",
    );
}

#[test]
fn attached_to_failure() {
    let one = r#"{"test": "fixture::cov::one", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#;
    let run = with_dispositions(&[TWO, one], "fixture::cov::");
    assert_eq!(run.test("fixture::cov::two")["status"], "fail");
    assert_eq!(
        run.test("fixture::cov::two")["disposition"]["problem_report"],
        "PR-7"
    );
    let passed = run.test("fixture::cov::one");
    assert_eq!(passed["status"], "pass");
    assert!(
        passed.get("disposition").is_none(),
        "a passing test carries no disposition"
    );
}

#[test]
fn unexplained_counted() {
    let without = run(FIXTURE, &["--filter", "fixture::cov::"]);
    assert_eq!(without.summary()["unexplained"], 1);
    let with = with_dispositions(&[TWO], "fixture::cov::");
    assert_eq!(with.summary()["unexplained"], 0);
    let status = run(FIXTURE, &["--filter", "fixture::status::"]);
    assert_eq!(
        status.summary()["unexplained"],
        8,
        "every non-pass test of the status set"
    );
}

#[test]
fn unused_listed() {
    let one = r#"{"test": "fixture::cov::one", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#;
    let row4 = r#"{"test": "fixture::status::row4_failed_check", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#;
    let run = with_dispositions(&[row4, TWO, one], "fixture::cov::");
    assert_eq!(
        run.summary()["unused_dispositions"],
        json!(["fixture::cov::one", "fixture::status::row4_failed_check"]),
        "one passed, row4 did not execute; execution order"
    );
}

#[test]
fn do_not_change_exit_status() {
    let explained = with_dispositions(&[TWO], "fixture::cov::");
    assert_eq!(explained.code, 1, "an explained failure is still a failure");
    let one = r#"{"test": "fixture::cov::one", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#;
    let passing = with_dispositions(&[one], "fixture::cov::one");
    assert_eq!(
        passing.code, 0,
        "an unused disposition does not fail the run"
    );
}

#[test]
fn crlf_line_endings() {
    let path = requirements_file(&format!("{TWO}\r\n"));
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::*",
            "--dispositions",
            path_str(&path),
        ],
    );
    assert_eq!(
        r.test("fixture::cov::two")["disposition"]["problem_report"],
        "PR-7"
    );
}
