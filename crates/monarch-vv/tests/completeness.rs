//! TOR-MON-140 and 141: run completeness in the summary record.

mod support;

use serde_json::{Value, json};
use support::{FIXTURE, FORMAL, run, run_plain};

#[test]
fn not_executed_listed() {
    let run = run(FIXTURE, &["--filter", "fixture::order::"]);
    let registered: Vec<String> = run_plain(FIXTURE, &["--list"])
        .stdout
        .lines()
        .map(str::to_owned)
        .collect();
    let expected: Vec<Value> = registered
        .iter()
        .filter(|id| !id.starts_with("fixture::order::"))
        .map(|id| json!(id))
        .collect();
    assert_eq!(run.summary()["not_executed"], Value::Array(expected));
    assert_eq!(
        run.summary()["executed"].as_u64().unwrap() as usize
            + run.summary()["not_executed"].as_array().unwrap().len(),
        registered.len()
    );
}

#[test]
fn flag_true_when_all_executed() {
    let run = run(FORMAL, &[]);
    assert_eq!(run.summary()["complete"], true);
    assert_eq!(run.summary()["not_executed"], json!([]));
}

#[test]
fn flag_false_when_filtered() {
    let run = run(FORMAL, &["--filter", "first"]);
    assert_eq!(run.summary()["complete"], false);
    assert_eq!(
        run.summary()["not_executed"],
        json!(["fixture_formal::second", "fixture_formal::third"])
    );
}
