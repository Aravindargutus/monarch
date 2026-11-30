//! Tests registered by `#[monarch_test]`, collected at link time.

#[doc(hidden)]
pub use monarch_core::linkme;
pub use monarch_core::{TESTS, TestDef};

/// All registered tests in execution order (TOR-MON-041).
pub fn registered() -> Vec<&'static TestDef> {
    let mut tests: Vec<&'static TestDef> = TESTS.iter().collect();
    tests.sort_by(|a, b| a.id.as_bytes().cmp(b.id.as_bytes()));
    tests
}
