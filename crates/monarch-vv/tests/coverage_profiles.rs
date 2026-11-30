//! TOR §28: per-test coverage profiles (TOR-MON-288 to 302).
//!
//! The cases that need profiles run `fixture_coverage` built a second time
//! with `-C instrument-coverage`, into a target directory of its own.

mod support;

use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use support::{Run, command, config_error, finish, instrumented, own_profiles, path_str, tmp};

const PLAIN: &str = env!("CARGO_BIN_EXE_fixture_coverage");

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A path for a coverage directory that does not exist yet.
fn new_dir() -> PathBuf {
    tmp("profiles")
}

/// Runs `bin` with `args`, without `--coverage-profiles`.
fn run_without(bin: &str, args: &[&str]) -> Run {
    let results = tmp("results.jsonl");
    let mut cmd = command(bin);
    cmd.env("LLVM_PROFILE_FILE", own_profiles())
        .args(args)
        .arg("--results")
        .arg(&results);
    finish(&mut cmd, results)
}

/// Runs `bin` with `--coverage-profiles dir` and `args`.
fn run_in(bin: &str, dir: &Path, args: &[&str]) -> Run {
    let results = tmp("results.jsonl");
    let mut cmd = command(bin);
    cmd.env("LLVM_PROFILE_FILE", own_profiles())
        .arg("--coverage-profiles")
        .arg(dir)
        .arg("--results")
        .arg(&results)
        .args(args);
    finish(&mut cmd, results)
}

fn profile(run: &Run, id: &str) -> Value {
    run.test(id)["coverage_profile"].clone()
}

/// The `pid=` a test printed.
fn pid_of(run: &Run, id: &str) -> u64 {
    let out = run.test(id)["stdout"]["text"].as_str().unwrap().to_owned();
    out.split_whitespace()
        .find_map(|w| w.strip_prefix("pid="))
        .unwrap_or_else(|| panic!("no pid in {out:?}"))
        .parse()
        .unwrap()
}

fn stdout_of(run: &Run, id: &str) -> String {
    run.test(id)["stdout"]["text"].as_str().unwrap().to_owned()
}

fn printed_profile_file(run: &Run, id: &str) -> String {
    let out = run.test(id)["stdout"]["text"].as_str().unwrap().to_owned();
    out.split_whitespace()
        .find_map(|w| w.strip_prefix("profile_file="))
        .unwrap_or_default()
        .to_owned()
}

fn schema_valid(run: &Run) {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/monarch-result-1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    for r in run.records() {
        let errors: Vec<String> = validator.iter_errors(&r).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{r}: {errors:?}");
    }
}

// --- the coverage directory (TOR-MON-288 to 291) -----------------------------

#[test]
fn directory_created() {
    let dir = new_dir();
    let r = run_in(PLAIN, &dir, &["--filter", "prof::a_pass"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(dir.is_dir());
}

#[test]
fn directory_exists() {
    let dir = new_dir();
    std::fs::create_dir(&dir).unwrap();
    let r = run_in(PLAIN, &dir, &["--filter", "prof::a_pass"]);
    config_error(&r, "TOR-MON-289");
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        0,
        "nothing written in it"
    );
    assert!(
        !r.results_exist() || r.text().is_empty(),
        "the results file is untouched"
    );
}

/// TOR-MON-289: an output inside the coverage directory is refused,
/// also when named through `..` or a symbolic link, and the directory and
/// the output are removed again.
#[test]
fn output_inside_the_directory() {
    for (option, via) in [
        ("--results", "plain"),
        ("--junit", "plain"),
        ("--junit", "dotdot"),
        ("--results", "link"),
        ("--junit", "last_link"),
    ] {
        let dir = new_dir();
        let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
        let inside = match via {
            "plain" => dir.join("out.file"),
            "dotdot" => dir.join("..").join(&name).join("out.file"),
            "link" => {
                let link = tmp("link");
                std::os::unix::fs::symlink(dir.parent().unwrap(), &link).unwrap();
                link.join(&name).join("out.file")
            }
            // the last component is a link to a file inside
            _ => {
                let link = tmp("out-link");
                std::os::unix::fs::symlink(dir.join("out.file"), &link).unwrap();
                link
            }
        };
        let results = tmp("results.jsonl");
        let mut cmd = command(PLAIN);
        cmd.args(["--filter", "prof::a_pass", "--coverage-profiles"])
            .arg(&dir)
            .arg(option)
            .arg(&inside);
        if option == "--junit" {
            cmd.arg("--results").arg(&results);
        }
        let r = finish(&mut cmd, results);
        config_error(&r, "TOR-MON-289");
        assert!(
            r.stderr.contains(&format!("{option} "))
                && r.stderr.contains("is inside --coverage-profiles"),
            "{option} {via}: {}",
            r.stderr
        );
        assert!(
            !dir.exists(),
            "{option} {via}: the directory is removed again"
        );
    }
}

#[test]
fn parent_missing() {
    let dir = new_dir().join("child");
    let r = run_in(PLAIN, &dir, &["--filter", "prof::a_pass"]);
    config_error(&r, "TOR-MON-289");
    assert!(!dir.parent().unwrap().exists(), "the parent is not created");
}

/// A second run given the directory while the first is running is refused,
/// and the first is unaffected.
#[test]
fn overlapping_runs() {
    let dir = new_dir();
    let results = tmp("results.jsonl");
    let release = tmp("release");
    let first = command(PLAIN)
        .env("MONARCH_VV_RELEASE", &release)
        .arg("--coverage-profiles")
        .arg(&dir)
        .arg("--results")
        .arg(&results)
        .args(["--filter", "prof::h_slow"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while !dir.exists() {
        assert!(
            started.elapsed().as_secs() < 30,
            "the first run did not create the directory"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Stops the first run if an assertion below fails.
    struct Reap(std::process::Child);
    impl Drop for Reap {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut first = Reap(first);
    let second = run_in(PLAIN, &dir, &["--filter", "prof::a_pass"]);
    config_error(&second, "TOR-MON-289");
    assert!(
        first.0.try_wait().unwrap().is_none(),
        "the first run was still running, so the runs overlapped"
    );
    std::fs::write(&release, b"").unwrap();
    assert_eq!(first.0.wait().unwrap().code(), Some(0));
    let entries: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        entries,
        [sha256_hex(b"fixture_coverage::prof::h_slow")],
        "only the first run's test"
    );
}

#[test]
fn percent_in_value() {
    let dir = tmp("pro%pfiles");
    let r = run_in(PLAIN, &dir, &["--filter", "prof::a_pass"]);
    config_error(&r, "TOR-MON-290");
    assert!(!dir.exists());
}

#[test]
fn percent_in_working_directory() {
    let cwd = tmp("work%d");
    std::fs::create_dir(&cwd).unwrap();
    let results = tmp("results.jsonl");
    let mut cmd = command(PLAIN);
    cmd.current_dir(&cwd)
        .args([
            "--coverage-profiles",
            "profiles",
            "--filter",
            "prof::a_pass",
            "--results",
        ])
        .arg(&results);
    let r = finish(&mut cmd, results);
    config_error(&r, "TOR-MON-290");
    assert!(!cwd.join("profiles").exists());
}

#[test]
fn target_runner_rejected() {
    let dir = new_dir();
    let r = run_in(
        PLAIN,
        &dir,
        &[
            "--target-runner",
            "qemu {image}",
            "--target-image",
            "/nonexistent",
        ],
    );
    config_error(&r, "TOR-MON-291");
    assert!(!dir.exists());
}

// --- per-test directories and the profile variable (TOR-MON-292, 293) -------

#[test]
fn one_directory_per_test() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &["--filter", "prof::a_pass", "--filter", "prof::b_fail"],
    );
    assert_eq!(r.code, 1, "{}", r.stderr);
    let absolute = std::fs::canonicalize(&dir).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut expected: Vec<String> = [
        "fixture_coverage::prof::a_pass",
        "fixture_coverage::prof::b_fail",
    ]
    .iter()
    .map(|id| sha256_hex(id.as_bytes()))
    .collect();
    expected.sort();
    assert_eq!(names, expected);
    for id in [
        "fixture_coverage::prof::a_pass",
        "fixture_coverage::prof::b_fail",
    ] {
        let name = sha256_hex(id.as_bytes());
        let printed = printed_profile_file(&r, id);
        assert_eq!(
            std::fs::canonicalize(Path::new(&printed).parent().unwrap()).unwrap(),
            absolute.join(&name),
            "{printed}"
        );
        assert!(
            printed.ends_with(&format!("{name}/%p.profraw")),
            "{printed}"
        );
        // TOR-MON-292: Monarch made it before the child started; the
        // profiling runtime would also make it, but only as the child exits.
        assert!(
            stdout_of(&r, id).contains("dir_exists=true"),
            "{}",
            stdout_of(&r, id)
        );
        let p = profile(&r, id);
        assert_eq!(p["file"], format!("{name}/{}.profraw", pid_of(&r, id)));
        assert_eq!(p["state"], "collected", "{p}");
        assert!(dir.join(p["file"].as_str().unwrap()).is_file());
    }
    schema_valid(&r);
    // Without instrumentation nothing else makes the directories.
    let plain = new_dir();
    let r = run_in(PLAIN, &plain, &["--filter", "prof::a_pass"]);
    let id = "fixture_coverage::prof::a_pass";
    assert!(plain.join(sha256_hex(id.as_bytes())).is_dir());
    assert!(
        stdout_of(&r, id).contains("dir_exists=true"),
        "{}",
        stdout_of(&r, id)
    );
}

#[test]
fn parallel_jobs() {
    let ids = [
        "fixture_coverage::prof::a_pass",
        "fixture_coverage::prof::b_fail",
        "fixture_coverage::prof::c_panics",
        "fixture_coverage::prof::h_slow",
    ];
    let filters: Vec<&str> = ids
        .iter()
        .flat_map(|id| ["--filter", id.rsplit("::").next().unwrap()])
        .collect();
    let (one, four) = (new_dir(), new_dir());
    let a = run_in(
        instrumented(),
        &one,
        &[&filters[..], &["--jobs", "1"]].concat(),
    );
    let b = run_in(
        instrumented(),
        &four,
        &[&filters[..], &["--jobs", "4"]].concat(),
    );
    for id in ids {
        let (p, q) = (profile(&a, id), profile(&b, id));
        let dir_of = |p: &Value| {
            p["file"]
                .as_str()
                .unwrap()
                .split('/')
                .next()
                .unwrap()
                .to_owned()
        };
        assert_eq!(dir_of(&p), sha256_hex(id.as_bytes()));
        assert_eq!(
            dir_of(&p),
            dir_of(&q),
            "the same directory whatever the number of jobs"
        );
        assert_eq!(q["state"], "collected", "{q}");
        assert_eq!(
            q["file"],
            format!("{}/{}.profraw", dir_of(&q), pid_of(&b, id))
        );
    }
}

#[test]
fn inherited_variable_replaced() {
    let dir = new_dir();
    let own = tmp("monarch-own");
    std::fs::create_dir(&own).unwrap();
    let results = tmp("results.jsonl");
    let mut cmd = command(instrumented());
    cmd.env("LLVM_PROFILE_FILE", own.join("monarch-%p.profraw"))
        .arg("--coverage-profiles")
        .arg(&dir)
        .args(["--filter", "prof::a_pass", "--results"])
        .arg(&results);
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let id = "fixture_coverage::prof::a_pass";
    let printed = printed_profile_file(&r, id);
    assert!(
        printed.ends_with(&format!("{}/%p.profraw", sha256_hex(id.as_bytes()))),
        "{printed}"
    );
    assert_eq!(profile(&r, id)["state"], "collected");
    // Monarch's own process wrote its profile where its own variable says;
    // the test's is not there.
    let theirs: Vec<String> = std::fs::read_dir(&own)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        !theirs.contains(&format!("monarch-{}.profraw", pid_of(&r, id))),
        "{theirs:?}"
    );
}

#[test]
fn subprocess_profile_kept_apart() {
    let dir = new_dir();
    let r = run_in(instrumented(), &dir, &["--filter", "prof::f_spawns"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let id = "fixture_coverage::prof::f_spawns";
    let p = profile(&r, id);
    assert_eq!(p["state"], "collected", "{p}");
    assert_eq!(
        p["file"],
        format!("{}/{}.profraw", sha256_hex(id.as_bytes()), pid_of(&r, id))
    );
    assert_eq!(
        p["other_files"], 1,
        "the subprocess's profile is counted, not taken: {p}"
    );
    // TOR-MON-303: `Command` started it with `posix_spawn`, not `fork`.
    assert_eq!(p["fork_free"], true, "{p}");
    let files = std::fs::read_dir(dir.join(sha256_hex(id.as_bytes())))
        .unwrap()
        .count();
    assert_eq!(files, 2);
}

// --- collecting the profile (TOR-MON-294 to 298) -----------------------------

#[test]
fn uninstrumented_binary() {
    let dir = new_dir();
    let r = run_in(PLAIN, &dir, &["--filter", "prof::a_pass"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let p = profile(&r, "fixture_coverage::prof::a_pass");
    assert_eq!(p["state"], "absent", "{p}");
    assert_eq!(p["exited"], true);
    assert_eq!(p["other_files"], 0);
    assert!(
        p.get("bytes").is_none() && p.get("sha256").is_none() && p.get("reason").is_none(),
        "{p}"
    );
    schema_valid(&r);
}

#[test]
fn unreadable_profile() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &[
            "--filter",
            "prof::g_blocks_its_profile",
            "--filter",
            "prof::a_pass",
        ],
    );
    // TOR-MON-299: the unreadable profile changes no status or exit status.
    assert_eq!(r.code, 0, "{}", r.stderr);
    let p = profile(&r, "fixture_coverage::prof::g_blocks_its_profile");
    assert_eq!(p["state"], "unreadable", "{p}");
    assert!(
        p["reason"].as_str().unwrap().contains("not a regular file"),
        "{p}"
    );
    assert!(p.get("bytes").is_none() && p.get("sha256").is_none(), "{p}");
    assert_eq!(
        r.test("fixture_coverage::prof::g_blocks_its_profile")["status"],
        "pass"
    );
    assert_eq!(r.summary()["verdict"], "pass");
    schema_valid(&r);
}

#[test]
fn digest_recorded() {
    let dir = new_dir();
    let r = run_in(instrumented(), &dir, &["--filter", "prof::a_pass"]);
    let p = profile(&r, "fixture_coverage::prof::a_pass");
    let bytes = std::fs::read(dir.join(p["file"].as_str().unwrap())).unwrap();
    assert!(!bytes.is_empty());
    assert_eq!(p["bytes"], bytes.len() as u64);
    assert_eq!(p["sha256"], sha256_hex(&bytes));
}

#[test]
fn timeout_no_profile() {
    let dir = new_dir();
    let r = run_in(instrumented(), &dir, &["--filter", "prof::e_hangs"]);
    let id = "fixture_coverage::prof::e_hangs";
    assert_eq!(r.test(id)["status"], "timeout");
    let p = profile(&r, id);
    assert_eq!(p["exited"], false, "{p}");
    assert_eq!(
        p["state"], "absent",
        "a process killed at its timeout writes no profile: {p}"
    );
}

#[test]
fn signal_not_exited() {
    let dir = new_dir();
    let r = run_in(instrumented(), &dir, &["--filter", "prof::d_aborts"]);
    let id = "fixture_coverage::prof::d_aborts";
    assert_eq!(r.test(id)["status"], "crash");
    assert_eq!(profile(&r, id)["exited"], false);
}

#[test]
fn panic_exited() {
    let dir = new_dir();
    let r = run_in(instrumented(), &dir, &["--filter", "prof::c_panics"]);
    let id = "fixture_coverage::prof::c_panics";
    assert_eq!(r.test(id)["status"], "panic");
    let p = profile(&r, id);
    assert_eq!(p["exited"], true, "{p}");
    assert_eq!(p["state"], "collected", "{p}");
}

// --- status, header, summary (TOR-MON-299 to 302) ----------------------------

/// Every test's status, the verdict and the exit status are the same with
/// and without the option, instrumented or not.
#[test]
fn status_unchanged() {
    let statuses = |r: &Run| -> Vec<(String, String)> {
        r.kind("test")
            .iter()
            .map(|t| {
                (
                    t["id"].as_str().unwrap().to_owned(),
                    t["status"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let without = run_without(instrumented(), &[]);
    for r in [
        run_in(instrumented(), &new_dir(), &[]),
        run_in(PLAIN, &new_dir(), &[]),
    ] {
        assert_eq!(r.code, without.code, "{}", r.stderr);
        assert_eq!(statuses(&r), statuses(&without));
        assert_eq!(r.summary()["verdict"], without.summary()["verdict"]);
        assert_eq!(r.summary()["counts"], without.summary()["counts"]);
    }
}

#[test]
fn header_records_directory() {
    let base = tmp("cwd");
    std::fs::create_dir(&base).unwrap();
    let results = tmp("results.jsonl");
    let mut cmd = command(PLAIN);
    cmd.current_dir(&base)
        .args([
            "--coverage-profiles",
            "rel/../profiles",
            "--filter",
            "prof::a_pass",
            "--results",
        ])
        .arg(&results);
    // `rel` must exist for the relative path to be created through it.
    std::fs::create_dir(base.join("rel")).unwrap();
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let recorded = r.header()["coverage_profiles"]["directory"]
        .as_str()
        .unwrap()
        .to_owned();
    // The value joined to the working directory, as it is: not resolved.
    let joined = std::fs::canonicalize(&base)
        .unwrap()
        .join("rel/../profiles");
    assert_eq!(recorded, path_str(&joined));
    let absolute = new_dir();
    let r = run_in(PLAIN, &absolute, &["--filter", "prof::a_pass"]);
    assert_eq!(
        r.header()["coverage_profiles"]["directory"],
        path_str(&absolute)
    );
}

#[test]
fn summary_counts() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &[
            "--filter",
            "prof::a_pass",
            "--filter",
            "prof::c_panics",
            "--filter",
            "prof::e_hangs",
            "--filter",
            "prof::g_blocks_its_profile",
        ],
    );
    let c = &r.summary()["coverage_profiles"];
    assert_eq!(
        (
            c["collected"].as_u64(),
            c["absent"].as_u64(),
            c["unreadable"].as_u64()
        ),
        (Some(2), Some(1), Some(1)),
        "{c}"
    );
    let states: Vec<Value> = r
        .kind("test")
        .iter()
        .map(|t| t["coverage_profile"]["state"].clone())
        .collect();
    assert_eq!(states.len(), 4);
    schema_valid(&r);
}

#[test]
fn absent_without_option() {
    let r = run_without(instrumented(), &["--filter", "prof::a_pass"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.header().get("coverage_profiles").is_none());
    assert!(r.summary().get("coverage_profiles").is_none());
    assert!(
        r.kind("test")
            .iter()
            .all(|t| t.get("coverage_profile").is_none())
    );
    schema_valid(&r);
}

// --- review of the first implementation --------------------------------------

/// TOR-MON-288: a configuration error found after the directory is created
/// removes it again.
#[test]
fn removed_after_configuration_error() {
    let dir = new_dir();
    let results = tmp("missing").join("r.jsonl");
    let mut cmd = command(PLAIN);
    cmd.arg("--coverage-profiles")
        .arg(&dir)
        .args(["--filter", "prof::a_pass", "--results"])
        .arg(&results);
    let r = finish(&mut cmd, results);
    config_error(&r, "TOR-MON-104");
    assert!(!dir.exists(), "the coverage directory is removed");
}

/// TOR-MON-290, 293: a relative value is made absolute once, and that one
/// path is the one every test's variable and the header use.
#[test]
fn relative_value() {
    let base = tmp("cwd");
    std::fs::create_dir_all(base.join("rel")).unwrap();
    let results = tmp("results.jsonl");
    let mut cmd = command(instrumented());
    cmd.current_dir(&base)
        .env("LLVM_PROFILE_FILE", own_profiles())
        .args([
            "--coverage-profiles",
            "rel/../profiles",
            "--filter",
            "prof::a_pass",
            "--filter",
            "prof::b_fail",
            "--results",
        ])
        .arg(&results);
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 1, "{}", r.stderr);
    let directory = r.header()["coverage_profiles"]["directory"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(Path::new(&directory).is_absolute(), "{directory}");
    for id in [
        "fixture_coverage::prof::a_pass",
        "fixture_coverage::prof::b_fail",
    ] {
        let expected = format!("{directory}/{}/%p.profraw", sha256_hex(id.as_bytes()));
        assert_eq!(printed_profile_file(&r, id), expected);
        assert_eq!(profile(&r, id)["state"], "collected");
    }
}

/// TOR-MON-290: a working directory whose path is not UTF-8. macOS refuses
/// to create one, so there the condition cannot arise.
#[cfg(unix)]
#[test]
fn non_utf8_working_directory() {
    use std::os::unix::ffi::OsStrExt;
    let parent = tmp("cwd");
    std::fs::create_dir(&parent).unwrap();
    let cwd = parent.join(std::ffi::OsStr::from_bytes(b"w\xff"));
    if let Err(e) = std::fs::create_dir(&cwd) {
        #[cfg(not(target_os = "macos"))]
        panic!("only macOS refuses such a name: {e}");
        #[cfg(target_os = "macos")]
        {
            let _ = e;
            return;
        }
    }
    let results = tmp("results.jsonl");
    let mut cmd = command(PLAIN);
    cmd.current_dir(&cwd)
        .args([
            "--coverage-profiles",
            "profiles",
            "--filter",
            "prof::a_pass",
            "--results",
        ])
        .arg(&results);
    let r = finish(&mut cmd, results);
    config_error(&r, "TOR-MON-300");
    assert!(!cwd.join("profiles").exists());
}

/// TOR-MON-292: a test's directory that cannot be created means its process
/// cannot be started, and TOR-MON-048 applies.
#[test]
fn test_directory_not_created() {
    let dir = new_dir();
    let later = "fixture_coverage::prof::l_after";
    let results = tmp("results.jsonl");
    let mut cmd = command(PLAIN);
    cmd.env("MONARCH_VV_TAKE_DIR", sha256_hex(later.as_bytes()))
        .arg("--coverage-profiles")
        .arg(&dir)
        .args([
            "--filter",
            "prof::k_takes_a_later_directory",
            "--filter",
            "prof::l_after",
            "--results",
        ])
        .arg(&results);
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr.contains("TOR-MON-048") && r.stderr.contains("coverage directory"),
        "{}",
        r.stderr
    );
    assert_eq!(
        r.test_ids(),
        ["fixture_coverage::prof::k_takes_a_later_directory"]
    );
}

/// TOR-MON-294: a symbolic link at the profile's path is not followed, even
/// when the runtime wrote the profile through it.
#[cfg(unix)]
#[test]
fn symbolic_link_not_followed() {
    let dir = new_dir();
    let target = tmp("linked.profraw");
    let results = tmp("results.jsonl");
    let mut cmd = command(instrumented());
    cmd.env("LLVM_PROFILE_FILE", own_profiles())
        .env("MONARCH_VV_LINK_TARGET", &target)
        .arg("--coverage-profiles")
        .arg(&dir)
        .args(["--filter", "prof::i_links_its_profile", "--results"])
        .arg(&results);
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(target.is_file(), "the runtime wrote through the link");
    let p = profile(&r, "fixture_coverage::prof::i_links_its_profile");
    assert_eq!(p["state"], "unreadable", "{p}");
    assert!(
        p["reason"].as_str().unwrap().contains("symbolic link"),
        "{p}"
    );
    schema_valid(&r);
}

/// TOR-MON-298: a test's directory that cannot be listed leaves the count
/// unknown, and the profile is not taken.
#[cfg(unix)]
#[test]
fn directory_not_listable() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &["--filter", "prof::j_hides_its_directory"],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let p = profile(&r, "fixture_coverage::prof::j_hides_its_directory");
    assert_eq!(p["state"], "unreadable", "{p}");
    assert!(
        p["reason"].as_str().unwrap().contains("cannot be listed"),
        "{p}"
    );
    assert_eq!(p["other_files"], 0);
    assert!(p.get("bytes").is_none() && p.get("sha256").is_none(), "{p}");
    schema_valid(&r);
}

/// TOR-MON-298: a test that puts a symbolic link in place of its
/// directory has its profile, written through the link, not taken.
#[test]
fn directory_replaced_by_a_link() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &["--filter", "prof::t_replaces_its_directory"],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let p = profile(&r, "fixture_coverage::prof::t_replaces_its_directory");
    assert_eq!(p["state"], "unreadable", "{p}");
    assert!(
        p["reason"]
            .as_str()
            .unwrap()
            .contains("is not a directory but a symbolic link"),
        "{p}"
    );
    assert_eq!(p["other_files"], 0);
    assert!(p.get("bytes").is_none() && p.get("sha256").is_none(), "{p}");
    schema_valid(&r);
}

/// TOR-MON-294: a real directory put in place of the test's
/// own is not read: only the directory Monarch created is.
#[test]
fn substituted_test_directory_not_read() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &["--filter", "prof::v_substitutes_its_directory"],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let p = profile(&r, "fixture_coverage::prof::v_substitutes_its_directory");
    assert!(
        dir.join(p["file"].as_str().unwrap()).is_file(),
        "a profile is at the name: {p}"
    );
    assert_eq!(p["state"], "unreadable", "{p}");
    assert!(
        p["reason"]
            .as_str()
            .unwrap()
            .contains("not the directory Monarch created"),
        "{p}"
    );
    assert!(p.get("bytes").is_none() && p.get("sha256").is_none(), "{p}");
    schema_valid(&r);
}

/// TOR-MON-294: the test's directory is held open from its
/// creation, so one removed and made again under its name, which may be
/// given the removed one's inode, is not read either.
#[test]
fn recreated_test_directory_not_read() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &["--filter", "prof::w_recreates_its_directory"],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let p = profile(&r, "fixture_coverage::prof::w_recreates_its_directory");
    assert!(
        dir.join(p["file"].as_str().unwrap()).is_file(),
        "a profile is at the name: {p}"
    );
    assert_eq!(p["state"], "unreadable", "{p}");
    assert!(
        p["reason"]
            .as_str()
            .unwrap()
            .contains("not the directory Monarch created"),
        "{p}"
    );
    assert!(p.get("bytes").is_none() && p.get("sha256").is_none(), "{p}");
    schema_valid(&r);
}

/// TOR-MON-294: the coverage directory is held open from its
/// creation, so one put in its place while a test runs is not read: the
/// profile written into the replacement is not collected.
#[test]
fn replaced_coverage_directory_not_read() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &["--filter", "prof::u_replaces_the_coverage_directory"],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let id = "fixture_coverage::prof::u_replaces_the_coverage_directory";
    let p = profile(&r, id);
    let written = dir.join(p["file"].as_str().unwrap());
    assert!(
        written.is_file(),
        "the runtime wrote into the replacement: {p}"
    );
    assert_eq!(
        p["state"], "absent",
        "nothing is read from the replacement: {p}"
    );
    schema_valid(&r);
}

// --- second review ------------------------------------------------------------

/// TOR-MON-303: a process created by `fork` keeps the child's profile file
/// name, so the profile is marked; one started by `posix_spawn` (as
/// `Command` starts one) is not created by `fork`.
#[test]
fn fork_recorded() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &[
            "--filter",
            "prof::m_forks",
            "--filter",
            "prof::a_pass",
            "--filter",
            "prof::f_spawns",
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let forked = profile(&r, "fixture_coverage::prof::m_forks");
    assert_eq!(forked["fork_free"], !cfg!(unix), "{forked}");
    for id in [
        "fixture_coverage::prof::a_pass",
        "fixture_coverage::prof::f_spawns",
    ] {
        assert_eq!(profile(&r, id)["fork_free"], true, "{id}");
    }
    schema_valid(&r);
}

/// TOR-MON-288: with the results file inside the coverage directory and a
/// scratch directory that cannot be made, nothing is left behind.
#[test]
fn nothing_left_when_scratch_fails() {
    let dir = new_dir();
    let not_a_dir = tmp("tmpdir-file");
    std::fs::write(&not_a_dir, b"x").unwrap();
    let results = dir.join("r.jsonl");
    let mut cmd = command(PLAIN);
    cmd.env("TMPDIR", &not_a_dir)
        .arg("--coverage-profiles")
        .arg(&dir)
        .args(["--filter", "prof::a_pass", "--results"])
        .arg(&results);
    let r = finish(&mut cmd, results);
    config_error(&r, "TOR-MON-102");
    assert!(!dir.exists(), "the coverage directory is not left behind");
}

// --- third review ---------------------------------------------------------------

/// TOR-MON-303, the reviewer's probes: a fork after the test changed its
/// working directory under a relative TMPDIR, and a fork with no file
/// descriptor free, are both seen.
#[cfg(unix)]
#[test]
fn fork_seen_after_chdir_and_without_descriptors() {
    let dir = new_dir();
    let base = tmp("cwd");
    std::fs::create_dir_all(base.join("tmp")).unwrap();
    let results = tmp("results.jsonl");
    let mut cmd = command(instrumented());
    cmd.current_dir(&base)
        .env("TMPDIR", "tmp")
        .env("LLVM_PROFILE_FILE", own_profiles())
        .arg("--coverage-profiles")
        .arg(&dir)
        .args([
            "--filter",
            "prof::p_forks_after_chdir",
            "--filter",
            "prof::q_forks_without_descriptors",
            "--results",
        ])
        .arg(&results);
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 0, "both tests pass: {}", r.stderr);
    for id in [
        "fixture_coverage::prof::p_forks_after_chdir",
        "fixture_coverage::prof::q_forks_without_descriptors",
    ] {
        assert_eq!(r.test(id)["status"], "pass", "{id}");
        let p = profile(&r, id);
        assert_eq!(p["fork_free"], false, "{id}: {p}");
    }
    schema_valid(&r);
}

/// TOR-MON-303: a child that delivered no complete result established
/// nothing, so its profile is not fork-free.
#[test]
fn no_result_is_not_fork_free() {
    let dir = new_dir();
    let r = run_in(
        instrumented(),
        &dir,
        &[
            "--filter",
            "prof::r_exits_early",
            "--filter",
            "prof::d_aborts",
        ],
    );
    let early = profile(&r, "fixture_coverage::prof::r_exits_early");
    assert_eq!(
        r.test("fixture_coverage::prof::r_exits_early")["status"],
        "crash"
    );
    assert_eq!(
        early["exited"], true,
        "it exited, without a result: {early}"
    );
    assert_eq!(early["fork_free"], false, "{early}");
    assert_eq!(
        profile(&r, "fixture_coverage::prof::d_aborts")["fork_free"],
        false
    );
}

/// TOR-MON-303, the reviewer's third probe: a fork handler registered
/// before Monarch's ends the new process first, and the attempt is still
/// noted, in the test's process, before the new process exists.
#[cfg(unix)]
#[test]
fn fork_seen_despite_earlier_handler() {
    let dir = new_dir();
    let results = tmp("results.jsonl");
    let mut cmd = command(instrumented());
    cmd.env("LLVM_PROFILE_FILE", own_profiles())
        .env("MONARCH_VV_EARLY_ATFORK", "1")
        .arg("--coverage-profiles")
        .arg(&dir)
        .args([
            "--filter",
            "prof::s_forks_with_early_handler",
            "--filter",
            "prof::a_pass",
            "--results",
        ])
        .arg(&results);
    let r = finish(&mut cmd, results);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let id = "fixture_coverage::prof::s_forks_with_early_handler";
    assert_eq!(r.test(id)["status"], "pass");
    let p = profile(&r, id);
    assert_eq!(p["state"], "collected", "{p}");
    assert_eq!(p["fork_free"], false, "{p}");
    // Registering a handler forks nothing.
    assert_eq!(
        profile(&r, "fixture_coverage::prof::a_pass")["fork_free"],
        true
    );
}
