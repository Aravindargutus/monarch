//! TOR-MON-130 through 133: the couplings file and coupling records.

mod support;

use serde_json::json;
use support::{FIXTURE, Run, config_error, path_str, requirements_file, run, tmp};

const ALL: &str = "DC-1\nCC-2\nCC-9\n";

fn with_couplings(content: &str, filter: &str) -> Run {
    let path = requirements_file(content);
    run(
        FIXTURE,
        &["--filter", filter, "--couplings", path_str(&path)],
    )
}

#[test]
fn file_parsed() {
    let run = with_couplings(
        "# from the coupling analysis\nDC-1\r\n\n CC-2 \nCC-9\n",
        "fixture::cpl::",
    );
    let ids: Vec<String> = run
        .kind("coupling")
        .iter()
        .map(|r| r["coupling"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, ["DC-1", "CC-2", "CC-9"]);
}

#[test]
fn file_errors() {
    for (content, rule) in [
        ("", "TOR-MON-082"),
        ("DC-1\nDC-1\nCC-2\n", "TOR-MON-083"),
        ("DC-1\nCC 2\n", "TOR-MON-084"),
    ] {
        config_error(
            &with_couplings(content, "fixture::cpl::"),
            &format!("({rule}, applied by TOR-MON-130)"),
        );
    }
    let missing = tmp("no-couplings.txt");
    config_error(
        &run(FIXTURE, &["--couplings", path_str(&missing)]),
        "(TOR-MON-081, applied by TOR-MON-130)",
    );
}

#[test]
fn unknown_identifier_in_test() {
    let run = with_couplings("DC-1\n", "fixture::cpl::");
    config_error(&run, "TOR-MON-131");
    assert!(run.stderr.contains("cites CC-2"), "{}", run.stderr);
}

#[test]
fn records() {
    let run = with_couplings(ALL, "fixture::cpl::");
    let c = run.kind("coupling");
    assert_eq!(c.len(), 3);
    assert_eq!(c[0]["coupling"], "DC-1");
    assert_eq!(c[0]["tests"], json!(["fixture::cpl::two"]));
    assert_eq!(c[0]["counts"]["fail"], 1);
    assert_eq!(c[1]["coupling"], "CC-2");
    assert_eq!(
        c[1]["tests"],
        json!(["fixture::cpl::one", "fixture::cpl::two"])
    );
    assert_eq!(
        c[1]["counts"],
        json!({"pass": 1, "fail": 1, "panic": 0, "timeout": 0, "crash": 0})
    );
    let records = run.records();
    assert_eq!(
        records[records.len() - 2]["record"],
        "coupling",
        "before the summary"
    );
}

#[test]
fn uncovered_listed() {
    let cc9 = &with_couplings(ALL, "fixture::cpl::").kind("coupling")[2];
    assert_eq!(cc9["coupling"], "CC-9");
    assert_eq!(cc9["tests"], json!([]));
}

#[test]
fn uncovered_does_not_fail() {
    let run = with_couplings(ALL, "fixture::cpl::one");
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.kind("coupling")[2]["tests"], json!([]));
}
