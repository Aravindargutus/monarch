//! Runs fixture binaries and reads their results files.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

pub const FIXTURE: &str = env!("CARGO_BIN_EXE_fixture");
pub const FORMAL: &str = env!("CARGO_BIN_EXE_fixture_formal");
pub const EMPTY: &str = env!("CARGO_BIN_EXE_fixture_empty");
pub const SPAWN: &str = env!("CARGO_BIN_EXE_fixture_spawn");
pub const ONCE: &str = env!("CARGO_BIN_EXE_fixture_once");
pub const FIXTURE_SOURCE: &str = include_str!("../../src/bin/fixture.rs");

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub fn tmp(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "{name}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ))
}

pub fn requirements_file(content: &str) -> PathBuf {
    let path = tmp("requirements.txt");
    std::fs::write(&path, content).unwrap();
    path
}

pub fn path_str(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Line number of the fixture source line containing `// marker:<name>`.
pub fn marker_line(name: &str) -> u64 {
    let needle = format!("// marker:{name}");
    FIXTURE_SOURCE
        .lines()
        .position(|l| l.contains(&needle))
        .map(|i| i as u64 + 1)
        .unwrap_or_else(|| panic!("marker {name} not in fixture"))
}

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub results: PathBuf,
}

impl Run {
    pub fn text(&self) -> String {
        std::fs::read_to_string(&self.results).unwrap_or_default()
    }

    pub fn records(&self) -> Vec<Value> {
        self.text()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("bad line {l}: {e}")))
            .collect()
    }

    pub fn kind(&self, kind: &str) -> Vec<Value> {
        self.records()
            .into_iter()
            .filter(|r| r["record"] == kind)
            .collect()
    }

    pub fn test(&self, id: &str) -> Value {
        self.kind("test")
            .into_iter()
            .find(|r| r["id"] == id)
            .unwrap_or_else(|| panic!("no record for {id}; stderr: {}", self.stderr))
    }

    pub fn test_ids(&self) -> Vec<String> {
        self.kind("test")
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect()
    }

    pub fn header(&self) -> Value {
        self.records()
            .into_iter()
            .next()
            .expect("results file has a first line")
    }

    pub fn summary(&self) -> Value {
        self.records()
            .into_iter()
            .last()
            .expect("results file has a last line")
    }

    pub fn results_exist(&self) -> bool {
        self.results.exists()
    }
}

/// A fixture command with the GitHub Actions context removed, so results do
/// not depend on whether the suite itself runs in CI (TOR-MON-164, 166).
pub fn command(bin: &str) -> Command {
    let mut c = Command::new(bin);
    c.env("RUST_BACKTRACE", "0")
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_ACTOR");
    c
}

/// Runs `cmd` (already given its arguments) and collects its output.
pub fn finish(cmd: &mut Command, results: PathBuf) -> Run {
    let out = cmd.output().expect("fixture starts");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        results,
    }
}

/// Runs `bin` with `args`, adding `--results <tmp>` unless `args` contains `--results`.
pub fn run(bin: &str, args: &[&str]) -> Run {
    let results = tmp("results.jsonl");
    let mut cmd = command(bin);
    cmd.args(args);
    if !args.iter().any(|a| a.starts_with("--results")) {
        cmd.arg("--results").arg(&results);
    }
    let out = cmd.output().expect("fixture starts");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        results,
    }
}

/// Runs `bin` with exactly `args` (no results file added).
pub fn run_plain(bin: &str, args: &[&str]) -> Run {
    let out = command(bin).args(args).output().expect("fixture starts");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        results: PathBuf::new(),
    }
}

pub fn config_error(run: &Run, requirement: &str) {
    assert_eq!(
        run.code, 2,
        "stdout: {}\nstderr: {}",
        run.stdout, run.stderr
    );
    assert!(
        run.stderr.contains(requirement),
        "stderr does not cite {requirement}: {}",
        run.stderr
    );
    assert!(
        !run.stdout.contains(" executed:"),
        "a test ran: {}",
        run.stdout
    );
}

/// Runs `git` in `dir` with a fixed identity, panicking on failure.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A new Git repository with one commit and no uncommitted changes.
pub fn clean_repo() -> PathBuf {
    let dir = tmp("repo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "c"]);
    dir
}

/// As `run_plain`, with `dir` as the working directory.
pub fn run_plain_in(bin: &str, args: &[&str], dir: &Path) -> Run {
    let mut cmd = command(bin);
    cmd.current_dir(dir).args(args);
    finish(&mut cmd, PathBuf::new())
}

/// Where Monarch's own process writes its profile when it is instrumented,
/// which would otherwise be `default.profraw` in the working directory.
pub fn own_profiles() -> PathBuf {
    let d = tmp("monarch-own");
    std::fs::create_dir_all(&d).unwrap();
    d.join("monarch-%p.profraw")
}

/// `fixture_coverage` built with `-C instrument-coverage`, once per suite run.
pub fn instrumented() -> &'static str {
    static BIN: OnceLock<String> = OnceLock::new();
    BIN.get_or_init(|| {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("instrumented");
        let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
            .current_dir(&workspace)
            .env("CARGO_TARGET_DIR", &target)
            .env("RUSTFLAGS", "-C instrument-coverage")
            // build scripts and proc macros are instrumented too, and run
            .env("LLVM_PROFILE_FILE", own_profiles())
            .env_remove("RUSTC_WRAPPER")
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            // takes precedence over RUSTFLAGS
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .args(["build", "-p", "monarch-vv", "--bin", "fixture_coverage"])
            .output()
            .expect("cargo starts");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let bin = target
            .join("debug")
            .join(format!("fixture_coverage{}", std::env::consts::EXE_SUFFIX));
        assert!(bin.exists(), "{}", bin.display());
        bin.to_str().unwrap().to_owned()
    })
}
