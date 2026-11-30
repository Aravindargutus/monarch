//! TOR-MON-050 through 061: check macros.

mod support;

use std::sync::OnceLock;

use serde_json::{Value, json};
use support::{FIXTURE, Run, marker_line, run};

fn checks_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run(FIXTURE, &["--filter", "fixture::checks::"]))
}

fn test(name: &str) -> Value {
    checks_run().test(&format!("fixture::checks::{name}"))
}

fn checks(name: &str) -> Vec<Value> {
    test(name)["checks"].as_array().unwrap().clone()
}

#[test]
fn check_fields() {
    let c = &checks("check_fields")[0];
    assert_eq!(c["kind"], "check");
    assert!(c["file"].as_str().unwrap().ends_with("src/bin/fixture.rs"));
    assert_eq!(c["line"].as_u64().unwrap(), marker_line("check_fields"));
    assert_eq!(c["expression"], "x > 0");
    assert_eq!(c["passed"], true);
}

#[test]
fn operands_each_operator() {
    let got: Vec<(Value, Value, Value, Value)> = checks("operators")
        .iter()
        .map(|c| {
            let cmp = &c["comparison"];
            (
                cmp["operator"].clone(),
                cmp["lhs"].clone(),
                cmp["rhs"].clone(),
                c["passed"].clone(),
            )
        })
        .collect();
    let expected = [
        ("==", "1", "1", true),
        ("!=", "1", "2", true),
        ("<", "1", "2", true),
        ("<=", "2", "2", true),
        (">", "3", "2", true),
        (">=", "3", "3", true),
        ("==", "4", "5", false),
    ];
    for (i, (op, l, r, ok)) in expected.iter().enumerate() {
        assert_eq!(
            got[i],
            (json!(op), json!(l), json!(r), json!(ok)),
            "check {i}"
        );
    }
    let not = &checks("operators")[7];
    assert_eq!(not["expression"], "!false");
    assert!(not.get("comparison").is_none(), "not a binary comparison");
}

#[test]
fn single_evaluation() {
    let c = checks("single_evaluation");
    assert_eq!(
        c[0]["comparison"]["lhs"], "1",
        "recorded value is the tested value"
    );
    assert_eq!(
        c[1]["passed"], true,
        "the operand with a side effect ran exactly once"
    );
}

#[test]
fn check_continues() {
    let c = checks("check_continues");
    assert_eq!(c.len(), 2);
    assert_eq!(c[0]["passed"], false);
    assert_eq!(c[1]["passed"], true);
    assert_eq!(test("check_continues")["status"], "fail");
}

#[test]
fn verify_fields() {
    let c = checks("verify_fields");
    assert_eq!(c[0]["kind"], "verify");
    assert_eq!(c[0]["line"].as_u64().unwrap(), marker_line("verify_fields"));
    assert_eq!(c[0]["expression"], "2 == 2");
    assert_eq!(
        c[0]["comparison"],
        json!({"operator": "==", "lhs": "2", "rhs": "2"})
    );
    assert_eq!(c[1]["expression"], "true");
    assert_eq!(test("verify_fields")["status"], "pass");
}

#[test]
fn verify_stops() {
    let t = test("verify_stops");
    let c = t["checks"].as_array().unwrap();
    assert_eq!(c.len(), 1, "nothing after the failed verify! ran");
    assert_eq!(c[0]["passed"], false);
    assert_eq!(
        t["status"], "fail",
        "a failed verify! is a failed check, not a panic"
    );
    assert!(t.get("message").is_none());
}

fn near(i: usize) -> Value {
    checks("near")[i].clone()
}

#[test]
fn near_inside() {
    assert_eq!(near(0)["passed"], true);
}

#[test]
fn near_on_boundary() {
    assert_eq!(near(1)["passed"], true, "|1.0 - 1.5| == 0.5 passes");
}

#[test]
fn near_outside() {
    assert_eq!(near(2)["passed"], false);
}

#[test]
fn near_nan_value() {
    assert_eq!(near(3)["passed"], false);
}

#[test]
fn near_nan_tolerance() {
    assert_eq!(near(4)["passed"], false);
}

#[test]
fn near_negative_tolerance() {
    assert_eq!(near(5)["passed"], false);
}

#[test]
fn near_infinity() {
    assert_eq!(
        near(6)["passed"],
        false,
        "inf - inf is NaN, so the difference is not within any tolerance"
    );
    assert_eq!(near(6)["near"]["difference"], "NaN");
    assert_eq!(near(7)["passed"], true, "|inf - 1| = inf <= inf");
}

#[test]
fn near_fields() {
    let c = near(0);
    assert_eq!(c["kind"], "near");
    assert_eq!(c["line"].as_u64().unwrap(), marker_line("near"));
    assert_eq!(c["expression"], "1.0, 1.05, 0.1");
    assert_eq!(
        c["near"],
        json!({"a": "1.0", "b": "1.05", "tolerance": "0.1", "difference": "0.050000000000000044"})
    );
}

/// TOR-MON-058: a failed `verify!` inside `assert_panics!` ends the
/// test as anywhere else, and records no `panics` check.
#[test]
fn panics_around_a_failed_verify() {
    let t = test("panics_around_a_failed_verify");
    assert_eq!(t["status"], "fail", "{t}");
    let c = t["checks"].as_array().unwrap();
    assert_eq!(c.len(), 1, "the verify!, and nothing after it: {t}");
    assert_eq!(c[0]["kind"], "verify");
    assert_eq!(c[0]["passed"], false);
}

/// the panic location recorded is the test's own,
/// also when another thread panics while it unwinds.
#[test]
fn panic_location_of_the_test_thread() {
    let t = test("panic_location_of_the_test_thread");
    assert_eq!(t["status"], "panic", "{t}");
    let message = t["message"].as_str().unwrap();
    let own = format!("fixture.rs:{}:", support::marker_line("test_thread_panic"));
    assert!(
        message.contains(&own) && message.contains("the test's own"),
        "{message}"
    );
}

#[test]
fn panics_when_panicking() {
    let c = checks("panics");
    assert!(
        c[..3]
            .iter()
            .all(|e| e["kind"] == "panics" && e["passed"] == true)
    );
}

#[test]
fn panics_when_not_panicking() {
    let c = &checks("panics")[3];
    assert_eq!(c["passed"], false);
    assert!(c.get("panic_message").is_none());
}

#[test]
fn panics_message_str() {
    assert_eq!(checks("panics")[0]["panic_message"], "static message");
}

#[test]
fn panics_message_string() {
    assert_eq!(checks("panics")[1]["panic_message"], "formatted 7");
}

#[test]
fn panics_message_other_payload() {
    let c = &checks("panics")[2];
    assert_eq!(c["passed"], true);
    assert!(
        c.get("panic_message").is_none(),
        "a u8 payload has no message"
    );
}

#[test]
fn capture_recorded() {
    let t = test("captures");
    assert_eq!(
        t["captures"],
        json!([{"expression": "v.len()", "value": "2"}, {"expression": "&v", "value": "[1, 2]"}])
    );
}

#[test]
fn entry_order() {
    let t = test("entry_order");
    let kinds: Vec<&str> = t["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["check", "near", "check", "panics", "verify"]);
    let passed: Vec<bool> = t["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["passed"].as_bool().unwrap())
        .collect();
    assert_eq!(passed, [true, true, false, true, true]);
    assert_eq!(t["captures"], json!([{"expression": "1", "value": "1"}]));
}

#[test]
fn fail_fields() {
    let c = &checks("fail_records")[0];
    assert_eq!(c["kind"], "fail");
    assert_eq!(c["passed"], false);
    assert_eq!(c["line"].as_u64().unwrap(), marker_line("fail"));
    assert_eq!(c["expression"], "\"value was {}\", value");
    assert_eq!(c["message"], "value was 3");
}

#[test]
fn fail_continues() {
    let t = test("fail_records");
    let c = t["checks"].as_array().unwrap();
    assert_eq!(c.len(), 2, "the check after fail! ran");
    assert_eq!(c[1]["passed"], true);
    assert_eq!(t["status"], "fail");
}

fn rel(i: usize) -> Value {
    checks("rel")[i].clone()
}

fn ulps(i: usize) -> Value {
    checks("ulps")[i].clone()
}

#[test]
fn rel_inside() {
    assert_eq!(rel(0)["passed"], true, "|100 - 101| = 1 <= 0.01 * 101");
    assert_eq!(rel(6)["passed"], true, "relative: tiny values within 10%");
    assert_eq!(
        rel(7)["passed"],
        true,
        "scaled by the larger magnitude: 1 <= 0.00995 * 101, though 1 > 0.00995 * 100"
    );
}

#[test]
fn rel_outside() {
    assert_eq!(rel(1)["passed"], false, "|100 - 102| = 2 > 0.01 * 102");
}

#[test]
fn rel_equal_values() {
    assert_eq!(rel(2)["passed"], true, "equal infinities");
    assert_eq!(rel(3)["passed"], true, "0 and -0 are equal");
}

#[test]
fn rel_extreme_values() {
    assert_eq!(
        rel(8)["passed"],
        false,
        "MAX and -MAX differ by 2 relative; the scaled tolerance must not overflow"
    );
    assert_eq!(rel(9)["passed"], true, "a relative difference of exactly 2");
    assert_eq!(rel(10)["passed"], false, "an infinite and a finite operand");
    assert_eq!(rel(11)["passed"], false, "opposite infinities");
}

#[test]
fn rel_nan() {
    assert_eq!(rel(4)["passed"], false);
}

#[test]
fn rel_negative_tolerance() {
    assert_eq!(rel(5)["passed"], false);
}

#[test]
fn rel_fields() {
    let c = rel(0);
    assert_eq!(c["kind"], "rel");
    assert_eq!(c["line"].as_u64().unwrap(), marker_line("rel"));
    assert_eq!(c["expression"], "100.0, 101.0, 0.01");
    assert_eq!(
        c["near"],
        json!({"a": "100.0", "b": "101.0", "tolerance": "0.01", "difference": "1.0"})
    );
}

#[test]
fn ulps_adjacent() {
    assert_eq!(ulps(0)["passed"], true);
    assert_eq!(ulps(0)["near"]["difference"], "1");
}

#[test]
fn ulps_signed_zero() {
    assert_eq!(ulps(1)["passed"], true);
    assert_eq!(ulps(1)["near"]["difference"], "0");
}

#[test]
fn ulps_outside() {
    assert_eq!(ulps(2)["passed"], false);
    assert_eq!(ulps(2)["near"]["difference"], "2");
}

#[test]
fn ulps_nan() {
    assert_eq!(ulps(3)["passed"], false);
    assert_eq!(ulps(3)["near"]["difference"], "undefined");
}

#[test]
fn ulps_f32() {
    assert_eq!(ulps(4)["passed"], true);
    assert_eq!(ulps(4)["near"]["a"], "1.0");
    assert_eq!(ulps(4)["near"]["b"], "1.0000001", "f32 precision, not f64");
}

#[test]
fn ulps_to_infinity() {
    assert_eq!(ulps(5)["passed"], true, "MAX and infinity are adjacent");
    assert_eq!(ulps(6)["passed"], false, "but not within 0");
}

#[test]
fn ulps_fields() {
    let c = ulps(0);
    assert_eq!(c["kind"], "ulps");
    assert_eq!(c["line"].as_u64().unwrap(), marker_line("ulps"));
    assert_eq!(c["expression"], "1.0, 1.0f64.next_up(), 1");
    assert_eq!(c["near"]["tolerance"], "1");
    assert_eq!(c["near"]["a"], "1.0");
}

fn matcher(i: usize) -> Value {
    checks("matchers")[i].clone()
}

#[test]
fn contains_found() {
    let c = matcher(0);
    assert_eq!(c["passed"], true);
    assert_eq!(c["line"].as_u64().unwrap(), marker_line("matchers"));
    assert_eq!(
        c["comparison"],
        json!({"operator": "contains", "lhs": "[1, 2, 3]", "rhs": "2"})
    );
}

#[test]
fn contains_missing() {
    assert_eq!(matcher(1)["passed"], false);
    assert_eq!(matcher(1)["comparison"]["rhs"], "9");
}

#[test]
fn str_contains_found() {
    let c = matcher(2);
    assert_eq!(c["passed"], true);
    assert_eq!(
        c["comparison"],
        json!({"operator": "str_contains", "lhs": "\"heading wrapped\"", "rhs": "\"wrap\""})
    );
}

#[test]
fn str_contains_missing() {
    assert_eq!(
        matcher(3)["passed"],
        false,
        "works on String as well as &str"
    );
}

#[test]
fn matches_yes() {
    let c = matcher(4);
    assert_eq!(c["passed"], true);
    assert_eq!(
        c["comparison"],
        json!({"operator": "matches", "lhs": "Some(3)", "rhs": "Some(_)"})
    );
}

#[test]
fn matches_no() {
    assert_eq!(matcher(5)["passed"], false);
    assert_eq!(matcher(5)["comparison"]["rhs"], "None");
}

#[test]
fn matches_guard() {
    assert_eq!(matcher(6)["passed"], true);
    assert_eq!(matcher(6)["comparison"]["rhs"], "Some(x) if x > 2");
    assert_eq!(matcher(7)["passed"], false);
    // Bindings have the value's own types, as in `match value`; a binding
    // that would move out of the value uses `ref`.
    assert_eq!(matcher(11)["passed"], true);
    assert_eq!(
        matcher(11)["comparison"]["rhs"],
        "Some(ref t) if t == \"x\""
    );
}

#[test]
fn matches_pattern_after_generic_arguments() {
    let c = matcher(9);
    assert_eq!(c["passed"], true);
    assert_eq!(
        c["comparison"]["rhs"], "None",
        "the comma between generic arguments is part of the value"
    );
}

#[test]
fn matches_pattern_text_after_literals() {
    assert_eq!(matcher(12)["passed"], true);
    assert_eq!(
        matcher(12)["comparison"]["rhs"],
        "'('     |     ')'",
        "spacing kept; a bracket in a character literal is not a bracket"
    );
    assert_eq!(matcher(13)["passed"], true);
    assert_eq!(
        matcher(13)["comparison"]["rhs"],
        "('\\'', \",\")   |   ('\"', \",\")",
        "an escaped quote and commas inside literals"
    );
}

#[test]
fn matches_pattern_text_keeps_comments() {
    assert_eq!(matcher(14)["passed"], true);
    assert_eq!(
        matcher(14)["comparison"]["rhs"],
        "Some(n) /* guard */ if n > 0"
    );
    assert_eq!(
        matcher(15)["comparison"]["rhs"],
        "Some(n) if n > 0",
        "a comma inside a comment after the value does not separate"
    );
    assert_eq!(matcher(16)["passed"], true);
    assert_eq!(
        matcher(16)["comparison"]["rhs"],
        "_    /* keep */    if true",
        "a comma inside a raw byte string in the value does not separate"
    );
}

#[test]
fn contains_uses_into_iterator() {
    assert_eq!(
        matcher(17)["passed"],
        false,
        "9 is yielded only by the collection's own `into_iter` and `__monarch_members`, \
         not by `IntoIterator`"
    );
    assert_eq!(matcher(18)["passed"], true);
}

#[test]
fn contains_borrowed_collection() {
    let c = matcher(10);
    assert_eq!(c["passed"], true);
    assert_eq!(
        c["comparison"],
        json!({"operator": "contains", "lhs": "[1, 2]", "rhs": "2"})
    );
}

#[test]
fn expression_text_inside_macro() {
    let c = &checks("inside_macro")[0];
    assert_eq!(
        c["expression"], "1 + 1 == 2",
        "text is recovered without a source span"
    );
    assert_eq!(
        c["comparison"],
        json!({"operator": "==", "lhs": "2", "rhs": "2"}),
        "operands are recorded through macro_rules"
    );
}

#[test]
fn non_comparison_binary() {
    let c = &checks("operators")[8];
    assert_eq!(c["expression"], "x > 0 && x < 2");
    assert!(c.get("comparison").is_none(), "&& is not a comparison");
}

#[test]
fn ulps_negative_f32() {
    assert_eq!(
        ulps(7)["passed"],
        true,
        "-1.0 and the next float down are 1 ULP apart"
    );
    assert_eq!(ulps(8)["passed"], true, "-0.0 and 0.0 are 0 ULP apart");
}

#[test]
fn matches_pattern_text_with_commas() {
    let c = matcher(8);
    assert_eq!(c["passed"], true);
    assert_eq!(c["comparison"]["lhs"], "(\"a,b\", [1, 2])");
    assert_eq!(
        c["comparison"]["rhs"], "(\"a,b\", [_, 2])",
        "the split ignores commas in strings and brackets"
    );
}
