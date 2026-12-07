# Tool Operational Requirements — Monarch

| Field | Value |
|---|---|
| Document ID | MON-TOR-001 |
| Revision | C (draft) |
| Tool | Monarch 0.1.0 |
| Governing standard | DO-330 §10.3.1 |
| Tool qualification level | TQL-5 (Criteria 3) |
| Date | 2026-11-26 |

## 0. How this document is written

### 0.1 Source and format

This document is generated. The stakeholder needs and requirements are
maintained in `requirements/tor.yaml`; the surrounding text is
maintained in `requirements/tor.template.md`. `scripts/tor.py render`
combines them into this file, and `scripts/tor.py check` fails when
this file differs from what the sources produce. Changes are made to
the sources, never to this file.

Each requirement is rendered as:

```
TOR-MON-nnn: <subject> shall <behaviour>.

Rationale: <why the requirement exists>
Parent: <SN-n | TOR-MON-nnn>
Verification: <test | review | analysis> — <verification case>
Status: <proposed | implemented | verified>
Verified: <reviewer>, <date>, <evidence>     (verified only)
```

The requirement statement is the paragraph beginning with the identifier.
Rationale is explanatory and is not itself a requirement.

### 0.2 Rules (INCOSE Guide for Writing Requirements v4)

Every requirement satisfies the nine INCOSE characteristics: necessary,
appropriate, unambiguous, complete, singular, feasible, verifiable,
correct, conforming. The mechanical subset is checked by
`scripts/tor.py lint`:

0. The YAML conforms to the schema in `scripts/tor.py`: no duplicate
   keys, no unknown fields, every value of the expected type.
1. The statement contains the word "shall" exactly once, in any case.
2. The statement does not contain "will", "must", "may", "can", "some",
   "several", "many", or "few".
3. Neither statement nor rationale contains: etc., e.g., and/or,
   as appropriate, if possible, normally, typically, user-friendly,
   fast, efficient, flexible, robust, TBD, TBC.
4. Rationale, Parent, and Verification are present and non-empty.
5. Parent names a defined stakeholder need or an existing requirement.
6. Verification begins with test, review, or analysis.
7. Identifiers are unique and strictly ascending.
8. Every stakeholder need has at least one requirement tracing to it.
9. Every requirement's chain of parents ends at a stakeholder need: no
   requirement is its own parent, directly or through others.

The lint reports the requirement count. No count is hand-maintained in
this or any other document.

The judgement-based characteristics (necessary, appropriate, correct,
feasible) are covered by the review checklist in `INCOSE-checklist.md`.

### 0.3 Conventions

- **Test identity**: the value of `module_path!()` at the annotated
  function, followed by `::` and the function name, extended for
  generated tests as defined in TOR-MON-021 and TOR-MON-035. A test
  declared inside a function body has the identity of its module;
  TOR-MON-038 rejects two tests with one identity.
- **Configuration error**: a condition reported with exit status 2
  before any test executes.
- **Binary comparison**: an expression whose top-level operator is one
  of `==`, `!=`, `<`, `<=`, `>`, `>=`.

### 0.4 Requirement status

Every requirement has one status. A requirement with no status recorded
is `proposed`.

| Status | Meaning | Checked by `scripts/tor.py lint` |
|---|---|---|
| `proposed` | Written and reviewed for wording; not yet implemented. | Nothing beyond §0.2. |
| `implemented` | The tool implements the requirement and every verification case exists and passes. | For test-verified requirements, every named case is a test function in the source and every compile-fail case's expected output cites the requirement. That the cases pass is shown by `cargo test`. |
| `verified` | As `implemented`, and a reviewer independent of the author has reviewed the implementation and its verification cases against this requirement. | As `implemented`, plus a `verified` record naming the reviewer, the date, and the evidence (pull request and commit). |

The lint reads the source, so it needs no build; it cannot tell that a
`#[cfg]` leaves a test out of the build. `scripts/tor.py cases` builds the
V&V suite and checks each case against the tests the build registers on
the platform it runs on, and a compile-fail case against its registered
driver; `scripts/qualify.py` records a case that did not run as failing.
Those two, not the lint, establish that a case exists where the results are
produced.

A status moves forward one step at a time. It moves back to `proposed`
when the requirement's statement changes, or to `implemented` when the
implementation changes after verification; the `verified` record is then
removed.

---

## 1. Scope

### 1.1 Tool

Monarch is a Rust test harness. It enforces DO-178C test metadata when the
test code is compiled, executes the tests, and writes a machine-readable
results file used as verification evidence.

### 1.2 Credit claimed

Monarch is a Criteria 3 tool (DO-178C §12.2.2). A defect
in Monarch could cause a test failure to go undetected or a trace
error to go unreported. Monarch produces no airborne software and its
output is not used to justify eliminating or reducing a verification
process other than the ones it automates. Tool qualification level:
TQL-5, which DO-178C Table 12-1 assigns to Criteria 3 tools at every
software level, A to D.

What Monarch automates:
- Execution of requirements-based tests and recording of their results.
- Detection of missing or malformed test-to-requirement trace metadata.
- Production of the per-requirement test listing used as input to
  requirements-based test coverage analysis.

What Monarch does not do, and what therefore stays a manual activity:
- Decide whether a test case is adequate for the requirement it cites.
- Decide whether a requirement with no test is acceptable (it may be
  verified by review or analysis).
- Explain discrepancies.

### 1.3 Qualified functions

| Function | Requirements |
|---|---|
| Test declaration and compile-time metadata checks | §4.1 |
| Data-driven test generation (`#[cases]`) | §4.2 |
| Section expansion (`section!`) | §4.3 |
| Test execution and status determination | §5 |
| Check macros | §6 |
| Results file | §7 |
| Requirements file and coverage listing | §8 |
| Formal run | §9 |
| Exit status and command line | §10 |
| Determinism | §11 |
| Test cases, inventory, and trace data | §12 |
| Couplings file and coupling listing | §13 |
| Run completeness | §14 |
| Discrepancy explanations (dispositions) | §15 |
| Run identification (executable, inputs, operator, revision, CI context, verdict) | §16 |
| JUnit XML view | §17 |
| Fixtures | §18 |
| Parallel execution | §19 |
| Test selection by pattern and tag | §20 |
| Relative and ULP floating-point checks | §21 |
| Tests that expect to end abnormally | §22 |
| Collection, string, and pattern checks; type-parameterised tests | §23 |
| Compatibility with cargo test arguments and cargo-nextest | §24 |
| Malformed input | §25 |
| Execution on the target computer or an emulator | §26 |
| Per-test coverage profiles | §28 |

### 1.4 Excluded from qualification

The following are outside the qualified scope. Their output carries no
certification credit:
- Console output written to stdout or stderr by the runner.
- Development-mode runs (any run without `--formal`).
- The `monarch-test` facade crate, which contains re-exports only.
- Example code, documentation tooling, and CI configuration.

Not provided, with the reason:
- **TAP and report formats other than JUnit XML.** They serve CI
  display, not a DO-178C objective. JUnit XML is provided (§17) as a
  view of the run for CI; the results file remains the Software
  Verification Results, and the JUnit file carries the results file's
  digest.
- **C and C++ tests.** Monarch is a Rust harness. Other languages are
  outside its scope.
- **Measuring structural coverage.** Monarch gives each test's process
  its own profile path and records the profile it finds (§28). The LLVM
  profiling runtime writes the profiles, and other tools merge and
  interpret them.
- **Per-test coverage on the target, BDD step aliases.** Planned; each
  requires its own TOR revision.

---

## 2. Context of use (§10.3.1.a)

### 2.1 Stakeholder needs

Every requirement traces to one of these needs. The DO-178C references
are recorded here once, not repeated per requirement.

| ID | Need | DO-178C reference |
|---|---|---|
<!-- needs -->

The DO-178C objective and section references above are open item OI-1
(§27.2) until confirmed by the independent reviewer.

### 2.2 Interfaces

- **Cargo**: the user's test target sets `harness = false` and its
  `main` function calls `monarch_test::main()`. Cargo builds the test
  binary and invokes it. Each test runs in a child process started from
  the same binary.
- **Target** (§26): for tests that run on the target, the test image is
  built with `monarch-test`'s `target` feature and the board support
  package passes a byte channel to `monarch_test::target::run`. A Monarch
  host executable, such as the `monarch` command, is given the image and
  a runner command with `--target-image` and `--target-runner`.
- **Butterfly**: consumes the results file. Butterfly's own qualification
  is separate.
- **Consumers of coverage profiles** (§28): a consumer locates a test's
  profile by joining `file` to the directory the profiles are in, which
  may be a copy of the coverage directory on another computer. It
  attributes the profile to the test only when `state` is `collected`,
  `exited` is true, `fork_free` is true, and the file it reads has the
  recorded `bytes` and `sha256`. It checks the records against the header in both directions:
  when the header carries `coverage_profiles`, every test record carries
  `coverage_profile`, and so does the summary of a completed run; when the
  header does not, no test record and no summary carries it. A run with no
  test records satisfies the first direction with its header and summary
  alone (TOR-MON-294, 300 to 303).

---

## 3. Operational environment (§10.3.1.b)

Verified environments for Monarch 0.1.0:

| Target triple | Host OS |
|---|---|
| `x86_64-unknown-linux-gnu` | Linux, glibc 2.31 or later |
| `aarch64-apple-darwin` | macOS 14 or later |

Verified compiler: rustc 1.97.1. The compiler is the one that builds the
user's test binary, not the one that builds Monarch. The compiler version
is recorded in every results file (TOR-MON-074) so a reviewer can
confirm a run used a verified compiler.

Target execution (§26) has been exercised on `aarch64-unknown-none-softfloat`
under QEMU 11.0.3 (`virt` machine, `cortex-a53`), driven from
`aarch64-apple-darwin`. It is not a verified environment until a V&V
results record exists for it, and results from an emulator are subject to
OC-14.

Results produced in an environment or with a compiler not listed above
carry no qualification credit until V&V results exist for it.

Monarch's own dependency versions are fixed by its committed `Cargo.lock`.

---

## 4. Inputs and compile-time checks (§10.3.1.c, §10.3.1.e)

### 4.1 Test declaration

<!-- requirements 4.1 -->
### 4.2 Data-driven tests (`#[cases]`)

<!-- requirements 4.2 -->
### 4.3 Sections (`section!`)

<!-- requirements 4.3 -->
## 5. Execution and status (§10.3.1.e)

<!-- requirements 5 -->
## 6. Checks (§10.3.1.e)

<!-- requirements 6 -->
## 7. Results file (§10.3.1.d)

<!-- requirements 7 -->
## 8. Requirements file and coverage listing (§10.3.1.c, §10.3.1.e)

<!-- requirements 8 -->
## 9. Formal run (§10.3.1.e)

<!-- requirements 9 -->
## 10. Exit status and command line (§10.3.1.g, §10.3.1.h)

<!-- requirements 10 -->
## 11. Determinism (§10.3.1.i)

<!-- requirements 11 -->
## 12. Test cases, inventory, and trace data (§10.3.1.c, §10.3.1.d, §10.3.1.e)

<!-- requirements 12 -->
## 13. Couplings file and coupling listing (§10.3.1.c, §10.3.1.e)

<!-- requirements 13 -->
## 14. Run completeness (§10.3.1.d)

<!-- requirements 14 -->
## 15. Discrepancy explanations (§10.3.1.c, §10.3.1.d)

<!-- requirements 15 -->
## 16. Run identification (§10.3.1.c, §10.3.1.d)

<!-- requirements 16 -->
## 17. JUnit XML view (§10.3.1.d)

<!-- requirements 17 -->
## 18. Fixtures (§10.3.1.e)

<!-- requirements 18 -->
## 19. Parallel execution (§10.3.1.e)

<!-- requirements 19 -->
## 20. Test selection (§10.3.1.h)

<!-- requirements 20 -->
## 21. Floating-point checks (§10.3.1.e)

<!-- requirements 21 -->
## 22. Tests that expect to end abnormally (§10.3.1.e)

<!-- requirements 22 -->
## 23. Matchers and type-parameterised tests (§10.3.1.e)

<!-- requirements 23 -->
## 24. Compatibility with Rust test tooling (§10.3.1.h)

<!-- requirements 24 -->
## 25. Malformed input (§10.3.1.f)

<!-- requirements 25 -->
## 26. Target execution (§10.3.1.b, §10.3.1.e)

The test binary is built for the target and runs there. The runtime on the
target, the *target agent*, has no standard library and no allocator. It
talks to Monarch on the host through a byte channel the board support
package provides, normally a serial port. Monarch on the host starts a
*runner command* once per test, for example an emulator or a script that
loads and resets a board. The runner command's stdin and stdout are the
target's channel. The host keeps the timer, so a target that hangs is
detected without its cooperation.

A protocol line from the target is the record separator U+001E, `@monarch `,
one JSON object, and a line feed. Every other byte is output of the code
under test and is kept unchanged, also when that output does not end in a
line feed. A line that a panic or crash interrupts ends with the cancel
character U+0018 and is discarded.

Monarch reads the image once and gives every start of the runner a private
copy of those bytes, so the image listed, identified, and executed is the
same. Monarch starts the runner once to list the tests and once for each
test. A failure of the start that lists the tests is a configuration error,
and a failure of a start for a test, or of the channel during a test, is a
failure of the test environment (Table 26-1). After such a failure no
further test starts, tests already running end and are recorded, and
Monarch exits with status 4.

<!-- requirements 26 -->
## 27. Operational constraints and open items

### 27.1 Operational constraints

These are conditions on the user. They are not tool requirements, and a
project's PSAC must address them.

- **OC-1**: In a test target with `harness = false`, functions annotated
  with the built-in `#[test]` attribute are neither compiled into the
  test binary nor reported. Monarch cannot detect them. The project's
  test review must confirm that no Monarch test target contains `#[test]`.
- **OC-2**: Only formal runs in a verified environment (§3) with a
  verified compiler produce results that carry credit.
- **OC-3**: Monarch confirms that a trace exists and is well formed. It
  does not confirm that a test adequately verifies the requirement it
  cites. That review stays manual (DO-178C §6.4.4.1.b, §6.4.5.a).
- **OC-4**: The user is responsible for the correctness of the
  requirements, test cases, couplings, and dispositions files.

- **OC-5**: DO-178C §6.4.3.a defines hardware/software integration
  testing as testing of the software in the target computer
  environment. A test declared `method = Hsi` provides that evidence
  only from a run on the target computer. The results header records
  the target triple (TOR-MON-074); the project's review must confirm
  that `hsi` results come from a target run.
- **OC-6**: On the host, `verify!`, `assert_panics!`, and the `panic`
  status rely on unwinding. When the test binary is built with
  `panic = "abort"`, any panic ends the test's process and the test's
  status is `crash`. A project relying on these must build its host test
  profile with `panic = "unwind"`, the Cargo default. OC-11 covers the
  target.
- **OC-7**: A disposition is the reviewer's statement. Monarch records
  it with the result and counts unexplained discrepancies; it does not
  judge whether an explanation is adequate, and it does not change the
  status of the test it explains.

- **OC-8**: The artifacts manifest is the user's statement of which
  files the tests depend on. Monarch identifies the files listed; it
  cannot detect a file a test reads that the manifest omits.
- **OC-9**: The operator recorded by TOR-MON-164 is as trustworthy as
  its source: an option the user types, the CI system's account, or the
  operating system account. It is not an authenticated signature.

- **OC-10**: `Fixture::tear_down` cannot run when a test times out or
  crashes, because the test's process is terminated. The operating
  system reclaims the process's memory and file handles; any resource
  outside the process (a file left on disk, a device in a changed state)
  is the project's to restore.

- **OC-11**: On the target there is no unwinding. A panic or a failed
  `verify!` ends the test without running `Fixture::tear_down`
  (TOR-MON-182 requires it only after the body returns). Each test
  starts the target afresh, so nothing carries over to the next test, but
  any state outside the target (an external device) is the project's to
  restore.
- **OC-12**: The board support package must connect the target agent to a
  channel that the runner command's stdin and stdout reach, end the test
  when the agent asks, and call the agent's crash function from its
  exception handlers. A fault the exception handlers do not report ends as
  a timeout or as a runner that ends early. A panic or fault inside the
  channel's own `write`, `read_byte`, or `end` is not reported: the agent
  does not enter the channel again while a call into it is in progress, so
  the test ends as a timeout.
- **OC-13**: A protocol line is recognised by the record separator U+001E
  and `@monarch `. Code under test that writes that sequence to the channel
  can forge a record. Project review must confirm that the code under test
  does not. More generally, target results are only as trustworthy as the
  code under test, the board support package, and the runner command, which
  share one channel with the agent. Evidence from a target whose code or
  runner is not trusted needs a separate reporting channel, which Monarch
  does not provide.
- **OC-14**: Results from an emulator are evidence from a target computer
  emulator (DO-178C §6.4.1). The project must address the differences
  between the emulator and the target computer (DO-178C §4.4.3.b); timing
  measured under an emulator is not timing of the target.
- **OC-15**: With `--jobs` above 1, Monarch starts that many runner
  commands at the same time. A runner that controls one physical board must
  be used with `--jobs 1`.
- **OC-16**: Monarch ends a test, or a target runner, with the processes in
  the process group it starts it to lead (TOR-MON-042, 279). A process that
  leaves that group by `setsid` or `setpgid` is not reached and can outlive
  the run; project review must confirm that the tests, and the runner, end
  what they start outside the group.
- **OC-17**: `fork_free` (TOR-MON-303) is established by a `pthread_atfork`
  handler, which sees a process created by the C library's `fork`. A
  process created by a direct `clone` or `fork` system call that goes on
  running the test's image keeps the child's profile file name unseen; one
  created by `vfork` or `posix_spawn` runs another program or calls
  `_exit` and writes no profile under that name. Project review must
  confirm that the tests create processes only through the C library.
- **OC-18**: The revision in the header is that of the Git working tree of
  the directory Monarch is started in, read by the `git` found on `PATH`
  (TOR-MON-165). Started from another clean repository, a `--formal` run
  records that repository's commit as clean; the project's procedure must
  start formal runs from the working tree of the sources the test
  executable was built from. On the host a test's report is read whole, so
  its size is bounded only by memory, where on a target the protocol limit
  (TOR-MON-287) bounds it.
- **OC-19**: A refused run removes a file it created only after moving it
  into a directory Monarch creates for the purpose, accessible to its
  account only (TOR-MON-304). The directory protects its contents from
  other accounts, not from processes of Monarch's own account, which can
  replace the entry between Monarch's identity check and its removal. The
  user must ensure that no other process of the account Monarch runs under
  modifies Monarch's rollback directory, named `.monarch-rollback-*` beside
  the output, while a run is refused.

### 27.2 Open items

- **OI-1**: The references in §2.1, §1.2, and §27.1 were checked by
  the author against DO-178C (RTCA, 2011) on 2026-11-26 and corrected.
  Confirmation by the independent reviewer remains open.

---

## 28. Per-test coverage profiles (§10.3.1.c, §10.3.1.d)

Monarch does not measure coverage. When the test binary is built with LLVM
coverage instrumentation (`-C instrument-coverage`), the profiling runtime
in each process writes a raw profile at exit to the path named by the
environment variable `LLVM_PROFILE_FILE`. With `--coverage-profiles`,
Monarch creates a new coverage directory for the run and a directory in it
for each test, points each test's child process there, and records in the
test's record the child's own profile and the outcome of collecting it.
Profiles of processes the test started are kept apart and counted, not
attributed. Merging and interpreting the profiles is done by other tools,
such as `llvm-profdata`, `llvm-cov`, or Butterfly, and is outside Monarch's
qualified scope; so is checking that a profile is a valid LLVM profile.
This revision covers tests on the host.

A test's own profile is the file named by its child's process identifier.
Should a process the test started outlive the child and the system then
give the child's identifier to a process that process starts, that process
writes to the same path: Monarch cannot tell its profile from the
child's. A test that leaves processes running after it ends is outside
what these requirements make attributable.

<!-- requirements 28 -->

## 29. Outputs of a refused run (§10.3.1.g)

Monarch opens `--results` and `--junit` before its last configuration
checks, so that those checks compare the files actually opened. A run
refused after that leaves the outputs as they were before it started, as
far as Monarch can establish what is its own, with one exception: outputs
are emptied one after another once every check has passed, and if emptying
one fails, an existing output emptied before it stays empty, as its
contents cannot be restored (DO-330 assessment §4).

<!-- requirements 29 -->

## 30. Evidence of a run on a target (§10.3.1.b, §10.3.1.g)

A tool that observes the target from outside, such as a trace plugin of
an emulator, records what it sees of each start of the target. With
`--evidence` Monarch gives that record what it needs to be tied to the
run: one identifier for the run, an ordinal for each test, the same
ordinal passed to the target, which marks the test's beginning and end in
its own execution, and a sealed manifest of what the run left in the
directory. Monarch does not interpret what the observer writes. Appendix D
defines the manifest; this section's requirements define the boundary
function only by its name and its two arguments.

<!-- requirements 30 -->

## 31. Versions of the trace records, and attempts (§10.3.1.c, §10.3.1.d, §10.3.1.e)

A tool that reads trace data credits a result to the versions of the test
cases and test procedures that held when the tests ran. Monarch does not
read trace data. With `--trace-versions` it records in the header the
versions such a tool computed when it prepared the run, as given, bound to
the file they came from. Every header also records that the run retried no
test, so that the one record of a test is known to be its only attempt.

<!-- requirements 31 -->
## Appendix A — Schema `monarch-result/1`

Each line of the results file is one JSON object. The `record` field
selects the record kind. Field order within an object carries no
meaning. Enumerated values are lower case with `_` as word separator.

### A.1 `header` (first line, exactly once)

| Field | Type | Notes |
|---|---|---|
| `record` | `"header"` | |
| `schema` | string | `"monarch-result/1"` |
| `monarch_version` | string | Semantic version |
| `rustc_version` | string | Output of `rustc --version` used to build the test binary; on a target run, the target image, from its ready line |
| `target` | string | Target triple of the test binary; on a target run, from the image's ready line |
| `host_os` | string | |
| `mode` | `"development"` \| `"formal"` | |
| `config_id` | string | Present only when given |
| `environment` | string | Present only when given |
| `started_utc` | string | RFC 3339, UTC, second precision |
| `registered_tests` | integer | |
| `executable` | object | `path`, `sha256` (TOR-MON-160); on a target run, the path of the target image given and the digest of the bytes every start of the runner received (TOR-MON-283) |
| `inputs` | array of input | One per file given (TOR-MON-161, TOR-MON-313); empty when none |
| `operator` | object | `name`, `source`: `"option"` \| `"github_actor"` \| `"os_user"` (TOR-MON-164) |
| `revision` | object | `available` (boolean); when available, `commit` (string) and `modified` (boolean) (TOR-MON-165) |
| `github` | object | Present only on GitHub Actions: `repository`, `workflow`, `run_id`, `run_attempt`, `ref`, `sha`, `actor` (TOR-MON-166) |
| `execution` | object | `kind`: `"host"` (TOR-MON-284), or `"target"` with `runner` (the command as given), `target` (triple), and `host_executable` (`path`, `sha256`) (TOR-MON-282). Monarch writes it in every header; the schema accepts a header without it, written before it was added |
| `coverage_profiles` | object | Present only with `--coverage-profiles`: `directory` (string), the absolute path of the coverage directory on the computer that ran the tests (TOR-MON-300) |
| `invocation` | string | Present only with `--evidence`: the run's identifier, 32 hexadecimal digits (TOR-MON-305) |
| `retries` | integer | 0: no test is executed more than once in a run (TOR-MON-311). Monarch writes it in every header; the schema accepts a header without it, written before it was added |
| `trace_versions` | object | Present only with `--trace-versions`: `schema` (string, when the file gives it), and `case_versions` and `procedure_versions`, each an object mapping an identifier to a SHA-256 digest, 64 lowercase hexadecimal characters (TOR-MON-313) |

**input**: `role` (`"requirements"` \| `"test_cases"` \| `"couplings"` \|
`"dispositions"` \| `"artifact"` \| `"trace_versions"`), `path` (string),
`bytes` (integer), `sha256` (64 lowercase hexadecimal characters).

### A.2 `test` (one per executed test)

| Field | Type | Notes |
|---|---|---|
| `record` | `"test"` | |
| `id` | string | Test identity |
| `file` | string | Source file |
| `line` | integer | Line of the annotated function |
| `requirements` | array of string | Non-empty |
| `test_type` | `"normal"` \| `"robustness"` | |
| `method` | `"hsi"` \| `"swi"` \| `"low_level"` | |
| `coupling` | array of string | Empty when not given |
| `test_cases` | array of string | Empty when not given |
| `tags` | array of string | Empty when not given (TOR-MON-205) |
| `expect_crash` | boolean | TOR-MON-222 |
| `expect_stderr` | string | Present only when given (TOR-MON-222) |
| `timeout_ms` | integer | Effective timeout (TOR-MON-043) |
| `status` | `"pass"` \| `"fail"` \| `"panic"` \| `"timeout"` \| `"crash"` | |
| `duration_ms` | integer | |
| `message` | string | Present for `panic`, `timeout`, `crash`, and for every status of a test with `expect_crash`; reason for the status |
| `checks` | array of check | In execution order |
| `captures` | array of capture | In execution order |
| `stdout` | stream | |
| `stderr` | stream | |
| `disposition` | disposition | Present when TOR-MON-153 applies |
| `coverage_profile` | coverage profile | Present only with `--coverage-profiles` (TOR-MON-294) |
| `ordinal` | integer | Present only with `--evidence`: the test's place in the run, from 1 to 4294967295 (TOR-MON-306) |

**check**

| Field | Type | Notes |
|---|---|---|
| `kind` | `"check"` \| `"verify"` \| `"near"` \| `"rel"` \| `"ulps"` \| `"panics"` \| `"fail"` | |
| `file` | string | |
| `line` | integer | |
| `expression` | string | Source text |
| `passed` | boolean | |
| `comparison` | object | Present for binary comparisons and the checks of TOR §23: `operator`, `lhs`, `rhs` (strings) |
| `near` | object | Present for `near`, `rel`, and `ulps`: `a`, `b`, `tolerance`, `difference` (strings, `Debug` form; for `ulps`, `tolerance` is max_ulps and `difference` the distance) |
| `panic_message` | string | Present for `panics` when TOR-MON-059 applies |
| `message` | string | Present for `fail`: the formatted message |

**capture**: `expression` (string), `value` (string).

**disposition**: `explanation`, `reviewer`, `date` (strings),
`problem_report` (string, present only when given).

**stream**: `text` (string, invalid UTF-8 replaced with U+FFFD),
`truncated` (boolean).

**coverage profile**: `file` (string, relative to the coverage
directory), `state` (`"collected"` \| `"absent"` \| `"unreadable"`),
`exited` (boolean), `other_files` (integer), `fork_free` (boolean); with
`collected`, `bytes` (integer) and `sha256` (64 lowercase hexadecimal
characters); with `unreadable`, `reason` (string) (TOR-MON-294 to 298,
303).

### A.3 `coverage` (one per requirement, only when `--requirements` given)

| Field | Type |
|---|---|
| `record` | `"coverage"` |
| `requirement` | string |
| `tests` | array of string |
| `counts` | status counts |

### A.4 `test_case` (one per test case, only when `--test-cases` given)

| Field | Type |
|---|---|
| `record` | `"test_case"` |
| `test_case` | string |
| `tests` | array of string |
| `counts` | status counts |

### A.5 `coupling` (one per coupling, only when `--couplings` given)

| Field | Type |
|---|---|
| `record` | `"coupling"` |
| `coupling` | string |
| `tests` | array of string |
| `counts` | status counts |

### A.6 `summary` (last line, exactly once, only when the run completed)

| Field | Type | Notes |
|---|---|---|
| `record` | `"summary"` | |
| `executed` | integer | |
| `counts` | status counts | |
| `not_executed` | array of string | Registered tests not executed, in execution order |
| `complete` | boolean | True if and only if `not_executed` is empty |
| `unexplained` | integer | Non-pass tests without a disposition |
| `unused_dispositions` | array of string | Dispositions for tests that passed or did not execute |
| `verdict` | `"pass"` \| `"fail"` | TOR-MON-167 |
| `finished_utc` | string | RFC 3339, UTC, second precision (TOR-MON-168) |
| `coverage_profiles` | object | Present only with `--coverage-profiles`: `collected`, `absent`, `unreadable` (integers) (TOR-MON-301) |

**status counts**: `pass`, `fail`, `panic`, `timeout`, `crash` (integers).

### A.7 Record order

`header`; one `test` record per executed test in execution order;
`coverage` records in requirements-file order; `test_case` records in
test-cases-file order; `coupling` records in couplings-file order;
`summary`.

### A.8 Machine-readable form

`schema/monarch-result-1.schema.json` is the same schema as a JSON
Schema (draft 2020-12). TOR-MON-078 requires every results record to
validate against it.

## Appendix B — Schema `monarch-inventory/1`

The inventory file (TOR-MON-126) is JSON Lines. Its first record is a
`header` with the fields of A.1 except that `schema` is
`"monarch-inventory/1"`, `mode` is absent, and `config_id`,
`environment`, and `started_utc` are absent. Each following record is:

| Field | Type | Notes |
|---|---|---|
| `record` | `"registered"` | |
| `id`, `file`, `line`, `requirements`, `test_type`, `method`, `coupling`, `test_cases` | as A.2 | |
| `timeout_ms` | integer or null | Declared `timeout_ms`, null when absent |

`schema/monarch-inventory-1.schema.json` is the machine-readable form
(TOR-MON-129).

## Appendix C — JUnit XML view

The element and attribute names follow the JUnit XML format read by
common CI systems (Maven Surefire, Jenkins, GitLab).

```
<testsuites name="monarch" tests failures errors skipped time>
  <testsuite name="monarch" tests failures errors skipped time timestamp>
    <properties>
      <property name="monarch_version" value="..."/>   header fields,
      ...                                               flattened
      <property name="results_sha256" value="..."/>     when --results given
    </properties>
    <testcase name="<identity>" classname="<module path>" file line time>
      <properties>
        <property name="requirement" value="..."/>       one per identifier
        <property name="test_case" value="..."/>
        <property name="coupling" value="..."/>
        <property name="test_type|method|timeout_ms|status" value="..."/>
        <property name="disposition.explanation|reviewer|date|problem_report" value="..."/>
      </properties>
      <failure message="..." type="fail">failed checks</failure>       status fail
      <error message="..." type="panic|timeout|crash">message</error>  other non-pass
      <skipped message="not executed"/>                                not executed
      <system-out>...</system-out>
      <system-err>...</system-err>
    </testcase>
  </testsuite>
</testsuites>
```

`failures` counts status `fail`; `errors` counts `panic`, `timeout`,
and `crash`; `skipped` counts registered tests not executed; `tests`
counts every registered test.

## Appendix D — Schema `monarch-evidence/1`

The evidence manifest, `monarch-evidence.json` in the directory
`--evidence` names (TOR-MON-308), is one JSON object. Field order
carries no meaning.

| Field | Type | Notes |
|---|---|---|
| `schema` | `"monarch-evidence/1"` | |
| `invocation` | string | The run's identifier, 32 lowercase hexadecimal digits, as in the results header (TOR-MON-305) |
| `results_sha256` | string or null | SHA-256 of the results file, 64 lowercase hexadecimal digits; null when the run wrote none |
| `tests` | array of objects | One per executed test, in the order of their ordinals: `ordinal`, an integer from 1 to 4294967295 (TOR-MON-306), and `id`, the test's identity |
| `files` | array of objects | One per other regular file in the directory, ordered by name, byte by byte: `name`, the file's name; `sha256`, 64 lowercase hexadecimal digits; and `bytes`, its length |
| `seal` | string | SHA-256 of the manifest as written with this field's value the empty string, 64 lowercase hexadecimal digits |

`schema/monarch-evidence-1.schema.json` is the machine-readable form
(TOR-MON-308).
