//! Verification cases for TOR-MON-020, 021, and 025.

mod common;

use std::cell::RefCell;

use common::{find, ids_with_prefix};
use monarch_test::prelude::*;

thread_local! {
    static SEEN: RefCell<Vec<(f64, f64)>> = const { RefCell::new(Vec::new()) };
}

#[monarch_test(req = ["LLR-NAV-001"], test_type = Normal, method = LowLevel, coupling = ["DC-1"], test_cases = ["TC-A"])]
#[cases(
    zero = (0.0, 0.0),
    full_turn = (360.0, 0.0),
    nan = (f64::NAN, -1.0) with (test_type = Robustness, req = ["LLR-NAV-002"]),
    swapped = (1.0, 2.0) with (method = Swi, coupling = ["DC-2", "DC-3"], test_cases = ["TC-B", "TC-C"]),
)]
fn wraps(input: f64, expected: f64) {
    SEEN.with(|s| s.borrow_mut().push((input, expected)));
}

#[monarch_test(req = ["LLR-NAV-003"], test_type = Normal, method = LowLevel)]
#[cases(only = ())]
fn no_parameters() {}

#[test]
fn one_test_per_case() {
    assert_eq!(
        ids_with_prefix("cases::wraps::"),
        [
            "cases::wraps::full_turn",
            "cases::wraps::nan",
            "cases::wraps::swapped",
            "cases::wraps::zero",
        ]
    );
    assert_eq!(
        ids_with_prefix("cases::no_parameters"),
        ["cases::no_parameters::only"]
    );
    assert!(
        !common::ids().contains(&"cases::wraps"),
        "the parameterised function itself is not a test"
    );

    SEEN.with(|s| s.borrow_mut().clear());
    (find("cases::wraps::full_turn").run)();
    (find("cases::wraps::swapped").run)();
    SEEN.with(|s| assert_eq!(*s.borrow(), [(360.0, 0.0), (1.0, 2.0)]));
}

#[test]
fn identity() {
    for case in ["zero", "full_turn", "nan", "swapped"] {
        let id = format!("cases::wraps::{case}");
        assert_eq!(find(&id).id, id);
    }
}

#[test]
fn override_each_field() {
    let base = find("cases::wraps::zero");
    assert_eq!(base.requirements, ["LLR-NAV-001"]);
    assert_eq!(base.test_type, TestType::Normal);
    assert_eq!(base.method, TestMethod::LowLevel);
    assert_eq!(base.coupling, ["DC-1"]);
    assert_eq!(base.test_cases, ["TC-A"]);

    let nan = find("cases::wraps::nan");
    assert_eq!(nan.requirements, ["LLR-NAV-002"]);
    assert_eq!(nan.test_type, TestType::Robustness);
    assert_eq!(nan.method, TestMethod::LowLevel, "not overridden");
    assert_eq!(nan.coupling, ["DC-1"], "not overridden");
    assert_eq!(nan.test_cases, ["TC-A"], "not overridden");

    let swapped = find("cases::wraps::swapped");
    assert_eq!(swapped.requirements, ["LLR-NAV-001"], "not overridden");
    assert_eq!(swapped.test_type, TestType::Normal, "not overridden");
    assert_eq!(swapped.method, TestMethod::Swi);
    assert_eq!(swapped.coupling, ["DC-2", "DC-3"]);
    assert_eq!(swapped.test_cases, ["TC-B", "TC-C"]);
}
