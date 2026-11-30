//! TOR-MON-170 through 177: the JUnit XML view.

mod support;

use std::sync::OnceLock;

use sha2::{Digest, Sha256};
use support::{FIXTURE, config_error, path_str, requirements_file, run, run_plain, tmp};

struct JunitRun {
    xml: String,
    results_sha256: String,
    summary: serde_json::Value,
}

fn junit(filter: &str, extra: &[&str]) -> JunitRun {
    let path = tmp("junit.xml");
    let mut args = vec!["--filter", filter, "--junit", path_str(&path)];
    args.extend(extra);
    let r = run(FIXTURE, &args);
    JunitRun {
        xml: std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("no JUnit file: {e}; {}", r.stderr)),
        results_sha256: Sha256::digest(std::fs::read(&r.results).unwrap())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        summary: r.summary(),
    }
}

fn status_run() -> &'static JunitRun {
    static RUN: OnceLock<JunitRun> = OnceLock::new();
    RUN.get_or_init(|| {
        let disp = requirements_file(
            r#"{"test": "fixture::status::row4_failed_check", "explanation": "known", "reviewer": "r", "date": "2026-11-27", "problem_report": "PR-9"}"#,
        );
        junit("fixture::status::", &["--dispositions", path_str(&disp)])
    })
}

fn doc(xml: &str) -> roxmltree::Document<'_> {
    roxmltree::Document::parse(xml).expect("well-formed XML")
}

fn case<'a>(d: &'a roxmltree::Document<'a>, name: &str) -> roxmltree::Node<'a, 'a> {
    d.descendants()
        .find(|n| n.has_tag_name("testcase") && n.attribute("name") == Some(name))
        .unwrap_or_else(|| panic!("no testcase {name}"))
}

fn props(node: roxmltree::Node, name: &str) -> Vec<String> {
    node.children()
        .filter(|c| c.has_tag_name("properties"))
        .flat_map(|p| p.children())
        .filter(|p| p.has_tag_name("property") && p.attribute("name") == Some(name))
        .map(|p| p.attribute("value").unwrap().to_owned())
        .collect()
}

#[test]
fn written_after_run() {
    let run = status_run();
    let d = doc(&run.xml);
    let listed: Vec<String> = run_plain(FIXTURE, &["--list"])
        .stdout
        .lines()
        .map(str::to_owned)
        .collect();
    let names: Vec<&str> = d
        .descendants()
        .filter(|n| n.has_tag_name("testcase"))
        .map(|n| n.attribute("name").unwrap())
        .collect();
    assert_eq!(
        names, listed,
        "one testcase per registered test, in execution order"
    );
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(
        props(suite, "results_sha256"),
        std::slice::from_ref(&run.results_sha256),
        "derived from the completed results file"
    );
}

#[test]
fn well_formed_with_hostile_output() {
    let run = junit("fixture::hostile::", &[]);
    let d = doc(&run.xml);
    let c = case(&d, "fixture::hostile::output");
    let out = c
        .children()
        .find(|n| n.has_tag_name("system-out"))
        .unwrap()
        .text()
        .unwrap();
    assert!(out.contains("ctl:\u{FFFD}\u{FFFD}[31m"), "{out:?}");
    assert!(
        out.contains("end:]]> tag:<a href=\"x\">&amp;"),
        "markup round-trips as text: {out:?}"
    );
    assert!(out.contains("nonchar:\u{FFFD}"));
    let err = c
        .children()
        .find(|n| n.has_tag_name("system-err"))
        .unwrap()
        .text()
        .unwrap();
    assert_eq!(err, "bell:\u{FFFD} quote:\"'");
    let failure = c.children().find(|n| n.has_tag_name("failure")).unwrap();
    assert!(
        failure
            .text()
            .unwrap()
            .contains("[message with <xml> & \"quotes\" and \u{FFFD} control]")
    );
}

#[test]
fn suite_fields() {
    let run = status_run();
    let d = doc(&run.xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    let listed = run_plain(FIXTURE, &["--list"]).stdout.lines().count();
    let c = &run.summary["counts"];
    assert_eq!(
        suite.attribute("tests").unwrap().parse::<usize>().unwrap(),
        listed
    );
    assert_eq!(suite.attribute("failures").unwrap(), c["fail"].to_string());
    let errors = c["panic"].as_u64().unwrap()
        + c["timeout"].as_u64().unwrap()
        + c["crash"].as_u64().unwrap();
    assert_eq!(suite.attribute("errors").unwrap(), errors.to_string());
    assert_eq!(
        suite.attribute("skipped").unwrap(),
        run.summary["not_executed"]
            .as_array()
            .unwrap()
            .len()
            .to_string()
    );
    assert!(suite.attribute("time").unwrap().parse::<f64>().unwrap() > 0.0);
    for name in [
        "monarch_version",
        "rustc_version",
        "target",
        "host_os",
        "mode",
        "started_utc",
        "finished_utc",
        "verdict",
        "executable.path",
        "executable.sha256",
        "operator.name",
        "operator.source",
        "revision.available",
        "input.0.role",
        "input.0.sha256",
        "results_sha256",
    ] {
        assert_eq!(props(suite, name).len(), 1, "suite property {name}");
    }
    assert_eq!(props(suite, "verdict"), ["fail"]);
}

#[test]
fn testcase_fields() {
    let cases = requirements_file("TC-1\nTC-2\n");
    let run = junit("fixture::tc::", &["--test-cases", path_str(&cases)]);
    let d = doc(&run.xml);
    let c = case(&d, "fixture::tc::two");
    assert_eq!(c.attribute("classname"), Some("fixture::tc"));
    assert!(c.attribute("file").unwrap().ends_with("src/bin/fixture.rs"));
    assert!(c.attribute("line").unwrap().parse::<u32>().unwrap() > 0);
    assert!(c.attribute("time").unwrap().contains('.'));
    assert_eq!(props(c, "requirement"), ["F-1"]);
    assert_eq!(props(c, "test_case"), ["TC-1", "TC-2"]);
    assert_eq!(props(c, "test_type"), ["normal"]);
    assert_eq!(props(c, "method"), ["low_level"]);
    assert_eq!(props(c, "timeout_ms"), ["60000"]);
    assert_eq!(props(c, "status"), ["fail"]);

    let det = junit("fixture::det::a_pass", &[]);
    let d = doc(&det.xml);
    assert_eq!(
        props(case(&d, "fixture::det::a_pass"), "coupling"),
        ["DC-1"]
    );

    let s = status_run();
    let d = doc(&s.xml);
    let row4 = case(&d, "fixture::status::row4_failed_check");
    assert_eq!(props(row4, "disposition.problem_report"), ["PR-9"]);
    assert_eq!(props(row4, "disposition.reviewer"), ["r"]);
}

/// an `expect_crash` test that fails without a failed check (it ended
/// normally, or its stderr lacked the text) carries its status message in
/// `failure`, not "no check was executed".
#[test]
fn failure_carries_the_status_message() {
    let path = tmp("junit-death.xml");
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::death::completes",
            "--filter",
            "fixture::death::stderr_mismatch",
            "--junit",
            path_str(&path),
        ],
    );
    let xml = std::fs::read_to_string(&path).unwrap();
    let d = doc(&xml);
    for (name, says) in [
        (
            "fixture::death::completes",
            "expected the test to end abnormally",
        ),
        (
            "fixture::death::stderr_mismatch",
            "stderr does not contain `other text`",
        ),
    ] {
        let record = r.test(name);
        assert_eq!(record["status"], "fail", "{name}");
        let message = record["message"].as_str().unwrap();
        assert!(message.contains(says), "{name}: {message}");
        let failure = case(&d, name)
            .children()
            .find(|n| n.has_tag_name("failure"))
            .unwrap();
        assert_eq!(failure.attribute("message"), Some(message), "{name}");
        assert!(failure.text().unwrap().starts_with(message), "{name}");
    }
}

#[test]
fn status_mapping() {
    let d = doc(&status_run().xml);
    let child = |name: &str, tag: &str| case(&d, name).children().find(|n| n.has_tag_name(tag));
    let failure = child("fixture::status::row4_failed_check", "failure").unwrap();
    assert_eq!(failure.attribute("type"), Some("fail"));
    assert!(
        failure.text().unwrap().contains("check 1 == 2 [1 == 2]"),
        "{:?}",
        failure.text()
    );
    assert_eq!(
        child("fixture::status::row5_no_checks", "failure")
            .unwrap()
            .attribute("message"),
        Some("no check was executed")
    );
    for (name, kind) in [
        ("fixture::status::row3_panic", "panic"),
        ("fixture::status::row1_timeout", "timeout"),
        ("fixture::status::row2_abort", "crash"),
        ("fixture::status::row2_signal", "crash"),
    ] {
        let e = child(name, "error").unwrap_or_else(|| panic!("{name} has no error"));
        assert_eq!(e.attribute("type"), Some(kind), "{name}");
        assert!(!e.attribute("message").unwrap().is_empty());
        assert!(child(name, "failure").is_none());
    }
    let pass = "fixture::status::row6_pass";
    assert!(
        child(pass, "failure").is_none()
            && child(pass, "error").is_none()
            && child(pass, "skipped").is_none()
    );
}

#[test]
fn not_executed_skipped() {
    let d = doc(&status_run().xml);
    let skipped = case(&d, "fixture::order::alpha");
    assert!(skipped.children().any(|n| n.has_tag_name("skipped")));
    let untested = case(&d, "fixture::tc::two");
    assert!(untested.children().any(|n| n.has_tag_name("skipped")));
    assert_eq!(props(untested, "requirement"), ["F-1"]);
    assert_eq!(
        props(untested, "test_case"),
        ["TC-1", "TC-2"],
        "trace data of a skipped test"
    );
    assert_eq!(props(untested, "method"), ["low_level"]);
    assert!(
        props(untested, "status").is_empty(),
        "no status: it did not run"
    );
    assert!(
        case(&d, "fixture::status::row6_pass")
            .children()
            .all(|n| !n.has_tag_name("skipped"))
    );
}

#[test]
fn output_streams() {
    let run = junit("fixture::output::", &[]);
    let d = doc(&run.xml);
    let text = |name: &str, tag: &str| {
        case(&d, name)
            .children()
            .find(|n| n.has_tag_name(tag))
            .and_then(|n| n.text())
            .unwrap_or("")
            .to_owned()
    };
    assert_eq!(
        text("fixture::output::below_limit", "system-out"),
        "hello out"
    );
    assert_eq!(
        text("fixture::output::below_limit", "system-err"),
        "hello err"
    );
    let over = text("fixture::output::over_limit", "system-out");
    assert!(over.starts_with(&"b".repeat(65_536)));
    assert!(over.ends_with("[monarch: output truncated at 65536 bytes]"));
}

#[test]
fn path_unwritable() {
    let path = tmp("no-such-dir").join("junit.xml");
    let r = run(
        FIXTURE,
        &["--filter", "fixture::cov::one", "--junit", path_str(&path)],
    );
    config_error(&r, "TOR-MON-177");
    assert!(!r.results_exist(), "nothing written");
}

#[test]
fn test_case_listing() {
    let cases = requirements_file("TC-1\nTC-2\nTC-9\n");
    let run = junit("fixture::tc::", &["--test-cases", path_str(&cases)]);
    let d = doc(&run.xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(props(suite, "test_case.0.id"), ["TC-1"]);
    assert_eq!(
        props(suite, "test_case.0.test"),
        ["fixture::tc::one", "fixture::tc::two"]
    );
    assert_eq!(
        props(suite, "test_case.0.counts"),
        ["pass=1 fail=1 panic=0 timeout=0 crash=0"]
    );
    assert_eq!(props(suite, "test_case.1.test"), ["fixture::tc::two"]);
    assert_eq!(props(suite, "test_case.2.id"), ["TC-9"]);
    assert!(
        props(suite, "test_case.2.test").is_empty(),
        "a test case with no procedure"
    );
    assert_eq!(
        props(suite, "test_case.2.counts"),
        ["pass=0 fail=0 panic=0 timeout=0 crash=0"]
    );
    let no_file = junit("fixture::tc::", &[]);
    let d = doc(&no_file.xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert!(
        props(suite, "test_case.0.id").is_empty(),
        "absent without a test cases file"
    );
}

#[test]
fn attribute_escaping() {
    let run = junit("fixture::robust::escaping*", &["--config-id", "x\ttab"]);
    let d = doc(&run.xml);
    let id = "fixture::robust::escaping::a \"q\" <b> & 'c'";
    let c = case(&d, id);
    assert_eq!(
        c.attribute("name"),
        Some(id),
        "quotes and markup survive in an attribute"
    );
    assert!(
        run.xml
            .contains("&quot;q&quot; &lt;b&gt; &amp; &apos;c&apos;")
    );
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(props(suite, "config_id"), ["x\ttab"], "a tab survives");
    assert!(run.xml.contains("x&#9;tab"));
}

/// the digest is of the bytes Monarch wrote. With a FIFO as the results
/// file, reading the path back would block, and would not be what was
/// written; the digest matches the bytes the reader received.
#[test]
fn results_digest_of_the_bytes_written() {
    use std::io::Read;
    let fifo = tmp("results-digest.fifo");
    let xml = tmp("junit.xml");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let mut child = std::process::Command::new(FIXTURE)
        .args([
            "--filter",
            "fixture::order::a10",
            "--results",
            path_str(&fifo),
        ])
        .args(["--junit", path_str(&xml)])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let reader = {
        let fifo = fifo.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            std::fs::File::open(&fifo)
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            bytes
        })
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            panic!("the run did not end: the digest read the FIFO back");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(0));
    let written: String = Sha256::digest(reader.join().unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let xml = std::fs::read_to_string(&xml).unwrap();
    let d = doc(&xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(props(suite, "results_sha256"), [written]);
}

#[test]
fn github_properties() {
    let path = tmp("gh.xml");
    let mut cmd = support::command(FIXTURE);
    cmd.args([
        "--filter",
        "fixture::sel::alpha",
        "--junit",
        path_str(&path),
    ])
    .env("GITHUB_ACTIONS", "true")
    .env("GITHUB_REPOSITORY", "Aravindargutus/monarch")
    .env("GITHUB_WORKFLOW", "V&V")
    .env("GITHUB_RUN_ID", "9")
    .env("GITHUB_RUN_ATTEMPT", "1")
    .env("GITHUB_REF", "refs/heads/x")
    .env("GITHUB_SHA", "abc")
    .env("GITHUB_ACTOR", "octocat");
    let r = support::finish(&mut cmd, std::path::PathBuf::new());
    assert_eq!(r.code, 0, "{}", r.stderr);
    let xml = std::fs::read_to_string(&path).unwrap();
    let d = doc(&xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(props(suite, "github.repository"), ["Aravindargutus/monarch"]);
    assert_eq!(props(suite, "github.workflow"), ["V&V"]);
    assert_eq!(props(suite, "github.actor"), ["octocat"]);
    assert_eq!(props(suite, "operator.source"), ["github_actor"]);
}

#[test]
fn config_and_environment_properties() {
    let run = junit(
        "fixture::sel::alpha",
        &["--config-id", "CFG-1", "--environment", "ENV-1"],
    );
    let d = doc(&run.xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(props(suite, "config_id"), ["CFG-1"]);
    assert_eq!(props(suite, "environment"), ["ENV-1"]);
}

#[test]
fn carriage_return_in_attribute() {
    let run = junit("fixture::robust::escaping*", &["--environment", "cr\rlf"]);
    let d = doc(&run.xml);
    let suite = d
        .descendants()
        .find(|n| n.has_tag_name("testsuite"))
        .unwrap();
    assert_eq!(
        props(suite, "environment"),
        ["cr\rlf"],
        "a parser keeps the carriage return"
    );
    assert!(run.xml.contains("cr&#13;lf"));
}

#[test]
fn near_failure_values() {
    let run = junit("fixture::checks::near", &[]);
    let d = doc(&run.xml);
    let failure = case(&d, "fixture::checks::near")
        .children()
        .find(|n| n.has_tag_name("failure"))
        .unwrap();
    let text = failure.text().unwrap();
    assert!(
        text.contains(
            "fixture.rs:217: near 1.0, 1.2, 0.1 [a=1.0, b=1.2, tolerance=0.1, difference=0.19999999999999996]"
        ),
        "{text}"
    );
}
