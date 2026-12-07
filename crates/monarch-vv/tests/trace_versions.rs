//! TOR §31: the versions of the trace records, and attempts (TOR-MON-311 to
//! 314), and TOR-MON-259 for the file given to `--trace-versions`.

mod support;

use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{
    FIXTURE, ONCE, Run, command, config_error, finish, path_str, requirements_file, run, run_plain,
    tmp,
};

const A: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

/// Runs the main fixture's `cov` tests with `--trace-versions`. One of
/// them fails on purpose, so a run that is not refused ends with status 1.
fn with_versions(content: &str) -> Run {
    let path = requirements_file(content);
    run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::",
            "--trace-versions",
            path_str(&path),
        ],
    )
}

fn rejected(content: &str, needle: &str) {
    let r = with_versions(content);
    config_error(&r, "TOR-MON-314");
    assert!(
        r.stderr.contains(needle),
        "expected `{needle}` in {}",
        r.stderr
    );
}

fn schema_valid(run: &Run) {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/monarch-result-1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    for r in run.records() {
        let errors: Vec<String> = validator.iter_errors(&r).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{r}: {errors:?}");
    }
}

/// Runs `fixture_once` with `--jobs jobs`, and returns the run and the
/// names of the tests executed, one per execution, sorted.
fn executions(jobs: &str) -> (Run, Vec<String>) {
    let dir = tmp("once");
    std::fs::create_dir_all(&dir).unwrap();
    let results = tmp("results.jsonl");
    let mut cmd = command(ONCE);
    cmd.env("MONARCH_VV_ONCE", &dir)
        .args(["--jobs", jobs, "--results"])
        .arg(&results);
    let r = finish(&mut cmd, results);
    // each execution leaves one file, `<name>.<process id>`
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| {
            let file = e.unwrap().file_name().into_string().unwrap();
            file.split_once('.').unwrap().0.to_owned()
        })
        .collect();
    names.sort();
    (r, names)
}

// --- attempts (TOR-MON-311) -------------------------------------------------

#[test]
fn each_test_executed_once() {
    for jobs in ["1", "4"] {
        let (r, names) = executions(jobs);
        assert_eq!(r.code, 1, "--jobs {jobs}: {}", r.stderr);
        assert_eq!(
            names,
            ["crashes", "fails", "panics", "passes", "times_out"],
            "--jobs {jobs}: each test is executed once, whatever its outcome"
        );
        let mut statuses: Vec<(String, String)> = r
            .kind("test")
            .iter()
            .map(|t| {
                (
                    t["id"].as_str().unwrap().to_owned(),
                    t["status"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        statuses.sort();
        assert_eq!(
            statuses,
            [
                ("fixture_once::once::crashes".to_owned(), "crash".to_owned()),
                ("fixture_once::once::fails".to_owned(), "fail".to_owned()),
                ("fixture_once::once::panics".to_owned(), "panic".to_owned()),
                ("fixture_once::once::passes".to_owned(), "pass".to_owned()),
                (
                    "fixture_once::once::times_out".to_owned(),
                    "timeout".to_owned()
                ),
            ]
        );
        assert_eq!(r.header()["retries"], 0);
    }
}

#[test]
fn header_states_no_retries() {
    let r = run(FIXTURE, &["--filter", "fixture::sel::alpha"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(r.header()["retries"], 0);
    let r = run(ONCE, &[]);
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert_eq!(r.header()["retries"], 0);
    schema_valid(&r);
}

// --- the versions file (TOR-MON-312, 313) ------------------------------------

#[test]
fn file_read_and_copied() {
    let content = format!(
        "{{\n  \"schema\": \"butterfly-versions/1\",\n  \"case_versions\": {{\n    \"TC-1\": \"{A}\",\n    \"TC-2\": \"{B}\"\n  }},\n  \"procedure_versions\": {{\n    \"TP-1\": \"{B}\"\n  }}\n}}\n"
    );
    let r = with_versions(&content);
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert_eq!(
        r.header()["trace_versions"],
        json!({
            "schema": "butterfly-versions/1",
            "case_versions": {"TC-1": A, "TC-2": B},
            "procedure_versions": {"TP-1": B}
        })
    );
    schema_valid(&r);
}

#[test]
fn schema_optional() {
    let r = with_versions(&format!(
        r#"{{"case_versions": {{}}, "procedure_versions": {{"TP-1": "{B}"}}}}"#
    ));
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert_eq!(
        r.header()["trace_versions"],
        json!({"case_versions": {}, "procedure_versions": {"TP-1": B}})
    );
    schema_valid(&r);
}

#[test]
fn input_entry() {
    let content = format!(r#"{{"case_versions": {{"TC-1": "{A}"}}, "procedure_versions": {{}}}}"#);
    let path = requirements_file(&content);
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::",
            "--trace-versions",
            path_str(&path),
        ],
    );
    assert_eq!(r.code, 1, "{}", r.stderr);
    let inputs: Vec<Value> = r.header()["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["role"] == "trace_versions")
        .cloned()
        .collect();
    assert_eq!(inputs.len(), 1, "{inputs:?}");
    let digest: String = Sha256::digest(content.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(inputs[0]["sha256"], digest);
    assert_eq!(inputs[0]["bytes"], content.len() as u64);
    assert_eq!(
        Path::new(inputs[0]["path"].as_str().unwrap()),
        path.canonicalize().unwrap()
    );
}

#[test]
fn absent_without_the_option() {
    let r = run(FIXTURE, &["--filter", "fixture::cov::"]);
    assert_eq!(r.code, 1, "{}", r.stderr);
    let h = r.header();
    assert!(h.get("trace_versions").is_none(), "{h}");
    assert!(
        h["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["role"] != "trace_versions"),
        "{h}"
    );
}

// --- refusals (TOR-MON-314) ---------------------------------------------------

#[test]
fn unreadable() {
    let dir = tmp("trace-versions-dir");
    std::fs::create_dir_all(&dir).unwrap();
    for path in [dir, tmp("trace-versions-missing.json")] {
        let r = run(FIXTURE, &["--trace-versions", path_str(&path)]);
        config_error(&r, "TOR-MON-314");
        assert!(r.stderr.contains("cannot be read"), "{}", r.stderr);
    }
    let latin1 = tmp("trace-versions-latin1.json");
    std::fs::write(
        &latin1,
        b"{\"case_versions\": {\"\xe9\": \"\"}, \"procedure_versions\": {}}",
    )
    .unwrap();
    let r = run(FIXTURE, &["--trace-versions", path_str(&latin1)]);
    config_error(&r, "TOR-MON-314");
    assert!(r.stderr.contains("cannot be read"), "{}", r.stderr);
}

#[test]
fn not_one_object() {
    let ok = r#"{"case_versions": {}, "procedure_versions": {}}"#;
    rejected("", "EOF while parsing");
    rejected("null", "expected one JSON object");
    rejected("[]", "expected one JSON object");
    // an array of the fields in order is not an object
    rejected(r#"["s", {}, {}]"#, "expected one JSON object");
    rejected("not json", "expected ident");
    rejected(&format!("{ok}\n{ok}\n"), "trailing characters");
    // TOR-MON-257 does not apply: the file is written by a tool
    rejected(&format!("\u{feff}{ok}"), "expected value");
}

#[test]
fn field_rules() {
    rejected(
        r#"{"procedure_versions": {}}"#,
        "missing field `case_versions`",
    );
    rejected(
        r#"{"case_versions": {}}"#,
        "missing field `procedure_versions`",
    );
    rejected(
        r#"{"case_versions": {}, "procedure_versions": {}, "run": "x"}"#,
        "unknown field `run`",
    );
    rejected(
        r#"{"schema": null, "case_versions": {}, "procedure_versions": {}}"#,
        "invalid type: null, expected a string",
    );
    rejected(
        r#"{"schema": 1, "case_versions": {}, "procedure_versions": {}}"#,
        "invalid type: integer `1`, expected a string",
    );
    rejected(
        r#"{"case_versions": [], "procedure_versions": {}}"#,
        "expected an object of identifiers and SHA-256 digests",
    );
    rejected(
        r#"{"case_versions": {"TC-1": 1}, "procedure_versions": {}}"#,
        "invalid type: integer `1`, expected a string",
    );
}

#[test]
fn given_twice() {
    rejected(
        r#"{"schema": "a", "schema": "b", "case_versions": {}, "procedure_versions": {}}"#,
        "field `schema` is given more than once",
    );
    rejected(
        r#"{"case_versions": {}, "case_versions": {}, "procedure_versions": {}}"#,
        "field `case_versions` is given more than once",
    );
    rejected(
        r#"{"case_versions": {}, "procedure_versions": {}, "procedure_versions": {}}"#,
        "field `procedure_versions` is given more than once",
    );
    rejected(
        &format!(
            r#"{{"case_versions": {{"TC-1": "{A}", "TC-1": "{B}"}}, "procedure_versions": {{}}}}"#
        ),
        "identifier `TC-1` is given more than once",
    );
    rejected(
        &format!(
            r#"{{"case_versions": {{}}, "procedure_versions": {{"TP-1": "{A}", "TP-1": "{A}"}}}}"#
        ),
        "identifier `TP-1` is given more than once",
    );
}

#[test]
fn identifier_and_digest_form() {
    let one = |id: &str, digest: &str| {
        format!(r#"{{"case_versions": {{"{id}": "{digest}"}}, "procedure_versions": {{}}}}"#)
    };
    rejected(&one("", A), "an identifier is empty");
    let wrong = "not 64 lowercase hexadecimal digits";
    rejected(&one("TC-1", &A.to_uppercase()), wrong);
    rejected(&one("TC-1", &A[1..]), wrong);
    rejected(&one("TC-1", &format!("{A}0")), wrong);
    rejected(&one("TC-1", &A.replace('a', "g")), wrong);
}

// --- an output that names the file (TOR-MON-259) -----------------------------

/// A copy of the fixture is run, so a failure of this check cannot damage
/// the built fixture.
#[test]
fn output_names_the_file() {
    let exe = tmp("fixture-copy");
    std::fs::copy(FIXTURE, &exe).unwrap();
    let content = format!(r#"{{"case_versions": {{"TC-1": "{A}"}}, "procedure_versions": {{}}}}"#);
    let versions = requirements_file(&content);
    let symlink = tmp("versions-symlink");
    std::os::unix::fs::symlink(&versions, &symlink).unwrap();
    let hard = tmp("versions-hard-link");
    std::fs::hard_link(&versions, &hard).unwrap();
    for (option, output) in [
        ("--results", path_str(&versions)),
        ("--junit", path_str(&symlink)),
        ("--results", path_str(&hard)),
        ("--inventory", path_str(&hard)),
    ] {
        let r = run_plain(
            path_str(&exe),
            &[
                "--filter",
                "fixture::sel::alpha",
                "--trace-versions",
                path_str(&versions),
                option,
                output,
            ],
        );
        config_error(&r, "TOR-MON-259");
    }
    assert_eq!(std::fs::read_to_string(&versions).unwrap(), content);
}

// --- which runs read the file (TOR-MON-312, 314, 259) ------------------------

/// TOR-MON-312, 314: only a run that prepares a results header reads the
/// file, with or without `--results`. Listing, `--ignored`, and an
/// inventory prepare none: given a file that a run refuses, each succeeds
/// and leaves the file as it is. An inventory that names the file, by its
/// path or through a hard link, is still refused (TOR-MON-259).
#[test]
fn read_only_by_a_run_that_prepares_a_header() {
    let content = r#"{"case_versions":null}"#;
    let versions = requirements_file(content);
    let hard = tmp("versions-hard-link");
    std::fs::hard_link(&versions, &hard).unwrap();
    let results = tmp("results.jsonl");
    let inventory = tmp("inventory.jsonl");
    // the options given before `--trace-versions`, the status, and the
    // requirement that decides it
    let rows: Vec<(Vec<&str>, i32, &str)> = vec![
        (
            vec![
                "--filter",
                "fixture::sel::alpha",
                "--results",
                path_str(&results),
            ],
            2,
            "TOR-MON-314",
        ),
        (vec!["--filter", "fixture::sel::alpha"], 2, "TOR-MON-314"),
        (vec!["--list"], 0, "TOR-MON-106"),
        (vec!["--list", "--ignored"], 0, "TOR-MON-243"),
        (vec!["--ignored"], 0, "TOR-MON-247"),
        (vec!["--inventory", path_str(&inventory)], 0, "TOR-MON-126"),
        (vec!["--inventory", path_str(&versions)], 2, "TOR-MON-259"),
        (vec!["--inventory", path_str(&hard)], 2, "TOR-MON-259"),
    ];
    let mut listed = String::new();
    for (options, code, requirement) in rows {
        let mut args = options.clone();
        args.extend(["--trace-versions", path_str(&versions)]);
        let r = run_plain(FIXTURE, &args);
        if code == 2 {
            config_error(&r, requirement);
        } else {
            assert_eq!(r.code, 0, "{options:?}: {}", r.stderr);
            assert!(
                !r.stderr.contains("TOR-MON-314"),
                "{options:?} read the file: {}",
                r.stderr
            );
        }
        if requirement == "TOR-MON-314" {
            assert!(
                r.stderr.contains("expected an object of identifiers"),
                "{options:?}: {}",
                r.stderr
            );
        }
        match requirement {
            "TOR-MON-106" => listed = r.stdout.clone(),
            "TOR-MON-243" => assert!(r.stdout.is_empty(), "{}", r.stdout),
            "TOR-MON-247" => assert!(r.stdout.contains("0 executed"), "{}", r.stdout),
            _ => {}
        }
        assert_eq!(
            std::fs::read_to_string(&versions).unwrap(),
            content,
            "{options:?} leaves the file as it is"
        );
    }
    // the refused run wrote no results, and the inventory holds a header
    // and one record for each test listed
    assert!(!results.exists(), "a refused run writes no results file");
    let records: Vec<Value> = std::fs::read_to_string(&inventory)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(records[0]["record"], "header");
    assert!(listed.lines().count() > 1, "{listed}");
    assert_eq!(records.len(), 1 + listed.lines().count(), "{listed}");
}
