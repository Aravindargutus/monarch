//! Command-line options (TOR §5, §7, §8, §9, §10, §12, §13, §15, §16, §17,
//! §19, §20, §24, §26, §28, §30, §31).

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;

pub const TIMEOUT_MAX_MS: u64 = 3_600_000;

#[derive(Debug, Default)]
pub(crate) struct Options {
    pub results: Option<PathBuf>,
    pub requirements: Option<PathBuf>,
    pub test_cases: Option<PathBuf>,
    pub couplings: Option<PathBuf>,
    pub dispositions: Option<PathBuf>,
    /// TOR-MON-312: the versions of the trace records.
    pub trace_versions: Option<PathBuf>,
    pub inventory: Option<PathBuf>,
    pub artifacts: Option<PathBuf>,
    pub junit: Option<PathBuf>,
    pub operator: Option<String>,
    pub formal: bool,
    pub config_id: Option<String>,
    pub environment: Option<String>,
    pub filters: Vec<String>,
    pub skips: Vec<String>,
    pub tags: Vec<String>,
    pub skip_tags: Vec<String>,
    pub default_timeout_ms: Option<u64>,
    pub jobs: Option<usize>,
    pub target_image: Option<PathBuf>,
    pub target_runner: Option<String>,
    pub evidence: Option<PathBuf>,
    pub target_boot_timeout_ms: Option<u64>,
    pub coverage_profiles: Option<PathBuf>,
    pub list: bool,
    pub exact: bool,
    pub ignored: bool,
    pub terse: bool,
    pub version: bool,
    pub help: bool,
}

/// Selection options may repeat; each value adds to the set (TOR-MON-104).
const REPEATABLE: [&str; 4] = ["--filter", "--skip", "--tag", "--skip-tag"];

const VALUE_OPTIONS: [&str; 26] = [
    "--format",
    "--color",
    "--test-threads",
    "--skip",
    "--tag",
    "--skip-tag",
    "--jobs",
    "--artifacts",
    "--junit",
    "--operator",
    "--results",
    "--requirements",
    "--test-cases",
    "--couplings",
    "--dispositions",
    "--trace-versions",
    "--inventory",
    "--config-id",
    "--environment",
    "--filter",
    "--default-timeout-ms",
    "--target-image",
    "--target-runner",
    "--evidence",
    "--target-boot-timeout-ms",
    "--coverage-profiles",
];
const FLAGS: [&str; 11] = [
    "--formal",
    "--list",
    "--version",
    "--help",
    "--exact",
    "--ignored",
    // Accepted from Rust test tooling with no effect (TOR-MON-245).
    "--include-ignored",
    "--nocapture",
    "--show-output",
    "--quiet",
    "-q",
];

pub(crate) const HELP: &str = "\
Usage: <test binary> [OPTIONS]

Runs every registered Monarch test, each in its own process.

Options:
  --results <PATH>              Write results to PATH as JSON Lines (schema monarch-result/1)
  --requirements <PATH>         Requirements file: one identifier per line; blank lines and
                                lines starting with # are ignored
  --test-cases <PATH>           Test cases file, in the same format as --requirements
  --couplings <PATH>            Couplings file, in the same format as --requirements
  --dispositions <PATH>         Reviewer explanations of failures, JSON Lines with fields
                                test, explanation, reviewer, date (YYYY-MM-DD), and
                                optionally problem_report
  --trace-versions <PATH>       Versions of the trace records, written by the tool that
                                reads the trace data: a JSON object with case_versions and
                                procedure_versions; copied into the header as given
  --artifacts <PATH>            Manifest of files the tests depend on (configuration, test
                                data, board description files): one path per line, relative
                                to the manifest; each is recorded with its SHA-256 digest
  --operator <NAME>             Who runs the tests; default GITHUB_ACTOR, then the OS user
  --junit <PATH>                Also write a JUnit XML view of the run to PATH
  --formal                      Formal run: requires --requirements, --test-cases,
                                --config-id, --environment, and --results; forbids
                                --filter, --skip, --tag, and --skip-tag; every test must
                                cite a test case; the source tree must be committed
  --config-id <TEXT>            Identifier of the configuration under test
  --environment <TEXT>          Identifier of the test environment
  --filter <PATTERN>            Run only tests whose identity matches PATTERN; repeatable.
                                With * or ?, the whole identity must match (* any text,
                                ? one character); without, the identity must contain it
  --skip <PATTERN>              Do not run tests whose identity matches PATTERN; repeatable
  --tag <TAG>                   Run only tests carrying TAG; repeatable (any of them)
  --skip-tag <TAG>              Do not run tests carrying TAG; repeatable
  --jobs <N>                    Run up to N tests at the same time (1 to 1024; default 1).
                                Results are written in execution order whatever N is
  --default-timeout-ms <MS>     Timeout for tests without timeout_ms (1 to 3600000; default 60000)
  --coverage-profiles <DIR>     Create DIR, which must not exist, and keep each test's LLVM
                                coverage profile in a directory of its own there; each is
                                recorded with its SHA-256 digest. Host execution only
  --list                        Print the identity of each registered test and run nothing
  --inventory <PATH>            Write every registered test and its trace data to PATH as
                                JSON Lines (schema monarch-inventory/1) and run nothing
  --version                     Print the Monarch version and run nothing

Execution on a target (the tests come from the target image):
  --target-image <PATH>         The test image built for the target
  --target-runner <COMMAND>     Command that starts the target once, with the target's
                                channel on its stdin and stdout; {image} is replaced by
                                the image path; split at spaces, without a shell
  --target-boot-timeout-ms <MS> Time for the target to start (1 to 3600000; default 10000)
  --evidence <DIR>              Existing directory for what the runner records of each
                                start. In the runner command {evidence} is replaced by
                                DIR, {invocation} by this run's identifier and {ordinal}
                                by the test's place in the run from 1 (0 when listing).
                                The target is told its ordinal, and after the run
                                Monarch writes DIR/monarch-evidence.json: the
                                identifier, each ordinal's test, and the SHA-256 digest
                                of the results file and of every file in DIR

Compatibility with cargo test and cargo-nextest:
  PATTERN                       A plain argument is a --filter pattern
  --exact                       Filter patterns match only an identical identity
  --list --format terse         List as `<identity>: test`
  --list --ignored              List nothing (Monarch has no ignored tests)
  --ignored                     Execute nothing and exit 0 (Monarch has no ignored tests)
  --test-threads <N>            The same as --jobs N
  --nocapture, --show-output, --quiet, -q, --include-ignored, --color <auto|always|never>
                                Accepted with no effect
  --help                        Print this help and run nothing

Options take their value as the next argument or after `=`.

Exit status: 0 all executed tests passed; 1 at least one did not pass;
2 configuration error, no test executed; 3 the results file could not be
written, no further test executed; 4 the test environment failed, no
further test executed.
";

/// Parses arguments; every problem found is returned, not only the first (TOR-MON-104).
pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Options, Vec<String>> {
    let mut opts = Options::default();
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    let mut args = args.into_iter().peekable();
    while let Some(raw) = args.next() {
        let Some(arg) = raw.to_str() else {
            errors.push(format!("argument {raw:?} is not valid UTF-8 (TOR-MON-255)"));
            continue;
        };
        // TOR-MON-240: `cargo test -- NAME` passes the name as a plain argument.
        if !arg.starts_with('-') {
            if arg.is_empty() {
                // an unset variable (`cargo test -- "$NAME"`) would
                // otherwise select every test
                errors.push(
                    "an empty test name pattern selects nothing in particular (TOR-MON-104)"
                        .to_owned(),
                );
            } else {
                opts.filters.push(arg.to_owned());
            }
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_owned())),
            _ => (arg, None),
        };
        let is_value = VALUE_OPTIONS.contains(&name);
        if !is_value && !FLAGS.contains(&name) {
            errors.push(format!("unrecognised option `{arg}` (TOR-MON-104)"));
            continue;
        }
        if !seen.insert(name.to_owned()) && !REPEATABLE.contains(&name) {
            errors.push(format!(
                "option `{name}` is given more than once (TOR-MON-104)"
            ));
            continue;
        }
        if !is_value {
            if inline.is_some() {
                errors.push(format!(
                    "option `{name}` does not take a value (TOR-MON-104)"
                ));
                continue;
            }
            match name {
                "--formal" => opts.formal = true,
                "--list" => opts.list = true,
                "--version" => opts.version = true,
                "--help" => opts.help = true,
                "--exact" => opts.exact = true,
                "--ignored" => opts.ignored = true,
                "--include-ignored" | "--nocapture" | "--show-output" | "--quiet" | "-q" => {}
                _ => unreachable!("checked against FLAGS"),
            }
            continue;
        }
        let value = match inline {
            Some(v) => Some(v),
            None => match args.peek().and_then(|v| v.to_str()) {
                Some(v) if !v.starts_with("--") => {
                    let v = v.to_owned();
                    args.next();
                    Some(v)
                }
                _ => None,
            },
        };
        let Some(value) = value else {
            errors.push(format!("option `{name}` requires a value (TOR-MON-104)"));
            continue;
        };
        // An empty pattern matches every identity, so `--filter ""` would run
        // every test and `--skip ""` none: almost always an unset variable,
        // never what was meant.
        if REPEATABLE.contains(&name) && value.is_empty() {
            errors.push(format!(
                "option `{name}` requires a non-empty value (TOR-MON-104)"
            ));
            continue;
        }
        match name {
            "--results" => opts.results = Some(PathBuf::from(value)),
            "--requirements" => opts.requirements = Some(PathBuf::from(value)),
            "--test-cases" => opts.test_cases = Some(PathBuf::from(value)),
            "--couplings" => opts.couplings = Some(PathBuf::from(value)),
            "--dispositions" => opts.dispositions = Some(PathBuf::from(value)),
            "--trace-versions" => opts.trace_versions = Some(PathBuf::from(value)),
            "--inventory" => opts.inventory = Some(PathBuf::from(value)),
            "--artifacts" => opts.artifacts = Some(PathBuf::from(value)),
            "--target-image" => opts.target_image = Some(PathBuf::from(value)),
            "--target-runner" => opts.target_runner = Some(value),
            "--evidence" => opts.evidence = Some(PathBuf::from(value)),
            "--coverage-profiles" => opts.coverage_profiles = Some(PathBuf::from(value)),
            "--target-boot-timeout-ms" => match value.parse::<u64>() {
                Ok(ms) if (1..=TIMEOUT_MAX_MS).contains(&ms) => {
                    opts.target_boot_timeout_ms = Some(ms)
                }
                _ => errors.push(format!(
                    "`--target-boot-timeout-ms` must be an integer from 1 to {TIMEOUT_MAX_MS}, got `{value}` (TOR-MON-277)"
                )),
            },
            "--junit" => opts.junit = Some(PathBuf::from(value)),
            // the header records the operator as nonblank
            "--operator" if value.trim().is_empty() => errors.push(
                "`--operator` must have text other than whitespace (TOR-MON-164)".to_owned(),
            ),
            "--operator" => opts.operator = Some(value),
            "--config-id" => opts.config_id = Some(value),
            "--environment" => opts.environment = Some(value),
            "--filter" => opts.filters.push(value),
            "--skip" => opts.skips.push(value),
            "--tag" => opts.tags.push(value),
            "--skip-tag" => opts.skip_tags.push(value),
            "--format" => match value.as_str() {
                "terse" => opts.terse = true,
                _ => errors.push(format!(
                    "`--format` accepts only `terse`, got `{value}` (TOR-MON-104)"
                )),
            },
            "--color" => {
                if !["auto", "always", "never"].contains(&value.as_str()) {
                    errors.push(format!(
                        "`--color` must be `auto`, `always`, or `never`, got `{value}` (TOR-MON-104)"
                    ));
                }
            }
            "--test-threads" => match value.parse::<usize>() {
                Ok(n) if (1..=1024).contains(&n) => opts.jobs = Some(n),
                _ => errors.push(format!(
                    "`--test-threads` must be an integer from 1 to 1024, got `{value}` (TOR-MON-193, TOR-MON-244)"
                )),
            },
            "--jobs" => match value.parse::<usize>() {
                Ok(n) if (1..=1024).contains(&n) => opts.jobs = Some(n),
                _ => errors.push(format!(
                    "`--jobs` must be an integer from 1 to 1024, got `{value}` (TOR-MON-193)"
                )),
            },
            "--default-timeout-ms" => match value.parse::<u64>() {
                Ok(ms) if (1..=TIMEOUT_MAX_MS).contains(&ms) => opts.default_timeout_ms = Some(ms),
                _ => errors.push(format!(
                    "`--default-timeout-ms` must be an integer from 1 to {TIMEOUT_MAX_MS}, got `{value}` (TOR-MON-104)"
                )),
            },
            _ => unreachable!("checked against VALUE_OPTIONS"),
        }
    }
    if seen.contains("--format") && !opts.list {
        errors.push("`--format` requires `--list` (TOR-MON-104)".to_owned());
    }
    if opts.coverage_profiles.is_some() && opts.target_runner.is_some() {
        errors.push(
            "`--coverage-profiles` cannot be given with `--target-runner`: a test on the target does not run in a process whose environment Monarch sets (TOR-MON-291)"
                .to_owned(),
        );
    }
    if seen.contains("--jobs") && seen.contains("--test-threads") {
        errors.push("give `--jobs` or `--test-threads`, not both (TOR-MON-104)".to_owned());
    }
    if errors.is_empty() {
        Ok(opts)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Options, Vec<String>> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn value_forms() {
        let o = parse_strs(&[
            "--filter",
            "a",
            "--results=r.jsonl",
            "--default-timeout-ms",
            "5",
        ])
        .unwrap();
        assert_eq!(o.filters, ["a"]);
        assert_eq!(o.results, Some(PathBuf::from("r.jsonl")));
        assert_eq!(o.default_timeout_ms, Some(5));
    }

    #[test]
    fn value_may_contain_equals_and_start_with_dashes_inline() {
        let o = parse_strs(&["--filter=--x=y"]).unwrap();
        assert_eq!(o.filters, ["--x=y"]);
    }

    #[test]
    fn errors_are_all_reported() {
        let e =
            parse_strs(&["--bogus", "--formal", "--formal", "--results", "--list=1"]).unwrap_err();
        assert_eq!(e.len(), 4, "{e:?}");
    }

    #[test]
    fn timeout_bounds() {
        assert!(parse_strs(&["--default-timeout-ms", "0"]).is_err());
        assert!(parse_strs(&["--default-timeout-ms", "3600001"]).is_err());
        assert!(parse_strs(&["--default-timeout-ms", "3600000"]).is_ok());
        assert!(parse_strs(&["--default-timeout-ms", "-1"]).is_err());
    }
}
