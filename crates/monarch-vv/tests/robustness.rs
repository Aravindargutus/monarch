//! TOR-MON-257: a UTF-8 byte order mark at the start of an input file.

mod support;

use support::{FIXTURE, path_str, requirements_file, run, tmp};

const BOM: &str = "\u{feff}";

#[test]
fn bom_requirements() {
    let reqs = requirements_file(&format!("{BOM}F-1\nF-2\nF-3\n"));
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::*",
            "--requirements",
            path_str(&reqs),
        ],
    );
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert_eq!(
        r.kind("coverage")[0]["requirement"],
        "F-1",
        "the mark is not part of the identifier"
    );
    let cases = requirements_file(&format!("{BOM}TC-1\nTC-2\n"));
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::tc::*",
            "--test-cases",
            path_str(&cases),
        ],
    );
    assert_eq!(r.kind("test_case")[0]["test_case"], "TC-1");
}

#[test]
fn bom_dispositions() {
    let path = requirements_file(&format!(
        r#"{BOM}{{"test": "fixture::cov::two", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}}"#
    ));
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::*",
            "--dispositions",
            path_str(&path),
        ],
    );
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert_eq!(r.test("fixture::cov::two")["disposition"]["reviewer"], "r");
}

#[test]
fn bom_manifest() {
    let dir = tmp("bom-manifest");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("data.tdf"), "x").unwrap();
    std::fs::write(dir.join("m.txt"), format!("{BOM}data.tdf\n")).unwrap();
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::sel::alpha",
            "--artifacts",
            path_str(&dir.join("m.txt")),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let input = &r.header()["inputs"][0];
    assert!(input["path"].as_str().unwrap().ends_with("data.tdf"));
}
