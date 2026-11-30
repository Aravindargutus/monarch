//! TOR §26: execution on a target. The image in `target-fixture` is built for
//! aarch64-unknown-none-softfloat and runs under QEMU's virt machine; the
//! host side is the `fixture_empty` binary, which registers no tests itself.
//! Needs `qemu-system-aarch64` and the `aarch64-unknown-none-softfloat` target.

mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use serde_json::Value;
use sha2::{Digest, Sha256};
use support::{EMPTY, FIXTURE, Run, config_error, path_str, tmp};

const QEMU: &str = "qemu-system-aarch64 -machine virt -cpu cortex-a53 -nographic -no-reboot -nodefaults -serial stdio -monitor none -kernel {image}";
const TRIPLE: &str = "aarch64-unknown-none-softfloat";
const P: &str = "target_fixture::tgt::";
const ENVIRONMENT: &str = "QEMU virt cortex-a53";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Starts a protocol line from the target (TOR-MON-268).
const START: &str = "\u{1e}@monarch ";

fn package(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
}

/// Cargo for a nested package: without the outer build's flags (coverage
/// instrumentation cannot build for a bare-metal target) or target directory.
fn cargo(dir: &Path, target_dir: &Path) -> Command {
    let mut c = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()));
    for (key, _) in std::env::vars() {
        let outer = key.starts_with("CARGO_") && key != "CARGO_HOME";
        if outer
            || key.starts_with("RUSTC")
            || key.contains("RUSTFLAGS")
            || key == "LLVM_PROFILE_FILE"
        {
            c.env_remove(key);
        }
    }
    c.current_dir(dir).arg("--quiet");
    c.env("CARGO_TARGET_DIR", target_dir);
    c
}

fn image() -> &'static Path {
    static IMAGE: OnceLock<PathBuf> = OnceLock::new();
    IMAGE.get_or_init(|| {
        let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("target-fixture-build");
        let out = cargo(&package("target-fixture"), &target_dir)
            .arg("build")
            .output()
            .expect("cargo starts");
        assert!(
            out.status.success(),
            "the target image did not build: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        target_dir.join(TRIPLE).join("debug/target-fixture")
    })
}

/// The instant a timed case starts from, once the image is built: the first
/// case to need the image builds it, and the cases waiting for it wait, so a
/// clock started before would count that build in the case's bound.
fn clock() -> std::time::Instant {
    image();
    std::time::Instant::now()
}

fn sha256(path: &Path) -> String {
    Sha256::digest(std::fs::read(path).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Runs the host side against `runner`, adding `--results` unless given.
fn run_with(runner: &str, args: &[&str]) -> Run {
    let results = tmp("target.jsonl");
    let mut cmd = support::command(EMPTY);
    cmd.args([
        "--target-image",
        path_str(image()),
        "--target-runner",
        runner,
    ])
    .args(args);
    if !args.contains(&"--environment") {
        cmd.args(["--environment", ENVIRONMENT]);
    }
    let plain = args
        .iter()
        .any(|a| ["--results", "--list", "--inventory"].contains(a));
    if !plain {
        cmd.arg("--results").arg(&results);
    }
    support::finish(&mut cmd, results)
}

fn run_target(args: &[&str]) -> Run {
    run_with(QEMU, args)
}

/// Every test in the `tgt` module, once.
fn full_run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| run_target(&["--filter", "target_fixture::tgt::*", "--jobs", "4"]))
}

fn test(name: &str) -> Value {
    full_run().test(&format!("{P}{name}"))
}

/// A shell script used as the runner command, in place of an emulator.
fn script(name: &str, body: &str) -> String {
    let path = tmp(name);
    std::fs::write(&path, body).unwrap();
    format!("/bin/sh {} {{image}}", path_str(&path))
}

/// The shell function `rec`, which writes its argument as a protocol line.
const REC: &str = "rec() { printf '\\036@monarch %s\\n' \"$1\"; }\n";

fn ready_json(version: &str, rustc: &str, command_max: usize) -> String {
    format!(
        r#"{{"ready":{{"protocol":"monarch-target/1","version":"{version}","target":"fake-target","rustc":"{rustc}","command_max":{command_max}}}}}"#
    )
}

fn fake_ready(version: &str) -> String {
    ready_json(version, "rustc fake", 1024)
}

fn listed(id: &str, expect_crash: bool, timeout_ms: Option<u64>) -> String {
    let timeout = timeout_ms.map_or("null".to_owned(), |t| t.to_string());
    format!(
        r#"{{"test":{{"id":"{id}","file":"f.rs","line":1,"requirements":["T-1"],"test_type":"normal","method":"low_level","coupling":[],"test_cases":[],"tags":[],"expect_crash":{expect_crash},"expect_stderr":null,"timeout_ms":{timeout}}}}}"#
    )
}

const CHECK: &str =
    r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"true","passed":true}}"#;

/// A runner speaking the protocol: it writes `ready`, lists `tests`, and for
/// any other command runs the shell code `run`, with the command in `$cmd`.
fn fake_with(ready: &str, tests: &[String], run: &str) -> String {
    let list: String = tests.iter().map(|t| format!("    rec '{t}'\n")).collect();
    script(
        "fake.sh",
        &format!(
            "{REC}rec '{ready}'\nread cmd\ncase \"$cmd\" in\n  list)\n{list}    rec '{{\"listed\":{}}}' ;;\n  *)\n{run}\n    ;;\nesac\n",
            tests.len()
        ),
    )
}

/// A runner speaking the protocol for one test, `fake::t`, whose run is `run`.
fn fake(run: &str) -> String {
    fake_with(&fake_ready(VERSION), &[listed("fake::t", false, None)], run)
}

// TOR-MON-260

#[test]
fn image_builds_without_std() {
    assert!(image().is_file(), "built for {TRIPLE}, which has no std");
    for krate in ["monarch-core", "monarch-target", "monarch-test"] {
        let lib = std::fs::read_to_string(package("..").join(krate).join("src/lib.rs")).unwrap();
        assert!(lib.contains("#![no_std]"), "{krate}");
        for forbidden in ["extern crate alloc", "extern crate std", "global_allocator"] {
            assert!(!lib.contains(forbidden), "{krate} uses {forbidden}");
        }
    }
}

// TOR-MON-261

/// The target's raw output for one command, without the host side.
fn raw(command: &str) -> String {
    let mut words = QEMU
        .split(' ')
        .map(|w| w.replace("{image}", path_str(image())));
    let mut child = Command::new(words.next().unwrap())
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(format!("{command}\n").as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn ready_line() {
    let text = raw("list");
    let first = text.lines().next().unwrap();
    let ready: Value = serde_json::from_str(first.strip_prefix(START).unwrap()).unwrap();
    assert_eq!(ready["ready"]["protocol"], "monarch-target/1");
    assert_eq!(ready["ready"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(ready["ready"]["target"], TRIPLE);
    // TOR-MON-269
    assert_eq!(ready["ready"]["command_max"], 1024);
    assert!(
        ready["ready"]["rustc"]
            .as_str()
            .unwrap()
            .starts_with("rustc 1.97.1")
    );
    // TOR-MON-262: the agent itself lists in identity order.
    let ids: Vec<String> = text
        .lines()
        .filter_map(|l| l.strip_prefix(START))
        .filter_map(|j| serde_json::from_str::<Value>(j).ok())
        .filter_map(|v| v["test"]["id"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(ids, listed_ids());
}

// TOR-MON-262, 272

fn listed_ids() -> Vec<String> {
    let mut ids: Vec<String> = [
        "cases::large",
        "cases::small",
        "crash",
        "expected_crash",
        "fail_check",
        "hang",
        "hostile_text",
        "no_checks",
        "output",
        "panic_in_channel",
        "panic_in_debug",
        "panics",
        "pass_checks",
        "powers_off",
        "verify_stops",
        "with_fixture",
    ]
    .iter()
    .map(|n| format!("{P}{n}"))
    .collect();
    ids.insert(0, "target_fixture::stderr::wants_stderr".to_owned());
    ids
}

#[test]
fn list_inventory() {
    let path = tmp("target-inventory.jsonl");
    let r = run_target(&["--inventory", path_str(&path)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let records: Vec<Value> = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(records[0]["target"], TRIPLE);
    let ids: Vec<&str> = records[1..]
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, listed_ids(), "identity order");
    let by = |name: &str| {
        records
            .iter()
            .find(|r| r["id"] == format!("{P}{name}"))
            .unwrap()
    };
    let pass = by("pass_checks");
    assert_eq!(pass["requirements"], serde_json::json!(["T-1"]));
    assert_eq!(pass["test_cases"], serde_json::json!(["TC-T1"]));
    assert_eq!(pass["tags"], serde_json::json!(["quick"]));
    assert_eq!(pass["file"], "src/main.rs");
    assert_eq!(by("hang")["timeout_ms"], 500);
    assert_eq!(by("expected_crash")["expect_crash"], true);
    assert_eq!(by("panics")["test_type"], "robustness");
}

#[test]
fn list_from_target() {
    let r = run_target(&["--list"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(r.stdout.lines().collect::<Vec<_>>(), listed_ids());
}

// TOR-MON-263

#[test]
fn run_records_checks() {
    let t = test("pass_checks");
    assert_eq!(t["status"], "pass");
    let kinds: Vec<&str> = t["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "check", "check", "near", "rel", "ulps", "check", "check", "check"
        ]
    );
    let first = &t["checks"][0];
    assert_eq!(first["expression"], "x < y");
    assert_eq!(first["file"], "src/main.rs");
    assert_eq!(
        first["comparison"],
        serde_json::json!({"operator": "<", "lhs": "2", "rhs": "3"})
    );
    assert_eq!(t["checks"][4]["near"]["difference"], "1", "one ULP apart");
    assert_eq!(
        t["checks"][7]["comparison"]["rhs"], "Some(n) if n > 2",
        "pattern text as written"
    );
    assert_eq!(
        t["captures"],
        serde_json::json!([{"expression": "x * y", "value": "6"}])
    );
}

#[test]
fn verify_stops_test() {
    let t = test("verify_stops");
    assert_eq!(t["status"], "fail");
    let checks = t["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "nothing after the failed verify! ran");
    assert_eq!(checks[0]["kind"], "verify");
    let text = raw(&format!("run {P}verify_stops"));
    assert_eq!(
        text.lines().last(),
        Some(format!(r#"{START}{{"end":"verify_failed"}}"#).as_str()),
        "the end line states that a verify! failed"
    );
    let text = raw(&format!("run {P}output"));
    assert_eq!(
        text.lines().last(),
        Some(format!(r#"{START}{{"end":"returned"}}"#).as_str())
    );
}

// TOR-MON-264, 265

#[test]
fn panic_status() {
    let t = test("panics");
    assert_eq!(t["status"], "panic");
    let message = t["message"].as_str().unwrap();
    assert!(
        message.starts_with("panicked at src/main.rs:") && message.ends_with(": boom 7"),
        "{message}"
    );
    assert_eq!(
        t["checks"].as_array().unwrap().len(),
        1,
        "checks before the panic kept"
    );
}

#[test]
fn crash_line() {
    let t = test("crash");
    assert_eq!(t["status"], "crash");
    assert_eq!(
        t["message"],
        "the target reported a crash: exception vector 4, ESR_EL1 0x02000000"
    );
    assert_eq!(
        t["checks"].as_array().unwrap().len(),
        1,
        "checks before the crash kept"
    );
}

// TOR-MON-266

#[test]
fn assert_panics_rejected() {
    let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("target-reject-build");
    let out = cargo(&package("target-reject"), &target_dir)
        .arg("check")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "assert_panics! compiled for a target"
    );
    assert!(
        stderr.contains("`assert_panics!` is not available on a target")
            && stderr.contains("TOR-MON-266"),
        "{stderr}"
    );
}

// TOR-MON-267

#[test]
fn hostile_text() {
    let s = "q\"uote\\ \t tab \u{1} é ✓";
    let t = test("hostile_text");
    assert_eq!(t["checks"][0]["comparison"]["lhs"], format!("{s:?}"));
    assert_eq!(t["checks"][1]["message"], format!("message {s}"));
    assert_eq!(t["captures"][0]["value"], format!("{s:?}"));
}

// TOR-MON-270, 271

#[test]
fn runner_command() {
    let args = tmp("runner-args.txt");
    let copy = tmp("runner-image");
    let modes = tmp("runner-image-modes");
    let ready = fake_ready(VERSION);
    let path = tmp("args.sh");
    std::fs::write(
        &path,
        format!(
            "{REC}for a in \"$@\"; do echo \"$a\" >> {}; done\ncp \"$1\" {}\nls -ld \"$(dirname \"$1\")\" \"$1\" > {}\nrec '{ready}'\nread cmd\nrec '{{\"listed\":0}}'\n",
            path_str(&args),
            path_str(&copy),
            path_str(&modes)
        ),
    )
    .unwrap();
    let runner = format!(
        "/bin/sh {}  {{image}}   --x={{image}} last",
        path_str(&path)
    );
    let r = run_with(&runner, &[]);
    config_error(&r, "TOR-MON-103");
    let given = std::fs::read_to_string(&args).unwrap();
    let given: Vec<&str> = given.lines().collect();
    let staged = given[0];
    assert_eq!(
        given,
        [
            staged.to_owned(),
            format!("--x={staged}"),
            "last".to_owned()
        ],
        "split at spaces, every {{image}} replaced, no shell"
    );
    // TOR-MON-283: the runner receives a private copy of the image's bytes.
    assert_ne!(Path::new(staged), image());
    assert_eq!(
        Path::new(staged).file_name(),
        image().file_name(),
        "the copy keeps the image's file name"
    );
    assert_eq!(sha256(&copy), sha256(image()));
    // A directory and a read-only file only the user running Monarch can access.
    let modes = std::fs::read_to_string(&modes).unwrap();
    let modes: Vec<&str> = modes.lines().map(|l| &l[..10]).collect();
    assert_eq!(modes, ["drwx------", "-r--------"], "directory, then image");
    assert!(
        !Path::new(staged).exists(),
        "the copy is removed at the end"
    );
}

#[test]
fn runner_options_checked() {
    let img = path_str(image());
    for args in [
        vec!["--target-runner", QEMU],
        vec!["--target-image", img],
        vec![
            "--target-image",
            img,
            "--target-runner",
            "qemu-system-aarch64 -kernel x",
        ],
    ] {
        let r = support::run_plain(EMPTY, &args);
        config_error(&r, "TOR-MON-271");
    }
}

// TOR-MON-273

#[test]
fn list_boot_failure() {
    let paused = format!("{QEMU} -S");
    let r = run_with(&paused, &["--target-boot-timeout-ms", "300"]);
    config_error(&r, "TOR-MON-273");
    assert!(
        r.stderr.contains("ready line within 300 ms"),
        "{}",
        r.stderr
    );
    let r = run_with(&script("exits.sh", "exit 0\n"), &[]);
    config_error(&r, "TOR-MON-273");
    assert!(
        r.stderr.contains("before the target wrote its ready line"),
        "{}",
        r.stderr
    );
}

/// a `test` line the target's own `#[monarch_test]` could not have
/// compiled is refused before any test starts, each with what breaks.
#[test]
fn listed_metadata_invalid() {
    let good = listed("fake::t", false, None);
    let crashing = listed("fake::t", true, None);
    for (from, to, base, says) in [
        (
            r#""timeout_ms":null"#,
            r#""timeout_ms":18446744073709551615"#,
            &good,
            "outside 1 to 3600000",
        ),
        (
            r#""timeout_ms":null"#,
            r#""timeout_ms":0"#,
            &good,
            "outside 1 to 3600000",
        ),
        (
            r#""timeout_ms":null"#,
            r#""timeout_ms":3600001"#,
            &good,
            "outside 1 to 3600000",
        ),
        (
            r#""requirements":["T-1"]"#,
            r#""requirements":[]"#,
            &good,
            "with no requirements",
        ),
        (
            r#""requirements":["T-1"]"#,
            r#""requirements":["T-1","T-1"]"#,
            &good,
            "requirement `T-1` more than once",
        ),
        (
            r#""requirements":["T-1"]"#,
            r#""requirements":[" "]"#,
            &good,
            "empty or has whitespace",
        ),
        (
            r#""tags":[]"#,
            r#""tags":["a b"]"#,
            &good,
            "tag `a b`, which is empty",
        ),
        (
            r#""test_cases":[]"#,
            r#""test_cases":[""]"#,
            &good,
            "test case ``, which is empty",
        ),
        (
            r#""coupling":[]"#,
            r#""coupling":["  "]"#,
            &good,
            "blank coupling identifier",
        ),
        (
            r#""id":"fake::t""#,
            r#""id":"fake::t\nrun other""#,
            &good,
            "has a control character",
        ),
        (r#""id":"fake::t""#, r#""id":" ""#, &good, "is blank"),
        (
            r#""expect_stderr":null"#,
            r#""expect_stderr":"x""#,
            &good,
            "`expect_stderr` but not `expect_crash`",
        ),
        (
            r#""expect_stderr":null"#,
            r#""expect_stderr":"  ""#,
            &crashing,
            "blank `expect_stderr`",
        ),
    ] {
        assert!(base.contains(from), "{from}");
        let runner = fake_with(
            &fake_ready(VERSION),
            &[base.replace(from, to)],
            "    exit 0",
        );
        let r = run_with(&runner, &[]);
        config_error(&r, "TOR-MON-273");
        assert!(r.stderr.contains(says), "{to}: {}", r.stderr);
    }
    let runner = fake_with(
        &fake_ready(VERSION),
        &[good.clone(), good.clone()],
        "    exit 0",
    );
    let r = run_with(&runner, &[]);
    config_error(&r, "TOR-MON-273");
    assert!(
        r.stderr.contains("test `fake::t` more than once"),
        "{}",
        r.stderr
    );
}

// TOR-MON-274

#[test]
fn one_start_per_test() {
    let starts = tmp("starts.txt");
    let qemu = QEMU.replace("{image}", "\"$1\"");
    let runner = script(
        "count.sh",
        &format!("echo start >> {}\nexec {qemu}\n", path_str(&starts)),
    );
    let r = run_with(
        &runner,
        &[
            "--filter",
            "target_fixture::tgt::cases::*",
            "--filter",
            "*::output",
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(r.test_ids().len(), 3);
    let n = std::fs::read_to_string(&starts).unwrap().lines().count();
    assert_eq!(n, 4, "one start to list and one per test");
}

// TOR-MON-275

#[test]
fn version_mismatch() {
    let runner = script(
        "old.sh",
        &format!("{REC}rec '{}'\nread cmd\n", fake_ready("9.9.9")),
    );
    let r = run_with(&runner, &[]);
    config_error(&r, "TOR-MON-275");
    assert!(r.stderr.contains("Monarch 9.9.9"), "{}", r.stderr);
    for (rustc, what) in [("", "blank compiler"), ("  ", "blank compiler")] {
        let runner = script(
            "blank.sh",
            &format!(
                "{REC}rec '{}'\nread cmd\n",
                ready_json(VERSION, rustc, 1024)
            ),
        );
        let r = run_with(&runner, &[]);
        config_error(&r, "TOR-MON-275");
        assert!(r.stderr.contains("blank"), "{what}: {}", r.stderr);
    }
}

// TOR-MON-276, 277

#[test]
fn boot_timeout_exit_4() {
    let starts = tmp("starts4.txt");
    let qemu = QEMU.replace("{image}", "\"$1\"");
    let runner = script(
        "fails-later.sh",
        &format!(
            "echo start >> {s}\nif [ \"$(wc -l < {s})\" -le 2 ]; then exec {qemu}; else exec {qemu} -S; fi\n",
            s = path_str(&starts)
        ),
    );
    let r = run_with(
        &runner,
        // The first two starts must boot within this timeout and the third
        // never does; 5 s leaves room for an emulated host, where QEMU
        // itself runs translated.
        &[
            "--filter",
            "target_fixture::tgt::cases::*",
            "--target-boot-timeout-ms",
            "5000",
        ],
    );
    assert_eq!(r.code, 4, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    // The failure is the third start's ready-line timeout, for the second
    // test, not an early end of the runner or another failure to start.
    assert!(
        r.stderr
            .contains("the target did not write its ready line within 5000 ms")
            && r.stderr
                .contains(&format!("test {P}cases::small did not start"))
            && r.stderr.contains("TOR-MON-276"),
        "{}",
        r.stderr
    );
    assert!(!r.stderr.contains("runner ended"), "{}", r.stderr);
    assert_eq!(
        std::fs::read_to_string(&starts).unwrap().lines().count(),
        3,
        "one start to list and one for each of the two tests"
    );
    assert_eq!(
        r.test_ids(),
        [format!("{P}cases::large")],
        "the first test is recorded"
    );
    assert!(r.kind("summary").is_empty(), "the run did not complete");
}

#[test]
fn boot_timeout_option() {
    for value in ["0", "3600001", "ten"] {
        let r = run_target(&["--target-boot-timeout-ms", value]);
        config_error(&r, "TOR-MON-277");
    }
    let r = run_target(&["--target-boot-timeout-ms", "3600000", "--list"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
}

// TOR-MON-278, 279

#[test]
fn status_table() {
    let expected = [
        ("cases::large", "pass"),
        ("cases::small", "pass"),
        ("crash", "crash"),
        ("expected_crash", "pass"),
        ("fail_check", "fail"),
        ("hang", "timeout"),
        ("hostile_text", "fail"),
        ("no_checks", "fail"),
        ("output", "pass"),
        ("panic_in_channel", "timeout"),
        ("panic_in_debug", "panic"),
        ("panics", "panic"),
        ("pass_checks", "pass"),
        ("powers_off", "crash"),
        ("verify_stops", "fail"),
        ("with_fixture", "pass"),
    ];
    for (name, status) in expected {
        assert_eq!(test(name)["status"], status, "{name}");
    }
    assert_eq!(full_run().code, 1);
    assert_eq!(full_run().test_ids().len(), expected.len());
}

#[test]
fn runner_ends_early() {
    let t = test("powers_off");
    assert_eq!(t["status"], "crash");
    assert_eq!(
        t["message"],
        "the runner ended (exit status 0) without delivering a complete result"
    );
}

#[test]
fn malformed_line() {
    // A protocol failure during a test is a failure of the test environment,
    // also for a test that expects to end abnormally (TOR-MON-276, 278).
    for expect_crash in [false, true] {
        let runner = fake_with(
            &fake_ready(VERSION),
            &[listed("fake::t", expect_crash, None)],
            "    rec '{\"start\":\"fake::t\"}'\n    rec '{\"check\": nope'",
        );
        let r = run_with(&runner, &[]);
        assert_eq!(r.code, 4, "expect_crash {expect_crash}: {}", r.stderr);
        assert!(
            r.stderr.contains("cannot be interpreted") && r.stderr.contains("TOR-MON-276"),
            "{}",
            r.stderr
        );
        assert!(r.test_ids().is_empty(), "no record for the test");
        let runner = fake_with(
            &fake_ready(VERSION),
            &[listed("fake::t", expect_crash, None)],
            &format!(
                "    rec '{{\"start\":\"fake::t\"}}'\n    rec '{}'",
                fake_ready(VERSION)
            ),
        );
        let r = run_with(&runner, &[]);
        assert_eq!(r.code, 4, "a ready line during the test: {}", r.stderr);
    }
}

#[test]
fn timeout() {
    let t = test("hang");
    assert_eq!(t["status"], "timeout");
    assert_eq!(
        t["message"],
        "did not complete within its timeout of 500 ms"
    );
    let ms = t["duration_ms"].as_u64().unwrap();
    assert!((500..5000).contains(&ms), "{ms} ms");
    assert_eq!(t["checks"].as_array().unwrap().len(), 1);
}

// TOR-MON-280

#[test]
fn output_capture() {
    // Output around a protocol line is kept byte for byte.
    assert_eq!(
        test("output")["stdout"]["text"],
        "hello from the target\nsecond line 2\nno line feed and more\r\n"
    );
    assert_eq!(
        test("with_fixture")["stdout"]["text"],
        "set_up\ntear_down\n"
    );
    let r = run_with(
        &fake(
            "    rec '{\"start\":\"fake::t\"}'\n    echo oops >&2\n    echo '@monarch {\"end\":\"returned\"}'\n    rec '{\"end\":\"returned\"}'",
        ),
        &[],
    );
    let t = r.test("fake::t");
    assert_eq!(t["stderr"]["text"], "oops\n", "the runner's stderr");
    // A separator byte not followed by the prefix is output, also directly
    // before a protocol line and at the end of the stream.
    let r = run_with(
        &fake(
            "    rec '{\"start\":\"fake::t\"}'\n    printf 'a\\036'\n    rec '{\"end\":\"returned\"}'\n    printf 'b\\036'",
        ),
        &[],
    );
    assert_eq!(r.test("fake::t")["stdout"]["text"], "a\u{1e}b\u{1e}");
    assert_eq!(
        t["stdout"]["text"], "@monarch {\"end\":\"returned\"}\n",
        "a line without the separator is output"
    );
    // The output limit applies as the bytes arrive.
    let r = run_with(
        &fake(
            "    rec '{\"start\":\"fake::t\"}'\n    head -c 200000 /dev/zero | tr '\\0' a\n    rec '{\"end\":\"returned\"}'",
        ),
        &[],
    );
    let t = r.test("fake::t");
    assert_eq!(t["stdout"]["text"].as_str().unwrap().len(), 65_536);
    assert_eq!(t["stdout"]["truncated"], true);
    assert_eq!(t["status"], "fail", "the end line after the output arrived");
}

// TOR-MON-281

#[test]
fn records_match_host_format() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/monarch-result-1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for r in full_run().records() {
        let errors: Vec<String> = validator.iter_errors(&r).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{r}: {errors:?}");
    }
    let junit = tmp("target.xml");
    let r = run_target(&["--filter", "*::pass_checks", "--junit", path_str(&junit)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let xml = std::fs::read_to_string(&junit).unwrap();
    let doc = roxmltree::Document::parse(&xml).expect("well-formed JUnit");
    assert!(
        doc.descendants()
            .any(|n| n.attribute("name") == Some(&format!("{P}pass_checks")))
    );
}

// TOR-MON-282, 283, 284

#[test]
fn header_execution() {
    let h = full_run().header();
    assert_eq!(h["execution"]["kind"], "target");
    assert_eq!(
        h["execution"]["runner"], QEMU,
        "as given, before {{image}} is replaced"
    );
    assert_eq!(h["execution"]["target"], TRIPLE);
    let host = Path::new(EMPTY).canonicalize().unwrap();
    assert_eq!(
        Path::new(h["execution"]["host_executable"]["path"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        host
    );
    assert_eq!(h["execution"]["host_executable"]["sha256"], sha256(&host));
}

#[test]
fn header_executable_is_image() {
    let h = full_run().header();
    assert_eq!(
        Path::new(h["executable"]["path"].as_str().unwrap()),
        image().canonicalize().unwrap()
    );
    assert_eq!(h["executable"]["sha256"], sha256(image()));
    assert_eq!(h["target"], TRIPLE);
    assert!(
        h["rustc_version"]
            .as_str()
            .unwrap()
            .starts_with("rustc 1.97.1")
    );
}

#[test]
fn header_execution_host() {
    let r = support::run(FIXTURE, &["--filter", "fixture::sel::alpha"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(r.header()["execution"], serde_json::json!({"kind": "host"}));
}

// TOR-MON-285

#[test]
fn expect_stderr_rejected() {
    let r = run_target(&["--filter", "target_fixture::stderr::*"]);
    config_error(&r, "TOR-MON-285");
}

// TOR-MON-268

#[test]
fn panic_while_writing_a_line() {
    let t = test("panic_in_debug");
    assert_eq!(t["status"], "panic");
    assert!(
        t["message"].as_str().unwrap().ends_with(": Debug failed"),
        "{t}"
    );
    assert_eq!(
        t["checks"].as_array().unwrap().len(),
        1,
        "earlier check kept"
    );
    assert_eq!(
        t["captures"],
        serde_json::json!([]),
        "the interrupted capture is discarded"
    );
    let text = raw(&format!("run {P}panic_in_debug"));
    assert!(
        text.contains(&format!(
            r#"{START}{{"capture":{{"expression":"Faulty","value":"partial"#
        )) && text.contains("\u{18}\n"),
        "the interrupted line ends with the cancel character: {text:?}"
    );
}

// TOR-MON-269

#[test]
fn command_longer_than_target_accepts() {
    let runner = fake_with(
        &ready_json(VERSION, "rustc fake", 11),
        &[
            listed("fake::t", false, None),
            listed("fake::long_name", false, None),
        ],
        "    rec '{\"start\":\"fake::t\"}'",
    );
    let r = run_with(&runner, &[]);
    config_error(&r, "TOR-MON-269");
    assert!(
        r.stderr
            .contains("fake::long_name is 19 bytes; the target accepts at most 11")
            && !r.stderr.contains("fake::t is"),
        "{}",
        r.stderr
    );
}

// TOR-MON-048, 276: a failure stops new starts; tests already started end
// and are recorded in execution order.

#[test]
fn parallel_start_failure() {
    let commands = tmp("commands.txt");
    let ids = ["fake::a", "fake::b", "fake::c", "fake::d", "fake::e"];
    let tests: Vec<String> = ids.iter().map(|id| listed(id, false, None)).collect();
    let runner = fake_with(
        &fake_ready(VERSION),
        &tests,
        &format!(
            "    echo \"$cmd\" >> {log}\n    if [ \"$cmd\" = 'run fake::b' ]; then sleep 0.3; exit 1; fi\n    rec \"{{\\\"start\\\":\\\"${{cmd#run }}\\\"}}\"\n    sleep 1\n    rec '{CHECK}'\n    rec '{{\"end\":\"returned\"}}'",
            log = path_str(&commands)
        ),
    );
    let r = run_with(&runner, &["--jobs", "4"]);
    assert_eq!(r.code, 4, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert!(
        r.stderr.contains("test fake::b did not start") && r.stderr.contains("TOR-MON-276"),
        "{}",
        r.stderr
    );
    assert_eq!(r.test_ids(), ["fake::a", "fake::c", "fake::d"]);
    assert!(r.kind("test").iter().all(|t| t["status"] == "pass"));
    let sent = std::fs::read_to_string(&commands).unwrap();
    assert!(
        !sent.contains("fake::e"),
        "no test started after the failure: {sent}"
    );
    assert!(r.kind("summary").is_empty(), "the run did not complete");
}

// TOR-MON-279

/// a runner that times out ends with the processes it started, which
/// would otherwise outlive the run.
#[test]
fn timeout_ends_the_processes_the_runner_started() {
    let pid = tmp("runner-child.pid");
    let runner = fake_with(
        &fake_ready(VERSION),
        &[listed("fake::t", false, Some(300))],
        &format!(
            "    sleep 30 &\n    echo $! > {}\n    rec '{{\"start\":\"fake::t\"}}'\n    sleep 20",
            path_str(&pid)
        ),
    );
    let r = run_with(&runner, &[]);
    assert_eq!(r.test("fake::t")["status"], "timeout");
    let pid = std::fs::read_to_string(&pid).unwrap();
    let pid = pid.trim();
    let alive = || {
        std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while alive() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let outlived = alive();
    let _ = std::process::Command::new("kill")
        .args(["-9", pid])
        .status();
    assert!(!outlived, "the runner's process {pid} outlived the timeout");
}

#[test]
fn timeout_while_the_target_writes_output() {
    let runner = fake_with(
        &fake_ready(VERSION),
        &[listed("fake::t", false, Some(300))],
        &format!(
            "    rec '{{\"start\":\"fake::t\"}}'\n    rec '{CHECK}'\n    echo output\n    end=$(( $(date +%s) + 20 ))\n    while [ $(date +%s) -lt $end ]; do echo output; done\n    rec '{{\"end\":\"returned\"}}'"
        ),
    );
    let started = clock();
    let r = run_with(&runner, &[]);
    let t = r.test("fake::t");
    assert_eq!(
        t["status"], "timeout",
        "an end line after the deadline does not count"
    );
    let ms = t["duration_ms"].as_u64().unwrap();
    assert!((300..1000).contains(&ms), "{ms} ms");
    // Far below the runner's 20 s of output, with room for an emulated host,
    // where starting the runner twice alone takes seconds; the first line is
    // written before the loop, whose `date` can take longer than the timeout.
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    assert!(
        t["stdout"]["text"]
            .as_str()
            .unwrap()
            .starts_with("output\n")
    );
}

#[test]
fn runner_closes_stdout_and_keeps_running() {
    let runner = fake_with(
        &fake_ready(VERSION),
        &[listed("fake::t", false, Some(300))],
        "    rec '{\"start\":\"fake::t\"}'\n    exec >&-\n    sleep 20",
    );
    let started = clock();
    let r = run_with(&runner, &[]);
    assert_eq!(r.test("fake::t")["status"], "timeout");
    // Far below the runner's 20 s, with room for an emulated host, where
    // starting the runner twice alone takes seconds.
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
}

// TOR-MON-278

#[test]
fn runner_ends_while_its_child_holds_stdout() {
    // Also when the timeout expires before the one-second grace ends: the
    // runner's exit was observed first, so the test crashed.
    for timeout in [20_000, 350] {
        let runner = fake_with(
            &fake_ready(VERSION),
            &[listed("fake::t", false, Some(timeout))],
            "    rec '{\"start\":\"fake::t\"}'\n    sleep 20 &\n    exit 0",
        );
        let started = clock();
        let r = run_with(&runner, &[]);
        let t = r.test("fake::t");
        assert_eq!(t["status"], "crash", "timeout {timeout}");
        assert!(
            t["message"]
                .as_str()
                .unwrap()
                .contains("without delivering a complete result"),
            "{t}"
        );
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    }
}

// TOR-MON-264, 265: a panic inside the channel's own write is not reported
// through the channel, which is not entered again; the test times out.

#[test]
fn panic_in_the_channel() {
    let t = test("panic_in_channel");
    assert_eq!(t["status"], "timeout");
    assert_eq!(t["checks"], serde_json::json!([]));
}

// TOR-MON-276

#[test]
fn ready_line_differs_from_listing() {
    let starts = tmp("ready-starts.txt");
    let first = fake_ready(VERSION);
    let other = ready_json(VERSION, "rustc other", 1024);
    let runner = script(
        "differs.sh",
        &format!(
            "{REC}echo x >> {s}\nif [ \"$(wc -l < {s})\" -le 1 ]; then rec '{first}'; else rec '{other}'; fi\nread cmd\ncase \"$cmd\" in\n  list) rec '{}'\n    rec '{{\"listed\":1}}' ;;\n  *) rec '{{\"start\":\"fake::t\"}}'\n    rec '{CHECK}'\n    rec '{{\"end\":\"returned\"}}' ;;\nesac\n",
            listed("fake::t", false, None),
            s = path_str(&starts)
        ),
    );
    let r = run_with(&runner, &[]);
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr
            .contains("differs from the one when the tests were listed")
            && r.stderr.contains("rustc other"),
        "{}",
        r.stderr
    );
    assert!(r.test_ids().is_empty());
}

// TOR-MON-286

#[test]
fn environment_required() {
    for environment in [None, Some(" ")] {
        let mut args = vec!["--target-image", path_str(image()), "--target-runner", QEMU];
        if let Some(e) = environment {
            args.extend(["--environment", e]);
        }
        let r = support::run_plain(EMPTY, &args);
        config_error(&r, "TOR-MON-286");
    }
}

// TOR-MON-259

#[test]
fn output_is_the_image() {
    let r = run_target(&["--results", path_str(image())]);
    config_error(&r, "TOR-MON-259");
    let link = tmp("image-hard-link");
    std::fs::hard_link(image(), &link).unwrap();
    let r = run_target(&["--junit", path_str(&link)]);
    config_error(&r, "TOR-MON-259");
    let r = run_target(&["--inventory", path_str(&link)]);
    config_error(&r, "TOR-MON-259");
    assert_eq!(sha256(&link), sha256(image()), "the image is unchanged");
}

/// a check entry the host's recorder could not make, which the results
/// format would reject, is a protocol failure: exit 4, no record.
#[test]
fn check_breaking_the_results_format() {
    for (check, says) in [
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"comparison":{"operator":"~~","lhs":"1","rhs":"1"}}}"#,
            "operator `~~`",
        ),
        (
            r#"{"check":{"kind":"fail","file":"f.rs","line":1,"expression":"a","passed":true,"message":"m"}}"#,
            "a `fail` check that passed",
        ),
        (
            r#"{"check":{"kind":"fail","file":"f.rs","line":1,"expression":"a","passed":false}}"#,
            "a `fail` check without a message",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":false,"message":"m"}}"#,
            "a `check` check with a message",
        ),
        (
            r#"{"check":{"kind":"near","file":"f.rs","line":1,"expression":"a","passed":true}}"#,
            "a `near` check without tolerance details",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"near":{"a":"1","b":"1","tolerance":"0","difference":"0"}}}"#,
            "a `check` check with tolerance details",
        ),
        (
            r#"{"check":{"kind":"verify","file":"f.rs","line":1,"expression":"a","passed":true,"panic_message":"p"}}"#,
            "a `verify` check with a panic message",
        ),
        // what deserializing would have dropped or read as absent
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"extra":1}}"#,
            "the check has a field `extra` the format does not have",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"message":null}}"#,
            "the check has `message` null",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"near":null}}"#,
            "the check has `near` null",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"comparison":{"operator":"==","lhs":"1","rhs":"1","note":"x"}}}"#,
            "its comparison has a field `note` the format does not have",
        ),
        (
            r#"{"check":{"kind":"near","file":"f.rs","line":1,"expression":"a","passed":true,"near":{"a":"1","b":"1","tolerance":"0"}}}"#,
            "its tolerance details has no `difference`",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":-1,"expression":"a","passed":true}}"#,
            "the check has `line` of the wrong type",
        ),
        (
            r#"{"check":{"kind":"guess","file":"f.rs","line":1,"expression":"a","passed":true}}"#,
            "unknown variant `guess`",
        ),
    ] {
        let r = run_with(
            &fake(&format!(
                "    rec '{{\"start\":\"fake::t\"}}'\n    rec '{check}'\n    rec '{{\"end\":\"returned\"}}'"
            )),
            &[],
        );
        assert_eq!(r.code, 4, "{check}: {}", r.stderr);
        assert!(
            r.stderr.contains("breaks the results format") && r.stderr.contains(says),
            "{check}: {}",
            r.stderr
        );
        assert!(r.test_ids().is_empty(), "no record for the test");
    }
}

/// a check line that gives a field twice, at any depth, cannot
/// be interpreted: exit 4, no record; read as a value, the last would win.
#[test]
fn check_with_a_field_given_twice() {
    for (check, field) in [
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":false,"passed":true}}"#,
            "passed",
        ),
        (
            r#"{"check":{"kind":"check","file":"f.rs","line":1,"expression":"a","passed":true,"comparison":{"operator":"==","lhs":"1","lhs":"2","rhs":"1"}}}"#,
            "lhs",
        ),
        (
            r#"{"check":{"kind":"near","file":"f.rs","line":1,"expression":"a","passed":true,"near":{"a":"1","a":"9","b":"1","tolerance":"0","difference":"0"}}}"#,
            "a",
        ),
    ] {
        let r = run_with(
            &fake(&format!(
                "    rec '{{\"start\":\"fake::t\"}}'\n    rec '{check}'\n    rec '{{\"end\":\"returned\"}}'"
            )),
            &[],
        );
        assert_eq!(r.code, 4, "{check}: {}", r.stderr);
        assert!(
            r.stderr.contains("cannot be interpreted")
                && r.stderr
                    .contains(&format!("field `{field}` is given twice")),
            "{check}: {}",
            r.stderr
        );
        assert!(r.test_ids().is_empty(), "no record for the test");
    }
}

// TOR-MON-276, 277: the command must be delivered within the boot timeout,
// also when the runner stops reading and the write cannot complete.

#[test]
fn runner_stops_reading_its_stdin() {
    let starts = tmp("stalls-starts.txt");
    let ready = ready_json(VERSION, "rustc fake", 1_000_000);
    let runner = script(
        "stalls.sh",
        &format!(
            r#"{REC}id=fake::$(head -c 200000 /dev/zero | tr '\0' a)
echo x >> {s}
rec '{ready}'
if [ "$(wc -l < {s})" -le 1 ]; then
  read cmd
  rec "{{\"test\":{{\"id\":\"$id\",\"file\":\"f.rs\",\"line\":1,\"requirements\":[\"T-1\"],\"test_type\":\"normal\",\"method\":\"low_level\",\"coupling\":[],\"test_cases\":[],\"tags\":[],\"expect_crash\":false,\"expect_stderr\":null,\"timeout_ms\":null}}}}"
  rec '{{"listed":1}}'
else
  sleep 20
fi
"#,
            s = path_str(&starts)
        ),
    );
    let started = clock();
    // The boot timeout also bounds the shell runner's ready line and list,
    // which build a 200 kB identity first: 300 ms was not always enough on
    // macOS, nor under emulation. The undelivered command still fails
    // at the timeout, far below the stalled runner's 20 s.
    let r = run_with(&runner, &["--target-boot-timeout-ms", "2000"]);
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr.contains("did not accept `run fake::aaa")
            && r.stderr.contains("not reading its stdin"),
        "{}",
        r.stderr
    );
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
}

// TOR-MON-287

#[test]
fn protocol_lines_beyond_the_limit() {
    let runner = fake(&format!(
        "    rec '{{\"start\":\"fake::t\"}}'\n    yes \"$(printf '\\036@monarch %s' '{CHECK}')\" | head -c 70000000"
    ));
    let started = clock();
    let r = run_with(&runner, &[]);
    assert_eq!(r.code, 4, "{}", r.stderr);
    assert!(
        r.stderr.contains("more than 64 MiB of protocol lines") && r.stderr.contains("TOR-MON-276"),
        "{}",
        r.stderr
    );
    assert!(r.test_ids().is_empty(), "no record for the test");
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

// TOR-MON-259: the image keeps the identity it had when it was staged, also
// for --inventory, when its path names another file by the time the output
// is opened.

#[test]
fn inventory_protects_the_image_as_staged() {
    let original = tmp("moved-image");
    std::fs::copy(image(), &original).unwrap();
    let inventory = tmp("moved-image-inventory.jsonl");
    let ready = fake_ready(VERSION);
    let runner = script(
        "moves-image.sh",
        &format!(
            "{REC}mv {orig} {inv}\necho other > {orig}\nrec '{ready}'\nread cmd\nrec '{}'\nrec '{{\"listed\":1}}'\n",
            listed("fake::t", false, None),
            orig = path_str(&original),
            inv = path_str(&inventory)
        ),
    );
    let before = sha256(image());
    let mut cmd = support::command(EMPTY);
    cmd.args([
        "--target-image",
        path_str(&original),
        "--target-runner",
        &runner,
        "--environment",
        ENVIRONMENT,
        "--inventory",
        path_str(&inventory),
    ]);
    let r = support::finish(&mut cmd, PathBuf::new());
    config_error(&r, "TOR-MON-259");
    assert!(r.stderr.contains("the target image"), "{}", r.stderr);
    assert_eq!(
        sha256(&inventory),
        before,
        "the image, moved there, is unchanged"
    );
}
