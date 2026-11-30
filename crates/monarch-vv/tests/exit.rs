//! TOR-MON-048 and TOR-MON-100 through 103: exit status.

mod support;

use std::process::{Command, Stdio};

use support::{EMPTY, FIXTURE, SPAWN, config_error, path_str, run, tmp};

fn code(filter: &str) -> i32 {
    let r = run(FIXTURE, &["--filter", filter]);
    assert!(r.results_exist(), "{}", r.stderr);
    r.code
}

#[test]
fn all_pass() {
    assert_eq!(code("fixture::status::row6_pass"), 0);
    assert_eq!(code("fixture::order::"), 0);
}

#[test]
fn one_fail() {
    assert_eq!(code("fixture::status::row4_failed_check"), 1);
    assert_eq!(code("fixture::cov::"), 1, "one pass and one fail");
}

#[test]
fn one_panic() {
    assert_eq!(code("fixture::status::row3_panic"), 1);
}

#[test]
fn one_timeout() {
    assert_eq!(code("fixture::status::row1_timeout"), 1);
}

#[test]
fn one_crash() {
    assert_eq!(code("fixture::status::row2_abort"), 1);
}

#[test]
fn config_error_runs_nothing() {
    let r = run(
        FIXTURE,
        &["--bogus", "--filter", "fixture::status::row6_pass"],
    );
    config_error(&r, "TOR-MON-102");
    assert!(!r.results_exist(), "results file not created");
    assert!(r.stdout.is_empty(), "no test line printed: {}", r.stdout);
}

#[test]
fn no_tests_registered() {
    let r = run(EMPTY, &[]);
    config_error(&r, "TOR-MON-103");
    assert!(r.stderr.contains("no test is registered"));
}

#[test]
fn filter_matches_nothing() {
    let r = run(FIXTURE, &["--filter", "no-such-test"]);
    config_error(&r, "TOR-MON-103");
}

/// The results file is a FIFO whose only reader closes immediately, so the
/// runner's first or second write fails with a broken pipe.
#[test]
fn results_write_failure() {
    let fifo = tmp("results.fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let child = Command::new(FIXTURE)
        .args(["--filter", "fixture::order::", "--results", path_str(&fifo)])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(std::fs::File::open(&fifo).unwrap());
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(3),
        "stdout: {stdout}\nstderr: {stderr}"
    );
    assert!(stderr.contains("TOR-MON-109"), "{stderr}");
    let executed = stdout
        .lines()
        .filter(|l| l.contains("fixture::order::"))
        .count();
    assert!(
        executed <= 1,
        "no further test after the failed write; {executed} ran: {stdout}"
    );
    assert!(
        !stdout.contains(" executed:"),
        "the run did not complete: {stdout}"
    );
}

/// As results_write_failure, for the JUnit file (TOR-MON-109).
#[test]
fn junit_write_failure() {
    let fifo = tmp("junit.fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let child = Command::new(FIXTURE)
        .env("RUST_BACKTRACE", "0")
        .args([
            "--filter",
            "fixture::order::a10",
            "--junit",
            path_str(&fifo),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(std::fs::File::open(&fifo).unwrap());
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(3), "stderr: {stderr}");
    assert!(
        stderr.contains("cannot write JUnit file") && stderr.contains("TOR-MON-109"),
        "{stderr}"
    );
}

/// The temporary directory for child reports cannot be created (TOR-MON-102).
#[test]
fn scratch_unavailable() {
    let not_a_dir = tmp("tmpdir-is-a-file");
    std::fs::write(&not_a_dir, "").unwrap();
    let results = tmp("scratch.jsonl");
    let mut cmd = support::command(FIXTURE);
    cmd.env("TMPDIR", &not_a_dir).args([
        "--filter",
        "fixture::order::a10",
        "--results",
        path_str(&results),
    ]);
    let out = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("cannot create scratch directory"),
        "{stderr}"
    );
    assert!(
        !stdout.contains("fixture::order::a10"),
        "no test ran: {stdout}"
    );
}

/// Runs a copy of `fixture_spawn`, whose first test removes the copy.
fn spawn_run(jobs: &str) -> support::Run {
    let exe = tmp("fixture_spawn");
    std::fs::copy(SPAWN, &exe).unwrap();
    let results = tmp("spawn.jsonl");
    let mut cmd = support::command(path_str(&exe));
    cmd.env("MONARCH_VV_REMOVE_SELF", "1")
        .args(["--jobs", jobs, "--results", path_str(&results)]);
    let r = support::finish(&mut cmd, results);
    assert!(!exe.exists(), "the first test removed the executable");
    assert_eq!(r.code, 4, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(r.stderr.contains("TOR-MON-048"), "{}", r.stderr);
    assert!(
        r.kind("summary").is_empty(),
        "the run did not complete: {}",
        r.text()
    );
    assert!(!r.stdout.contains(" executed:"), "{}", r.stdout);
    r
}

/// The first test removes the test executable, so the runner cannot start
/// the second (TOR-MON-048).
#[test]
fn start_failure_exit_4() {
    let r = spawn_run("1");
    assert!(
        r.stderr
            .contains("cannot start test fixture_spawn::spawn::b_slow"),
        "{}",
        r.stderr
    );
    assert_eq!(
        r.test_ids(),
        ["fixture_spawn::spawn::a_removes_executable"],
        "the earlier test is recorded and no record is written for the test not started"
    );
}

/// a test process that cannot write its report is a failure of the
/// test environment, never an abnormal end an `expect_crash` test passes on.
#[test]
fn report_not_delivered_exit_4() {
    let r = run(
        FIXTURE,
        &["--filter", "fixture::harness::report_unwritable"],
    );
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr.contains(
            "test fixture::harness::report_unwritable: its process ended with status 125 without a report"
        ) && r.stderr.contains("TOR-MON-048"),
        "{}",
        r.stderr
    );
    assert!(r.test_ids().is_empty(), "no record for the test");
}

/// TOR-MON-044, 048, 221: a test process that exits with 125
/// without a complete result is a failure of the test environment, also
/// when the test chose the status; neither status table gives it a status.
#[test]
fn exit_125_is_an_environment_failure() {
    let r = run(FIXTURE, &["--filter", "fixture::harness::exits_with_125"]);
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr
            .contains("its process ended with status 125 without a report")
            && r.stderr.contains("TOR-MON-048"),
        "{}",
        r.stderr
    );
    assert!(
        r.test_ids().is_empty(),
        "no record, so no status, for the test"
    );
}

/// With two workers, the test already running when another cannot start
/// ends and is recorded, in execution order, and no later test starts
/// (TOR-MON-048).
#[test]
fn parallel_start_failure() {
    let r = spawn_run("2");
    assert!(
        r.stderr
            .contains("cannot start test fixture_spawn::spawn::c"),
        "{}",
        r.stderr
    );
    assert_eq!(
        r.test_ids(),
        [
            "fixture_spawn::spawn::a_removes_executable",
            "fixture_spawn::spawn::b_slow"
        ]
    );
    assert!(
        !r.stdout.contains("fixture_spawn::spawn::d"),
        "{}",
        r.stdout
    );
}
