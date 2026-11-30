//! TOR-MON-126, 127, and 129: the inventory file.

mod support;

use serde_json::{Value, json};
use support::{FIXTURE, path_str, run_plain, tmp};

fn inventory() -> (support::Run, Vec<Value>) {
    let path = tmp("inventory.jsonl");
    let run = run_plain(FIXTURE, &["--inventory", path_str(&path)]);
    let records = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    (run, records)
}

fn registered(records: &[Value], id: &str) -> Value {
    records
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("{id} not in inventory"))
        .clone()
}

#[test]
fn written_without_running() {
    let (run, records) = inventory();
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.is_empty(), "no test ran: {}", run.stdout);
    let listed: Vec<String> = run_plain(FIXTURE, &["--list"])
        .stdout
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(records[0]["record"], "header");
    let ids: Vec<String> = records[1..]
        .iter()
        .map(|r| {
            assert_eq!(r["record"], "registered");
            r["id"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(ids, listed, "every registered test, in execution order");
    assert_eq!(
        records[0]["registered_tests"].as_u64().unwrap() as usize,
        listed.len()
    );
}

#[test]
fn record_fields() {
    let (_, records) = inventory();
    let h = &records[0];
    assert_eq!(h["schema"], "monarch-inventory/1");
    assert_eq!(h["monarch_version"], env!("CARGO_PKG_VERSION"));
    assert!(h["rustc_version"].as_str().unwrap().starts_with("rustc "));
    assert!(h.get("mode").is_none() && h.get("started_utc").is_none());

    let two = registered(&records, "fixture::tc::two");
    assert!(
        two["file"]
            .as_str()
            .unwrap()
            .ends_with("src/bin/fixture.rs")
    );
    assert!(two["line"].as_u64().unwrap() > 0);
    assert_eq!(two["requirements"], json!(["F-1"]));
    assert_eq!(two["test_type"], "normal");
    assert_eq!(two["method"], "low_level");
    assert_eq!(two["coupling"], json!([]));
    assert_eq!(two["test_cases"], json!(["TC-1", "TC-2"]));
    assert_eq!(two["timeout_ms"], Value::Null, "declared timeout absent");

    assert_eq!(
        registered(&records, "fixture::status::row1_timeout")["timeout_ms"],
        100
    );
    assert_eq!(
        registered(&records, "fixture::cpl::two")["coupling"],
        json!(["DC-1", "CC-2"])
    );
    assert_eq!(
        registered(&records, "fixture::det::c_panic")["method"],
        "swi"
    );
}

#[test]
fn json_schema_validation() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../schema/monarch-inventory-1.schema.json"
    ))
    .unwrap();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    let (_, records) = inventory();
    for r in &records {
        let errors: Vec<String> = validator.iter_errors(r).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{r}: {errors:?}");
    }
    let mut broken = records[1].clone();
    broken.as_object_mut().unwrap().remove("test_cases");
    assert!(
        !validator.is_valid(&broken),
        "the schema rejects a record missing a field"
    );
}

#[test]
fn path_unwritable() {
    let path = tmp("no-such-dir").join("inventory.jsonl");
    let r = run_plain(FIXTURE, &["--inventory", path_str(&path)]);
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(r.stderr.contains("cannot write inventory"), "{}", r.stderr);
    assert!(r.stdout.is_empty(), "no test ran");
}
