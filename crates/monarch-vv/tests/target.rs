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

/// TOR-MON-311: a run on the target executes each test once, whatever its
/// outcome, and its header says that no test was retried.
#[test]
fn header_states_no_retries() {
    let r = full_run();
    assert_eq!(r.header()["retries"], 0);
    let ids = r.test_ids();
    let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
    assert!(!ids.is_empty(), "{}", r.stderr);
    assert_eq!(distinct.len(), ids.len(), "a test has two records: {ids:?}");
    // The starts of the target themselves, counted: the runner command
    // creates a file of its own for each start, named by the ordinal of the
    // test the start is for (0 for the start that lists the tests), before
    // the emulator replaces it.
    let dir = fresh("no-retries");
    let qemu = QEMU.replace("{image}", "\"$1\"");
    let runner = script(
        "count-starts.sh",
        &format!("set -C\n: > \"$3/start-$2.$$\"\nexec {qemu}\n"),
    );
    let r = run_with(
        &format!("{runner} {{ordinal}} {{evidence}}"),
        &[
            "--filter",
            "target_fixture::tgt::*",
            "--jobs",
            "4",
            "--evidence",
            path_str(&dir),
        ],
    );
    assert!(r.stdout.contains(" executed:"), "{}", r.stderr);
    assert_eq!(r.header()["retries"], 0);
    let mut starts: Vec<u64> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            let (ordinal, _pid) = name.strip_prefix("start-")?.split_once('.')?;
            Some(ordinal.parse().unwrap())
        })
        .collect();
    starts.sort_unstable();
    let mut expected: Vec<u64> = r
        .kind("test")
        .iter()
        .map(|t| t["ordinal"].as_u64().unwrap())
        .chain([0])
        .collect();
    expected.sort_unstable();
    assert!(expected.len() > 1, "{}", r.stderr);
    assert_eq!(
        starts, expected,
        "one start for the listing and one for each test, whatever its outcome"
    );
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

// TOR-MON-305, 306, 308

/// The SHA-256 digest of `bytes`, in hexadecimal.
fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn evidence_run() {
    let dir = tmp("evidence-run");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Something the observation rests on, there before the run.
    std::fs::write(dir.join("plan.txt"), b"plan\n").unwrap();
    // A file longer than the pieces in which a file is read for its digest.
    let large: Vec<u8> = (0..3 * 65536 + 7).map(|i| (i % 251) as u8).collect();
    std::fs::write(dir.join("large.bin"), &large).unwrap();
    // The emulator writes one log for each start, named by the placeholders.
    let runner = format!("{QEMU} -D {{evidence}}/{{invocation}}-{{ordinal}}.log -d guest_errors");
    let a = format!("{P}pass_checks");
    let b = format!("{P}with_fixture");
    let r = run_with(
        &runner,
        &["--filter", &a, "--filter", &b, "--evidence", path_str(&dir)],
    );
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);

    // TOR-MON-305: one identifier, in the header and in every start's name.
    let invocation = r.header()["invocation"].as_str().unwrap().to_owned();
    assert_eq!(invocation.len(), 32);
    assert!(
        invocation
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    );
    for ordinal in 0..=2 {
        assert!(
            dir.join(format!("{invocation}-{ordinal}.log")).is_file(),
            "start {ordinal}"
        );
    }
    // TOR-MON-306: the tests' places in the run, from 1, in identity order.
    assert_eq!(r.test(&a)["ordinal"], 1);
    assert_eq!(r.test(&b)["ordinal"], 2);

    // TOR-MON-308: the manifest.
    let text = std::fs::read(dir.join("monarch-evidence.json")).unwrap();
    let manifest: Value = serde_json::from_slice(&text).unwrap();
    assert_eq!(manifest["schema"], "monarch-evidence/1");
    assert_eq!(manifest["invocation"], invocation.as_str());
    assert_eq!(manifest["results_sha256"], sha256(&r.results).as_str());
    assert_eq!(
        manifest["tests"],
        serde_json::json!([{"ordinal": 1, "id": a}, {"ordinal": 2, "id": b}])
    );
    let files = manifest["files"].as_array().unwrap();
    let names: Vec<&str> = files.iter().map(|f| f["name"].as_str().unwrap()).collect();
    let mut expected = vec![
        format!("{invocation}-0.log"),
        format!("{invocation}-1.log"),
        format!("{invocation}-2.log"),
        "large.bin".to_owned(),
        "plan.txt".to_owned(),
    ];
    expected.sort();
    assert_eq!(names, expected, "every file but the manifest, by name");
    for f in files {
        let bytes = std::fs::read(dir.join(f["name"].as_str().unwrap())).unwrap();
        assert_eq!(f["sha256"], digest(&bytes).as_str());
        assert_eq!(f["bytes"], bytes.len());
    }
    // The seal is the digest of the manifest with `seal` empty, as written.
    let seal = manifest["seal"].as_str().unwrap();
    let unsealed = String::from_utf8(text.clone())
        .unwrap()
        .replace(&format!("\"seal\":\"{seal}\""), "\"seal\":\"\"");
    assert_eq!(digest(unsealed.as_bytes()), seal);

    // Another run has another identifier.
    let again = tmp("evidence-again");
    let _ = std::fs::remove_dir_all(&again);
    std::fs::create_dir_all(&again).unwrap();
    let r2 = run_with(&runner, &["--filter", &a, "--evidence", path_str(&again)]);
    assert_eq!(r2.code, 0, "stderr: {}", r2.stderr);
    assert_ne!(r2.header()["invocation"], invocation.as_str());

    // Without --evidence nothing of it appears, and `run` is sent.
    let plain = run_target(&["--filter", &a]);
    assert!(plain.header().get("invocation").is_none());
    assert!(plain.test(&a).get("ordinal").is_none());
}

// TOR-MON-308: the manifest validates against its JSON Schema, which
// rejects what Appendix D does not allow.

#[test]
fn evidence_manifest_schema() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../schema/monarch-evidence-1.schema.json"
    ))
    .unwrap();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    let a = format!("{P}pass_checks");
    let b = format!("{P}with_fixture");
    // With a results file, two tests, and a file put there before the run.
    let dir = fresh("evidence-schema");
    std::fs::write(dir.join("plan.txt"), b"plan\n").unwrap();
    let r = run_with(
        QEMU,
        &["--filter", &a, "--filter", &b, "--evidence", path_str(&dir)],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    // Without a results file: `results_sha256` is null.
    let bare = fresh("evidence-schema-bare");
    let out = support::command(EMPTY)
        .args([
            "--target-image",
            path_str(image()),
            "--target-runner",
            QEMU,
            "--environment",
            ENVIRONMENT,
            "--filter",
            &a,
            "--evidence",
            path_str(&bare),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let manifests: Vec<Value> = [&dir, &bare]
        .iter()
        .map(|d| {
            serde_json::from_slice(&std::fs::read(d.join("monarch-evidence.json")).unwrap())
                .unwrap()
        })
        .collect();
    for m in &manifests {
        let errors: Vec<String> = validator.iter_errors(m).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{m}: {errors:?}");
    }
    assert!(manifests[0]["results_sha256"].is_string());
    assert!(manifests[1]["results_sha256"].is_null());
    assert_eq!(manifests[1]["files"], serde_json::json!([]));

    // The schema is not vacuous: each of these must be rejected.
    let good = &manifests[0];
    let changed = |f: &dyn Fn(&mut Value)| {
        let mut m = good.clone();
        f(&mut m);
        m
    };
    let bad = [
        changed(&|m| {
            m.as_object_mut().unwrap().remove("seal");
        }),
        changed(&|m| m["schema"] = "monarch-evidence/2".into()),
        changed(&|m| m["invocation"] = "0123456789ABCDEF0123456789ABCDEF".into()),
        changed(&|m| m["results_sha256"] = "not a digest".into()),
        changed(&|m| m["tests"][0]["ordinal"] = 0.into()),
        changed(&|m| m["tests"][0]["ordinal"] = 4294967296u64.into()),
        changed(&|m| m["tests"][0]["id"] = " ".into()),
        changed(&|m| m["files"][0]["bytes"] = (-1).into()),
        changed(&|m| m["files"][0]["name"] = "monarch-evidence.json".into()),
        changed(&|m| m["files"][0]["sha256"] = "AB".into()),
        changed(&|m| m["tests"][0]["extra"] = 1.into()),
        changed(&|m| m["extra"] = 1.into()),
    ];
    for m in &bad {
        assert!(!validator.is_valid(m), "the schema accepted {m}");
    }
    // The largest ordinal is one a manifest can hold.
    assert!(validator.is_valid(&changed(
        &|m| m["tests"][0]["ordinal"] = 4294967295u64.into()
    )));
}

// TOR-MON-306, 307

/// How many times execution entered `monarch_test_boundary`, from the
/// emulator's log of executed blocks. The function is several blocks, and
/// calls others between them, so a call is counted by its first block: the
/// lowest address among the blocks the log names as the function's.
fn entries(log: &Path) -> usize {
    let text = std::fs::read_to_string(log).unwrap();
    // `Trace 0: 0x... [flags/pc/...] symbol`: the address is the second field.
    let pcs: Vec<u64> = text
        .lines()
        .filter(|l| l.starts_with("Trace") && l.trim_end().ends_with("monarch_test_boundary"))
        .map(|l| {
            let fields = l
                .split('[')
                .nth(1)
                .and_then(|f| f.split(']').next())
                .unwrap();
            u64::from_str_radix(fields.split('/').nth(1).unwrap(), 16).unwrap()
        })
        .collect();
    let entry = pcs.iter().min();
    pcs.iter().filter(|pc| Some(*pc) == entry).count()
}

/// The arguments of each call of `monarch_test_boundary`, in order, from
/// the emulator's log of executed blocks with the registers before each
/// (`-d cpu,exec,nochain`): x0 and x1 at the function's entry block.
fn boundary_args(log: &Path) -> Vec<(u64, u64)> {
    let text = std::fs::read_to_string(log).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let pc = |l: &str| {
        let fields = l
            .split('[')
            .nth(1)
            .and_then(|f| f.split(']').next())
            .unwrap();
        u64::from_str_radix(fields.split('/').nth(1).unwrap(), 16).unwrap()
    };
    let at: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            lines[i].starts_with("Trace") && lines[i].trim_end().ends_with("monarch_test_boundary")
        })
        .collect();
    let Some(entry) = at.iter().map(|&i| pc(lines[i])).min() else {
        return Vec::new();
    };
    let reg = |line: &str, name: &str| {
        let v = line
            .split(name)
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        u64::from_str_radix(v, 16).unwrap()
    };
    at.into_iter()
        .filter(|&i| pc(lines[i]) == entry)
        .map(|i| (reg(lines[i + 1], "X00="), reg(lines[i + 1], "X01=")))
        .collect()
}

/// The target's raw output for one command, and the arguments of each
/// call of `monarch_test_boundary`.
fn raw_args(command: &str, name: &str) -> (String, Vec<(u64, u64)>) {
    let log = tmp(name);
    let _ = std::fs::remove_file(&log);
    let runner = format!("{QEMU} -d cpu,exec,nochain -D {}", path_str(&log));
    let mut words = runner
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
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        boundary_args(&log),
    )
}

/// The target's raw output for one command, and how many times execution
/// entered `monarch_test_boundary`.
fn raw_counting(command: &str, name: &str) -> (String, usize) {
    let log = tmp(name);
    let _ = std::fs::remove_file(&log);
    let runner = format!("{QEMU} -d exec,nochain -D {}", path_str(&log));
    let mut words = runner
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
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        entries(&log),
    )
}

#[test]
fn boundary_calls() {
    let id = format!("{P}pass_checks");
    // `run-at`: before the test, after it, and before the start ends.
    let (text, calls) = raw_counting(&format!("run-at 7 {id}"), "boundary-at.log");
    assert!(
        text.contains(&format!("{START}{{\"start\":\"{id}\"}}")),
        "{text}"
    );
    assert!(
        text.contains(&format!("{START}{{\"end\":\"returned\"}}")),
        "{text}"
    );
    assert_eq!(calls, 3, "{text}");
    // Their arguments, in order: begin, end, then the end of the start.
    let (_, args) = raw_args(&format!("run-at 2 {id}"), "boundary-args.log");
    assert_eq!(args, [(0, 2), (1, 2), (2, 0)]);
    // At the top of the range, the ordinal is passed whole.
    let (_, args) = raw_args(&format!("run-at 4294967295 {id}"), "boundary-max.log");
    assert_eq!(args, [(0, 4294967295), (1, 4294967295), (2, 0)]);
    // A test that panics leaves its window open: only the begin call.
    let (_, args) = raw_args(&format!("run-at 3 {P}panics"), "boundary-panic-args.log");
    assert_eq!(args, [(0, 3)]);
    // A failed `verify!` ends the test: its window is closed as for a
    // return, and the line that ends the test says why.
    let (text, args) = raw_args(
        &format!("run-at 4 {P}verify_stops"),
        "boundary-verify-args.log",
    );
    assert_eq!(args, [(0, 4), (1, 4), (2, 0)], "{text}");
    assert_eq!(
        text.lines().last(),
        Some(format!(r#"{START}{{"end":"verify_failed"}}"#).as_str()),
        "{text}"
    );
    // `run`: never.
    let (text, calls) = raw_counting(&format!("run {id}"), "boundary-run.log");
    assert!(
        text.contains(&format!("{START}{{\"end\":\"returned\"}}")),
        "{text}"
    );
    assert_eq!(calls, 0);
    let (text, calls) = raw_counting(&format!("run {P}verify_stops"), "boundary-run-verify.log");
    assert!(
        text.contains(&format!("{START}{{\"end\":\"verify_failed\"}}")),
        "{text}"
    );
    assert_eq!(calls, 0, "`run`: no call when a verify! fails either");
    // A test that panics leaves its window open: one call.
    let (text, calls) = raw_counting(&format!("run-at 1 {P}panics"), "boundary-panic.log");
    assert!(text.contains("\"panic\""), "{text}");
    assert_eq!(calls, 1);
    // The host sends `run-at` and the ordinal with --evidence.
    let dir = tmp("evidence-boundary");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let runner = format!("{QEMU} -d exec,nochain -D {{evidence}}/{{ordinal}}.log");
    let r = run_with(&runner, &["--filter", &id, "--evidence", path_str(&dir)]);
    assert_eq!(r.code, 0, "stderr: {}", r.stderr);
    let entered = |n: u32| entries(&dir.join(format!("{n}.log")));
    assert_eq!(
        (entered(0), entered(1)),
        (0, 3),
        "listing never, the test's start three times"
    );
}

// TOR-MON-307

#[test]
fn run_at_malformed() {
    let id = format!("{P}no_checks");
    for command in [
        format!("run-at 0 {id}"),
        format!("run-at 01 {id}"),
        format!("run-at -1 {id}"),
        format!("run-at x {id}"),
        "run-at 1".to_owned(),
        format!("run-at 1234567890123456789 {id}"),
        format!("run-at 4294967296 {id}"),
        format!("run-at +1 {id}"),
        format!("run-at 0x2 {id}"),
    ] {
        let text = raw(&command);
        assert!(text.contains("\"error\""), "{command}: {text}");
        assert!(!text.contains("\"start\""), "{command}: {text}");
    }
}

// TOR-MON-309

#[test]
fn evidence_needs_a_target_and_a_directory() {
    let dir = tmp("evidence-config");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Without a target.
    let mut cmd = support::command(EMPTY);
    cmd.args(["--evidence", path_str(&dir)]);
    let r = support::finish(&mut cmd, tmp("evidence-config.jsonl"));
    config_error(&r, "TOR-MON-309");
    // A path that does not exist, and one that is a file.
    let missing = dir.join("missing");
    let r = run_target(&["--evidence", path_str(&missing)]);
    config_error(&r, "TOR-MON-309");
    let file = dir.join("file");
    std::fs::write(&file, b"").unwrap();
    let r = run_target(&["--evidence", path_str(&file)]);
    config_error(&r, "TOR-MON-309");
}

// TOR-MON-307: the largest ordinal is accepted, and the test runs.

#[test]
fn run_at_largest_ordinal() {
    let text = raw(&format!("run-at 4294967295 {P}no_checks"));
    assert!(
        text.contains(&format!("{START}{{\"start\":\"{P}no_checks\"}}")),
        "{text}"
    );
    assert!(!text.contains("\"error\""), "{text}");
}

// TOR-MON-310, 258

/// The digest of a file's bytes, or "absent".
fn digest_of(path: &Path) -> String {
    std::fs::read(path).map_or("absent".to_owned(), |b| digest(&b))
}

/// An empty directory of its own.
fn fresh(name: &str) -> PathBuf {
    let dir = tmp(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

type Collision = Box<dyn Fn(&Path) -> Vec<String>>;

#[test]
fn evidence_manifest_collisions() {
    let run_in = |dir: &Path, extra: &[&str]| {
        let mut args = vec![
            "--filter",
            "target_fixture::tgt::with_fixture",
            "--evidence",
            path_str(dir),
        ];
        args.extend_from_slice(extra);
        run_with(QEMU, &args)
    };
    // A results file and the manifest at different paths both survive, and
    // the manifest names the results as they are on disk.
    let dir = fresh("collide-ok");
    let results = tmp("collide-ok.jsonl");
    let r = run_in(&dir, &["--results", path_str(&results)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(dir.join("monarch-evidence.json")).unwrap()).unwrap();
    assert_eq!(manifest["results_sha256"], digest_of(&results).as_str());
    println!(
        "COLLISION none: exit {}, executed 1, results {}",
        r.code,
        digest_of(&results)
    );

    // Each collision: the manifest would be an output or an input. The run
    // is refused before any test starts, and what was there stays.
    let manifest_in = |d: &Path| d.join("monarch-evidence.json");
    let cases: Vec<(&str, Collision)> = vec![
        (
            "same path",
            Box::new(move |d: &Path| vec!["--results".into(), path_str(&manifest_in(d)).into()]),
        ),
        (
            "path alias",
            Box::new(|d: &Path| {
                let alias = d
                    .join("..")
                    .join(d.file_name().unwrap())
                    .join(".")
                    .join("monarch-evidence.json");
                vec!["--results".into(), path_str(&alias).into()]
            }),
        ),
        (
            "symbolic link",
            Box::new(|d: &Path| {
                let link = d.with_extension("link.jsonl");
                let _ = std::fs::remove_file(&link);
                std::os::unix::fs::symlink(d.join("monarch-evidence.json"), &link).unwrap();
                vec!["--results".into(), path_str(&link).into()]
            }),
        ),
        (
            "hard link",
            Box::new(|d: &Path| {
                let hard = d.with_extension("hard.jsonl");
                let _ = std::fs::remove_file(&hard);
                std::fs::hard_link(d.join("monarch-evidence.json"), &hard).unwrap();
                vec!["--results".into(), path_str(&hard).into()]
            }),
        ),
        (
            "JUnit output",
            Box::new(|d: &Path| {
                vec![
                    "--junit".into(),
                    path_str(&d.join("monarch-evidence.json")).into(),
                ]
            }),
        ),
        (
            "protected input",
            Box::new(|d: &Path| {
                vec![
                    "--requirements".into(),
                    path_str(&d.join("monarch-evidence.json")).into(),
                ]
            }),
        ),
    ];
    for (n, (what, args)) in cases.iter().enumerate() {
        let dir = fresh(&format!("collide-{n}"));
        let manifest = dir.join("monarch-evidence.json");
        std::fs::write(&manifest, "R-1\n").unwrap();
        let extra = args(&dir);
        let before = digest_of(&manifest);
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        let r = run_in(&dir, &extra);
        assert_eq!(r.code, 2, "{what}: {}", r.stderr);
        assert!(!r.stdout.contains(" executed:"), "{what}: a test ran");
        assert!(
            r.stderr.contains("TOR-MON-258") || r.stderr.contains("TOR-MON-259"),
            "{what}: {}",
            r.stderr
        );
        assert!(
            r.stderr.contains("evidence manifest"),
            "{what}: {}",
            r.stderr
        );
        assert_eq!(digest_of(&manifest), before, "{what}: the file was changed");
        println!(
            "COLLISION {what}: exit {}, executed 0, before {before}, after {}",
            r.code,
            digest_of(&manifest)
        );
    }
    // No manifest yet: the outputs are compared with each other, every
    // pair, before any is opened, so the run is refused and nothing is
    // created at the manifest's path.
    for (what, option) in [("results", "--results"), ("JUnit", "--junit")] {
        let dir = fresh(&format!("collide-absent-{what}"));
        let manifest = dir.join("monarch-evidence.json");
        let r = run_in(&dir, &[option, path_str(&manifest)]);
        assert_eq!(r.code, 2, "{what}: {}", r.stderr);
        assert!(!r.stdout.contains(" executed:"), "{what}: a test ran");
        assert!(
            r.stderr.contains(&format!(
                "{option} and the evidence manifest name the same file"
            )),
            "{what}: {}",
            r.stderr
        );
        assert!(r.stderr.contains("TOR-MON-258"), "{what}: {}", r.stderr);
        assert!(!manifest.exists(), "{what}: something was created");
    }
    // A symbolic link whose destination does not exist yet names the file
    // it would create, through a chain of links too, relative or absolute.
    // The comparison before opening follows it, so the run is refused there:
    // not by the check of the opened files ("are the same file"), which
    // comes only after the manifest has been created through the link. The
    // link stays as it was, and nothing is created in DIR.
    for (what, option) in [("results", "--results"), ("JUnit", "--junit")] {
        for chain in [false, true] {
            let case = format!("{what}, {}", if chain { "two links" } else { "one link" });
            let dir = fresh(&format!("collide-dangling-{what}"));
            let links = fresh(&format!("collide-dangling-links-{what}"));
            let manifest = dir.join("monarch-evidence.json");
            let link = links.join("out.link");
            let first = if chain {
                std::os::unix::fs::symlink(&manifest, links.join("step.link")).unwrap();
                PathBuf::from("step.link")
            } else {
                manifest.clone()
            };
            std::os::unix::fs::symlink(&first, &link).unwrap();
            let r = run_in(&dir, &[option, path_str(&link)]);
            assert_eq!(r.code, 2, "{case}: {}", r.stderr);
            assert!(!r.stdout.contains(" executed:"), "{case}: a test ran");
            assert!(
                r.stderr.contains(&format!(
                    "{option} and the evidence manifest name the same file"
                )),
                "{case}: {}",
                r.stderr
            );
            assert!(
                !r.stderr.contains("are the same file"),
                "{case}: {}",
                r.stderr
            );
            assert_eq!(
                std::fs::read_link(&link).unwrap(),
                first,
                "{case}: the link changed"
            );
            assert!(
                std::fs::symlink_metadata(&manifest).is_err(),
                "{case}: the manifest was created"
            );
            assert_eq!(
                std::fs::read_dir(&dir).unwrap().count(),
                0,
                "{case}: something was created in DIR"
            );
        }
    }
    // The other way round: the manifest's path is a link to where the
    // results file would be.
    let dir = fresh("collide-dangling-manifest");
    let out = fresh("collide-dangling-out");
    let results = out.join("results.jsonl");
    let manifest = dir.join("monarch-evidence.json");
    std::os::unix::fs::symlink(&results, &manifest).unwrap();
    let r = run_in(&dir, &["--results", path_str(&results)]);
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(!r.stdout.contains(" executed:"), "a test ran");
    assert!(
        r.stderr
            .contains("--results and the evidence manifest name the same file"),
        "{}",
        r.stderr
    );
    assert!(!r.stderr.contains("are the same file"), "{}", r.stderr);
    assert_eq!(
        std::fs::read_link(&manifest).unwrap(),
        results,
        "the link changed"
    );
    assert!(
        std::fs::symlink_metadata(&results).is_err(),
        "the results file was created"
    );
}

// TOR-MON-110, 305: repeated runs with --evidence differ only in the
// fields TOR-MON-110 excludes.

#[test]
fn evidence_repeat_run_identical() {
    let masked = |r: &Run| -> Vec<Value> {
        r.records()
            .into_iter()
            .map(|mut v| {
                let obj = v.as_object_mut().unwrap();
                for key in ["started_utc", "finished_utc", "duration_ms", "invocation"] {
                    obj.remove(key);
                }
                v
            })
            .collect()
    };
    let mut ids = Vec::new();
    let mut runs = Vec::new();
    for n in 0..2 {
        let dir = fresh(&format!("evidence-repeat-{n}"));
        let r = run_target(&[
            "--filter",
            "target_fixture::tgt::pass_checks",
            "--evidence",
            path_str(&dir),
        ]);
        assert_eq!(r.code, 0, "{}", r.stderr);
        ids.push(r.header()["invocation"].as_str().unwrap().to_owned());
        runs.push(r);
    }
    assert_ne!(ids[0], ids[1], "each run has its own identifier");
    assert_eq!(masked(&runs[0]), masked(&runs[1]));
    println!(
        "REPEAT invocations {} {}; equal after masking",
        ids[0], ids[1]
    );
    // Without --evidence, no identifier and no ordinal.
    let plain = run_target(&["--filter", "target_fixture::tgt::pass_checks"]);
    assert!(plain.header().get("invocation").is_none());
    assert!(
        plain
            .test("target_fixture::tgt::pass_checks")
            .get("ordinal")
            .is_none()
    );
}

// TOR-MON-274, 305, 306: one start to list and one per test, and the
// command each start receives in each mode.

#[test]
fn evidence_commands() {
    // In identity order.
    let a = format!("{P}pass_checks");
    let b = format!("{P}with_fixture");
    let sequence = |evidence: bool| -> Vec<String> {
        let log = tmp("commands.log");
        let _ = std::fs::remove_file(&log);
        let qemu = QEMU.replace("{image}", "\"$1\"");
        let runner = script(
            "tee.sh",
            &format!(
                "echo \"start $2\" >> {log}\ntee -a {log} | {qemu}\n",
                log = path_str(&log)
            ),
        );
        let runner = if evidence {
            format!("{runner} {{ordinal}}")
        } else {
            format!("{runner} -")
        };
        let dir = fresh("commands-evidence");
        let mut args = vec!["--filter", a.as_str(), "--filter", b.as_str()];
        if evidence {
            args.extend(["--evidence", path_str(&dir)]);
        }
        let r = run_with(&runner, &args);
        assert_eq!(r.code, 0, "{}", r.stderr);
        if evidence {
            assert_eq!(r.test(&a)["ordinal"], 1);
            assert_eq!(r.test(&b)["ordinal"], 2);
            let manifest: Value =
                serde_json::from_slice(&std::fs::read(dir.join("monarch-evidence.json")).unwrap())
                    .unwrap();
            assert_eq!(
                manifest["tests"],
                serde_json::json!([{"ordinal": 1, "id": a}, {"ordinal": 2, "id": b}])
            );
        }
        std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    };
    let ordinary = sequence(false);
    assert_eq!(
        ordinary,
        [
            "start -".to_owned(),
            "list".to_owned(),
            "start -".to_owned(),
            format!("run {a}"),
            "start -".to_owned(),
            format!("run {b}"),
        ]
    );
    let evidence = sequence(true);
    assert_eq!(
        evidence,
        [
            "start 0".to_owned(),
            "list".to_owned(),
            "start 1".to_owned(),
            format!("run-at 1 {a}"),
            "start 2".to_owned(),
            format!("run-at 2 {b}"),
        ]
    );
    println!("COMMANDS ordinary {ordinary:?}");
    println!("COMMANDS evidence {evidence:?}");
}

// TOR-MON-305: placeholders are replaced in the runner template only.

#[test]
fn evidence_literal_placeholders() {
    let dir = fresh("lit-{ordinal}-{invocation}");
    let received = tmp("received.log");
    let _ = std::fs::remove_file(&received);
    let qemu = QEMU.replace("{image}", "\"$1\"");
    let runner = script(
        "literal.sh",
        &format!(
            "echo \"$2|$3\" >> {r}\n: > \"$2/start-$3.txt\"\nexec {qemu}\n",
            r = path_str(&received)
        ),
    );
    let r = run_with(
        &format!("{runner} {{evidence}} {{ordinal}}"),
        &[
            "--filter",
            &format!("{P}with_fixture"),
            "--evidence",
            path_str(&dir),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let lines: Vec<String> = std::fs::read_to_string(&received)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    let d = path_str(&dir);
    assert_eq!(lines, [format!("{d}|0"), format!("{d}|1")]);
    for n in 0..2 {
        assert!(dir.join(format!("start-{n}.txt")).is_file());
    }
    println!("LITERAL received {lines:?}");
}

// TOR-MON-269, 306: the command's length, with each test's own ordinal.

#[test]
fn evidence_command_length() {
    // Ten tests in identity order. The first has the longest identity; the
    // tenth's ordinal has two digits, and a short identity.
    let mut ids = vec!["fake::a_longest_name".to_owned()];
    ids.extend(('b'..='j').map(|c| format!("fake::{c}")));
    let tests: Vec<String> = ids.iter().map(|id| listed(id, false, None)).collect();
    let run_line = format!(
        "    rec \"{{\\\"start\\\":\\\"${{cmd##* }}\\\"}}\"\n    rec '{CHECK}'\n    rec '{{\"end\":\"returned\"}}'"
    );
    let first = format!("run-at 1 {}", ids[0]).len();
    let tenth = format!("run-at 10 {}", ids[9]).len();
    assert!(tenth < first);
    let dir = fresh("length-evidence");
    let args = ["--evidence", path_str(&dir)];
    // The first command fits exactly: the run goes ahead.
    let r = run_with(
        &fake_with(&ready_json(VERSION, "rustc fake", first), &tests, &run_line),
        &args,
    );
    assert_eq!(r.code, 0, "limit {first}: {}", r.stderr);
    assert_eq!(r.test_ids().len(), 10);
    // One byte less: refused before any test starts, naming that command.
    let r = run_with(
        &fake_with(
            &ready_json(VERSION, "rustc fake", first - 1),
            &tests,
            &run_line,
        ),
        &args,
    );
    config_error(&r, "TOR-MON-269");
    assert!(
        r.stderr.contains(&format!(
            "{} is {first} bytes; the target accepts at most {}",
            ids[0],
            first - 1
        )),
        "{}",
        r.stderr
    );
    println!(
        "LENGTH ordinal 1: {first} bytes, limit {first}: ran 10 tests; limit {}: exit 2; ordinal 10: {tenth} bytes",
        first - 1
    );
}

// TOR-MON-308, 310, 109: what the runner does to the manifest's file during
// the run does not survive into it; a manifest that cannot be published
// ends the run with status 3.

#[test]
fn evidence_manifest_written_whole() {
    let qemu = QEMU.replace("{image}", "\"$1\"");
    // The runner writes 3000 bytes into the manifest's file during the run:
    // the manifest written at the end is still the whole file.
    let dir = fresh("written-whole");
    let runner = script(
        "scribble.sh",
        &format!(
            "head -c 3000 /dev/zero | tr '\\0' x > \"$2/monarch-evidence.json\"\nexec {qemu}\n"
        ),
    );
    let r = run_with(
        &format!("{runner} {{evidence}}"),
        &[
            "--filter",
            &format!("{P}with_fixture"),
            "--evidence",
            path_str(&dir),
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    let text = std::fs::read(dir.join("monarch-evidence.json")).unwrap();
    let manifest: Value = serde_json::from_slice(&text).expect("the whole file is the manifest");
    assert_eq!(manifest["schema"], "monarch-evidence/1");
    // The runner replaces the file: the manifest is not written into the
    // file opened at the start, which no one would read; the run says so,
    // with status 3.
    let dir = fresh("replaced");
    let runner = script(
        "replace.sh",
        &format!(
            "rm -f \"$2/monarch-evidence.json\"\necho other > \"$2/monarch-evidence.json\"\nexec {qemu}\n"
        ),
    );
    let r = run_with(
        &format!("{runner} {{evidence}}"),
        &[
            "--filter",
            &format!("{P}with_fixture"),
            "--evidence",
            path_str(&dir),
        ],
    );
    assert_eq!(r.code, 3, "{}", r.stderr);
    assert!(
        r.stderr.contains("no longer the file opened"),
        "{}",
        r.stderr
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("monarch-evidence.json")).unwrap(),
        "other\n"
    );
}

// TOR-MON-308, 109: the directory holds regular files only. An entry of
// another kind makes writing the manifest fail with status 3, once every
// test has ended, and leaves the manifest empty.

#[test]
fn evidence_manifest_regular_files_only() {
    type Make = Box<dyn Fn(&Path)>;
    let kinds: Vec<(&str, &str, Make)> = vec![
        (
            "directory",
            "sub",
            Box::new(|d: &Path| std::fs::create_dir(d.join("sub")).unwrap()),
        ),
        (
            "symbolic link",
            "link",
            Box::new(|d: &Path| {
                std::fs::write(d.join("plan.txt"), b"plan\n").unwrap();
                std::os::unix::fs::symlink("plan.txt", d.join("link")).unwrap();
            }),
        ),
        (
            "named pipe",
            "pipe",
            Box::new(|d: &Path| {
                assert!(
                    Command::new("mkfifo")
                        .arg(d.join("pipe"))
                        .status()
                        .unwrap()
                        .success()
                );
            }),
        ),
    ];
    for (what, name, make) in kinds {
        let dir = fresh(&format!("regular-only-{name}"));
        make(&dir);
        let r = run_with(
            QEMU,
            &[
                "--filter",
                &format!("{P}pass_checks"),
                "--evidence",
                path_str(&dir),
            ],
        );
        assert_eq!(r.code, 3, "{what}: {}", r.stderr);
        assert!(
            r.stderr.contains("cannot write the evidence manifest")
                && r.stderr.contains(&format!("{name} is not a regular file")),
            "{what}: {}",
            r.stderr
        );
        // Every test ended first: the results file is written to its end.
        let summary = r.kind("summary");
        assert_eq!(summary.len(), 1, "{what}");
        assert_eq!(summary[0]["executed"], 1, "{what}");
        assert_eq!(
            r.test(&format!("{P}pass_checks"))["status"],
            "pass",
            "{what}"
        );
        assert_eq!(
            std::fs::read(dir.join("monarch-evidence.json")).unwrap(),
            b"",
            "{what}: the manifest is left empty"
        );
    }
}

// TOR-MON-310: publication of the manifest is complete only when it has
// been written and synced and the file at its path is still that file.

#[test]
fn evidence_publication_complete() {
    use monarch_test::evidence::{NAME, publish};
    let text = b"{\"schema\":\"monarch-evidence/1\"}";
    let open = |dir: &Path| {
        std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(NAME))
            .unwrap()
    };
    // Ordinary publication: the whole file is the manifest.
    let dir = fresh("publish-ok");
    std::fs::write(
        dir.join(NAME),
        b"left over from before, longer than the manifest",
    )
    .unwrap();
    let mut file = open(&dir);
    publish(&dir, &mut file, text, || {}).unwrap();
    assert_eq!(std::fs::read(dir.join(NAME)).unwrap(), text);
    // The path replaced at the moment the manifest has been written and
    // synced, before publication completes: a failure, and the replacement
    // is left as it is.
    let dir = fresh("publish-replaced");
    let mut file = open(&dir);
    let path = dir.join(NAME);
    let e = publish(&dir, &mut file, text, || {
        let staged = path.with_extension("staged");
        std::fs::write(&staged, b"replacement").unwrap();
        std::fs::rename(&staged, &path).unwrap();
    })
    .unwrap_err();
    assert!(e.contains("not published"), "{e}");
    assert_eq!(std::fs::read(&path).unwrap(), b"replacement");
    // Removed at that moment: a failure too.
    let dir = fresh("publish-removed");
    let mut file = open(&dir);
    let path = dir.join(NAME);
    assert!(
        publish(&dir, &mut file, text, || std::fs::remove_file(&path)
            .unwrap())
        .is_err()
    );
    assert!(!path.exists());
    // A named pipe in its place, put there during the run or at that
    // moment: a failure, reported without waiting for a writer, and the
    // pipe is left as it is.
    let mkfifo = |path: &Path| {
        let staged = path.with_extension("fifo");
        assert!(
            Command::new("mkfifo")
                .arg(&staged)
                .status()
                .unwrap()
                .success()
        );
        std::fs::rename(&staged, path).unwrap();
    };
    for during in [false, true] {
        let dir = fresh(&format!("publish-fifo-{during}"));
        let mut file = open(&dir);
        let path = dir.join(NAME);
        if !during {
            mkfifo(&path);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let at = path.clone();
        std::thread::spawn(move || {
            let result = publish(&dir, &mut file, text, || {
                if during {
                    mkfifo(&at);
                }
            });
            tx.send(result).unwrap();
        });
        let result = rx
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("publication waits on the named pipe");
        let e = result.unwrap_err();
        assert!(e.contains("not published"), "{e}");
        use std::os::unix::fs::FileTypeExt;
        assert!(
            std::fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_fifo()
        );
    }
}
