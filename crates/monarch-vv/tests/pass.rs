//! Verification case for TOR-MON-018 (accepted bounds) and plain-test registration.

mod common;

use common::find;
use monarch_test::prelude::*;

#[monarch_test(req = ["LLR-T-1"], test_type = Normal, method = LowLevel, timeout_ms = 1)]
fn lower_bound() {}

#[monarch_test(req = ["LLR-T-2"], test_type = Normal, method = LowLevel, timeout_ms = 3600000)]
fn upper_bound() {}

#[monarch_test(req = ["LLR-T-3", "LLR-T-4"], test_type = Normal, method = Hsi)]
fn no_timeout() {}

#[allow(clippy::unused_unit)]
#[monarch_test(req = ["LLR-T-5"], test_type = Normal, method = LowLevel)]
fn unit_return() -> () {}

#[test]
fn explicit_unit_return() {
    assert!(
        common::ids().contains(&"pass::unit_return"),
        "`-> ()` is accepted"
    );
}

#[test]
fn timeout_bounds() {
    assert_eq!(find("pass::lower_bound").timeout_ms, Some(1));
    assert_eq!(find("pass::upper_bound").timeout_ms, Some(3_600_000));
    assert_eq!(find("pass::no_timeout").timeout_ms, None);
}

#[test]
fn plain_test_registration() {
    let t = find("pass::no_timeout");
    assert_eq!(t.requirements, ["LLR-T-3", "LLR-T-4"]);
    assert_eq!(t.method, TestMethod::Hsi);
    assert!(t.coupling.is_empty());
    assert!(t.file.ends_with("tests/pass.rs"), "file was {}", t.file);
    assert_eq!(t.line, 15, "line of the function name");
    (t.run)();
}
