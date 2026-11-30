//! TOR-MON-110: repeat runs produce identical results apart from time fields.

mod support;

use serde_json::Value;
use support::{FIXTURE, path_str, requirements_file, run};

fn masked(run: &support::Run) -> Vec<Value> {
    run.records()
        .into_iter()
        .map(|mut r| {
            let obj = r.as_object_mut().unwrap();
            obj.remove("started_utc");
            obj.remove("finished_utc");
            obj.remove("duration_ms");
            r
        })
        .collect()
}

#[test]
fn repeat_run_identical() {
    let reqs = requirements_file("F-1\nF-2\nF-3\n");
    let args = [
        "--filter",
        "fixture::det::",
        "--requirements",
        path_str(&reqs),
        "--config-id",
        "C-1",
    ];
    let first = run(FIXTURE, &args);
    let second = run(FIXTURE, &args);
    assert_eq!(first.records().len(), 1 + 4 + 3 + 1);
    let statuses: Vec<Value> = first
        .kind("test")
        .iter()
        .map(|t| t["status"].clone())
        .collect();
    assert_eq!(
        statuses,
        ["pass", "fail", "panic", "pass"],
        "the set covers several statuses"
    );
    assert_eq!(masked(&first), masked(&second));
    assert_eq!(first.code, second.code);
}

/// TOR-MON-110 with `--coverage-profiles`: the same directory, made anew for
/// each run, and only the profile's file, size and digest differ.
#[test]
fn repeat_run_identical_with_coverage_profiles() {
    let dir = support::tmp("profiles");
    let args = [
        "--filter",
        "fixture::det::",
        "--coverage-profiles",
        path_str(&dir),
    ];
    let first = run(FIXTURE, &args);
    std::fs::remove_dir_all(&dir).unwrap();
    let second = run(FIXTURE, &args);
    let without_profile_identity = |run: &support::Run| -> Vec<Value> {
        masked(run)
            .into_iter()
            .map(|mut r| {
                if let Some(p) = r.get_mut("coverage_profile").and_then(Value::as_object_mut) {
                    assert!(p.contains_key("file"));
                    for field in ["file", "bytes", "sha256"] {
                        p.remove(field);
                    }
                }
                r
            })
            .collect()
    };
    assert!(
        first
            .kind("test")
            .iter()
            .all(|t| t.get("coverage_profile").is_some())
    );
    assert_eq!(
        without_profile_identity(&first),
        without_profile_identity(&second)
    );
    assert_ne!(
        masked(&first),
        masked(&second),
        "the profile's file name carries the process identifier"
    );
    assert_eq!(first.code, second.code);
}

/// TOR-MON-110 with profiles collected: the instrumented fixture, with its
/// output made deterministic, run twice into the same directory, made anew.
/// Both tests carry a collected profile in both runs, and the records
/// differ only in the profiles' file, size and digest.
#[test]
fn repeat_run_identical_with_collected_profiles() {
    let dir = support::tmp("profiles");
    let ids = [
        "fixture_coverage::prof::a_pass",
        "fixture_coverage::prof::b_fail",
    ];
    let args = [
        "--filter",
        ids[0],
        "--filter",
        ids[1],
        "--coverage-profiles",
        path_str(&dir),
    ];
    let once = || {
        let results = support::tmp("results.jsonl");
        let mut cmd = support::command(support::instrumented());
        cmd.env("LLVM_PROFILE_FILE", support::own_profiles())
            .env("MONARCH_VV_QUIET", "1")
            .args(args)
            .arg("--results")
            .arg(&results);
        support::finish(&mut cmd, results)
    };
    let first = once();
    std::fs::remove_dir_all(&dir).unwrap();
    let second = once();
    for run in [&first, &second] {
        assert_eq!(run.test_ids(), ids);
        for id in ids {
            assert_eq!(
                run.test(id)["coverage_profile"]["state"],
                "collected",
                "{id}"
            );
        }
    }
    let exempt = |run: &support::Run| -> Vec<Value> {
        masked(run)
            .into_iter()
            .map(|mut r| {
                if let Some(p) = r.get_mut("coverage_profile").and_then(Value::as_object_mut) {
                    for field in ["file", "bytes", "sha256"] {
                        p.remove(field);
                    }
                }
                r
            })
            .collect()
    };
    assert_eq!(exempt(&first), exempt(&second));
    assert_eq!(first.code, second.code);
}
