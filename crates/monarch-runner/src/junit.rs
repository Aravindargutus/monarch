//! The JUnit XML view of a run (TOR §17, Appendix C).

use std::fmt::Write as _;

use crate::registry::TestDef;
use crate::types::{CheckEntry, Header, Status, StatusCounts, SummaryRecord, TestRecord};

/// Identifier, executed tests citing it, and their status counts.
pub(crate) type Listing = (String, Vec<String>, StatusCounts);

/// Replaces characters XML 1.0 does not permit with U+FFFD (TOR-MON-171).
fn permitted(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().map(|c| match c {
        '\t' | '\n' | '\r' => c,
        '\u{FFFE}' | '\u{FFFF}' => '\u{FFFD}',
        c if c < '\u{20}' => '\u{FFFD}',
        c => c,
    })
}

fn text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in permitted(s) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

fn attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in permitted(s) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
    out
}

fn seconds(ms: u64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

fn property(out: &mut String, indent: &str, name: &str, value: &str) {
    let _ = writeln!(
        out,
        "{indent}<property name=\"{}\" value=\"{}\"/>",
        attr(name),
        attr(value)
    );
}

fn suite_properties(
    header: &Header,
    summary: &SummaryRecord,
    test_cases: Option<&[Listing]>,
    results_sha256: Option<&str>,
) -> Vec<(String, String)> {
    let mut p: Vec<(String, String)> = vec![
        ("schema".into(), header.schema.clone()),
        ("monarch_version".into(), header.monarch_version.clone()),
        ("rustc_version".into(), header.rustc_version.clone()),
        ("target".into(), header.target.clone()),
        ("host_os".into(), header.host_os.clone()),
        ("mode".into(), format!("{:?}", header.mode).to_lowercase()),
    ];
    if let Some(v) = &header.config_id {
        p.push(("config_id".into(), v.clone()));
    }
    if let Some(v) = &header.environment {
        p.push(("environment".into(), v.clone()));
    }
    p.push(("started_utc".into(), header.started_utc.clone()));
    p.push(("finished_utc".into(), summary.finished_utc.clone()));
    p.push((
        "verdict".into(),
        format!("{:?}", summary.verdict).to_lowercase(),
    ));
    p.push(("executable.path".into(), header.executable.path.clone()));
    p.push(("executable.sha256".into(), header.executable.sha256.clone()));
    p.push(("operator.name".into(), header.operator.name.clone()));
    let source = serde_json::to_value(header.operator.source)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    p.push(("operator.source".into(), source));
    p.push((
        "revision.available".into(),
        header.revision.available.to_string(),
    ));
    if let Some(c) = &header.revision.commit {
        p.push(("revision.commit".into(), c.clone()));
    }
    if let Some(m) = header.revision.modified {
        p.push(("revision.modified".into(), m.to_string()));
    }
    if let Some(g) = &header.github {
        for (k, v) in [
            ("repository", &g.repository),
            ("workflow", &g.workflow),
            ("run_id", &g.run_id),
            ("run_attempt", &g.run_attempt),
            ("ref", &g.git_ref),
            ("sha", &g.sha),
            ("actor", &g.actor),
        ] {
            p.push((format!("github.{k}"), v.clone()));
        }
    }
    for (i, input) in header.inputs.iter().enumerate() {
        let role = serde_json::to_value(input.role)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        p.push((format!("input.{i}.role"), role));
        p.push((format!("input.{i}.path"), input.path.clone()));
        p.push((format!("input.{i}.bytes"), input.bytes.to_string()));
        p.push((format!("input.{i}.sha256"), input.sha256.clone()));
    }
    // TOR-MON-178: each test case with the procedures that implement it.
    for (i, (id, tests, c)) in test_cases.unwrap_or_default().iter().enumerate() {
        p.push((format!("test_case.{i}.id"), id.clone()));
        for t in tests {
            p.push((format!("test_case.{i}.test"), t.clone()));
        }
        p.push((
            format!("test_case.{i}.counts"),
            format!(
                "pass={} fail={} panic={} timeout={} crash={}",
                c.pass, c.fail, c.panic, c.timeout, c.crash
            ),
        ));
    }
    if let Some(d) = results_sha256 {
        p.push(("results_sha256".into(), d.to_owned()));
    }
    p
}

/// Trace properties declared by the test, written for executed and skipped tests alike.
fn trace_properties(out: &mut String, test: &TestDef) {
    let ind = "        ";
    for v in test.requirements {
        property(out, ind, "requirement", v);
    }
    for v in test.test_cases {
        property(out, ind, "test_case", v);
    }
    for v in test.coupling {
        property(out, ind, "coupling", v);
    }
    for v in test.tags {
        property(out, ind, "tag", v);
    }
    property(out, ind, "expect_crash", &test.expect_crash.to_string());
    if let Some(s) = test.expect_stderr {
        property(out, ind, "expect_stderr", s);
    }
    property(
        out,
        ind,
        "test_type",
        &format!("{:?}", test.test_type).to_lowercase(),
    );
    let method = serde_json::to_value(test.method)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    property(out, ind, "method", &method);
}

fn describe(c: &CheckEntry) -> String {
    let kind = serde_json::to_value(c.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let detail = if let Some(cmp) = &c.comparison {
        format!(" [{} {} {}]", cmp.lhs, cmp.operator, cmp.rhs)
    } else if let Some(n) = &c.near {
        format!(
            " [a={}, b={}, tolerance={}, difference={}]",
            n.a, n.b, n.tolerance, n.difference
        )
    } else if let Some(m) = &c.message {
        format!(" [{m}]")
    } else {
        String::new()
    };
    format!("{}:{}: {kind} {}{detail}", c.file, c.line, c.expression)
}

fn testcase(out: &mut String, test: &TestDef, record: Option<&TestRecord>) {
    let classname = test.id.rsplit_once("::").map_or(test.id, |(m, _)| m);
    let time = record.map_or(0, |r| r.duration_ms);
    let _ = writeln!(
        out,
        "    <testcase name=\"{}\" classname=\"{}\" file=\"{}\" line=\"{}\" time=\"{}\">",
        attr(test.id),
        attr(classname),
        attr(test.file),
        test.line,
        seconds(time)
    );
    out.push_str("      <properties>\n");
    trace_properties(out, test);
    let Some(r) = record else {
        out.push_str("      </properties>\n");
        out.push_str("      <skipped message=\"not executed\"/>\n");
        out.push_str("    </testcase>\n");
        return;
    };
    let ind = "        ";
    property(out, ind, "timeout_ms", &r.timeout_ms.to_string());
    property(
        out,
        ind,
        "status",
        &format!("{:?}", r.status).to_lowercase(),
    );
    if let Some(d) = &r.disposition {
        property(out, ind, "disposition.explanation", &d.explanation);
        property(out, ind, "disposition.reviewer", &d.reviewer);
        property(out, ind, "disposition.date", &d.date);
        if let Some(pr) = &d.problem_report {
            property(out, ind, "disposition.problem_report", pr);
        }
    }
    out.push_str("      </properties>\n");
    match r.status {
        Status::Pass => {}
        Status::Fail => {
            let failed: Vec<&CheckEntry> = r.checks.iter().filter(|c| !c.passed).collect();
            let checks = failed.iter().map(|c| describe(c));
            // A status message says why the test failed when its checks do
            // not: an `expect_crash` test that ended normally, or whose
            // stderr lacked the text.
            let (message, body) = match &r.message {
                Some(m) => (
                    m.clone(),
                    std::iter::once(m.clone())
                        .chain(checks)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                None if failed.is_empty() => (
                    "no check was executed".to_owned(),
                    "no check was executed".to_owned(),
                ),
                None => (
                    format!("{} failed check(s)", failed.len()),
                    checks.collect::<Vec<_>>().join("\n"),
                ),
            };
            let _ = writeln!(
                out,
                "      <failure message=\"{}\" type=\"fail\">{}</failure>",
                attr(&message),
                text(&body)
            );
        }
        Status::Panic | Status::Timeout | Status::Crash => {
            let kind = format!("{:?}", r.status).to_lowercase();
            let message = r.message.clone().unwrap_or_default();
            let _ = writeln!(
                out,
                "      <error message=\"{}\" type=\"{kind}\">{}</error>",
                attr(&message),
                text(&message)
            );
        }
    }
    for (tag, s) in [("system-out", &r.stdout), ("system-err", &r.stderr)] {
        let mut body = s.text.clone();
        if s.truncated {
            body.push_str("\n[monarch: output truncated at 65536 bytes]");
        }
        let _ = writeln!(out, "      <{tag}>{}</{tag}>", text(&body));
    }
    out.push_str("    </testcase>\n");
}

/// `records` holds the record of each executed test, by identity.
pub(crate) fn render(
    header: &Header,
    summary: &SummaryRecord,
    all: &[&'static TestDef],
    records: &std::collections::HashMap<&str, TestRecord>,
    test_cases: Option<&[Listing]>,
    results_sha256: Option<&str>,
) -> String {
    let failures = summary.counts.fail;
    let errors = summary.counts.panic + summary.counts.timeout + summary.counts.crash;
    let skipped = summary.not_executed.len();
    let total_ms: u64 = records.values().map(|r| r.duration_ms).sum();
    let counts = format!(
        "tests=\"{}\" failures=\"{failures}\" errors=\"{errors}\" skipped=\"{skipped}\" time=\"{}\"",
        all.len(),
        seconds(total_ms)
    );
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(out, "<testsuites name=\"monarch\" {counts}>");
    let _ = writeln!(
        out,
        "  <testsuite name=\"monarch\" {counts} timestamp=\"{}\">",
        attr(&header.started_utc)
    );
    out.push_str("    <properties>\n");
    for (k, v) in suite_properties(header, summary, test_cases, results_sha256) {
        property(&mut out, "      ", &k, &v);
    }
    out.push_str("    </properties>\n");
    for test in all {
        testcase(&mut out, test, records.get(test.id));
    }
    out.push_str("  </testsuite>\n</testsuites>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        assert_eq!(text("a<b>&c]]>"), "a&lt;b&gt;&amp;c]]&gt;");
        assert_eq!(
            text("x\u{1}y\u{1b}z\u{FFFF}\t\n"),
            "x\u{FFFD}y\u{FFFD}z\u{FFFD}\t\n"
        );
        assert_eq!(attr("\"'\n"), "&quot;&apos;&#10;");
    }

    #[test]
    fn seconds_format() {
        assert_eq!(seconds(0), "0.000");
        assert_eq!(seconds(1234), "1.234");
        assert_eq!(seconds(5), "0.005");
    }
}
