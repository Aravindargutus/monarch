//! Records of the `monarch-result/1` schema (TOR Appendix A).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use monarch_core::{CheckKind, TestMethod, TestType};

pub const SCHEMA: &str = "monarch-result/1";
pub const INVENTORY_SCHEMA: &str = "monarch-inventory/1";

/// Status of an executed test, determined by TOR-MON-044 Table 5-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pass,
    Fail,
    Panic,
    Timeout,
    Crash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    Development,
    Formal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    pub operator: String,
    pub lhs: String,
    pub rhs: String,
}

/// Values are `Debug` strings: JSON has no NaN or infinity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Near {
    pub a: String,
    pub b: String,
    pub tolerance: String,
    pub difference: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckEntry {
    pub kind: CheckKind,
    pub file: String,
    pub line: u32,
    pub expression: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Comparison>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<Near>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panic_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// A reviewer's explanation of a discrepancy (TOR §15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disposition {
    pub explanation: String,
    pub reviewer: String,
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem_report: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capture {
    pub expression: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stream {
    pub text: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusCounts {
    pub pass: u64,
    pub fail: u64,
    pub panic: u64,
    pub timeout: u64,
    pub crash: u64,
}

impl StatusCounts {
    pub fn add(&mut self, status: Status) {
        match status {
            Status::Pass => self.pass += 1,
            Status::Fail => self.fail += 1,
            Status::Panic => self.panic += 1,
            Status::Timeout => self.timeout += 1,
            Status::Crash => self.crash += 1,
        }
    }

    pub fn total(&self) -> u64 {
        self.pass + self.fail + self.panic + self.timeout + self.crash
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub schema: String,
    pub monarch_version: String,
    pub rustc_version: String,
    pub target: String,
    pub host_os: String,
    pub mode: RunMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    pub started_utc: String,
    pub registered_tests: u64,
    pub executable: Executable,
    pub inputs: Vec<Input>,
    pub operator: Operator,
    pub revision: Revision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<GithubContext>,
    pub execution: ExecutionContext,
    /// TOR-MON-300, 302: present only with `--coverage-profiles`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_profiles: Option<CoverageDirectory>,
    /// Present only with `--evidence`: this run's identifier, issued by
    /// the runner when the run starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation: Option<String>,
    /// TOR-MON-311: 0, as no test is executed more than once in a run.
    /// Monarch writes it in every header; it is absent only from a header
    /// written before it was added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retries: Option<u32>,
    /// TOR-MON-313: present only with `--trace-versions`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_versions: Option<TraceVersions>,
}

/// The versions of the trace records, as the file given to
/// `--trace-versions` states them (TOR-MON-312, 313). Each maps an
/// identifier to a SHA-256 digest; Monarch does not interpret them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceVersions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub case_versions: BTreeMap<String, String>,
    pub procedure_versions: BTreeMap<String, String>,
}

/// Where the run's coverage profiles were written (TOR-MON-300).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageDirectory {
    pub directory: String,
}

/// The outcome of collecting a test's own profile (TOR-MON-294).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileState {
    Collected,
    Absent,
    Unreadable,
}

/// The profile of a test's child process (TOR-MON-294 to 298).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageProfile {
    /// Relative to the coverage directory: `<test directory>/<pid>.profraw`.
    pub file: String,
    pub state: ProfileState,
    /// True when the child ended by exiting, false when a signal ended it.
    pub exited: bool,
    /// Entries in the test's directory other than the child's profile.
    pub other_files: u64,
    /// True only when Monarch established that no process was created
    /// from the child by `fork` while the test ran (TOR-MON-303).
    pub fork_free: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// How many tests' profiles had each state (TOR-MON-301).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileCounts {
    pub collected: u64,
    pub absent: u64,
    pub unreadable: u64,
}

impl ProfileCounts {
    pub fn add(&mut self, state: ProfileState) {
        match state {
            ProfileState::Collected => self.collected += 1,
            ProfileState::Absent => self.absent += 1,
            ProfileState::Unreadable => self.unreadable += 1,
        }
    }
}

/// Where the tests executed (TOR-MON-282, 284).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExecutionContext {
    Host,
    Target {
        runner: String,
        target: String,
        host_executable: Executable,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executable {
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputRole {
    Requirements,
    TestCases,
    Couplings,
    Dispositions,
    Artifact,
    TraceVersions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Input {
    pub role: InputRole,
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatorSource {
    Option,
    GithubActor,
    OsUser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operator {
    pub name: String,
    pub source: OperatorSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubContext {
    pub repository: String,
    pub workflow: String,
    pub run_id: String,
    pub run_attempt: String,
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub sha: String,
    pub actor: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestRecord {
    pub id: String,
    pub file: String,
    pub line: u32,
    pub requirements: Vec<String>,
    pub test_type: TestType,
    pub method: TestMethod,
    pub coupling: Vec<String>,
    pub test_cases: Vec<String>,
    pub tags: Vec<String>,
    pub expect_crash: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect_stderr: Option<String>,
    pub timeout_ms: u64,
    pub status: Status,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub checks: Vec<CheckEntry>,
    pub captures: Vec<Capture>,
    pub stdout: Stream,
    pub stderr: Stream,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<Disposition>,
    /// TOR-MON-294, 302: present only with `--coverage-profiles`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_profile: Option<CoverageProfile>,
    /// Present only with `--evidence`: the test's place in the run, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordinal: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageRecord {
    pub requirement: String,
    pub tests: Vec<String>,
    pub counts: StatusCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCaseRecord {
    pub test_case: String,
    pub tests: Vec<String>,
    pub counts: StatusCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CouplingRecord {
    pub coupling: String,
    pub tests: Vec<String>,
    pub counts: StatusCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryRecord {
    pub executed: u64,
    pub counts: StatusCounts,
    pub not_executed: Vec<String>,
    pub complete: bool,
    pub unexplained: u64,
    pub unused_dispositions: Vec<String>,
    pub verdict: Verdict,
    pub finished_utc: String,
    /// TOR-MON-301, 302: present only with `--coverage-profiles`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_profiles: Option<ProfileCounts>,
}

/// One line of the results file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub enum Record {
    Header(Header),
    Test(TestRecord),
    Coverage(CoverageRecord),
    TestCase(TestCaseRecord),
    Coupling(CouplingRecord),
    Summary(SummaryRecord),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryHeader {
    pub schema: String,
    pub monarch_version: String,
    pub rustc_version: String,
    pub target: String,
    pub host_os: String,
    pub registered_tests: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredRecord {
    pub id: String,
    pub file: String,
    pub line: u32,
    pub requirements: Vec<String>,
    pub test_type: TestType,
    pub method: TestMethod,
    pub coupling: Vec<String>,
    pub test_cases: Vec<String>,
    pub tags: Vec<String>,
    pub expect_crash: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect_stderr: Option<String>,
    /// Declared `timeout_ms`; serialized as `null` when absent.
    pub timeout_ms: Option<u64>,
}

/// One line of an inventory file (TOR Appendix B).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub enum InventoryRecord {
    Header(InventoryHeader),
    Registered(RegisteredRecord),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn sample_test() -> TestRecord {
        TestRecord {
            id: "nav::heading_wraps".into(),
            file: "tests/nav.rs".into(),
            line: 7,
            requirements: vec!["LLR-NAV-001".into()],
            test_type: TestType::Robustness,
            method: TestMethod::LowLevel,
            coupling: vec![],
            test_cases: vec![],
            tags: vec![],
            expect_crash: false,
            expect_stderr: None,
            timeout_ms: 60_000,
            status: Status::Pass,
            duration_ms: 3,
            message: None,
            checks: vec![CheckEntry {
                kind: CheckKind::Check,
                file: "tests/nav.rs".into(),
                line: 9,
                expression: "wrap(360.0) == 0.0".into(),
                passed: true,
                comparison: Some(Comparison {
                    operator: "==".into(),
                    lhs: "0.0".into(),
                    rhs: "0.0".into(),
                }),
                near: None,
                panic_message: None,
                message: None,
            }],
            captures: vec![],
            stdout: Stream::default(),
            stderr: Stream::default(),
            disposition: None,
            coverage_profile: None,
            ordinal: None,
        }
    }

    #[test]
    fn enums_serialize_as_schema_values() {
        assert_eq!(serde_json::to_value(Status::Pass).unwrap(), json!("pass"));
        assert_eq!(serde_json::to_value(Status::Crash).unwrap(), json!("crash"));
        assert_eq!(
            serde_json::to_value(TestMethod::LowLevel).unwrap(),
            json!("low_level")
        );
        assert_eq!(
            serde_json::to_value(TestType::Robustness).unwrap(),
            json!("robustness")
        );
        assert_eq!(
            serde_json::to_value(RunMode::Formal).unwrap(),
            json!("formal")
        );
        assert_eq!(
            serde_json::to_value(CheckKind::Panics).unwrap(),
            json!("panics")
        );
    }

    #[test]
    fn test_record_is_tagged_and_omits_absent_optionals() {
        let v: Value = serde_json::to_value(Record::Test(sample_test())).unwrap();
        assert_eq!(v["record"], "test");
        assert_eq!(v["status"], "pass");
        assert!(v.get("message").is_none());
        let check = &v["checks"][0];
        assert_eq!(check["comparison"]["operator"], "==");
        assert!(check.get("near").is_none());
        assert!(check.get("panic_message").is_none());
    }

    #[test]
    fn records_round_trip() {
        let records = [
            Record::Header(Header {
                schema: SCHEMA.into(),
                monarch_version: "0.1.0".into(),
                rustc_version: "rustc 1.97.1".into(),
                target: "aarch64-apple-darwin".into(),
                host_os: "macos".into(),
                mode: RunMode::Formal,
                config_id: Some("FCS-1.2".into()),
                environment: Some("bench-3".into()),
                started_utc: "2026-11-26T10:00:00Z".into(),
                registered_tests: 1,
                executable: Executable {
                    path: "/t/nav".into(),
                    sha256: "0".repeat(64),
                },
                inputs: vec![],
                operator: Operator {
                    name: "q".into(),
                    source: OperatorSource::Option,
                },
                revision: Revision {
                    available: false,
                    commit: None,
                    modified: None,
                },
                github: None,
                execution: ExecutionContext::Target {
                    runner: "qemu-system-aarch64 -kernel {image}".into(),
                    target: "aarch64-unknown-none-softfloat".into(),
                    host_executable: Executable {
                        path: "/t/monarch".into(),
                        sha256: "1".repeat(64),
                    },
                },
                coverage_profiles: Some(CoverageDirectory {
                    directory: "/w/profiles".into(),
                }),
                invocation: None,
                retries: Some(0),
                trace_versions: None,
            }),
            Record::Test(sample_test()),
            Record::Test(TestRecord {
                coverage_profile: Some(CoverageProfile {
                    file: format!("{}/4242.profraw", "a".repeat(64)),
                    state: ProfileState::Collected,
                    exited: true,
                    other_files: 0,
                    fork_free: true,
                    bytes: Some(12),
                    sha256: Some("2".repeat(64)),
                    reason: None,
                }),
                ..sample_test()
            }),
            Record::Coverage(CoverageRecord {
                requirement: "LLR-NAV-002".into(),
                tests: vec![],
                counts: StatusCounts::default(),
            }),
            Record::Summary(SummaryRecord {
                executed: 1,
                counts: StatusCounts {
                    pass: 1,
                    ..Default::default()
                },
                not_executed: vec![],
                complete: true,
                unexplained: 0,
                unused_dispositions: vec![],
                verdict: Verdict::Pass,
                finished_utc: "2026-11-26T10:00:01Z".into(),
                coverage_profiles: Some(ProfileCounts {
                    collected: 1,
                    ..Default::default()
                }),
            }),
        ];
        for r in records {
            let line = serde_json::to_string(&r).unwrap();
            assert!(!line.contains('\n'));
            assert_eq!(serde_json::from_str::<Record>(&line).unwrap(), r);
        }
    }

    #[test]
    fn status_counts_total_matches_additions() {
        let mut c = StatusCounts::default();
        for s in [
            Status::Pass,
            Status::Fail,
            Status::Panic,
            Status::Timeout,
            Status::Crash,
            Status::Pass,
        ] {
            c.add(s);
        }
        assert_eq!(c.pass, 2);
        assert_eq!(c.total(), 6);
    }
}
