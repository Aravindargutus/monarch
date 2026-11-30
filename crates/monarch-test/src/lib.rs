#![no_std]

#[cfg(all(feature = "host", feature = "target"))]
compile_error!("enable one of the `host` and `target` features of monarch-test, not both");
#[cfg(not(any(feature = "host", feature = "target")))]
compile_error!("enable the `host` or the `target` feature of monarch-test");

pub use monarch_core::{Fixture, TestMethod, TestType};
pub use monarch_macros::{
    assert_near, assert_panics, assert_rel, assert_ulps, capture, cases, check, check_contains,
    check_matches, check_str_contains, fail, monarch_test, section, types, verify,
};
#[cfg(feature = "host")]
pub use monarch_runner::*;
/// The target agent: what a board support package calls (TOR §26).
#[cfg(feature = "target")]
pub use monarch_target as target;

pub mod prelude {
    pub use monarch_core::{Fixture, TestMethod, TestType};
    pub use monarch_macros::{
        assert_near, assert_panics, assert_rel, assert_ulps, capture, cases, check, check_contains,
        check_matches, check_str_contains, fail, monarch_test, section, types, verify,
    };
    #[cfg(feature = "host")]
    pub use monarch_runner::Status;
}

/// Paths used by macro-generated code. Not a public API.
#[doc(hidden)]
pub mod __private {
    pub use monarch_core::linkme;
    pub use monarch_core::{
        CheckKind, FixtureGuard, Members, MembersDeref, MembersDirect, Raw, TESTS, TestDef,
        TestMethod, TestType,
    };
    #[cfg(feature = "host")]
    pub use monarch_runner::record::{
        AssertUnwindSafe, catch_unwind, record_capture, record_check, record_fail, record_near,
        record_panics, record_rel, record_ulps, verify_failed,
    };
    #[cfg(feature = "target")]
    pub use monarch_target::record::{
        AssertUnwindSafe, catch_unwind, record_capture, record_check, record_fail, record_near,
        record_panics, record_rel, record_ulps, verify_failed,
    };
}
