//! Verification cases for TOR-MON-030, 031, 035, and 037.

mod common;

use std::cell::RefCell;

use common::{find, ids_with_prefix};
use monarch_test::prelude::*;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(s: impl Into<String>) {
    LOG.with(|l| l.borrow_mut().push(s.into()));
}

fn run(id: &str) -> Vec<String> {
    LOG.with(|l| l.borrow_mut().clear());
    (find(id).run)();
    LOG.with(|l| l.borrow().clone())
}

#[monarch_test(req = ["LLR-SEC-001"], test_type = Robustness, method = Swi, coupling = ["CC-9"], test_cases = ["TC-S"], timeout_ms = 250)]
fn shared_setup() {
    let mut state = vec!["setup"];
    log("before");
    section!("first", {
        state.push("first");
        log(format!("first sees {state:?}"));
    });
    section!("second", {
        state.push("second");
        log(format!("second sees {state:?}"));
    });
    log(format!("after sees {state:?}"));
}

#[monarch_test(req = ["LLR-SEC-002"], test_type = Normal, method = LowLevel)]
fn nested() {
    log("root");
    section!("a", {
        log("a");
        section!("a1", {
            log("a1");
            section!("x", { log("x") });
            section!("y", { log("y") });
            log("a1 tail");
        });
        section!("a2", { log("a2") });
        log("a tail");
    });
    section!("b", { log("b") });
    log("root tail");
}

#[test]
fn one_test_per_leaf() {
    assert_eq!(
        ids_with_prefix("sections::shared_setup"),
        [
            "sections::shared_setup::first",
            "sections::shared_setup::second"
        ]
    );
    assert_eq!(
        ids_with_prefix("sections::nested"),
        [
            "sections::nested::a::a1::x",
            "sections::nested::a::a1::y",
            "sections::nested::a::a2",
            "sections::nested::b",
        ]
    );
}

#[test]
fn sibling_isolation() {
    assert_eq!(
        run("sections::shared_setup::second"),
        [
            "before",
            r#"second sees ["setup", "second"]"#,
            r#"after sees ["setup", "second"]"#,
        ]
    );
}

#[test]
fn statements_after_section() {
    assert_eq!(
        run("sections::shared_setup::first"),
        [
            "before",
            r#"first sees ["setup", "first"]"#,
            r#"after sees ["setup", "first"]"#,
        ]
    );
}

#[test]
fn three_levels() {
    assert_eq!(
        run("sections::nested::a::a1::y"),
        ["root", "a", "a1", "y", "a1 tail", "a tail", "root tail"]
    );
    assert_eq!(
        run("sections::nested::a::a2"),
        ["root", "a", "a2", "a tail", "root tail"]
    );
    assert_eq!(run("sections::nested::b"), ["root", "b", "root tail"]);
}

#[test]
fn identity() {
    for id in [
        "sections::nested::a::a1::x",
        "sections::shared_setup::first",
    ] {
        assert_eq!(find(id).id, id);
    }
}

#[test]
fn metadata_inherited() {
    for leaf in ["first", "second"] {
        let t = find(&format!("sections::shared_setup::{leaf}"));
        assert_eq!(t.requirements, ["LLR-SEC-001"]);
        assert_eq!(t.test_type, TestType::Robustness);
        assert_eq!(t.method, TestMethod::Swi);
        assert_eq!(t.coupling, ["CC-9"]);
        assert_eq!(t.test_cases, ["TC-S"]);
        assert_eq!(t.timeout_ms, Some(250));
    }
}
