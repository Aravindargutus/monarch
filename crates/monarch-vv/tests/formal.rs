//! TOR-MON-090 through 095: formal runs.

mod support;

use std::path::PathBuf;

use std::path::Path;
use std::sync::OnceLock;

use support::{FORMAL, clean_repo, config_error, path_str, requirements_file, run_plain_in, tmp};

/// Formal runs need a clean source revision (TOR-MON-096); they run in one.
fn clean() -> &'static Path {
    static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
    DIR.get_or_init(clean_repo)
}

fn run_plain(bin: &str, args: &[&str]) -> support::Run {
    run_plain_in(bin, args, clean())
}

struct Args {
    reqs: PathBuf,
    cases: PathBuf,
    results: PathBuf,
}

impl Args {
    fn new() -> Self {
        Args {
            reqs: requirements_file("FF-1\nFF-2\n"),
            cases: requirements_file("FT-1\nFT-2\nFT-3\n"),
            results: tmp("formal.jsonl"),
        }
    }

    /// A complete formal invocation with `drop` options removed and `extra` appended.
    fn build<'a>(&'a self, drop: &[&str], extra: &[&'a str]) -> Vec<&'a str> {
        let mut args = vec!["--formal"];
        for (name, value) in [
            ("--requirements", path_str(&self.reqs)),
            ("--test-cases", path_str(&self.cases)),
            ("--config-id", "FCS-1.2"),
            ("--environment", "bench-3"),
            ("--results", path_str(&self.results)),
        ] {
            if !drop.contains(&name) {
                args.extend([name, value]);
            }
        }
        args.extend(extra);
        args
    }
}

#[test]
fn requires_requirements() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--requirements"], &[])),
        "TOR-MON-090",
    );
    assert!(
        !a.results.exists(),
        "nothing written on a configuration error"
    );
}

#[test]
fn requires_config_id() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--config-id"], &[])),
        "TOR-MON-091",
    );
}

#[test]
fn rejects_blank_config_id() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--config-id"], &["--config-id", "   "])),
        "TOR-MON-091",
    );
}

#[test]
fn requires_environment() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--environment"], &[])),
        "TOR-MON-092",
    );
}

#[test]
fn rejects_blank_environment() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--environment"], &["--environment="])),
        "TOR-MON-092",
    );
}

#[test]
fn requires_results() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--results"], &[])),
        "TOR-MON-093",
    );
}

#[test]
fn rejects_filter() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&[], &["--filter", "first"])),
        "TOR-MON-094",
    );
}

#[test]
fn all_tests_executed() {
    let a = Args::new();
    let r = run_plain(FORMAL, &a.build(&[], &[]));
    assert_eq!(r.code, 0, "{}", r.stderr);
    let r = support::Run {
        results: a.results.clone(),
        ..r
    };
    let h = r.header();
    assert_eq!(h["mode"], "formal");
    assert_eq!(h["config_id"], "FCS-1.2");
    assert_eq!(h["environment"], "bench-3");
    assert_eq!(h["registered_tests"], 3);
    assert_eq!(r.summary()["executed"], 3);
    assert_eq!(
        r.test_ids(),
        [
            "fixture_formal::first",
            "fixture_formal::second",
            "fixture_formal::third"
        ]
    );
    assert_eq!(r.kind("coverage").len(), 2);
    assert_eq!(r.kind("test_case").len(), 3);
    assert_eq!(r.summary()["complete"], true);
}

#[test]
fn requires_test_cases() {
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&["--test-cases"], &[])),
        "TOR-MON-124",
    );
}

#[test]
fn rejects_test_without_test_case() {
    let reqs = requirements_file("F-1\nF-2\nF-3\n");
    let cases = requirements_file("TC-1\nTC-2\n");
    let results = tmp("formal-main.jsonl");
    let r = run_plain(
        support::FIXTURE,
        &[
            "--formal",
            "--requirements",
            path_str(&reqs),
            "--test-cases",
            path_str(&cases),
            "--config-id",
            "C",
            "--environment",
            "E",
            "--results",
            path_str(&results),
        ],
    );
    config_error(&r, "TOR-MON-125");
    assert!(
        r.stderr.contains("fixture::status::row6_pass cites none"),
        "{}",
        r.stderr
    );
    assert!(
        !r.stderr.contains("fixture::tc::one cites none"),
        "tests with test cases pass the rule"
    );
}

#[test]
fn rejects_modified_tree() {
    let a = Args::new();
    let repo = clean_repo();
    std::fs::write(repo.join("a.txt"), "changed\n").unwrap();
    let r = run_plain_in(FORMAL, &a.build(&[], &[]), &repo);
    config_error(&r, "TOR-MON-096");
    assert!(r.stderr.contains("uncommitted changes"), "{}", r.stderr);
}

#[test]
fn rejects_no_revision() {
    let a = Args::new();
    let dir = tmp("no-repo");
    std::fs::create_dir_all(&dir).unwrap();
    let mut cmd = support::command(FORMAL);
    cmd.current_dir(&dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .args(a.build(&[], &[]));
    let r = support::finish(&mut cmd, std::path::PathBuf::new());
    config_error(&r, "TOR-MON-096");
    assert!(r.stderr.contains("none is available"), "{}", r.stderr);
}

#[test]
fn rejects_other_selection_options() {
    for extra in [["--skip", "x"], ["--tag", "x"], ["--skip-tag", "x"]] {
        let a = Args::new();
        config_error(&run_plain(FORMAL, &a.build(&[], &extra)), "TOR-MON-094");
    }
    let a = Args::new();
    config_error(
        &run_plain(FORMAL, &a.build(&[], &["--ignored"])),
        "TOR-MON-094",
    );
    // Also when listing or writing an inventory, which return early.
    let inventory = tmp("formal-ignored-inventory.jsonl");
    for extra in [
        vec!["--ignored", "--list"],
        vec!["--ignored", "--inventory", path_str(&inventory)],
    ] {
        let a = Args::new();
        config_error(&run_plain(FORMAL, &a.build(&[], &extra)), "TOR-MON-094");
    }
    assert!(!inventory.exists(), "no inventory written");
}
