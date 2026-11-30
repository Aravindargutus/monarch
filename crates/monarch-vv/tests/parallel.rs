//! TOR-MON-190 through 194 and the parallel case of TOR-MON-072.

mod support;

use serde_json::Value;
use support::{FIXTURE, Run, config_error, path_str, requirements_file, run};

/// The largest number of the run's tests that were executing at one instant.
fn max_concurrency(run: &Run) -> usize {
    let mut events: Vec<(u128, i32)> = Vec::new();
    for t in run.kind("test") {
        let out = t["stdout"]["text"].as_str().unwrap();
        let field = |name: &str| -> u128 {
            out.split_whitespace()
                .find_map(|w| w.strip_prefix(name))
                .unwrap_or_else(|| panic!("no {name} in {out:?}"))
                .parse()
                .unwrap()
        };
        events.push((field("start="), 1));
        events.push((field("end="), -1));
    }
    events.sort_by_key(|&(t, d)| (t, d));
    let (mut now, mut max) = (0i32, 0i32);
    for (_, d) in events {
        now += d;
        max = max.max(now);
    }
    max as usize
}

fn par(jobs: Option<&str>) -> Run {
    let mut args = vec!["--filter", "fixture::par::"];
    if let Some(j) = jobs {
        args.extend(["--jobs", j]);
    }
    let r = run(FIXTURE, &args);
    assert_eq!(r.code, 0, "{}", r.stderr);
    r
}

#[test]
fn at_most_n_at_once() {
    let n = max_concurrency(&par(Some("2")));
    assert!(n <= 2, "{n} tests ran at once with --jobs 2");
}

#[test]
fn slots_kept_busy() {
    assert_eq!(
        max_concurrency(&par(Some("4"))),
        4,
        "four slots, four tests: all ran together"
    );
    assert_eq!(max_concurrency(&par(Some("2"))), 2);
}

#[test]
fn default_one_at_a_time() {
    assert_eq!(max_concurrency(&par(None)), 1);
}

#[test]
fn jobs_invalid() {
    for bad in ["0", "1025", "-1", "two", "1.5"] {
        config_error(&run(FIXTURE, &["--jobs", bad]), "TOR-MON-193");
    }
}

#[test]
fn records_in_execution_order() {
    let r = par(Some("4"));
    assert_eq!(
        r.test_ids(),
        [
            "fixture::par::p1",
            "fixture::par::p2",
            "fixture::par::p3",
            "fixture::par::p4"
        ],
        "p4 finishes first, but records follow execution order"
    );
    let console: Vec<&str> = r
        .stdout
        .lines()
        .filter(|l| l.contains("fixture::par::"))
        .collect();
    assert!(
        console[0].contains("p1") && console[3].contains("p4"),
        "{console:?}"
    );
}

fn masked(run: &Run) -> Vec<Value> {
    run.records()
        .into_iter()
        .map(|mut r| {
            let o = r.as_object_mut().unwrap();
            for f in ["started_utc", "finished_utc", "duration_ms"] {
                o.remove(f);
            }
            r
        })
        .collect()
}

#[test]
fn results_independent_of_jobs() {
    let reqs = requirements_file("F-1\nF-2\nF-3\n");
    let base = [
        "--filter",
        "fixture::det::",
        "--requirements",
        path_str(&reqs),
    ];
    let one = run(FIXTURE, &base);
    let mut four_args = base.to_vec();
    four_args.extend(["--jobs", "4"]);
    let four = run(FIXTURE, &four_args);
    assert_eq!(masked(&one), masked(&four));
}

#[test]
fn crashes_under_parallelism() {
    let one = run(FIXTURE, &["--filter", "fixture::status::*"]);
    let eight = run(FIXTURE, &["--filter", "fixture::status::*", "--jobs", "8"]);
    assert_eq!(one.code, eight.code);
    assert_eq!(
        masked(&one),
        masked(&eight),
        "timeouts, aborts, and signals do not disturb order or content"
    );
}
