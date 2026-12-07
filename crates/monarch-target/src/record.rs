//! Check and capture recording on the target (TOR-MON-263, 280). Each entry
//! is written as it is made, so entries made before a crash or hang arrive.

use core::fmt::{self, Debug};

use monarch_core::{CheckKind, UlpFloat};

use crate::{Out, line};

fn check_line(
    kind: CheckKind,
    file: &str,
    line_no: u32,
    expression: &str,
    passed: bool,
    rest: impl FnOnce(&mut Out),
) {
    line(|o| {
        o.raw("{\"check\":{\"kind\":");
        o.str(kind.name());
        o.raw(",\"file\":");
        o.str(file);
        o.raw(",\"line\":");
        o.display(&line_no);
        o.raw(",\"expression\":");
        o.str(expression);
        o.raw(",\"passed\":");
        o.raw(if passed { "true" } else { "false" });
        rest(o);
        o.raw("}}");
    });
}

fn near_fields(
    o: &mut Out,
    a: &dyn Debug,
    b: &dyn Debug,
    tolerance: &dyn Debug,
    difference: &dyn Debug,
) {
    o.raw(",\"near\":{\"a\":");
    o.debug(a);
    o.raw(",\"b\":");
    o.debug(b);
    o.raw(",\"tolerance\":");
    o.debug(tolerance);
    o.raw(",\"difference\":");
    o.debug(difference);
    o.raw("}");
}

/// `check!` and `verify!`.
pub fn record_check(
    kind: CheckKind,
    file: &str,
    line: u32,
    expression: &str,
    comparison: Option<(&str, &dyn Debug, &dyn Debug)>,
    passed: bool,
) -> bool {
    check_line(kind, file, line, expression, passed, |o| {
        if let Some((operator, lhs, rhs)) = comparison {
            o.raw(",\"comparison\":{\"operator\":");
            o.str(operator);
            o.raw(",\"lhs\":");
            o.debug(lhs);
            o.raw(",\"rhs\":");
            o.debug(rhs);
            o.raw("}");
        }
    });
    passed
}

/// Ends the test after a failed `verify!`. There is no unwinding on the
/// target, so `Fixture::tear_down` does not run (OC-11). Under `run-at` the
/// test's window is closed first, as when it returns (TOR-MON-307).
pub fn verify_failed() -> ! {
    crate::close_window();
    crate::end_line("verify_failed");
    crate::end()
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
    check_line(CheckKind::Near, file, line, expression, passed, |o| {
        near_fields(o, &a, &b, &tolerance, &difference)
    });
    passed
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
    check_line(CheckKind::Rel, file, line, expression, passed, |o| {
        near_fields(o, &a, &b, &tolerance, &difference)
    });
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
    check_line(CheckKind::Ulps, file, line, expression, passed, |o| {
        o.raw(",\"near\":{\"a\":");
        o.debug(&a);
        o.raw(",\"b\":");
        o.debug(&b);
        o.raw(",\"tolerance\":");
        o.debug(&max_ulps);
        o.raw(",\"difference\":");
        match distance {
            Some(d) => o.fmt_str(format_args!("{d}")),
            None => o.str("undefined"),
        }
        o.raw("}");
    });
    passed
}

/// `fail!` (TOR-MON-062).
pub fn record_fail(file: &str, line: u32, expression: &str, message: fmt::Arguments<'_>) {
    check_line(CheckKind::Fail, file, line, expression, false, |o| {
        o.raw(",\"message\":");
        o.fmt_str(message);
    });
}

/// `capture!` (TOR-MON-060).
pub fn record_capture(expression: &str, value: &dyn Debug) {
    line(|o| {
        o.raw("{\"capture\":{\"expression\":");
        o.str(expression);
        o.raw(",\"value\":");
        o.debug(value);
        o.raw("}}");
    });
}

/// Implemented by nothing: `assert_panics!` needs unwinding (TOR-MON-266).
#[diagnostic::on_unimplemented(
    message = "monarch: `assert_panics!` is not available on a target, which has no unwinding (TOR-MON-266)",
    label = "used in a test compiled with the `target` feature"
)]
pub trait Unwinding {}

#[doc(hidden)]
pub struct AssertUnwindSafe<F>(pub F);

#[doc(hidden)]
pub fn catch_unwind<F: Unwinding>(_f: F) -> Result<(), core::convert::Infallible> {
    unreachable!("`Unwinding` has no implementation")
}

#[doc(hidden)]
pub fn record_panics(
    _file: &str,
    _line: u32,
    _expression: &str,
    _result: Result<(), core::convert::Infallible>,
) -> bool {
    unreachable!("`Unwinding` has no implementation")
}
