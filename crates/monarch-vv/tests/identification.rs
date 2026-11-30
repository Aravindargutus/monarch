//! TOR-MON-160 through 168: run identification.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{
    FIXTURE, Run, clean_repo, command, config_error, finish, git, path_str, requirements_file, run,
    tmp,
};

fn sha256(path: &Path) -> String {
    Sha256::digest(std::fs::read(path).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Runs the fixture with `args` and environment `env`, in directory `cwd`.
fn run_in(cwd: &Path, env: &[(&str, &str)], args: &[&str]) -> Run {
    let results = tmp("ident.jsonl");
    let mut cmd = command(FIXTURE);
    cmd.current_dir(cwd)
        .args(args)
        .args(["--filter", "fixture::cov::one", "--results"])
        .arg(&results);
    for (k, v) in env {
        cmd.env(k, v);
    }
    finish(&mut cmd, results)
}

#[test]
fn executable_digest() {
    let h = run(FIXTURE, &["--filter", "fixture::cov::one"]).header();
    let exe = Path::new(FIXTURE).canonicalize().unwrap();
    let recorded = Path::new(h["executable"]["path"].as_str().unwrap())
        .canonicalize()
        .unwrap();
    assert_eq!(recorded, exe);
    assert_eq!(h["executable"]["sha256"], sha256(&exe));
}

#[test]
fn input_digests() {
    let dir = tmp("inputs");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/nav.tdf"), "TDF 1\n").unwrap();
    std::fs::write(dir.join("board one.bdf"), "BDF\n").unwrap();
    std::fs::write(dir.join("manifest.txt"), "data/nav.tdf\nboard one.bdf\n").unwrap();
    let reqs = requirements_file("F-1\nF-2\nF-3\n");
    let cases = requirements_file("TC-1\nTC-2\n");
    let couplings = requirements_file("DC-1\nCC-2\n");
    let disp = requirements_file(
        r#"{"test": "fixture::cov::one", "explanation": "x", "reviewer": "r", "date": "2026-11-27"}"#,
    );
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::one",
            "--requirements",
            path_str(&reqs),
            "--test-cases",
            path_str(&cases),
            "--couplings",
            path_str(&couplings),
            "--dispositions",
            path_str(&disp),
            "--artifacts",
            path_str(&dir.join("manifest.txt")),
        ],
    );
    let inputs = r.header()["inputs"].as_array().unwrap().clone();
    let expected: Vec<(&str, PathBuf)> = vec![
        ("requirements", reqs),
        ("test_cases", cases),
        ("couplings", couplings),
        ("dispositions", disp),
        ("artifact", dir.join("data/nav.tdf")),
        ("artifact", dir.join("board one.bdf")),
    ];
    assert_eq!(inputs.len(), expected.len(), "{inputs:?}");
    for (input, (role, path)) in inputs.iter().zip(&expected) {
        let path = path.canonicalize().unwrap();
        assert_eq!(input["role"], *role);
        assert_eq!(Path::new(input["path"].as_str().unwrap()), path);
        assert_eq!(input["bytes"], std::fs::metadata(&path).unwrap().len());
        assert_eq!(input["sha256"], sha256(&path));
    }
}

#[test]
fn manifest_parsed() {
    let dir = tmp("manifest");
    std::fs::create_dir_all(dir.join("cfg")).unwrap();
    std::fs::write(dir.join("cfg/app.cfg"), "k=v\n").unwrap();
    std::fs::write(
        dir.join("m.txt"),
        "# test data for the formal run\n\n   cfg/app.cfg   \r\n\t# indented comment\n",
    )
    .unwrap();
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::cov::one",
            "--artifacts",
            path_str(&dir.join("m.txt")),
        ],
    );
    let inputs = r.header()["inputs"].as_array().unwrap().clone();
    assert_eq!(inputs.len(), 1);
    assert_eq!(
        Path::new(inputs[0]["path"].as_str().unwrap()),
        dir.join("cfg/app.cfg").canonicalize().unwrap(),
        "relative to the manifest's directory, not the working directory"
    );
}

#[test]
fn manifest_errors() {
    let dir = tmp("manifest-errors");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.bin"), "a").unwrap();
    for (content, needle) in [
        ("", "lists no path"),
        ("# only comments\n", "lists no path"),
        ("a.bin\n./a.bin\n", "listed more than once"),
        ("missing.bin\n", "cannot read artifact"),
        (".\n", "is not a file"),
    ] {
        std::fs::write(dir.join("m.txt"), content).unwrap();
        let r = run(FIXTURE, &["--artifacts", path_str(&dir.join("m.txt"))]);
        config_error(&r, "TOR-MON-163");
        assert!(r.stderr.contains(needle), "{content:?}: {}", r.stderr);
    }
    let r = run(
        FIXTURE,
        &["--artifacts", path_str(&dir.join("no-manifest.txt"))],
    );
    config_error(&r, "TOR-MON-163");
}

#[test]
fn operator_from_option() {
    let r = run_in(
        Path::new("."),
        &[("GITHUB_ACTOR", "octocat")],
        &["--operator", "Q. Tester"],
    );
    assert_eq!(
        r.header()["operator"],
        json!({"name": "Q. Tester", "source": "option"})
    );
}

/// the header records the operator as nonblank text, so a blank
/// `--operator`, as an unset variable gives, is refused.
#[test]
fn operator_blank() {
    for blank in ["", "   ", "--operator="] {
        let args: &[&str] = if blank.starts_with("--") {
            &[blank]
        } else {
            &["--operator", blank]
        };
        let r = run(FIXTURE, args);
        config_error(&r, "TOR-MON-164");
        assert!(
            r.stderr.contains("`--operator` must have text"),
            "{blank:?}: {}",
            r.stderr
        );
    }
}

#[test]
fn operator_from_github() {
    let r = run_in(Path::new("."), &[("GITHUB_ACTOR", "octocat")], &[]);
    assert_eq!(
        r.header()["operator"],
        json!({"name": "octocat", "source": "github_actor"})
    );
}

#[test]
fn operator_from_os() {
    let r = run_in(
        Path::new("."),
        &[("USER", "os-person"), ("GITHUB_ACTOR", "")],
        &[],
    );
    assert_eq!(
        r.header()["operator"],
        json!({"name": "os-person", "source": "os_user"})
    );
}

#[test]
fn revision_clean() {
    let repo = clean_repo();
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let r = run_in(&repo, &[], &[]);
    assert_eq!(
        r.header()["revision"],
        json!({"available": true, "commit": head, "modified": false})
    );
}

#[test]
fn revision_modified() {
    let repo = clean_repo();
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    let r = run_in(&repo, &[], &[]);
    assert_eq!(r.header()["revision"]["modified"], true);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    std::fs::write(repo.join("new.txt"), "untracked\n").unwrap();
    assert_eq!(
        run_in(&repo, &[], &[]).header()["revision"]["modified"],
        true,
        "untracked files count"
    );
}

#[test]
fn revision_unavailable() {
    let dir = tmp("not-a-repo");
    std::fs::create_dir_all(&dir).unwrap();
    let r = run_in(
        &dir,
        &[("GIT_CEILING_DIRECTORIES", path_str(dir.parent().unwrap()))],
        &[],
    );
    assert_eq!(r.header()["revision"], json!({"available": false}));
}

#[test]
fn github_context() {
    let env = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_REPOSITORY", "Aravindargutus/monarch"),
        ("GITHUB_WORKFLOW", "V&V Linux x86_64"),
        ("GITHUB_RUN_ID", "123"),
        ("GITHUB_RUN_ATTEMPT", "2"),
        ("GITHUB_REF", "refs/heads/close-gaps"),
        ("GITHUB_SHA", "abc"),
        ("GITHUB_ACTOR", "octocat"),
    ];
    let r = run_in(Path::new("."), &env, &[]);
    assert_eq!(
        r.header()["github"],
        json!({
            "repository": "Aravindargutus/monarch", "workflow": "V&V Linux x86_64", "run_id": "123",
            "run_attempt": "2", "ref": "refs/heads/close-gaps", "sha": "abc", "actor": "octocat"
        })
    );
}

#[test]
fn no_github_context() {
    let r = run_in(Path::new("."), &[("GITHUB_ACTIONS", "false")], &[]);
    assert!(r.header().get("github").is_none());
}

#[test]
fn verdict_pass() {
    let r = run(FIXTURE, &["--filter", "fixture::cov::one"]);
    assert_eq!(r.summary()["verdict"], "pass");
    assert_eq!(r.code, 0);
}

#[test]
fn verdict_fail() {
    for filter in [
        "fixture::cov::",
        "fixture::status::row1_timeout",
        "fixture::status::row5_no_checks",
    ] {
        let r = run(FIXTURE, &["--filter", filter]);
        assert_eq!(r.summary()["verdict"], "fail", "{filter}");
        assert_eq!(r.code, 1);
    }
}

#[test]
fn finish_time() {
    let r = run(FIXTURE, &["--filter", "fixture::exec::sleeps_50ms"]);
    let (start, end) = (
        r.header()["started_utc"].clone(),
        r.summary()["finished_utc"].clone(),
    );
    let end = end.as_str().unwrap();
    assert_eq!(end.len(), 20);
    assert!(end.ends_with('Z') && &end[10..11] == "T");
    assert!(
        end >= start.as_str().unwrap(),
        "RFC 3339 UTC strings order chronologically"
    );
    let _: Value = r.summary();
}

/// A listed file that exists but cannot be read (TOR-MON-163).
#[test]
fn manifest_unreadable_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tmp("manifest-unreadable");
    std::fs::create_dir_all(&dir).unwrap();
    let secret = dir.join("secret.bin");
    std::fs::write(&secret, "s").unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&secret).is_ok() {
        eprintln!("skipped: permissions do not apply to this user (root)");
        return;
    }
    std::fs::write(dir.join("m.txt"), "secret.bin\n").unwrap();
    let r = run(FIXTURE, &["--artifacts", path_str(&dir.join("m.txt"))]);
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o644)).unwrap();
    config_error(&r, "TOR-MON-163");
    assert!(r.stderr.contains("secret.bin"), "{}", r.stderr);
}

/// TOR-MON-161: an input file is read once, and its digest describes the
/// bytes that governed the run. Named pipes can be read only once, so a
/// second read for the digest would wait for a writer that never comes.
#[test]
fn inputs_read_once() {
    let fifo = |name: &str, content: &'static str| {
        let path = tmp(name);
        assert!(
            Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let writer = path.clone();
        std::thread::spawn(move || std::fs::write(writer, content).unwrap());
        path
    };
    let requirements = fifo("once-requirements", "F-1\nF-2\nF-3\n");
    let dispositions = fifo("once-dispositions", "");
    let results = tmp("once.jsonl");
    let mut child = support::command(FIXTURE)
        .args([
            "--filter",
            "fixture::sel::alpha",
            "--requirements",
            path_str(&requirements),
            "--dispositions",
            path_str(&dispositions),
            "--results",
            path_str(&results),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            panic!("the run waited for a second read of an input");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
    assert_eq!(status.code(), Some(0), "{stderr}");
    let header: serde_json::Value = serde_json::from_str(
        std::fs::read_to_string(&results)
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    let inputs = header["inputs"].as_array().unwrap();
    let digest = |text: &str| -> String {
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    assert_eq!(inputs[0]["role"], "requirements");
    assert_eq!(inputs[0]["sha256"], digest("F-1\nF-2\nF-3\n"));
    assert_eq!(inputs[1]["role"], "dispositions");
    assert_eq!(inputs[1]["sha256"], digest(""));
}
