# Structural coverage of Monarch

This analysis records how much of Monarch's own code the V&V suite executes,
and accounts for every source line it does not.

DO-330 does not require structural coverage of a TQL-5 tool. This record is
quality evidence for the reviewer, not a qualification objective. It is also
the way untraced behaviour was found: every line that a user can reach and no
test executed was given a requirement and a verification case, or is listed
below as a finding.

## How it was measured

| Item | Value |
|---|---|
| Revision | a development revision before the public source snapshot |
| Toolchain | rustc 1.97.1 (8bab26f4f 2026-07-14), aarch64-apple-darwin |
| Tool | cargo-llvm-cov 0.8.7 (LLVM source-based coverage) |
| Command | `cargo llvm-cov --workspace --no-report` then `cargo llvm-cov report --ignore-filename-regex '(monarch-vv/\|/tests/)'` |
| Tests | the whole workspace: the V&V suite, the compile-fail cases, and the unit tests; 281 tests, all passed |
| Measured code | `crates/monarch-macros/src` and `crates/monarch-runner/src` |
| Excluded | `crates/monarch-vv` (the suite and its fixture binaries) and test files |

The procedural macros are measured: cargo-llvm-cov instruments the compiler
processes that load them, so the compile-fail cases count.

Region and line coverage only. Branch and MC/DC coverage need unstable compiler
options and are not measured.

## Result

| File | Regions | Lines |
|---|---|---|
| monarch-macros/src/args.rs | 98.5% | 99.3% |
| monarch-macros/src/checks.rs | 93.3% | 91.8% |
| monarch-macros/src/lib.rs | 96.9% | 99.1% |
| monarch-macros/src/sections.rs | 97.5% | 99.1% |
| monarch-runner/src/child.rs | 97.1% | 94.6% |
| monarch-runner/src/cli.rs | 97.9% | 96.9% |
| monarch-runner/src/exec.rs | 94.7% | 96.9% |
| monarch-runner/src/fixture.rs | 80.0% | 76.9% |
| monarch-runner/src/ident.rs | 95.6% | 95.4% |
| monarch-runner/src/junit.rs | 98.9% | 99.7% |
| monarch-runner/src/record.rs | 98.9% | 99.0% |
| monarch-runner/src/run.rs | 97.0% | 97.1% |
| clock, dispositions, registry, reqfile, select, types | 100% | 100% |
| **Total** | **97.4%** | **97.8%** |

`--show-missing-lines` lists 35 distinct source lines. The per-file missed-line
counts in the summary are higher; the cause of the difference has not been
investigated. Every listed line is accounted for below.

## The lines not executed

### A. Unreachable by construction

Each follows a check that has already rejected every other case.

| Line | Why it cannot run |
|---|---|
| macros/args.rs:208 | `unreachable!` after names are checked against the allowed list |
| macros/lib.rs:294 | `unreachable!` after an error has been pushed and returned |
| macros/sections.rs:133 | `unreachable!`: a leaf path indexes only sections |
| runner/cli.rs:179 | `unreachable!` after the flag is checked against `FLAGS` |
| runner/cli.rs:245 | `unreachable!` after the option is checked against `VALUE_OPTIONS` |
| macros/checks.rs:194 | the matcher's comma split returns `None`; the argument parser has already required a top-level comma |

### B. Input the compiler does not produce

| Line | Why |
|---|---|
| macros/lib.rs:296 | `#[monarch_test]` input that is not an item. The compiler applies attribute macros to items only and rejects other positions before expansion. |
| macros/checks.rs:31 | The call site has no source text. This happens only when another procedural macro generates the `check!` call. The result is the token text, the same fallback that `checks/expression_text_inside_macro` verifies. |

### C. Guaranteed by the platform or the type system

| Line | Why |
|---|---|
| runner/child.rs:73 | A panic with no location. The standard library's panic hook always supplies one. |
| runner/exec.rs:160 | A child that ended with neither an exit code nor a signal. On Unix, a process collected by `wait` has one or the other. |
| runner/fixture.rs:28-30 | `FixtureGuard`'s `Deref`. `DerefMut` requires it, but generated code uses only mutable access. |

### D. Monarch's internal interface misused

| Line | Why |
|---|---|
| runner/child.rs:35-36 | A child process asked to run a test that is not registered. This is reachable only by setting Monarch's internal environment variables by hand. It exits with status 3 and a message. |

### E. Operating-system failure after start-up

None of these can be produced from the command line, and testing them would
need fault injection. Each has been reviewed for its effect.

| Line | Failure | Effect |
|---|---|---|
| runner/ident.rs:40-44, run.rs:203-208 | The test executable cannot be read for its digest | Configuration error, exit 2, no test executed |
| runner/run.rs:309 | A regular output file, already opened for writing, cannot be emptied | Configuration error, exit 2, no test executed |
| runner/run.rs:611-614 | A test process cannot be started (for example, the process limit is reached) | Exit 2 and stop. **See finding F-1**, since closed: exit 4, verified by `exit/start_failure_exit_4`. |
| runner/run.rs:596 | A worker finishes after the run has already stopped (only with `--jobs` above 1) | The worker discards its result and ends; nothing more is written |

### F. Propagation of a write failure that is tested elsewhere

| Line | Why |
|---|---|
| runner/run.rs:634-635, 643-644, 713 | A results write fails at a test record or at the trailer rather than at the header. It goes through the same `write` function, whose failure `exit/results_write_failure` and `exit/junit_write_failure` verify at the header. A test at these points would need the reader to close at an exact record boundary, which a pipe does not allow reliably. These lines only return the code `write` produced. |

## Findings

**F-1. A test that cannot be started ends the run with exit status 2.**
TOR-MON-102 gives status 2 the meaning "configuration error, no test executed".
When a test process fails to start partway through a run, earlier tests have
executed and their records are in the results file, so the status is wrong.
The TOR defines no outcome for a test that cannot be started. Open: decide the
outcome (for example, status 3 with no further test executed, by analogy with
TOR-MON-109), add a requirement, and correct `run.rs`.

*Closed.* TOR-MON-048 gives the outcome: no further test starts, tests
already running end and are recorded in execution order, and the exit
status is 4, the status TOR-MON-276 gives a target that does not start.
`run.rs` is corrected. A first correction handled only `--jobs 1`; review
found that with more jobs a worker could still start tests after the
failure and records of tests already running could be lost. Taking the next
test, starting its process, and stopping the run now share one lock.
`exit/start_failure_exit_4` and `exit/parallel_start_failure` verify it
with a test that removes the test executable, so a later test cannot be
started; the lines are therefore no longer unreachable from the command
line.

## What closing the gaps changed

The first measurement (94.7% of lines, 94.1% of regions) showed behaviour a user can reach with
no requirement or test. Closing it added TOR §25 (TOR-MON-250 to 258),
TOR-MON-046 and 047, and cases on existing requirements. Two defects were
found and corrected:

- `check!` used inside a `macro_rules!` macro recorded the expression as the
  macro's own text, for example `$e`, and recorded no operands. It now records
  the expression and its operands (`checks/expression_text_inside_macro`).
- An unreadable artifact cited the requirement for the other input files,
  TOR-MON-161, instead of TOR-MON-163 (`identification/manifest_unreadable_file`).
