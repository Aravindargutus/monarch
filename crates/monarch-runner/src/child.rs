//! The child side: runs one test in this process and reports to the parent.

use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::record::{self, VerifyFailure};
use crate::registry::registered;
use crate::types::{Capture, CheckEntry};

pub(crate) const CHILD_ENV: &str = "MONARCH_CHILD_TEST";
pub(crate) const REPORT_ENV: &str = "MONARCH_CHILD_REPORT";
/// With `--coverage-profiles`: set when the child is to watch for `fork`
/// (TOR-MON-303).
pub(crate) const FORK_ENV: &str = "MONARCH_CHILD_WATCH_FORKS";
/// The one argument Monarch starts a test's process with. With the
/// variables, it makes the process a child; the variables alone, as a
/// caller's environment can hold them, do not (TOR-MON-040).
pub(crate) const CHILD_ARG: &str = "--monarch-child-process";
/// The exit status of a child that could not write its report: the test
/// environment failed, which the parent never takes for an abnormal end
/// that an `expect_crash` test could pass on (TOR-MON-048).
pub(crate) const REPORT_FAILED: i32 = 125;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Outcome {
    Completed,
    VerifyFailed,
    Panicked { message: String },
}

/// Written by the child only after the test body has finished. Its absence
/// means the test did not deliver a complete result (TOR-MON-044 row 2).
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ChildReport {
    pub complete: bool,
    pub outcome: Outcome,
    pub checks: Vec<CheckEntry>,
    pub captures: Vec<Capture>,
    /// With `--coverage-profiles`: true only when the child established
    /// that no process was created from it by `fork` while the test ran
    /// (TOR-MON-303).
    #[serde(default)]
    pub fork_free: bool,
}

pub(crate) fn run_child(id: &str, report_path: &Path) -> ! {
    let Some(test) = registered().into_iter().find(|t| t.id == id) else {
        eprintln!("monarch: internal error: no registered test {id}");
        std::process::exit(3);
    };

    // Set up before the test starts, so nothing the test does to its working
    // directory, file descriptors or disk can stop a fork from being seen.
    let watching = std::env::var_os(FORK_ENV).is_some() && forks::watch();

    // The test, and any process it starts, runs without the variables that
    // made this process a child: one that starts this executable again runs
    // Monarch, not a second child writing this report (TOR-MON-040). The
    // report's path stays; it names only this test's own report, and without
    // the test's identity no process becomes a child.
    for name in [CHILD_ENV, FORK_ENV] {
        // SAFETY: no other thread runs yet; the test, which may start
        // threads, has not begun, and nothing before it reads the
        // environment concurrently.
        unsafe { std::env::remove_var(name) };
    }

    // Replaces the default hook, whose message includes the OS thread id and
    // would make the recorded stderr differ between identical runs (TOR-MON-110).
    // The test's own panic is the one recorded: a panic of another thread,
    // even one while the test's unwinds, does not replace its location.
    let test_thread = std::thread::current().id();
    panic::set_hook(Box::new(move |info| {
        if info.payload().is::<VerifyFailure>() {
            return;
        }
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        let thread = std::thread::current();
        let text = record::panic_message(info.payload())
            .unwrap_or_else(|| "non-string panic payload".to_owned());
        eprintln!(
            "thread '{}' panicked at {}:\n{text}",
            thread.name().unwrap_or("<unnamed>"),
            location.as_deref().unwrap_or("<unknown location>")
        );
        let backtrace = std::backtrace::Backtrace::capture();
        if backtrace.status() == std::backtrace::BacktraceStatus::Captured {
            eprintln!("{backtrace}");
        }
        if thread.id() == test_thread {
            record::set_panic_location(location);
        }
    }));

    let result = panic::catch_unwind(AssertUnwindSafe(test.run));
    let recorded = record::take();
    let outcome = match result {
        Ok(()) => Outcome::Completed,
        Err(payload) if payload.is::<VerifyFailure>() => Outcome::VerifyFailed,
        Err(payload) => {
            let text = record::panic_message(&*payload)
                .unwrap_or_else(|| "non-string panic payload".to_owned());
            let message = match recorded.panic_location {
                Some(at) => format!("panicked at {at}: {text}"),
                None => format!("panicked: {text}"),
            };
            Outcome::Panicked { message }
        }
    };
    let report = ChildReport {
        complete: true,
        outcome,
        checks: recorded.checks,
        captures: recorded.captures,
        // Read as late as the report allows.
        fork_free: watching && !forks::seen(),
    };

    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let tmp = report_path.with_extension("partial");
    let written = serde_json::to_vec(&report)
        .map_err(std::io::Error::other)
        .and_then(|bytes| std::fs::write(&tmp, bytes))
        .and_then(|()| std::fs::rename(&tmp, report_path));
    std::process::exit(if written.is_ok() { 0 } else { REPORT_FAILED });
}

/// Notes that this process attempted to create a process by `fork`
/// (TOR-MON-303). Such a process keeps the profile file name the profiling
/// runtime fixed when this process started, so it can write into this
/// test's profile.
///
/// The note is made by a `pthread_atfork` prepare handler, which runs in
/// this process before the new one exists, so no handler that runs in the
/// new process, earlier registered or not, can keep it from being made. A
/// fork that then fails is noted too.
#[cfg(unix)]
mod forks {
    use std::sync::atomic::{AtomicBool, Ordering};

    static ATTEMPTED: AtomicBool = AtomicBool::new(false);

    /// Runs in this process just before `fork`; an atomic store is
    /// async-signal-safe.
    extern "C" fn before_fork() {
        ATTEMPTED.store(true, Ordering::SeqCst);
    }

    /// Starts watching; false when the watch could not be set up, in which
    /// case no fork can be ruled out.
    pub(super) fn watch() -> bool {
        // SAFETY: the handler is a plain `extern "C"` function with no
        // arguments, as `pthread_atfork` requires.
        unsafe { libc::pthread_atfork(Some(before_fork), None, None) == 0 }
    }

    /// Whether this process attempted a `fork` since `watch`.
    pub(super) fn seen() -> bool {
        ATTEMPTED.load(Ordering::SeqCst)
    }
}

/// Without `fork`, no process can be created by it.
#[cfg(not(unix))]
mod forks {
    pub(super) fn watch() -> bool {
        true
    }

    pub(super) fn seen() -> bool {
        false
    }
}
