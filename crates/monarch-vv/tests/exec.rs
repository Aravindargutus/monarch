//! TOR-MON-040 through 043 and 045: execution, order, timeouts, duration.

mod support;

use std::sync::OnceLock;

use support::{FIXTURE, Run, path_str, run, tmp};

fn status_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run(FIXTURE, &["--filter", "fixture::status::"]))
}

fn exec_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| {
        run(
            FIXTURE,
            &["--filter", "fixture::exec::", "--default-timeout-ms", "300"],
        )
    })
}

/// Every selected test after `failing` was still executed and recorded.
fn isolated(failing: &str, expected_status: &str) {
    let run = status_run();
    let ids = run.test_ids();
    let at = ids
        .iter()
        .position(|id| id == &format!("fixture::status::{failing}"))
        .expect("failing test recorded");
    assert_eq!(run.test(&ids[at])["status"], expected_status);
    assert!(
        at + 1 < ids.len(),
        "{failing} is not the last test, so isolation is observable"
    );
    assert_eq!(ids.len(), 9, "every selected test has a record: {ids:?}");
    assert_eq!(run.summary()["record"], "summary");
    assert_eq!(run.summary()["executed"], 9);
}

#[test]
fn abort_isolated() {
    isolated("row2_abort", "crash");
}

#[test]
fn segfault_isolated() {
    isolated("row2_signal", "crash");
}

#[test]
fn hang_isolated() {
    isolated("row1_timeout", "timeout");
}

#[test]
fn panic_isolated() {
    isolated("row3_panic", "panic");
}

#[test]
fn order() {
    let run = run(FIXTURE, &["--filter", "fixture::order::"]);
    let ids = run.test_ids();
    assert_eq!(
        ids,
        [
            "fixture::order::Zeta",
            "fixture::order::a10",
            "fixture::order::a2",
            "fixture::order::a_1",
            "fixture::order::alpha",
            "fixture::order::beta",
            "fixture::order::über",
        ],
        "ascending UTF-8 byte order, not declaration, natural, or case-insensitive order"
    );
    let mut sorted = ids.clone();
    sorted.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    assert_eq!(ids, sorted);
}

#[test]
fn timeout_terminates() {
    let r = exec_run().test("fixture::exec::hangs_with_attribute");
    assert_eq!(r["status"], "timeout");
    let ms = r["duration_ms"].as_u64().unwrap();
    assert!(
        (200..5_000).contains(&ms),
        "terminated near its 200 ms timeout, took {ms} ms"
    );
}

#[test]
fn timeout_from_attribute() {
    let r = exec_run().test("fixture::exec::hangs_with_attribute");
    assert_eq!(
        r["timeout_ms"], 200,
        "attribute wins over --default-timeout-ms 300"
    );
}

#[test]
fn timeout_from_option() {
    let r = exec_run().test("fixture::exec::hangs_without_attribute");
    assert_eq!(r["timeout_ms"], 300);
    assert_eq!(r["status"], "timeout");
    let passing = exec_run().test("fixture::exec::passes_without_attribute");
    assert_eq!(passing["timeout_ms"], 300);
}

#[test]
fn timeout_default() {
    let run = run(
        FIXTURE,
        &["--filter", "fixture::exec::passes_without_attribute"],
    );
    let r = run.test("fixture::exec::passes_without_attribute");
    assert_eq!(r["timeout_ms"], 60_000);
    assert_eq!(r["status"], "pass");
}

#[test]
fn duration_recorded() {
    let r = exec_run().test("fixture::exec::sleeps_50ms");
    assert_eq!(r["status"], "pass");
    let ms = r["duration_ms"].as_u64().unwrap();
    assert!((50..5_000).contains(&ms), "slept 50 ms, recorded {ms} ms");
}

#[test]
fn timeout_with_output() {
    let r = run(FIXTURE, &["--filter", "fixture::robust::prints_then_hangs"]);
    let t = r.test("fixture::robust::prints_then_hangs");
    assert_eq!(t["status"], "timeout");
    assert_eq!(
        t["stdout"]["text"].as_str().unwrap(),
        "x".repeat(65_536),
        "output before the timeout is kept"
    );
    assert_eq!(t["stdout"]["truncated"], true);
}

/// TOR-MON-049: the reports of child processes are kept in a directory
/// only the user running Monarch can access.
#[test]
fn scratch_private() {
    let r = run(
        FIXTURE,
        &["--filter", "fixture::robust::report_directory_private"],
    );
    let t = r.test("fixture::robust::report_directory_private");
    assert_eq!(t["status"], "pass", "{t}");
    assert_eq!(t["checks"][0]["comparison"]["lhs"], "448", "mode 0o700");
}

/// TOR-MON-040: the test runs without the variable that made its
/// process a child, so the executable it starts again runs as Monarch.
#[test]
fn child_variables_removed() {
    let r = run(
        FIXTURE,
        &["--filter", "fixture::robust::child_variables_removed"],
    );
    let t = r.test("fixture::robust::child_variables_removed");
    assert_eq!(t["status"], "pass", "{t}");
    assert_eq!(t["checks"].as_array().unwrap().len(), 4, "{t}");
}

/// TOR-MON-040: the child's variable in a caller's environment does
/// not make an invocation a child; the command line is parsed as given.
#[test]
fn ambient_child_variable_ignored() {
    let out = support::command(FIXTURE)
        .env("MONARCH_CHILD_TEST", "fixture::order::a10")
        .arg("--list")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let listed = String::from_utf8_lossy(&out.stdout);
    assert!(
        listed.contains("fixture::order::a10") && listed.lines().count() > 1,
        "{listed}"
    );
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Whether every process in `pids` ends within 5 s; any left is ended.
fn all_end(pids: &[&str]) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while pids.iter().any(|p| alive(p)) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let ended = !pids.iter().any(|p| alive(p));
    for p in pids {
        let _ = std::process::Command::new("kill").args(["-9", p]).status();
    }
    ended
}

/// TOR-MON-042: a test that times out ends with the processes it
/// started, which would otherwise outlive the run.
#[test]
fn timeout_ends_the_processes_the_test_started() {
    let pids = tmp("pids.txt");
    let results = tmp("results.jsonl");
    let mut cmd = support::command(FIXTURE);
    cmd.env("FIXTURE_PIDS", &pids).args([
        "--filter",
        "fixture::harness::times_out_with_grandchild",
        "--results",
        path_str(&results),
    ]);
    let r = support::finish(&mut cmd, results);
    assert_eq!(
        r.test("fixture::harness::times_out_with_grandchild")["status"],
        "timeout"
    );
    let pids = std::fs::read_to_string(&pids).unwrap();
    let pids: Vec<&str> = pids.split(' ').collect();
    assert!(all_end(&pids), "{pids:?} outlived the test's timeout");
}

/// TOR-MON-042: when Monarch is ended by SIGTERM, the running test and
/// the processes it started end too, though in a process group of their own
/// they receive no signal meant for Monarch's group.
#[test]
fn signal_ending_monarch_ends_the_tests() {
    let pids = tmp("pids.txt");
    let mut monarch = support::command(FIXTURE)
        .env("FIXTURE_PIDS", &pids)
        .args([
            "--filter",
            "fixture::harness::hangs_with_grandchild",
            "--results",
            path_str(&tmp("results.jsonl")),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !pids.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let written = std::fs::read_to_string(&pids).unwrap();
    let test_pids: Vec<&str> = written.split(' ').collect();
    let monarch_pid = monarch.id().to_string();
    assert!(
        std::process::Command::new("kill")
            .args(["-TERM", &monarch_pid])
            .status()
            .unwrap()
            .success()
    );
    let status = monarch.wait().unwrap();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(
        status.signal(),
        Some(15),
        "Monarch ends by the signal: {status:?}"
    );
    assert!(all_end(&test_pids), "{test_pids:?} outlived Monarch");
}

#[test]
fn grandchild_holds_output() {
    let start = std::time::Instant::now();
    let r = run(
        FIXTURE,
        &["--filter", "fixture::robust::leaves_background_process"],
    );
    let elapsed = start.elapsed();
    assert_eq!(
        r.test("fixture::robust::leaves_background_process")["status"],
        "pass"
    );
    // Far below the background process's 20 s, with room for a slow or
    // emulated host, where starting the run alone takes seconds.
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "the run did not wait for the 20 s background process: {elapsed:?}"
    );
}

#[test]
fn panic_backtrace() {
    let id = "fixture::robust::non_string_payload";
    let stderr = |setting: &str| {
        let results = support::tmp("backtrace.jsonl");
        let mut cmd = support::command(FIXTURE);
        cmd.env("RUST_BACKTRACE", setting).args([
            "--filter",
            id,
            "--results",
            support::path_str(&results),
        ]);
        let r = support::finish(&mut cmd, results);
        let t = r.test(id);
        t["stderr"]["text"].as_str().unwrap().to_owned()
    };
    let on = stderr("1");
    assert!(
        on.contains("non_string_payload"),
        "the frames name the test: {on}"
    );
    assert!(on.lines().count() > 3, "{on}");
    let off = stderr("0");
    assert!(off.starts_with("thread 'main' panicked at "), "{off}");
    assert_eq!(
        off.lines().count(),
        2,
        "only the panic location and message: {off}"
    );
    assert!(!off.contains("non_string_payload"), "no frames: {off}");
}
