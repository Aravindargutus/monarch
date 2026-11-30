//! TOR-MON-121 through 123 and 128: the test cases file and test case records.

mod support;

use serde_json::json;
use support::{FIXTURE, Run, config_error, path_str, requirements_file, run, tmp};

fn with_test_cases(content: &str, filter: &str) -> Run {
    let path = requirements_file(content);
    run(
        FIXTURE,
        &["--filter", filter, "--test-cases", path_str(&path)],
    )
}

fn test_case_ids(run: &Run) -> Vec<String> {
    run.kind("test_case")
        .iter()
        .map(|r| r["test_case"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn file_parsed() {
    let run = with_test_cases(
        "# from the SVCP\nTC-1\r\n\n  TC-2  \nTC-9\n",
        "fixture::tc::",
    );
    assert_eq!(test_case_ids(&run), ["TC-1", "TC-2", "TC-9"]);
}

#[test]
fn file_errors() {
    for (content, rule) in [
        ("", "TOR-MON-082"),
        ("# only a comment\n", "TOR-MON-082"),
        ("TC-1\nTC-1\nTC-2\n", "TOR-MON-083"),
        ("TC-1\nTC 2\n", "TOR-MON-084"),
        ("TC-1,TC-2\n", "TOR-MON-084"),
    ] {
        let run = with_test_cases(content, "fixture::tc::");
        config_error(&run, &format!("({rule}, applied by TOR-MON-121)"));
    }
    let missing = tmp("no-test-cases.txt");
    let run = run(FIXTURE, &["--test-cases", path_str(&missing)]);
    config_error(&run, "(TOR-MON-081, applied by TOR-MON-121)");
}

#[test]
fn unknown_identifier_in_test() {
    let run = with_test_cases("TC-1\n", "fixture::tc::one");
    config_error(&run, "TOR-MON-122");
    assert!(
        run.stderr.contains("fixture::tc::two cites TC-2"),
        "{}",
        run.stderr
    );
}

#[test]
fn records() {
    let run = with_test_cases("TC-1\nTC-2\nTC-9\n", "fixture::tc::");
    let kinds: Vec<String> = run
        .records()
        .iter()
        .map(|r| r["record"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        kinds,
        [
            "header",
            "test",
            "test",
            "test_case",
            "test_case",
            "test_case",
            "summary"
        ]
    );
    let tc = run.kind("test_case");
    assert_eq!(
        tc[0]["tests"],
        json!(["fixture::tc::one", "fixture::tc::two"])
    );
    assert_eq!(
        tc[0]["counts"],
        json!({"pass": 1, "fail": 1, "panic": 0, "timeout": 0, "crash": 0})
    );
    assert_eq!(tc[1]["tests"], json!(["fixture::tc::two"]));
    assert_eq!(
        run.test("fixture::tc::two")["test_cases"],
        json!(["TC-1", "TC-2"])
    );
}

#[test]
fn case_without_procedure_listed() {
    let run = with_test_cases("TC-1\nTC-2\nTC-9\n", "fixture::tc::");
    let tc9 = &run.kind("test_case")[2];
    assert_eq!(tc9["test_case"], "TC-9");
    assert_eq!(tc9["tests"], json!([]));
    assert_eq!(
        tc9["counts"],
        json!({"pass": 0, "fail": 0, "panic": 0, "timeout": 0, "crash": 0})
    );
}

#[test]
fn uncovered_does_not_fail() {
    let run = with_test_cases("TC-1\nTC-2\nTC-9\n", "fixture::tc::one");
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.kind("test_case")[2]["tests"], json!([]));
}
