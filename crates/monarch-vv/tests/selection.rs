//! TOR-MON-105 and 200 through 206: test selection.

mod support;

use serde_json::json;
use support::{FIXTURE, path_str, run, run_plain, tmp};

fn ids(args: &[&str]) -> Vec<String> {
    let r = run(FIXTURE, args);
    assert_eq!(r.code, 0, "{}", r.stderr);
    r.test_ids()
}

const SEL: &str = "fixture::sel::*";

#[test]
fn glob_star() {
    assert_eq!(
        ids(&["--filter", "fixture::sel::*a"]),
        [
            "fixture::sel::alpha",
            "fixture::sel::beta",
            "fixture::sel::delta",
            "fixture::sel::gamma"
        ],
        "a pattern with * must match the whole identity, so zeta::left and epsilon::one do not"
    );
    assert_eq!(
        ids(&["--filter", "*::sel::eps*::two"]),
        ["fixture::sel::epsilon::two"]
    );
}

#[test]
fn glob_question() {
    assert_eq!(
        ids(&["--filter", "fixture::order::a?"]),
        ["fixture::order::a2"]
    );
    assert_eq!(
        ids(&["--filter", "fixture::order::a??"]),
        ["fixture::order::a10", "fixture::order::a_1"]
    );
}

#[test]
fn substring_without_wildcards() {
    assert_eq!(
        ids(&["--filter", "sel::e"]),
        ["fixture::sel::epsilon::one", "fixture::sel::epsilon::two"],
        "no wildcard: the identity contains the pattern"
    );
}

#[test]
fn several_filters() {
    assert_eq!(
        ids(&[
            "--filter",
            "fixture::sel::alpha",
            "--filter",
            "fixture::sel::gamma"
        ]),
        ["fixture::sel::alpha", "fixture::sel::gamma"]
    );
}

#[test]
fn skip() {
    assert_eq!(
        ids(&[
            "--filter",
            SEL,
            "--skip",
            "*::epsilon::*",
            "--skip",
            "*zeta*"
        ]),
        [
            "fixture::sel::alpha",
            "fixture::sel::beta",
            "fixture::sel::delta",
            "fixture::sel::gamma"
        ]
    );
}

#[test]
fn tag() {
    assert_eq!(
        ids(&["--tag", "nav"]),
        [
            "fixture::sel::beta",
            "fixture::sel::delta",
            "fixture::sel::epsilon::one",
            "fixture::sel::epsilon::two"
        ]
    );
    assert_eq!(
        ids(&["--tag", "slow", "--tag", "quick"]),
        [
            "fixture::sel::alpha",
            "fixture::sel::beta",
            "fixture::sel::zeta::left",
            "fixture::sel::zeta::right"
        ],
        "any of the given tags"
    );
}

#[test]
fn skip_tag() {
    assert_eq!(
        ids(&["--filter", SEL, "--skip-tag", "nav", "--skip-tag", "quick"]),
        ["fixture::sel::gamma"]
    );
}

#[test]
fn combined() {
    assert_eq!(
        ids(&[
            "--filter",
            SEL,
            "--tag",
            "nav",
            "--skip-tag",
            "slow",
            "--skip",
            "*::two"
        ]),
        ["fixture::sel::delta", "fixture::sel::epsilon::one"],
        "every option applies; exclusions win"
    );
}

#[test]
fn tags_recorded() {
    let r = run(FIXTURE, &["--filter", "fixture::sel::beta"]);
    assert_eq!(r.test("fixture::sel::beta")["tags"], json!(["slow", "nav"]));
    let inventory = tmp("inv.jsonl");
    run_plain(FIXTURE, &["--inventory", path_str(&inventory)]);
    let text = std::fs::read_to_string(&inventory).unwrap();
    let beta = text
        .lines()
        .find(|l| l.contains("\"fixture::sel::beta\""))
        .unwrap();
    let beta: serde_json::Value = serde_json::from_str(beta).unwrap();
    assert_eq!(beta["tags"], json!(["slow", "nav"]));
    let junit = tmp("sel.xml");
    run(
        FIXTURE,
        &[
            "--filter",
            "fixture::sel::beta",
            "--junit",
            path_str(&junit),
        ],
    );
    let xml = std::fs::read_to_string(&junit).unwrap();
    assert!(
        xml.contains(r#"<property name="tag" value="slow"/>"#)
            && xml.contains(r#"<property name="tag" value="nav"/>"#)
    );
}

#[test]
fn tags_inherited() {
    let r = run(FIXTURE, &["--filter", SEL]);
    for id in ["fixture::sel::epsilon::one", "fixture::sel::epsilon::two"] {
        assert_eq!(r.test(id)["tags"], json!(["nav"]), "{id}");
    }
    for id in ["fixture::sel::zeta::left", "fixture::sel::zeta::right"] {
        assert_eq!(r.test(id)["tags"], json!(["quick"]), "{id}");
    }
}
