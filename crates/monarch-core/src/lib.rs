//! What the host runtime and the target agent share (TOR §26). No standard
//! library and no allocator, so it builds for bare-metal targets
//! (TOR-MON-260).

#![no_std]

use core::fmt;
use core::ops::{Deref, DerefMut};

use serde::{Deserialize, Serialize};

#[doc(hidden)]
pub use linkme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestType {
    Normal,
    Robustness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestMethod {
    Hsi,
    Swi,
    LowLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    Check,
    Verify,
    Near,
    Rel,
    Ulps,
    Panics,
    Fail,
}

impl CheckKind {
    /// The name used in results files.
    pub fn name(self) -> &'static str {
        match self {
            CheckKind::Check => "check",
            CheckKind::Verify => "verify",
            CheckKind::Near => "near",
            CheckKind::Rel => "rel",
            CheckKind::Ulps => "ulps",
            CheckKind::Panics => "panics",
            CheckKind::Fail => "fail",
        }
    }
}

impl TestType {
    pub fn name(self) -> &'static str {
        match self {
            TestType::Normal => "normal",
            TestType::Robustness => "robustness",
        }
    }
}

impl TestMethod {
    pub fn name(self) -> &'static str {
        match self {
            TestMethod::Hsi => "hsi",
            TestMethod::Swi => "swi",
            TestMethod::LowLevel => "low_level",
        }
    }
}

/// One registered test. Constructed only by `#[monarch_test]` expansion.
#[derive(Debug)]
pub struct TestDef {
    pub id: &'static str,
    pub file: &'static str,
    pub line: u32,
    pub requirements: &'static [&'static str],
    pub test_type: TestType,
    pub method: TestMethod,
    pub coupling: &'static [&'static str],
    pub test_cases: &'static [&'static str],
    pub tags: &'static [&'static str],
    /// The passing outcome is an abnormal end of the test (TOR §22).
    pub expect_crash: bool,
    pub expect_stderr: Option<&'static str>,
    /// `None` means the runner's default timeout applies (TOR-MON-043).
    pub timeout_ms: Option<u64>,
    pub run: fn(),
}

#[linkme::distributed_slice]
pub static TESTS: [TestDef];

/// Shared set-up and tear-down for tests that declare `fixture = Type`.
pub trait Fixture: Sized {
    /// Runs before the test body (TOR-MON-181).
    fn set_up() -> Self;

    /// Runs after the test body returns, fails a `verify!`, or panics
    /// (TOR-MON-182). Not run when the test times out or crashes (OC-10),
    /// nor on a target after a panic or a failed `verify!` (OC-11).
    fn tear_down(&mut self) {}
}

/// Owns a fixture for one test; dropping it, including while unwinding,
/// runs `tear_down`. Constructed only by `#[monarch_test]` expansion.
#[doc(hidden)]
pub struct FixtureGuard<F: Fixture>(F);

impl<F: Fixture> FixtureGuard<F> {
    pub fn set_up() -> Self {
        FixtureGuard(F::set_up())
    }
}

impl<F: Fixture> Deref for FixtureGuard<F> {
    type Target = F;
    fn deref(&self) -> &F {
        &self.0
    }
}

impl<F: Fixture> DerefMut for FixtureGuard<F> {
    fn deref_mut(&mut self) -> &mut F {
        &mut self.0
    }
}

impl<F: Fixture> Drop for FixtureGuard<F> {
    fn drop(&mut self) {
        self.0.tear_down();
    }
}

/// Text recorded as written, where `Debug` would quote it: the pattern of
/// `check_matches!`.
#[doc(hidden)]
pub struct Raw<'a>(pub &'a str);

impl fmt::Debug for Raw<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// `check_contains!` (TOR-MON-230): the elements of a collection, through the
/// `IntoIterator` implementation of a reference to it or, failing that, of a
/// reference to what it dereferences to (`&[T]`, `Box<Vec<T>>`).
///
/// The method is called on this wrapper, not on the collection, so no method
/// of the collection's own can answer instead. Which trait applies is chosen
/// by auto-referencing: [`MembersDirect`] needs no extra reference and wins.
#[doc(hidden)]
pub struct Members<'a, C: ?Sized>(pub &'a C);

#[doc(hidden)]
pub trait MembersDirect<'a> {
    type Iter: Iterator;
    fn __monarch_members(&self) -> Self::Iter;
}

impl<'a, C: ?Sized> MembersDirect<'a> for Members<'a, C>
where
    &'a C: IntoIterator,
{
    type Iter = <&'a C as IntoIterator>::IntoIter;
    fn __monarch_members(&self) -> Self::Iter {
        self.0.into_iter()
    }
}

#[doc(hidden)]
pub trait MembersDeref<'a> {
    type Iter: Iterator;
    fn __monarch_members(&self) -> Self::Iter;
}

impl<'a, C: ?Sized + core::ops::Deref> MembersDeref<'a> for &Members<'a, C>
where
    &'a C::Target: IntoIterator,
{
    type Iter = <&'a C::Target as IntoIterator>::IntoIter;
    fn __monarch_members(&self) -> Self::Iter {
        (&**self.0).into_iter()
    }
}

/// `assert_near!` (TOR-MON-056, 057): whether it passes, and the difference.
pub fn near(a: f64, b: f64, tolerance: f64) -> (bool, f64) {
    let difference = (a - b).abs();
    let passed = !a.is_nan()
        && !b.is_nan()
        && !tolerance.is_nan()
        && tolerance >= 0.0
        && difference <= tolerance;
    (passed, difference)
}

/// `assert_rel!` (TOR-MON-210, 211): whether it passes, and the difference.
///
/// The relative difference is computed without overflow: for finite values
/// whose difference exceeds the largest `f64`, both are halved first. With an
/// infinite operand it is NaN unless the operands are equal, so it fails.
pub fn rel(a: f64, b: f64, tolerance: f64) -> (bool, f64) {
    let difference = (a - b).abs();
    let scale = a.abs().max(b.abs());
    let relative = if difference.is_finite() {
        difference / scale
    } else {
        (a * 0.5 - b * 0.5).abs() / (scale * 0.5)
    };
    let passed = !a.is_nan()
        && !b.is_nan()
        && !tolerance.is_nan()
        && tolerance >= 0.0
        && (a == b || relative <= tolerance);
    (passed, difference)
}

/// `assert_ulps!` (TOR-MON-212, 213): the distance in ULPs, `None` with a NaN.
pub fn ulps<T: UlpFloat>(a: T, b: T) -> Option<u128> {
    a.ordinal()
        .zip(b.ordinal())
        .map(|(x, y)| (x - y).unsigned_abs())
}

/// Floating-point types `assert_ulps!` accepts.
pub trait UlpFloat: Copy + fmt::Debug + sealed::Sealed {
    /// A position on a scale where adjacent representable values differ by one
    /// and positive and negative zero coincide; `None` for NaN.
    fn ordinal(self) -> Option<i128>;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for f32 {}
    impl Sealed for f64 {}
}

impl UlpFloat for f64 {
    fn ordinal(self) -> Option<i128> {
        if self.is_nan() {
            return None;
        }
        let bits = self.to_bits() as i64;
        Some(if bits < 0 {
            i64::MIN.wrapping_sub(bits)
        } else {
            bits
        } as i128)
    }
}

impl UlpFloat for f32 {
    fn ordinal(self) -> Option<i128> {
        if self.is_nan() {
            return None;
        }
        let bits = self.to_bits() as i32;
        Some(if bits < 0 {
            i32::MIN.wrapping_sub(bits)
        } else {
            bits
        } as i128)
    }
}

#[cfg(test)]
mod tests {
    use super::{UlpFloat, rel};

    #[test]
    fn rel_does_not_overflow() {
        assert!(!rel(f64::MAX, -f64::MAX, 1.5).0, "relative difference 2");
        assert!(rel(f64::MAX, -f64::MAX, 2.0).0);
        assert!(rel(f64::MAX, f64::MAX.next_down(), 1.0e-15).0);
        assert!(
            !rel(f64::MAX, f64::MAX / 4.0, 0.7).0,
            "relative difference 0.75"
        );
        assert!(rel(1.0e-300, 1.1e-300, 0.1).0);
        assert!(!rel(f64::INFINITY, f64::MAX, 1.0e300).0);
        assert!(!rel(f64::INFINITY, f64::NEG_INFINITY, f64::MAX).0);
        assert!(rel(f64::NEG_INFINITY, f64::NEG_INFINITY, 0.0).0);
    }

    #[test]
    fn ordinals() {
        assert_eq!(0.0f64.ordinal(), (-0.0f64).ordinal());
        assert_eq!(
            1.0f64.next_up().ordinal().unwrap() - 1.0f64.ordinal().unwrap(),
            1
        );
        assert_eq!(
            f64::INFINITY.ordinal().unwrap() - f64::MAX.ordinal().unwrap(),
            1
        );
        assert_eq!(
            (f64::MIN_POSITIVE / 2.0).ordinal().unwrap()
                - (-f64::MIN_POSITIVE / 2.0).ordinal().unwrap(),
            2 * (f64::MIN_POSITIVE / 2.0).to_bits() as i128,
            "subnormals on both sides of zero"
        );
        assert_eq!(
            1.0f32.next_up().ordinal().unwrap() - 1.0f32.ordinal().unwrap(),
            1
        );
        assert!(f64::NAN.ordinal().is_none() && f32::NAN.ordinal().is_none());
        assert!(
            (-1.0f64).ordinal().unwrap() < (-0.5f64).ordinal().unwrap(),
            "order preserved below zero"
        );
    }
}
