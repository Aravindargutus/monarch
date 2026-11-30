//! TOR-MON-080 through 087: the requirements file and coverage listing.

mod support;

use serde_json::json;
use support::{FIXTURE, Run, config_error, path_str, requirements_file, run, tmp};

const ALL: &str = "F-1\nF-2\nF-3\n";

fn with_requirements(content: &str, filter: &str) -> Run {
    let path = requirements_file(content);
    run(
        FIXTURE,
        &["--filter", filter, "--requirements", path_str(&path)],
    )
}

fn coverage_ids(run: &Run) -> Vec<String> {
    run.kind("coverage")
        .iter()
        .map(|r| r["requirement"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn parse_basic() {
    assert_eq!(
        coverage_ids(&with_requirements(ALL, "fixture::cov::")),
        ["F-1", "F-2", "F-3"]
    );
}

#[test]
fn comments_and_blanks() {
    let run = with_requirements(
        "# heading\n\n  F-1  \n\t# indented comment\nF-2\n\n   \nF-3\n",
        "fixture::cov::",
    );
    assert_eq!(coverage_ids(&run), ["F-1", "F-2", "F-3"]);
}

#[test]
fn crlf_line_endings() {
    let run = with_requirements("F-1\r\nF-2\r\nF-3\r\n", "fixture::cov::");
    assert_eq!(coverage_ids(&run), ["F-1", "F-2", "F-3"]);
}

#[test]
fn missing() {
    let path = tmp("does-not-exist.txt");
    config_error(
        &run(FIXTURE, &["--requirements", path_str(&path)]),
        "TOR-MON-081",
    );
}

#[test]
fn unreadable() {
    let dir = tmp("a-directory");
    std::fs::create_dir_all(&dir).unwrap();
    config_error(
        &run(FIXTURE, &["--requirements", path_str(&dir)]),
        "TOR-MON-081",
    );
}

#[test]
fn empty() {
    config_error(&with_requirements("", "fixture::cov::"), "TOR-MON-082");
}

#[test]
fn only_comments() {
    config_error(
        &with_requirements("# a\n\n  # b\n", "fixture::cov::"),
        "TOR-MON-082",
    );
}

#[test]
fn duplicate() {
    config_error(
        &with_requirements("F-1\nF-2\nF-1\nF-3\n", "fixture::cov::"),
        "TOR-MON-083",
    );
}

#[test]
fn inner_space() {
    config_error(
        &with_requirements("F-1\nF-2\nF-3\nF 4\n", "fixture::cov::"),
        "TOR-MON-084",
    );
}

#[test]
fn comma() {
    config_error(
        &with_requirements("F-1\nF-2,F-3\n", "fixture::cov::"),
        "TOR-MON-084",
    );
}

#[test]
fn unknown_identifier_in_test() {
    let run = with_requirements("F-1\nF-3\n", "fixture::cov::one");
    config_error(&run, "TOR-MON-085");
    assert!(run.stderr.contains("cites F-2"), "{}", run.stderr);
}

#[test]
fn coverage_records() {
    let run = with_requirements("F-1\nF-2\nF-3\nU-9\n", "fixture::cov::");
    let records = run.records();
    let kinds: Vec<&str> = records
        .iter()
        .map(|r| r["record"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "header", "test", "test", "coverage", "coverage", "coverage", "coverage", "summary"
        ]
    );
    let f1 = &run.kind("coverage")[0];
    assert_eq!(f1["requirement"], "F-1");
    assert_eq!(
        f1["tests"],
        json!(["fixture::cov::one", "fixture::cov::two"])
    );
    assert_eq!(
        f1["counts"],
        json!({"pass": 1, "fail": 1, "panic": 0, "timeout": 0, "crash": 0})
    );
    let f2 = &run.kind("coverage")[1];
    assert_eq!(f2["tests"], json!(["fixture::cov::two"]));
    assert_eq!(f2["counts"]["fail"], 1);
}

#[test]
fn uncovered_requirement_listed() {
    let run = with_requirements("F-1\nF-2\nF-3\nU-9\n", "fixture::cov::");
    let u9 = &run.kind("coverage")[3];
    assert_eq!(u9["requirement"], "U-9");
    assert_eq!(u9["tests"], json!([]));
    assert_eq!(
        u9["counts"],
        json!({"pass": 0, "fail": 0, "panic": 0, "timeout": 0, "crash": 0})
    );
    let f3 = &run.kind("coverage")[2];
    assert_eq!(
        f3["tests"],
        json!([]),
        "F-3 is cited only by tests not selected"
    );
}

#[test]
fn uncovered_does_not_fail() {
    let run = with_requirements("F-1\nF-2\nF-3\nU-9\n", "fixture::cov::one");
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.kind("coverage")[3]["tests"], json!([]));
}
