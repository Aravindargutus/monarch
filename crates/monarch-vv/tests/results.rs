//! TOR-MON-070 through 078: the results file.

mod support;

use std::collections::BTreeSet;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;
use support::{FIXTURE, path_str, requirements_file, run, tmp};

fn keys(v: &Value) -> BTreeSet<&str> {
    v.as_object().unwrap().keys().map(String::as_str).collect()
}

fn set(items: &[&'static str]) -> BTreeSet<&'static str> {
    items.iter().copied().collect()
}

/// Checks one record against TOR Appendix A, independently of the runner's own types.
fn conforms(r: &Value) -> Result<(), String> {
    let is_str = |v: &Value| v.is_string();
    let is_uint = |v: &Value| v.is_u64();
    let is_strs = |v: &Value| v.as_array().is_some_and(|a| a.iter().all(Value::is_string));
    let one_of = |v: &Value, opts: &[&str]| v.as_str().is_some_and(|s| opts.contains(&s));
    let counts_ok = |v: &Value| {
        keys(v) == set(&["pass", "fail", "panic", "timeout", "crash"])
            && v.as_object().unwrap().values().all(Value::is_u64)
    };
    let (required, optional): (&[&str], &[&str]) = match r["record"].as_str() {
        Some("header") => (
            &[
                "record",
                "schema",
                "monarch_version",
                "rustc_version",
                "target",
                "host_os",
                "mode",
                "started_utc",
                "registered_tests",
                "executable",
                "inputs",
                "operator",
                "revision",
                "execution",
                "retries",
            ],
            &["config_id", "environment", "github"],
        ),
        Some("test") => (
            &[
                "record",
                "id",
                "file",
                "line",
                "requirements",
                "test_type",
                "method",
                "coupling",
                "test_cases",
                "tags",
                "expect_crash",
                "timeout_ms",
                "status",
                "duration_ms",
                "checks",
                "captures",
                "stdout",
                "stderr",
            ],
            &["message", "disposition", "expect_stderr"],
        ),
        Some("coverage") => (&["record", "requirement", "tests", "counts"], &[]),
        Some("test_case") => (&["record", "test_case", "tests", "counts"], &[]),
        Some("coupling") => (&["record", "coupling", "tests", "counts"], &[]),
        Some("summary") => (
            &[
                "record",
                "executed",
                "counts",
                "not_executed",
                "complete",
                "unexplained",
                "unused_dispositions",
                "verdict",
                "finished_utc",
            ],
            &[],
        ),
        other => return Err(format!("unknown record kind {other:?}")),
    };
    let k = keys(r);
    for f in required {
        if !k.contains(f) {
            return Err(format!("missing {f} in {r}"));
        }
    }
    for f in &k {
        if !required.contains(f) && !optional.contains(f) {
            return Err(format!("unexpected field {f} in {r}"));
        }
    }
    let ok = match r["record"].as_str().unwrap() {
        "header" => {
            r["schema"] == "monarch-result/1"
                && [
                    "monarch_version",
                    "rustc_version",
                    "target",
                    "host_os",
                    "started_utc",
                ]
                .iter()
                .all(|f| is_str(&r[*f]))
                && one_of(&r["mode"], &["development", "formal"])
                && is_uint(&r["registered_tests"])
                && ["config_id", "environment"]
                    .iter()
                    .all(|f| r.get(*f).is_none_or(is_str))
                && keys(&r["executable"]) == set(&["path", "sha256"])
                && r["executable"]["sha256"]
                    .as_str()
                    .is_some_and(|d| d.len() == 64)
                && r["inputs"].as_array().is_some_and(|a| {
                    a.iter()
                        .all(|i| keys(i) == set(&["role", "path", "bytes", "sha256"]))
                })
                && keys(&r["operator"]) == set(&["name", "source"])
                && one_of(
                    &r["operator"]["source"],
                    &["option", "github_actor", "os_user"],
                )
                && r["revision"]["available"].is_boolean()
                && match r["execution"]["kind"].as_str() {
                    Some("host") => keys(&r["execution"]) == set(&["kind"]),
                    Some("target") => {
                        keys(&r["execution"])
                            == set(&["kind", "runner", "target", "host_executable"])
                            && keys(&r["execution"]["host_executable"]) == set(&["path", "sha256"])
                    }
                    _ => false,
                }
                && r["retries"] == 0
        }
        "test" => {
            let stream_ok = |s: &Value| {
                keys(s) == set(&["text", "truncated"])
                    && s["text"].is_string()
                    && s["truncated"].is_boolean()
            };
            let check_ok = |c: &Value| {
                let ck = keys(c);
                let base = set(&["kind", "file", "line", "expression", "passed"]);
                base.is_subset(&ck)
                    && ck.iter().all(|f| {
                        base.contains(f)
                            || ["comparison", "near", "panic_message", "message"].contains(f)
                    })
                    && one_of(
                        &c["kind"],
                        &["check", "verify", "near", "rel", "ulps", "panics", "fail"],
                    )
                    && (["near", "rel", "ulps"].contains(&c["kind"].as_str().unwrap())
                        == c.get("near").is_some())
                    && (c["kind"] == "fail") == c.get("message").is_some()
                    && c["comparison"]
                        .as_object()
                        .is_none_or(|_| keys(&c["comparison"]) == set(&["operator", "lhs", "rhs"]))
                    && c["near"].as_object().is_none_or(|_| {
                        keys(&c["near"]) == set(&["a", "b", "tolerance", "difference"])
                    })
            };
            let capture_ok = |c: &Value| keys(c) == set(&["expression", "value"]);
            is_str(&r["id"])
                && is_str(&r["file"])
                && is_uint(&r["line"])
                && is_strs(&r["requirements"])
                && !r["requirements"].as_array().unwrap().is_empty()
                && one_of(&r["test_type"], &["normal", "robustness"])
                && one_of(&r["method"], &["hsi", "swi", "low_level"])
                && is_strs(&r["coupling"])
                && is_strs(&r["test_cases"])
                && is_strs(&r["tags"])
                && is_uint(&r["timeout_ms"])
                && one_of(&r["status"], &["pass", "fail", "panic", "timeout", "crash"])
                && is_uint(&r["duration_ms"])
                && r.get("message").is_none_or(is_str)
                && r["checks"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(check_ok))
                && r["captures"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(capture_ok))
                && stream_ok(&r["stdout"])
                && stream_ok(&r["stderr"])
                && r.get("disposition").is_none_or(|d| {
                    let dk = keys(d);
                    set(&["explanation", "reviewer", "date"]).is_subset(&dk)
                        && dk.iter().all(|f| {
                            ["explanation", "reviewer", "date", "problem_report"].contains(f)
                        })
                        && d.as_object().unwrap().values().all(Value::is_string)
                })
                && (r.get("disposition").is_none() || r["status"] != "pass")
        }
        "coverage" => is_str(&r["requirement"]) && is_strs(&r["tests"]) && counts_ok(&r["counts"]),
        "test_case" => is_str(&r["test_case"]) && is_strs(&r["tests"]) && counts_ok(&r["counts"]),
        "coupling" => is_str(&r["coupling"]) && is_strs(&r["tests"]) && counts_ok(&r["counts"]),
        "summary" => {
            is_uint(&r["executed"])
                && counts_ok(&r["counts"])
                && is_strs(&r["not_executed"])
                && r["complete"].is_boolean()
                && (r["complete"] == true) == r["not_executed"].as_array().unwrap().is_empty()
                && is_uint(&r["unexplained"])
                && is_strs(&r["unused_dispositions"])
                && one_of(&r["verdict"], &["pass", "fail"])
                && is_str(&r["finished_utc"])
        }
        _ => unreachable!(),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("wrong value type in {r}"))
    }
}

#[test]
fn jsonl_well_formed() {
    let run = run(FIXTURE, &["--filter", "fixture::output::"]);
    let text = run.text();
    assert!(text.ends_with('\n'));
    for line in text.lines() {
        assert!(!line.is_empty(), "no blank lines");
        let v: Value = serde_json::from_str(line).expect("each line is one JSON value");
        assert!(v.is_object());
    }
    assert_eq!(
        text.lines().count(),
        1 + 4 + 1,
        "header, four tests, summary"
    );
}

/// Runs that together produce every record kind, every check kind, and a disposition.
fn broad_runs() -> Vec<support::Run> {
    let reqs = requirements_file("F-1\nF-2\nF-3\nU-9\n");
    let cases = requirements_file("TC-1\nTC-2\nTC-9\n");
    let couplings = requirements_file("DC-1\nCC-2\n");
    let dispositions = requirements_file(
        r#"{"test": "fixture::status::row4_failed_check", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#,
    );
    [
        "fixture::checks::",
        "fixture::status::",
        "fixture::det::",
        "fixture::tc::",
    ]
    .iter()
    .map(|filter| {
        run(
            FIXTURE,
            &[
                "--filter",
                filter,
                "--requirements",
                path_str(&reqs),
                "--test-cases",
                path_str(&cases),
                "--couplings",
                path_str(&couplings),
                "--dispositions",
                path_str(&dispositions),
                "--config-id",
                "C-1",
            ],
        )
    })
    .collect()
}

fn coverage_of_runs(runs: &[support::Run]) -> (BTreeSet<String>, BTreeSet<String>, bool) {
    let mut kinds = BTreeSet::new();
    let mut check_kinds = BTreeSet::new();
    let mut disposition = false;
    for r in runs.iter().flat_map(|run| run.records()) {
        kinds.insert(r["record"].as_str().unwrap().to_owned());
        for c in r["checks"].as_array().into_iter().flatten() {
            check_kinds.insert(c["kind"].as_str().unwrap().to_owned());
        }
        disposition |= r.get("disposition").is_some();
    }
    (kinds, check_kinds, disposition)
}

#[test]
fn schema_conformance() {
    let runs = broad_runs();
    for r in runs.iter().flat_map(|run| run.records()) {
        conforms(&r).unwrap();
    }
    let (kinds, check_kinds, disposition) = coverage_of_runs(&runs);
    let strings = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<BTreeSet<_>>();
    assert_eq!(
        kinds,
        strings(&[
            "coupling",
            "coverage",
            "header",
            "summary",
            "test",
            "test_case"
        ])
    );
    assert_eq!(
        check_kinds,
        strings(&["check", "fail", "near", "panics", "rel", "ulps", "verify"])
    );
    assert!(disposition, "a disposition was exercised");
}

#[test]
fn json_schema_validation() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/monarch-result-1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    let runs = broad_runs();
    let records: Vec<Value> = runs.iter().flat_map(|run| run.records()).collect();
    for r in &records {
        let errors: Vec<String> = validator.iter_errors(r).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{r}: {errors:?}");
    }
    let (kinds, check_kinds, disposition) = coverage_of_runs(&runs);
    assert_eq!(kinds.len(), 6);
    assert_eq!(check_kinds.len(), 7);
    assert!(disposition);

    // The schema is not vacuous: each of these mutations must be rejected.
    let test = records
        .iter()
        .find(|r| r["record"] == "test" && r["status"] == "pass")
        .unwrap();
    let summary = records.iter().find(|r| r["record"] == "summary").unwrap();
    let mut bad = Vec::new();
    let mut m = test.clone();
    m.as_object_mut().unwrap().remove("test_cases");
    bad.push(m);
    let mut m = test.clone();
    m["status"] = Value::from("passed");
    bad.push(m);
    let mut m = test.clone();
    m["message"] = Value::from("a pass has no message");
    bad.push(m);
    let mut m = test.clone();
    m["extra"] = Value::from(1);
    bad.push(m);
    let mut m = summary.clone();
    m["complete"] = Value::from(!m["complete"].as_bool().unwrap());
    bad.push(m);
    let header = records.iter().find(|r| r["record"] == "header").unwrap();
    let mut m = header.clone();
    m["execution"] = serde_json::json!({"kind": "board"});
    bad.push(m);
    // An ordinal past the largest a run gives (TOR-MON-306).
    let mut m = test.clone();
    m["ordinal"] = Value::from(4294967296u64);
    bad.push(m);
    // A header stating a retry, or the count as text (TOR-MON-311).
    for retries in [Value::from(1), Value::from("0")] {
        let mut m = header.clone();
        m["retries"] = retries;
        bad.push(m);
    }
    for m in &bad {
        assert!(!validator.is_valid(m), "schema accepted invalid record {m}");
    }
    let mut top = test.clone();
    top["ordinal"] = Value::from(4294967295u64);
    assert!(validator.is_valid(&top), "the largest ordinal: {top}");

    // A header written before `execution` existed still conforms (Appendix A).
    let mut old = header.clone();
    old.as_object_mut().unwrap().remove("execution");
    assert!(validator.is_valid(&old), "{old}");
}

#[test]
fn flush_before_next() {
    let partial = killed_mid_run();
    let ids: Vec<&str> = partial
        .iter()
        .filter(|r| r["record"] == "test")
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["fixture::killme::a_first"],
        "the first record was on disk while the second test ran"
    );
}

#[test]
fn summary_absent_when_killed() {
    let partial = killed_mid_run();
    assert_eq!(partial[0]["record"], "header");
    assert!(partial.iter().all(|r| r["record"] != "summary"));
}

/// Starts a run, waits until the first test's record is on disk, kills the runner.
fn killed_mid_run() -> Vec<Value> {
    let results = tmp("killed.jsonl");
    let mut child = Command::new(FIXTURE)
        .args([
            "--filter",
            "fixture::killme::",
            "--results",
            path_str(&results),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !std::fs::read_to_string(&results)
        .unwrap_or_default()
        .contains("fixture::killme::a_first")
    {
        assert!(Instant::now() < deadline, "first record never appeared");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    child.kill().unwrap();
    child.wait().unwrap();
    let text = std::fs::read_to_string(&results).unwrap();
    assert!(text.ends_with('\n'), "no partial line");
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn test_output_contained() {
    let run = run(FIXTURE, &["--filter", "fixture::output::fake_records"]);
    let kinds: Vec<String> = run
        .records()
        .iter()
        .map(|r| r["record"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(kinds, ["header", "test", "summary"]);
    assert_eq!(
        run.summary()["executed"],
        1,
        "the fake summary the test printed is not a record"
    );
    let t = run.test("fixture::output::fake_records");
    assert_eq!(
        t["stdout"]["text"],
        "{\"record\":\"summary\",\"executed\":999}\n"
    );
    assert_eq!(
        t["stderr"]["text"],
        "{\"record\":\"header\",\"schema\":\"fake\"}\n"
    );
}

#[test]
fn header_fields() {
    let run = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::output::below",
            "--config-id",
            "C-7",
            "--environment",
            "bench",
        ],
    );
    let h = run.header();
    assert_eq!(h["record"], "header");
    assert_eq!(h["schema"], "monarch-result/1");
    assert_eq!(h["monarch_version"], env!("CARGO_PKG_VERSION"));
    assert!(h["rustc_version"].as_str().unwrap().starts_with("rustc "));
    assert!(h["target"].as_str().unwrap().contains('-'));
    assert_eq!(h["host_os"], std::env::consts::OS);
    assert_eq!(h["mode"], "development");
    assert_eq!(h["config_id"], "C-7");
    assert_eq!(h["environment"], "bench");
    let t = h["started_utc"].as_str().unwrap();
    assert_eq!(t.len(), 20, "{t}");
    assert!(
        t.ends_with('Z') && &t[4..5] == "-" && &t[10..11] == "T",
        "{t}"
    );
    let listed = support::run_plain(FIXTURE, &["--list"])
        .stdout
        .lines()
        .count();
    assert_eq!(h["registered_tests"].as_u64().unwrap() as usize, listed);

    let bare = support::run(FIXTURE, &["--filter", "fixture::output::below"]).header();
    assert!(
        bare.get("config_id").is_none() && bare.get("environment").is_none(),
        "absent when not given"
    );
}

#[test]
fn test_record_fields() {
    let run = run(FIXTURE, &["--filter", "fixture::det::a_pass"]);
    let t = run.test("fixture::det::a_pass");
    assert_eq!(
        t["file"]
            .as_str()
            .map(|f| f.ends_with("src/bin/fixture.rs")),
        Some(true)
    );
    assert!(t["line"].as_u64().unwrap() > 0);
    assert_eq!(t["requirements"], serde_json::json!(["F-3"]));
    assert_eq!(t["test_type"], "normal");
    assert_eq!(t["method"], "low_level");
    assert_eq!(t["coupling"], serde_json::json!(["DC-1"]));
    assert_eq!(t["timeout_ms"], 60_000);
    assert_eq!(t["status"], "pass");
    assert!(t["duration_ms"].is_u64());
    assert_eq!(t["checks"].as_array().unwrap().len(), 1);
    assert_eq!(
        t["captures"],
        serde_json::json!([{"expression": "[1, 2, 3]", "value": "[1, 2, 3]"}])
    );
    conforms(&t).unwrap();
}

#[test]
fn summary_last() {
    let run = run(FIXTURE, &["--filter", "fixture::status::"]);
    let s = run.summary();
    assert_eq!(s["record"], "summary");
    assert_eq!(s["executed"], 9);
    assert_eq!(
        s["counts"],
        serde_json::json!({"pass": 1, "fail": 2, "panic": 2, "timeout": 1, "crash": 3})
    );
}

fn output_run() -> support::Run {
    run(FIXTURE, &["--filter", "fixture::output::"])
}

#[test]
fn output_below_limit() {
    let t = output_run().test("fixture::output::below_limit");
    assert_eq!(
        t["stdout"],
        serde_json::json!({"text": "hello out", "truncated": false})
    );
    assert_eq!(
        t["stderr"],
        serde_json::json!({"text": "hello err", "truncated": false})
    );
}

#[test]
fn output_at_limit() {
    let t = output_run().test("fixture::output::at_limit");
    assert_eq!(t["stdout"]["text"].as_str().unwrap(), "a".repeat(65_536));
    assert_eq!(t["stdout"]["truncated"], false);
}

#[test]
fn output_truncated() {
    let t = output_run().test("fixture::output::over_limit");
    assert_eq!(t["stdout"]["text"].as_str().unwrap(), "b".repeat(65_536));
    assert_eq!(t["stdout"]["truncated"], true);
    assert_eq!(t["stderr"]["text"].as_str().unwrap(), "c".repeat(65_536));
    assert_eq!(t["stderr"]["truncated"], true);
    assert_eq!(
        t["status"], "pass",
        "a test whose output was cut still completed"
    );
}

#[test]
fn output_invalid_utf8() {
    let r = run(FIXTURE, &["--filter", "fixture::robust::invalid_utf8"]);
    let t = r.test("fixture::robust::invalid_utf8");
    assert_eq!(t["stdout"]["text"], "\u{FFFD}\u{FFFD}ok");
    conforms(&t).unwrap();
}

/// a results path that is a symbolic link to a
/// file not there yet is written through the link.
#[test]
fn results_through_a_dangling_link() {
    let target = support::tmp("linked-results.jsonl");
    let link = support::tmp("results-link.jsonl");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let mut cmd = support::command(support::FIXTURE);
    cmd.args(["--filter", "fixture::order::a10", "--results"])
        .arg(&link);
    let r = support::finish(&mut cmd, target.clone());
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(
        std::fs::read_to_string(&target)
            .unwrap()
            .contains("\"summary\"")
    );
}

/// TOR-MON-304: a refused run removes only what it created:
/// the file it made through the caller's dangling link goes, the link stays,
/// and an output that was there keeps its contents.
#[test]
fn refused_run_removes_only_what_it_created() {
    let target = support::tmp("linked-results.jsonl");
    let link = support::tmp("results-link.jsonl");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let unopenable = support::tmp("missing-dir").join("junit.xml");
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::order::a10",
            "--results",
            path_str(&link),
            "--junit",
            path_str(&unopenable),
        ],
    );
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "the caller's link is kept"
    );
    assert!(
        !target.exists(),
        "the file this run made through it is removed"
    );

    // a chain of dangling links: both links stay, the file at the end goes
    let end = support::tmp("chained-results.jsonl");
    let middle = support::tmp("results-link-2.jsonl");
    let first = support::tmp("results-link-1.jsonl");
    std::os::unix::fs::symlink(&end, &middle).unwrap();
    std::os::unix::fs::symlink(&middle, &first).unwrap();
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::order::a10",
            "--results",
            path_str(&first),
            "--junit",
            path_str(&unopenable),
        ],
    );
    assert_eq!(r.code, 2, "{}", r.stderr);
    for link in [&first, &middle] {
        assert!(
            std::fs::symlink_metadata(link)
                .unwrap()
                .file_type()
                .is_symlink(),
            "{link:?} is kept"
        );
    }
    assert!(
        !end.exists(),
        "the file this run made at the chain's end is removed"
    );

    let existing = support::tmp("existing-results.jsonl");
    std::fs::write(&existing, "keep\n").unwrap();
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::order::a10",
            "--results",
            path_str(&existing),
            "--junit",
            path_str(&unopenable),
        ],
    );
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert_eq!(
        std::fs::read_to_string(&existing).unwrap(),
        "keep\n",
        "an output that was there is untouched"
    );
}

/// TOR-MON-304: an output with the longest name a directory
/// entry can have is removed when the run is refused, and nothing of the
/// rollback is left beside it.
#[test]
fn refused_run_removes_a_long_named_output() {
    let dir = support::tmp("long-named");
    std::fs::create_dir(&dir).unwrap();
    let results = dir.join(format!("{}.jsonl", "r".repeat(249)));
    assert_eq!(results.file_name().unwrap().len(), 255);
    let unopenable = support::tmp("missing-dir").join("junit.xml");
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::order::a10",
            "--results",
            path_str(&results),
            "--junit",
            path_str(&unopenable),
        ],
    );
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(!r.stderr.contains("left in place"), "{}", r.stderr);
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert!(left.is_empty(), "nothing is left: {left:?}");
}
