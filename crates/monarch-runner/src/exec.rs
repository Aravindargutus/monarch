//! The parent side: runs one test in a child process (TOR §5).

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::child::{
    CHILD_ARG, CHILD_ENV, ChildReport, FORK_ENV, Outcome, REPORT_ENV, REPORT_FAILED,
};
use crate::groups::{self, Group};
use crate::registry::TestDef;
use crate::types::{Capture, CheckEntry, Status, Stream};

pub const OUTPUT_LIMIT: usize = 65_536;

/// How long to keep reading a stream after the test process has ended. A
/// process the test started may still hold the stream open.
const DRAIN_GRACE: Duration = Duration::from_secs(1);

pub(crate) struct Execution {
    pub status: Status,
    pub duration_ms: u64,
    pub message: Option<String>,
    pub checks: Vec<CheckEntry>,
    pub captures: Vec<Capture>,
    pub stdout: Stream,
    pub stderr: Stream,
    /// On the host: the child's process identifier, and whether it ended by
    /// exiting rather than by a signal (TOR-MON-294, 297).
    pub child: Option<(u32, bool)>,
    /// With `--coverage-profiles`: whether the child established that no
    /// process was created from it by `fork` (TOR-MON-303).
    pub fork_free: bool,
    /// With `--coverage-profiles`, the child's profile as collected.
    pub coverage_profile: Option<crate::types::CoverageProfile>,
}

#[derive(Default)]
pub(crate) struct Captured {
    bytes: Vec<u8>,
    truncated: bool,
    done: bool,
}

pub(crate) fn capture(mut source: impl Read + Send + 'static) -> Arc<Mutex<Captured>> {
    let shared = Arc::new(Mutex::new(Captured::default()));
    let sink = Arc::clone(&shared);
    thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            let n = match source.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let mut c = sink.lock().unwrap_or_else(|e| e.into_inner());
            let room = OUTPUT_LIMIT - c.bytes.len();
            c.bytes.extend_from_slice(&buf[..n.min(room)]);
            if n > room {
                c.truncated = true;
            }
        }
        sink.lock().unwrap_or_else(|e| e.into_inner()).done = true;
    });
    shared
}

pub(crate) fn finish(shared: &Arc<Mutex<Captured>>, until: Instant) -> Stream {
    while !shared.lock().unwrap_or_else(|e| e.into_inner()).done && Instant::now() < until {
        thread::sleep(Duration::from_millis(2));
    }
    let c = shared.lock().unwrap_or_else(|e| e.into_inner());
    Stream {
        text: String::from_utf8_lossy(&c.bytes).into_owned(),
        truncated: c.truncated,
    }
}

#[cfg(unix)]
fn signal_of(status: &ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(status)
}

#[cfg(not(unix))]
fn signal_of(_: &ExitStatus) -> Option<i32> {
    None
}

fn signal_name(signal: i32) -> String {
    let name = match signal {
        6 => " (SIGABRT)",
        9 => " (SIGKILL)",
        11 => " (SIGSEGV)",
        15 => " (SIGTERM)",
        _ => "",
    };
    format!("signal {signal}{name}")
}

/// A test whose child process has been started (TOR-MON-041).
pub(crate) struct Launched {
    child: Child,
    group: Group,
    start: Instant,
    stdout: Arc<Mutex<Captured>>,
    stderr: Arc<Mutex<Captured>>,
    report_path: PathBuf,
}

/// Starts the child process that executes `test`. With `profile`, the
/// child's `LLVM_PROFILE_FILE` is set to it, replacing any value Monarch
/// inherited (TOR-MON-293).
pub(crate) fn launch(
    test: &TestDef,
    report_path: &Path,
    profile: Option<&Path>,
) -> io::Result<Launched> {
    let _ = std::fs::remove_file(report_path);
    let start = Instant::now();
    let exe = std::env::current_exe()?;
    // TOR-MON-048: a platform may report a failed exec as the child's exit
    // status 127 instead of an error. Checking first keeps a missing
    // executable a failure to start on every platform.
    std::fs::metadata(&exe)?;
    let mut command = Command::new(exe);
    command.arg(CHILD_ARG);
    match profile {
        Some(profile) => command
            .env(crate::profiles::PROFILE_ENV, profile)
            .env(FORK_ENV, "1"),
        None => command.env_remove(FORK_ENV),
    };
    command
        .env(CHILD_ENV, test.id)
        .env(REPORT_ENV, report_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, group) = groups::spawn(&mut command)?;
    let stdout = capture(child.stdout.take().expect("stdout is piped"));
    let stderr = capture(child.stderr.take().expect("stderr is piped"));
    Ok(Launched {
        child,
        group,
        start,
        stdout,
        stderr,
        report_path: report_path.to_path_buf(),
    })
}

/// Waits for the test that `launch` started and determines its status.
pub(crate) fn execute(
    launched: Launched,
    test: &TestDef,
    timeout_ms: u64,
) -> io::Result<Execution> {
    let Launched {
        mut child,
        group,
        start,
        stdout,
        stderr,
        report_path,
    } = launched;
    let report_path = report_path.as_path();
    let deadline = start + Duration::from_millis(timeout_ms);
    // The status the child ended with, and whether the timeout was reached.
    let (ended, exit) = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| io::Error::new(e.kind(), format!("cannot wait for its process: {e}")))?
        {
            break (Some(status), Some(status));
        }
        if Instant::now() >= deadline {
            // the processes the test started end with it (TOR-MON-042)
            group.kill();
            let _ = child.kill();
            // A child that exited just before the kill ended by exiting
            // (TOR-MON-297), though it is still a timeout.
            break (child.wait().ok(), None);
        }
        thread::sleep(Duration::from_millis(1));
    };
    // The leader has been waited for: its identity may be reused, so the
    // signal handler no longer ends its group.
    drop(group);
    let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    let exited = ended.is_some_and(|e| signal_of(&e).is_none());

    let until = Instant::now() + DRAIN_GRACE;
    let stdout = finish(&stdout, until);
    let stderr = finish(&stderr, until);
    let report: Option<ChildReport> = std::fs::read(report_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(|r: &ChildReport| r.complete);
    let _ = std::fs::remove_file(report_path);
    // A child that delivered no complete report established nothing.
    let fork_free = report.as_ref().is_some_and(|r| r.fork_free);

    let mut execution = Execution {
        status: Status::Pass,
        duration_ms,
        message: None,
        checks: Vec::new(),
        captures: Vec::new(),
        stdout,
        stderr,
        child: Some((child.id(), exited)),
        fork_free,
        coverage_profile: None,
    };
    // Monarch's own child failed to deliver the report: an environment
    // failure, not a result (TOR-MON-048).
    if report.is_none() && exit.is_some_and(|e| e.code() == Some(REPORT_FAILED)) {
        return Err(io::Error::other(format!(
            "its process ended with status {REPORT_FAILED} without a report, the status of a test process that could not write its report"
        )));
    }
    let (status, message) = match (exit, report) {
        (None, _) => (
            Status::Timeout,
            Some(format!(
                "did not complete within its timeout of {timeout_ms} ms"
            )),
        ),
        (Some(exit), _) if signal_of(&exit).is_some() => (
            Status::Crash,
            Some(format!(
                "terminated by {}",
                signal_name(signal_of(&exit).expect("checked"))
            )),
        ),
        (Some(exit), None) => (
            Status::Crash,
            Some(match exit.code() {
                Some(code) => {
                    format!("exited with status {code} without delivering a complete result")
                }
                None => format!("exited ({exit}) without delivering a complete result"),
            }),
        ),
        (Some(_), Some(report)) => {
            execution.checks = report.checks;
            execution.captures = report.captures;
            status_of(report.outcome, &execution.checks)
        }
    };
    let (status, message) = if test.expect_crash {
        expected_crash(status, message, test.expect_stderr, &execution)
    } else {
        (status, message)
    };
    execution.status = status;
    execution.message = message;
    Ok(execution)
}

/// Table 5-1 rows 3 to 6, for a test that delivered a complete result.
pub(crate) fn status_of(outcome: Outcome, checks: &[CheckEntry]) -> (Status, Option<String>) {
    match outcome {
        Outcome::Panicked { message } => (Status::Panic, Some(message)),
        Outcome::Completed | Outcome::VerifyFailed if checks.iter().any(|c| !c.passed) => {
            (Status::Fail, None)
        }
        Outcome::Completed | Outcome::VerifyFailed if checks.is_empty() => (Status::Fail, None),
        Outcome::Completed | Outcome::VerifyFailed => (Status::Pass, None),
    }
}

/// TOR-MON-221, Table 22-1, from the status Table 5-1 assigned.
pub(crate) fn expected_crash(
    status: Status,
    message: Option<String>,
    expect_stderr: Option<&str>,
    execution: &Execution,
) -> (Status, Option<String>) {
    let ended_abnormally = status == Status::Crash;
    match status {
        Status::Timeout => (status, message),
        _ if !ended_abnormally => (
            Status::Fail,
            Some(format!(
                "expected the test to end abnormally, but it delivered a complete result ({})",
                format!("{status:?}").to_lowercase()
            )),
        ),
        _ => match expect_stderr {
            Some(text) if !execution.stderr.text.contains(text) => (
                Status::Fail,
                Some(format!(
                    "ended abnormally ({}), but stderr does not contain `{text}`",
                    message.unwrap_or_default()
                )),
            ),
            _ => (
                Status::Pass,
                Some(format!(
                    "ended abnormally as expected: {}",
                    message.unwrap_or_default()
                )),
            ),
        },
    }
}
