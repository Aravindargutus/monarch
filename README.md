# Monarch

**A Rust test harness for software verified under DO-178C.**

Monarch runs your Rust tests and keeps the evidence a certification project
needs alongside them: which requirement each test verifies, exactly what was
tested and where, and a record of every result that nothing can silently drop.
It runs tests on the host or on a bare-metal target, through an emulator or a
board. A run can write a JSON Lines evidence file (`results.jsonl`) and a
JUnit XML report (`junit.xml`) for CI.

```rust
use monarch_test::prelude::*;

#[monarch_test(req = ["LLR-ALT-1"], test_type = Robustness, method = LowLevel, timeout_ms = 100)]
fn rejects_negative_altitude() {
    check!(clamp_altitude(-5) == 0);
}
```

Write a test without `req`, misspell a parameter, or cite the same requirement
twice, and the test does not compile.

> **Status: 0.1.0, pre-release.** Monarch is specified by its
> [Tool Operational Requirements](docs/qualification/TOR.md) and assessed in a
> [DO-330 assessment](docs/qualification/DO-330-assessment.md) that targets
> TQL-5 (a Criteria 3 tool). Public V&V records and independent review records
> are not yet published, so Monarch is not a qualified tool today.

## Why not `cargo test`?

`cargo test` is built for development. For certification evidence, it leaves
gaps that projects usually fill with naming conventions, spreadsheets and
scripts. Monarch closes them in the harness:

| What a verification record needs | Rust's built-in `#[test]` | Monarch |
|---|---|---|
| Each test traced to a requirement | Only by convention | `req = [...]` is mandatory and checked when the test compiles |
| A crash doesn't take other tests with it | Tests are threads of one process by default, so one abort ends the run | Every test runs in its own process, or its own target boot |
| Hangs are caught | A slow test only gets a warning | A per-test timeout, kept by the host |
| Results as evidence | Human-readable console output | A JSON Lines results file with a published schema, plus a JUnit XML view |
| What exactly was tested | Not recorded | SHA-256 of the test binary and every input file, git revision, operator, CI context |
| Nothing silently skipped | Not reported | The summary lists every registered test that didn't run |
| Requirement coverage listing | Not available | Per requirement, test case and coupling: the tests that cite it and their results |

Monarch still accepts `cargo test` arguments and works with
[cargo-nextest](https://nexte.st).

## Quick start

Monarch isn't on crates.io yet; depend on it from this repository. A Monarch
test target uses its own `main`, so it is declared with `harness = false`.

`Cargo.toml`:

```toml
[dev-dependencies]
monarch-test = { git = "https://github.com/Aravindargutus/monarch" }

[[test]]
name = "requirements"
path = "tests/requirements.rs"
harness = false
```

`tests/requirements.rs`:

```rust
use monarch_test::prelude::*;

fn main() {
    monarch_test::main()
}

fn clamp_altitude(ft: i32) -> i32 {
    ft.clamp(0, 45_000)
}

#[monarch_test(req = ["LLR-ALT-1"], test_type = Normal, method = LowLevel)]
fn clamps_within_range() {
    check!(clamp_altitude(12_000) == 12_000);
}

#[monarch_test(req = ["LLR-ALT-1"], test_type = Robustness, method = LowLevel)]
fn clamps_out_of_range() {
    check!(clamp_altitude(-5) == 0);
    check!(clamp_altitude(60_000) == 45_000);
}
```

Run it with the requirements in scope and request both reports:

```sh
printf 'LLR-ALT-1\nLLR-ALT-2\n' > requirements.txt
cargo test --test requirements -- \
  --requirements requirements.txt --results results.jsonl --junit junit.xml
```

```
pass     requirements::clamps_out_of_range (2 ms)
pass     requirements::clamps_within_range (2 ms)
monarch: 2 executed: 2 pass, 0 fail, 0 panic, 0 timeout, 0 crash; 0 unexplained
```

`results.jsonl` now holds the run's identification, a record per test, and a
coverage record per requirement. `LLR-ALT-2` is listed with no tests, so the
gap is visible rather than hidden. `junit.xml` presents the same test run
in JUnit XML format for CI.

> **Important:** in a `harness = false` target, functions marked with the
> built-in `#[test]` are neither compiled nor reported, and Monarch can't
> detect them. Use `#[monarch_test]` for every test there.

## Writing tests

### Declaring a test

| Parameter | Required | Meaning |
|---|---|---|
| `req = ["..."]` | yes | The requirement identifiers the test verifies. Not empty, no duplicates, no whitespace or commas. |
| `test_type = Normal` or `Robustness` | yes | Normal range or robustness test. |
| `method = LowLevel`, `Swi` or `Hsi` | yes | Low-level, software integration, or hardware/software integration test. |
| `test_cases = ["..."]` | | Test case identifiers. Required for every test in a formal run. |
| `coupling = ["..."]` | | Data or control couplings the test exercises. |
| `timeout_ms = N` | | The test's timeout (1 to 3,600,000 ms; the default is 60 s or `--default-timeout-ms`). |
| `tags = ["..."]` | | Tags for selecting tests with `--tag` and `--skip-tag`. |
| `fixture = Type` | | A set-up and tear-down fixture (see below). |
| `expect_crash = true`, `expect_stderr = "..."` | | The test is expected to end abnormally, optionally writing the given text to stderr. |

Any other parameter, a repeated parameter, or a missing required one is a
compile-time error. So is putting `#[monarch_test]` on anything other than a
plain, non-async function returning `()`. Two tests with the same identity in
one crate fail the build.

### Checks

| Macro | What it does |
|---|---|
| `check!(expr)` | Records a check. A comparison (`a == b`, `a < b`, …) records both values. The test continues after a failure. |
| `verify!(expr)` | Like `check!`, but stops the test when it fails. |
| `fail!("message")` | Records a failed check with a message. The test continues. |
| `assert_near!(a, b, tol)` | Absolute floating-point tolerance. |
| `assert_rel!(a, b, tol)` | Relative floating-point tolerance. |
| `assert_ulps!(a, b, n)` | Within `n` units in the last place (`f32` or `f64`). |
| `check_contains!(collection, item)` | The collection contains the item. |
| `check_str_contains!(text, part)` | The string contains the substring. |
| `check_matches!(value, pattern)` | The value matches a Rust pattern, with an optional `if` guard. |
| `assert_panics!(expr)` | Evaluating the expression panics (host only). |
| `capture!(expr)` | Records the expression and its value, for the reviewer. |

Every check is recorded in order with its file, line, expression and values. A
test that executes no check at all does **not** pass.

### Data-driven, sectioned and type-parameterised tests

```rust
// One test per case: requirements::scales::small, requirements::scales::large.
// A case can override the test's trace data.
#[monarch_test(req = ["LLR-SCALE-1"], test_type = Normal, method = LowLevel)]
#[cases(small = (1, 2), large = (40, 80) with (req = ["LLR-SCALE-2"]))]
fn scales(input: u32, expected: u32) {
    check!(input * 2 == expected);
}

// One test per leaf section; each runs the shared code on its path.
#[monarch_test(req = ["LLR-BUF-1"], test_type = Normal, method = LowLevel)]
fn buffer() {
    let mut buf: Vec<u8> = Vec::new();
    section!("push", {
        buf.push(1);
        check!(buf.len() == 1);
    });
    section!("clear", {
        buf.clear();
        check!(buf.is_empty());
    });
}

// One test per listed type.
#[monarch_test(req = ["LLR-WIDTH-1"], test_type = Normal, method = LowLevel)]
#[types(u8, u16, u32)]
fn default_is_zero<T: Default + PartialEq + core::fmt::Debug + From<u8>>() {
    check!(T::default() == T::from(0u8));
}
```

### Fixtures

```rust
struct Bus {
    frames: u32,
}

impl Fixture for Bus {
    fn set_up() -> Self {
        Bus { frames: 0 }
    }
    fn tear_down(&mut self) {}
}

#[monarch_test(req = ["LLR-BUS-1"], test_type = Normal, method = LowLevel, fixture = Bus)]
fn counts_frames(bus: &mut Bus) {
    bus.frames += 1;
    check!(bus.frames == 1);
}
```

Each test, case and section gets its own fixture. Checks made in `set_up` and
`tear_down` are recorded with the test.

### Tests that are expected to crash

The test passes only if it ends by abort, by signal, or without delivering a
result, and, when `expect_stderr` is given, only if its stderr contains that
text. Returning normally or panicking counts as a failure.

```rust
#[monarch_test(req = ["LLR-WD-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
fn watchdog_aborts() {
    std::process::abort();
}
```

## Running tests

The test binary is the runner. Pass options after `--` with `cargo test`, or
run the binary directly. `--help` lists them all.

| Option | Purpose |
|---|---|
| `--results PATH` | Write the results file (JSON Lines, schema `monarch-result/1`). |
| `--junit PATH` | Also write a JUnit XML view. When `--results` is also given, it carries the results file's SHA-256. |
| `--requirements PATH`, `--test-cases PATH`, `--couplings PATH` | Identifier lists, one per line. Every cited identifier must be in the list, and each gets a coverage record. |
| `--dispositions PATH` | Reviewers' explanations of failures (JSON Lines: test, explanation, reviewer, date, optional problem report). |
| `--artifacts PATH` | A manifest of files the tests depend on. Each is recorded with its SHA-256. |
| `--config-id TEXT`, `--environment TEXT`, `--operator NAME` | Identify the configuration, environment and operator. |
| `--filter`, `--skip`, `--tag`, `--skip-tag` | Select tests by identity pattern or tag. |
| `--jobs N` | Run up to N tests at once. The results are written in the same order whatever N is. |
| `--list`, `--inventory PATH` | List the registered tests, or write their trace data, without running anything. |
| `--formal` | A formal run (below). |

### Formal runs

A run whose results are meant to carry credit uses `--formal`. Monarch then
requires `--requirements`, `--test-cases`, `--config-id`, `--environment` and
`--results`. It also requires every test to cite a test case and the source
tree to be committed. It refuses any test selection and runs every registered
test.

### Exit status

| Status | Meaning |
|---|---|
| 0 | Every executed test passed |
| 1 | At least one test didn't pass |
| 2 | Configuration error; no test was executed |
| 3 | The results or JUnit file couldn't be written; no further test was executed |
| 4 | The test environment failed (for example the target); no further test was executed |

## What a run records

**The results file** (`--results`), one JSON record per line, validated against
[`schema/monarch-result-1.schema.json`](schema/monarch-result-1.schema.json):

- **header:**
  - the Monarch and rustc versions, target, mode, configuration and environment;
  - the SHA-256 of the test binary (or target image) and of every input file;
  - the git revision and whether the tree had uncommitted changes;
  - the operator and, on GitHub Actions, the workflow run.
- **test**, one per executed test:
  - identity, file and line, requirements, test cases, couplings, type, method, tags;
  - status (`pass`, `fail`, `panic`, `timeout` or `crash`) and duration;
  - every check with its values;
  - captured stdout and stderr;
  - the reviewer's disposition, if one explains a failure.
- **coverage**, **test_case**, **coupling**, one per listed identifier: the tests that cite it and their result counts.
- **summary:**
  - counts per status;
  - the tests that weren't executed, and whether the run was complete;
  - failures no disposition explains;
  - the verdict and the finish time.

A run that doesn't complete has no summary record, so it can't be mistaken for
a complete one. Given the same test binary, options, inputs, operator and
source revision, and tests that are themselves deterministic, two runs produce
identical files apart from the start and finish times, durations, and
per-test coverage profile names and digests.

**The JUnit XML file** (`--junit`) presents the same run for CI systems:
failures, errors (panics, timeouts and crashes), each test's requirements as
properties, and, when `--results` is also given, the results file's digest.

**The inventory** (`--inventory`) lists every registered test and its trace
data without running anything, validated against
[`schema/monarch-inventory-1.schema.json`](schema/monarch-inventory-1.schema.json).

## Running on a target

Monarch runs the same kind of tests on a bare-metal target, through an emulator
such as QEMU or on a board:

- **The image.** The tests are built into a target image with `monarch-test`'s
  `target` feature. A small agent in it has no standard library and no
  allocator.
- **The channel.** The agent talks to Monarch on the host through a byte
  channel your board support package provides, normally a serial port.
- **The runner.** Monarch starts a runner command, for example `qemu-system-…`
  or a script that loads and resets a board, once per test. So every test runs
  from a fresh boot.
- **Timeouts.** The host keeps the timer, so a target that hangs is detected
  without its cooperation.

```sh
monarch --target-image path/to/image \
  --target-runner "qemu-system-aarch64 -machine virt -cpu cortex-a53 -nographic -no-reboot -nodefaults -serial stdio -monitor none -kernel {image}" \
  --environment "QEMU virt, Cortex-A53" --results results.jsonl
```

`monarch` is the `monarch-cli` crate in this repository:
`cargo install --git https://github.com/Aravindargutus/monarch monarch-cli`.

**What the board support package provides:** boot code, the channel, ending the
test when the agent asks, and calling the agent's crash function from its
exception handlers. A minimal example for QEMU's `virt` machine is
[`crates/monarch-vv/target-fixture`](crates/monarch-vv/target-fixture), built for
`aarch64-unknown-none-softfloat`.

**Differences from the host:**
- There's no unwinding, so a panic or a failed `verify!` ends the test.
- `assert_panics!` isn't available.
- Results from an emulator are emulator evidence, and timing under an emulator
  isn't target timing.
- A runner that controls one physical board must be used with `--jobs 1`.

## Testing linked C code

A Rust `#[monarch_test]` can exercise C code linked into the test binary.
Compile the C source in `build.rs` with the `cc` crate. If your package
has a library target, declare the C functions in the library so its native
link dependency is carried into the test. For a library named `my_crate`,
add the declaration to `src/lib.rs`:

```rust
unsafe extern "C" {
    pub fn clamp_altitude(ft: i32) -> i32;
}
```

Import the function in a test target configured with `harness = false` as
shown in the quick start:

```rust
use monarch_test::prelude::*;
use my_crate::clamp_altitude;

fn main() {
    monarch_test::main()
}

#[monarch_test(req = ["LLR-ALT-1"], test_type = Robustness, method = LowLevel)]
fn clamps_out_of_range() {
    check!(unsafe { clamp_altitude(-5) } == 0);
    check!(unsafe { clamp_altitude(60_000) } == 45_000);
}
```

A package without a library target can put the `unsafe extern "C"` block
directly in the test file and omit the `my_crate` import. For a bare-metal
build, compile the C source for the target as freestanding code and link it
into the Monarch test image.

In a proof of concept, the same C source ran on the host and on a bare-metal
AArch64 image in QEMU. The QEMU run booted once per test and recorded a
failed check for a planted arithmetic defect, a crash for a trap, and a
timeout for a hang. A test marked with `expect_crash` passed when it trapped.

Using Monarch to test C or C++ is outside its qualified scope
([TOR §1.4](docs/qualification/TOR.md#14-excluded-from-qualification)).

## Per-test coverage profiles

With `--coverage-profiles DIR` (host only), Monarch gives each test's process
its own directory for its LLVM coverage profile and records the profile with
its SHA-256. Monarch doesn't measure coverage. Merging and interpreting the
profiles is left to tools such as `llvm-profdata` and `llvm-cov`.

## Compatibility with Rust test tooling

- **`cargo test` arguments are accepted:** a plain argument is a filter;
  `--exact`, `--test-threads` and `--list --format terse` behave as in
  `cargo test`; `--ignored` runs nothing and exits 0, since Monarch has no
  ignored tests; `--nocapture` and similar flags are accepted with no effect.
- **cargo-nextest can run a Monarch test target.**

## Limits

Monarch confirms that a trace exists and is well formed. **It doesn't judge**:
- whether a test adequately verifies the requirement it cites;
- whether a requirement with no test is acceptable;
- whether a reviewer's disposition is adequate.

Those reviews stay manual. You are responsible for the correctness of the
requirements, test cases, couplings and dispositions files. Only formal runs,
in a verified environment with a verified compiler, are meant to produce
results that carry credit. The full list of operational constraints is in
[TOR §27](docs/qualification/TOR.md).

## Documentation

- [Tool Operational Requirements](docs/qualification/TOR.md): what Monarch
  does, requirement by requirement, with the verification case for each. This
  is the authoritative description of its behaviour.
- [DO-330 assessment](docs/qualification/DO-330-assessment.md): the tool
  qualification classification and the remaining work.
- [Results](schema/monarch-result-1.schema.json) and
  [inventory](schema/monarch-inventory-1.schema.json) schemas.

## Building and testing Monarch

From a checkout, with the Rust toolchain pinned in `rust-toolchain.toml`:

```sh
cargo build --locked
cargo test --locked --workspace
```

The full verification suite also needs `cargo-nextest`, `qemu-system-aarch64`
and the `aarch64-unknown-none-softfloat` Rust target.

## Security and licence

Report vulnerabilities through the [security policy](SECURITY.md).

Monarch is available under either the [MIT licence](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.
