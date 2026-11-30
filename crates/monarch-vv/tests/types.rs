//! TOR-MON-233 and 234: type-parameterised tests.

mod support;

use support::{FIXTURE, run};

#[test]
fn one_test_per_type() {
    let r = run(FIXTURE, &["--filter", "fixture::ty::*"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let out: Vec<String> = r
        .kind("test")
        .iter()
        .map(|t| t["stdout"]["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        out,
        ["bits=64\n", "bits=32\n", "bits=8\n"],
        "each test called with its type"
    );
}

#[test]
fn identity() {
    let r = run(FIXTURE, &["--filter", "fixture::ty::*"]);
    assert_eq!(
        r.test_ids(),
        [
            "fixture::ty::width::f64",
            "fixture::ty::width::i32",
            "fixture::ty::width::u8"
        ]
    );
    assert_eq!(
        r.test("fixture::ty::width::u8")["tags"],
        serde_json::json!(["typed"])
    );
}
