//! TOR-MON-044: status determination, Table 5-1.

mod support;

use std::sync::OnceLock;

use support::{FIXTURE, Run, run};

fn status_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run(FIXTURE, &["--filter", "fixture::status::"]))
}

fn status_of(name: &str) -> (String, Option<String>) {
    let r = status_run().test(&format!("fixture::status::{name}"));
    (
        r["status"].as_str().unwrap().to_owned(),
        r["message"].as_str().map(str::to_owned),
    )
}

#[test]
fn row1_timeout() {
    let (status, message) = status_of("row1_timeout");
    assert_eq!(status, "timeout");
    assert_eq!(
        message.unwrap(),
        "did not complete within its timeout of 100 ms"
    );
}

#[test]
fn row2_abort() {
    let (status, message) = status_of("row2_abort");
    assert_eq!(status, "crash");
    assert!(message.unwrap().contains("SIGABRT"));
}

#[test]
fn row2_signal() {
    let (status, message) = status_of("row2_signal");
    assert_eq!(status, "crash");
    let message = message.unwrap();
    assert!(message.starts_with("terminated by signal"), "{message}");
}

#[test]
fn row2_no_result() {
    let (status, message) = status_of("row2_no_result");
    assert_eq!(status, "crash");
    assert!(
        message
            .unwrap()
            .contains("without delivering a complete result")
    );
}

#[test]
fn row3_panic() {
    let (status, message) = status_of("row3_panic");
    assert_eq!(status, "panic");
    let message = message.unwrap();
    assert!(message.starts_with("panicked at "), "{message}");
    assert!(message.ends_with(": row three"), "{message}");
}

#[test]
fn row3_panic_after_failed_check() {
    let (status, _) = status_of("row3_panic_after_failed_check");
    assert_eq!(status, "panic", "row 3 is applied before row 4");
}

#[test]
fn row4_failed_check() {
    let (status, message) = status_of("row4_failed_check");
    assert_eq!(status, "fail");
    assert_eq!(message, None);
}

#[test]
fn row5_no_checks() {
    let (status, _) = status_of("row5_no_checks");
    assert_eq!(status, "fail", "a test that checks nothing does not pass");
    let r = status_run().test("fixture::status::row5_no_checks");
    assert_eq!(r["checks"].as_array().unwrap().len(), 0);
}

#[test]
fn row6_pass() {
    let (status, message) = status_of("row6_pass");
    assert_eq!(status, "pass");
    assert_eq!(message, None);
}

fn robust_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run(FIXTURE, &["--filter", "fixture::robust::*"]))
}

fn robust(name: &str) -> (String, String) {
    let r = robust_run().test(&format!("fixture::robust::{name}"));
    (
        r["status"].as_str().unwrap().to_owned(),
        r["message"].as_str().unwrap_or("").to_owned(),
    )
}

#[test]
fn row2_sigterm() {
    let (status, message) = robust("sigterm");
    assert_eq!(status, "crash");
    assert_eq!(message, "terminated by signal 15 (SIGTERM)");
}

#[test]
fn row2_double_panic() {
    let (status, message) = robust("double_panic");
    assert_eq!(
        status, "crash",
        "a panic during unwinding aborts the process"
    );
    assert!(message.contains("SIGABRT"), "{message}");
}

#[test]
fn row3_non_string_payload() {
    let (status, message) = robust("non_string_payload");
    assert_eq!(status, "panic");
    assert!(message.ends_with(": non-string panic payload"), "{message}");
}

#[test]
fn row2_sigkill() {
    let (status, message) = robust("sigkill");
    assert_eq!(status, "crash");
    assert_eq!(message, "terminated by signal 9 (SIGKILL)");
}

#[test]
fn row2_unnamed_signal() {
    let (status, message) = robust("sigusr1");
    assert_eq!(status, "crash");
    assert!(message.starts_with("terminated by signal "), "{message}");
    assert!(
        !message.contains('('),
        "no name for signals outside the named set: {message}"
    );
}
