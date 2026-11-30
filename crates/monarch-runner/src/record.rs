//! Check and capture recording inside a test's process (TOR §6).
//!
//! Each test runs in its own process, so one process-wide recorder holds
//! exactly one test's entries, including those made from other threads.

use std::any::Any;
use std::fmt::{self, Debug};
use std::sync::Mutex;

pub use monarch_core::{Raw, UlpFloat};
pub use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::types::{Capture, CheckEntry, CheckKind, Comparison, Near};

#[derive(Default)]
pub(crate) struct Recorder {
    pub checks: Vec<CheckEntry>,
    pub captures: Vec<Capture>,
    pub panic_location: Option<String>,
}

static RECORDER: Mutex<Recorder> = Mutex::new(Recorder {
    checks: Vec::new(),
    captures: Vec::new(),
    panic_location: None,
});

fn with<R>(f: impl FnOnce(&mut Recorder) -> R) -> R {
    let mut guard = RECORDER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

pub(crate) fn take() -> Recorder {
    with(std::mem::take)
}

pub(crate) fn set_panic_location(location: Option<String>) {
    with(|r| r.panic_location = location);
}

/// Panic payload of a failed `verify!`; distinguishes it from a test panic.
pub struct VerifyFailure;

pub fn verify_failed() -> ! {
    std::panic::panic_any(VerifyFailure)
}

fn entry(kind: CheckKind, file: &str, line: u32, expression: &str, passed: bool) -> CheckEntry {
    CheckEntry {
        kind,
        file: file.to_owned(),
        line,
        expression: expression.to_owned(),
        passed,
        comparison: None,
        near: None,
        panic_message: None,
        message: None,
    }
}

/// `check!` and `verify!`. `comparison` is (operator, lhs, rhs) for binary comparisons.
pub fn record_check(
    kind: CheckKind,
    file: &str,
    line: u32,
    expression: &str,
    comparison: Option<(&str, &dyn Debug, &dyn Debug)>,
    passed: bool,
) -> bool {
    let mut e = entry(kind, file, line, expression, passed);
    e.comparison = comparison.map(|(operator, lhs, rhs)| Comparison {
        operator: operator.to_owned(),
        lhs: format!("{lhs:?}"),
        rhs: format!("{rhs:?}"),
    });
    with(|r| r.checks.push(e));
    passed
}

/// `assert_near!` (TOR-MON-056, 057).
pub fn record_near<T: Into<f64> + Copy + Debug>(
    file: &str,
    line: u32,
    expression: &str,
    a: T,
    b: T,
    tolerance: T,
) -> bool {
    let (passed, difference) = monarch_core::near(a.into(), b.into(), tolerance.into());
    let mut e = entry(CheckKind::Near, file, line, expression, passed);
    e.near = Some(Near {
        a: format!("{a:?}"),
        b: format!("{b:?}"),
        tolerance: format!("{tolerance:?}"),
        difference: format!("{difference:?}"),
    });
    with(|r| r.checks.push(e));
    passed
}

pub(crate) fn panic_message(payload: &(dyn Any + Send)) -> Option<String> {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
}

/// `assert_panics!` (TOR-MON-058, 059).
pub fn record_panics(
    file: &str,
    line: u32,
    expression: &str,
    result: std::thread::Result<()>,
) -> bool {
    let (passed, message) = match result {
        Ok(()) => (false, None),
        // A failed `verify!` ends the test wherever it is; its own entry is
        // recorded, and it is not a panic of the expression.
        Err(payload) if payload.is::<VerifyFailure>() => std::panic::resume_unwind(payload),
        Err(payload) => (true, panic_message(&*payload)),
    };
    let mut e = entry(CheckKind::Panics, file, line, expression, passed);
    e.panic_message = message;
    with(|r| r.checks.push(e));
    passed
}

/// `fail!` (TOR-MON-062).
pub fn record_fail(file: &str, line: u32, expression: &str, message: fmt::Arguments<'_>) {
    let mut e = entry(CheckKind::Fail, file, line, expression, false);
    e.message = Some(message.to_string());
    with(|r| r.checks.push(e));
}

/// `capture!` (TOR-MON-060).
pub fn record_capture(expression: &str, value: &dyn Debug) {
    let value = format!("{value:?}");
    with(|r| {
        r.captures.push(Capture {
            expression: expression.to_owned(),
            value,
        })
    });
}

/// `assert_rel!` (TOR-MON-210, 211).
pub fn record_rel<T: Into<f64> + Copy + Debug>(
    file: &str,
    line: u32,
    expression: &str,
    a: T,
    b: T,
    tolerance: T,
) -> bool {
    let (passed, difference) = monarch_core::rel(a.into(), b.into(), tolerance.into());
    let mut e = entry(CheckKind::Rel, file, line, expression, passed);
    e.near = Some(Near {
        a: format!("{a:?}"),
        b: format!("{b:?}"),
        tolerance: format!("{tolerance:?}"),
        difference: format!("{difference:?}"),
    });
    with(|r| r.checks.push(e));
    passed
}

/// `assert_ulps!` (TOR-MON-212, 213).
pub fn record_ulps<T: UlpFloat>(
    file: &str,
    line: u32,
    expression: &str,
    a: T,
    b: T,
    max_ulps: u64,
) -> bool {
    let distance = monarch_core::ulps(a, b);
    let passed = distance.is_some_and(|d| d <= u128::from(max_ulps));
    let mut e = entry(CheckKind::Ulps, file, line, expression, passed);
    e.near = Some(Near {
        a: format!("{a:?}"),
        b: format!("{b:?}"),
        tolerance: format!("{max_ulps:?}"),
        difference: distance.map_or_else(|| "undefined".to_owned(), |d| d.to_string()),
    });
    with(|r| r.checks.push(e));
    passed
}
