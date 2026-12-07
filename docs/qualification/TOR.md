<!-- Generated from requirements/tor.yaml and requirements/tor.template.md by scripts/tor.py. Do not edit. -->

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
| SN-1 | Every test case traces to at least one software requirement, and the trace is correct. | §6.5.a, §11.21 (Trace Data output of A-6 objectives 1–4); used by §6.4.4.1.a for A-7 objectives 3 and 4 |
| SN-2 | Every test case is classified as normal range or robustness. | §6.4.2.1, §6.4.2.2; A-6 objectives 1 and 3 (normal range), 2 and 4 (robustness) |
| SN-3 | Every test case identifies its test method (hardware/software integration, software integration, or low-level). | §6.4.3 a–c |
| SN-4 | Test results are recorded with enough detail for a reviewer to confirm they are correct and to explain discrepancies. | §6.4.5.c, §11.14.a, §11.14.c; A-7 objective 2 |
| SN-5 | The tool produces, per requirement, the list of tests that cite it and their outcomes, as input to requirements-based test coverage analysis. | §6.4.4.1.a; A-7 objectives 3 and 4 |
| SN-6 | A failure, crash, or hang in one test does not lose or corrupt another test's evidence. | §6.5.c, §11.14.a; A-7 objective 2 |
| SN-7 | A formal run identifies the configuration and environment tested and executes the complete test set. | §11.14.b (configuration tested), §11.13 (test environment), §6.5.c (complete set of procedures executed) |
| SN-8 | Repeating a run with the same inputs produces the same results. | DO-330 §2.0 (output that varies is acceptable when the variation does not affect its intended use) |
| SN-9 | Errors in test metadata or tool configuration are reported before any test executes. | §6.5.a for trace metadata; otherwise a tool-integrity need with no DO-178C reference |
| SN-10 | Test cases record which data and control couplings they exercise. | §6.4.4.2.c; A-7 objective 8 |
| SN-11 | Multiple test cases sharing setup code are expressible without copying that code. | Developer need; no DO-178C reference |
| SN-12 | A developer executes a chosen subset of tests during development. | Developer need; no DO-178C reference |
| SN-13 | Trace data associates each test procedure with the test cases it implements, in both directions, so that test cases with no procedure are visible. | §6.5.b, §11.21.e, §11.13.b |
| SN-14 | Each discrepancy between actual and expected results is explained, and the explanation is recorded with the results it explains. | §6.4.5.c, §11.14; A-7 objective 2 |
| SN-15 | The tool produces, per data or control coupling, the list of tests that exercise it and their outcomes, as input to coupling coverage analysis. | §6.4.4.2.c, §6.4.4.d; A-7 objective 8 |
| SN-16 | A results file shows whether every registered test was executed. | §6.5.c, §11.21.f |
| SN-17 | The results identify who ran the tests, from which source revision and in which CI run, with which test executable and input files, and when the run finished. | §11.14.b, §11.15, §11.16.i |
| SN-18 | Test results are available in the JUnit XML format that CI systems display. | Developer need; no DO-178C reference |
| SN-19 | Tests share set-up and tear-down code through a fixture, as in other test frameworks. | Developer need; no DO-178C reference |
| SN-20 | Large test suites run in a time comparable to other test frameworks by executing tests in parallel. | Developer need; no DO-178C reference |
| SN-21 | Developers select tests by name pattern and by tag, and exclude tests by either. | Developer need; no DO-178C reference |
| SN-22 | Floating-point results are checked against tolerances relative to their magnitude and in units of least precision, not only absolute tolerances. | Developer need; no DO-178C reference |
| SN-23 | Robustness tests verify that the software ends its process on a fatal fault, such as calling abort, when its requirements say it must. | §6.4.2.2 (robustness test cases) |
| SN-24 | Checks on collections, strings, and patterns record the values involved, and one test body runs for several types, without boilerplate. | Developer need; no DO-178C reference |
| SN-25 | Monarch test binaries work with the tools that drive Rust test binaries: `cargo test` arguments and cargo-nextest. | Developer need; no DO-178C reference |
| SN-26 | Malformed test declarations, command lines, and input files are rejected with an error that names the problem, rather than being accepted or misread. | §6.5 (trace data integrity); tool-integrity need |
| SN-27 | Tests execute on the target computer or a target computer emulator, and the results record which environment executed them. | §6.4.1 (test environment; 6.4.1.a selected tests in the integrated target computer environment); §4.4.3 (target computer, emulator, or host simulator) |
| SN-28 | Structural coverage measured during a run is attributable to the test whose execution produced it, so that coverage analysis can determine which code each requirements-based test exercised. | §6.4.4.2.a (structural coverage analysis of the requirements-based test procedures); A-7 objectives 5–7 |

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

TOR-MON-010: The `#[monarch_test]` macro shall emit a compile-time error
for any parameter name other than `req`, `test_type`, `method`,
`coupling`, `test_cases`, `timeout_ms`, `fixture`, `tags`,
`expect_crash`, and `expect_stderr`, and for any parameter name given
more than once.

Rationale: A misspelt parameter (for example `reqs`) would otherwise be
ignored, leaving the test without the metadata the author intended. A
repeated parameter leaves it unclear which value applies.
Parent: SN-9
Verification: test — compile_fail/unknown_parameter, compile_fail/duplicate_parameter, compile_fail/two_unknown_parameters
Status: implemented

---

TOR-MON-011: The `#[monarch_test]` macro shall emit a compile-time error
when the `req` parameter is absent.

Rationale: A test without a requirement trace has no verification value.
Parent: SN-1
Verification: test — compile_fail/req_absent
Status: implemented

---

TOR-MON-012: The `#[monarch_test]` macro shall emit a compile-time error
when the `req` list is empty or any element of it is an empty or
whitespace-only string.

Rationale: `req = []` or `req = [""]` satisfies presence but provides no
trace.
Parent: SN-1
Verification: test — compile_fail/req_empty_list, compile_fail/req_empty_string, compile_fail/req_whitespace_string
Status: implemented

---

TOR-MON-013: The `#[monarch_test]` macro shall emit a compile-time error
when the `req` list contains the same identifier more than once.

Rationale: A duplicate entry inflates the per-requirement listing and
indicates an authoring error.
Parent: SN-1
Verification: test — compile_fail/req_duplicate
Status: implemented

---

TOR-MON-014: The `#[monarch_test]` macro shall emit a compile-time error
when a `req` identifier contains a whitespace character or a comma.

Rationale: Whitespace or a comma inside one identifier is
indistinguishable from two identifiers in downstream tools and in the
requirements file.
Parent: SN-1
Verification: test — compile_fail/req_contains_space, compile_fail/req_contains_comma
Status: implemented

---

TOR-MON-015: The `#[monarch_test]` macro shall emit a compile-time error
unless the `test_type` parameter is present with the value `Normal` or
`Robustness`.

Rationale: DO-178C distinguishes normal range and robustness test cases;
no other classification exists.
Parent: SN-2
Verification: test — compile_fail/test_type_absent, compile_fail/test_type_invalid
Status: implemented

---

TOR-MON-016: The `#[monarch_test]` macro shall emit a compile-time error
unless the `method` parameter is present with the value `Hsi`, `Swi`, or
`LowLevel`.

Rationale: The three values correspond to the three requirements-based
test methods of DO-178C §6.4.3.
Parent: SN-3
Verification: test — compile_fail/method_absent, compile_fail/method_invalid
Status: implemented

---

TOR-MON-017: The `#[monarch_test]` macro shall emit a compile-time error
when the `coupling` parameter is present and its list is empty or any
element of it is an empty or whitespace-only string.

Rationale: The same reasoning as TOR-MON-012 applies to coupling
identifiers. The parameter itself is optional because not every test
exercises a coupling.
Parent: SN-10
Verification: test — compile_fail/coupling_empty_list, compile_fail/coupling_empty_string
Status: implemented

---

TOR-MON-018: The `#[monarch_test]` macro shall emit a compile-time error
when `timeout_ms` is present and is not an integer literal in the range
1 to 3 600 000 inclusive.

Rationale: Zero or a negative value is meaningless. One hour is an upper
bound beyond which a single test indicates a defect in the test.
Parent: SN-9
Verification: test — compile_fail/timeout_zero, compile_fail/timeout_too_large, compile_fail/timeout_not_literal, pass/timeout_bounds
Status: implemented

---

TOR-MON-019: The `#[monarch_test]` macro shall emit a compile-time error
when applied to an item other than a free function that is not async,
not unsafe, returns `()`, carries no other `#[monarch_test]` attribute,
is generic only when it carries `#[types]`, and has no argument of type
`impl Trait`.

Rationale: The runner calls each test as a plain function with no
arguments and no return value. A returned `Result` would be silently
discarded, an async or generic function cannot be called that way, and a
second attribute would register the same test twice.
Parent: SN-9
Verification: test — compile_fail/applied_to_struct, compile_fail/async_fn, compile_fail/returns_result, compile_fail/generic_fn, compile_fail/unsafe_fn, compile_fail/attribute_twice, compile_fail/method_receiver, pass/explicit_unit_return, compile_fail/generic_impl_trait_arg
Status: implemented

---

### 4.2 Data-driven tests (`#[cases]`)

TOR-MON-020: When a function annotated with `#[monarch_test]` is also
annotated with `#[cases]`, Monarch shall register one test per case.

Rationale: Each case is a separate test case for trace and evidence.
Parent: SN-11
Verification: test — cases/one_test_per_case
Status: implemented

---

TOR-MON-021: The identity of a test generated from a case shall be the
identity of the annotated function followed by `::` and the case name.

Rationale: The case name, not a positional index, identifies the
evidence, so reordering cases does not change identities.
Parent: TOR-MON-020
Verification: test — cases/identity
Status: implemented

---

TOR-MON-022: The `#[cases]` macro shall emit a compile-time error when
two cases of the same function have the same name.

Rationale: Duplicate names would produce duplicate test identities.
Parent: TOR-MON-021
Verification: test — compile_fail/cases_duplicate_name
Status: implemented

---

TOR-MON-023: The `#[cases]` macro shall emit a compile-time error when
it contains no case.

Rationale: A function with an empty case list would register no test,
and the absence would go unnoticed.
Parent: TOR-MON-020
Verification: test — compile_fail/cases_empty, compile_fail/cases_bare_attribute
Status: implemented

---

TOR-MON-024: The `#[cases]` macro shall emit a compile-time error when a
case supplies a number of argument values different from the number of
parameters of the annotated function, not counting the fixture
parameter.

Rationale: A mismatch is an authoring error and has no defined meaning.
Parent: TOR-MON-020
Verification: test — compile_fail/cases_too_few_values, compile_fail/cases_too_many_values
Status: implemented

---

TOR-MON-025: When a case specifies a value for `req`, `test_type`,
`method`, `coupling`, or `test_cases`, the test generated from that case
shall carry that value in place of the value given in `#[monarch_test]`.

Rationale: One function commonly covers both nominal and boundary
inputs, which differ in classification and sometimes in requirement.
Parent: SN-2
Verification: test — cases/override_each_field
Status: implemented

---

TOR-MON-026: The `#[cases]` macro shall apply the checks of TOR-MON-012
through TOR-MON-017 and TOR-MON-120 to every per-case value.

Rationale: An override must not be a route to a test with malformed
metadata.
Parent: SN-9
Verification: test — compile_fail/case_override_req_empty, compile_fail/case_override_test_type_invalid, compile_fail/case_override_method_invalid, compile_fail/case_override_test_cases_empty
Status: implemented

---

TOR-MON-027: The `#[monarch_test]` macro shall emit a compile-time error
when the annotated function has one or more parameters other than the
fixture parameter and no `#[cases]` attribute.

Rationale: Without cases, the runner has no values to pass.
Parent: SN-9
Verification: test — compile_fail/params_without_cases
Status: implemented

---

TOR-MON-028: The `#[cases]` macro shall emit a compile-time error for
any per-case parameter name other than `req`, `test_type`, `method`,
`coupling`, and `test_cases`, and for any per-case parameter name given
more than once in the same case.

Rationale: The same reasoning as TOR-MON-010 applies to overrides.
`timeout_ms` is not overridable because a case-specific timeout has no
defined use.
Parent: SN-9
Verification: test — compile_fail/case_override_unknown, compile_fail/case_override_timeout, compile_fail/case_override_duplicate
Status: implemented

---

TOR-MON-029: The `#[monarch_test]` macro shall emit a compile-time error
when the annotated function carries more than one `#[cases]` attribute.

Rationale: Two case lists have no defined combination.
Parent: SN-9
Verification: test — compile_fail/cases_twice
Status: implemented

---

### 4.3 Sections (`section!`)

TOR-MON-030: When the body of a function annotated with
`#[monarch_test]` contains `section!` invocations, Monarch shall
register one test per leaf section.

Rationale: Each path from the test body to a leaf section is a separate
test case that shares setup with its siblings.
Parent: SN-11
Verification: test — sections/one_test_per_leaf
Status: implemented

---

TOR-MON-031: The test registered for a leaf section shall execute, in
source order, every statement on the path from the function body to that
leaf that lies outside all sections, and the body of each section on
that path, and no statement belonging to any section off that path.

Rationale: This defines exactly which code runs for each leaf, so a
mutation inside one section is never visible to a sibling.
Parent: TOR-MON-030
Verification: test — sections/sibling_isolation, sections/statements_after_section, sections/three_levels
Status: implemented

---

TOR-MON-032: The `#[monarch_test]` macro shall emit a compile-time error
when a `section!` invocation appears anywhere other than as a statement
directly in the function body or directly in the body of another
section.

Rationale: Sections inside conditionals, loops, closures, or nested
functions have no defined compile-time expansion.
Parent: SN-9
Verification: test — compile_fail/section_in_if, compile_fail/section_in_loop, compile_fail/section_in_closure
Status: implemented

---

TOR-MON-033: The `#[monarch_test]` macro shall emit a compile-time error
when two sections with the same parent have the same name.

Rationale: Duplicate names would produce duplicate test identities.
Parent: SN-9
Verification: test — compile_fail/section_duplicate_sibling
Status: implemented

---

TOR-MON-034: The `#[monarch_test]` macro shall emit a compile-time error
when a section name is empty, is whitespace-only, or contains the
character `:` or a control character (Unicode general category Cc).

Rationale: `::` separates the parts of a test identity (TOR-MON-035). A
single `:` at either end of a name would join with that separator, so
the paths `["a:", "b"]` and `["a", ":b"]` would both give `a:::b`. A
control character cannot be carried by every use of an identity: a NUL
ends the symbol that rejects duplicate identities (TOR-MON-038), and a
line feed splits it in a listing (TOR-MON-242) and in the command that
runs a test on the target (TOR-MON-274), which end at a line feed.
Parent: SN-9
Verification: test — compile_fail/section_name_empty, compile_fail/section_name_separator, compile_fail/section_name_colon, compile_fail/section_name_control
Status: implemented

---

TOR-MON-035: The identity of a test registered for a leaf section shall
be the identity of the annotated function followed, for each section on
the path from the outermost to the leaf, by `::` and that section's
name.

Rationale: The identity locates the scenario within the function.
Parent: TOR-MON-030
Verification: test — sections/identity
Status: implemented

---

TOR-MON-036: The `#[monarch_test]` macro shall emit a compile-time error
when a function annotated with `#[cases]` contains a `section!`
invocation.

Rationale: Combining both expansions is not defined in this version;
rejecting it keeps the generated test set simple to review.
Parent: SN-9
Verification: test — compile_fail/cases_with_sections
Status: implemented

---

TOR-MON-037: Every test registered for a leaf section shall carry the
`req`, `test_type`, `method`, `coupling`, `test_cases`, and `timeout_ms`
values of the annotated function.

Rationale: Sections are scenarios of one test case and share its trace.
Parent: SN-1
Verification: test — sections/metadata_inherited
Status: implemented

---

TOR-MON-038: The `#[monarch_test]` macro shall make the build of a crate
fail when two tests in that crate have the same identity.

The check is made when the crate is compiled to object code, so `cargo
build` and `cargo test` report it and `cargo check` does not. A test
declared inside a function body has the identity of its module (§0.3),
so two such tests with the same name in one module are rejected.

Rationale: Results are attributed by identity. Two tests with one
identity would make their evidence indistinguishable.
Parent: SN-9
Verification: test — identity/duplicate_identity
Status: implemented

---

TOR-MON-039: The `#[monarch_test]` macro shall emit a compile-time error
when a `section!` statement carries an attribute.

Rationale: An attribute such as `#[cfg(...)]` on a section would be lost
when the section is expanded, so a disabled section would still be
registered and executed. Rejecting it keeps the set of leaves the same
in every build.
Parent: SN-9
Verification: test — compile_fail/section_attribute
Status: implemented

---

## 5. Execution and status (§10.3.1.e)

TOR-MON-040: Monarch shall execute tests so that the panic, abort,
termination by signal, or timeout of one test does not prevent the
execution and recording of any other test, and so that no test, and no
process a test starts, is taken for another test's process: a host test
runs without the variable that identifies the test to its process, and
the test executable runs one test in place of its command line only when
Monarch started it with that variable and its own argument.

Rationale: One defective test must not cost the evidence of the others.
A test that starts the test executable again, or a variable left in the
caller's environment, would otherwise run a test in place of the command
given, in a process writing another test's report.
Parent: SN-6
Verification: test — exec/abort_isolated, exec/segfault_isolated, exec/hang_isolated, exec/panic_isolated, exec/child_variables_removed, exec/ambient_child_variable_ignored
Status: implemented

---

TOR-MON-041: Monarch shall start tests in ascending order of the UTF-8
byte sequence of their identities, where starting a test is starting its
process: the test's child process on the host, or the runner process
with `--target-runner`.

Rationale: A fixed order is a precondition for repeatable results. With
several jobs, tests start in this order and their records are written in
it (TOR-MON-072).
Parent: SN-8
Verification: test — exec/order
Status: implemented

---

TOR-MON-042: When a test has not completed within its timeout, or
Monarch is ended by SIGINT, SIGTERM, or SIGHUP while the test runs,
Monarch shall terminate that test's process and the processes in its
process group, which Monarch starts the test's process to lead.

Rationale: A hanging test must not block the run or withhold the results
of the tests after it. A process the test started would otherwise
outlive the run, holding the test's output open. In a group of its own
the test does not receive the terminal's signals to Monarch's group, so
Monarch passes on the end. A process that leaves the group by setsid or
setpgid is not reached (OC-16).
Parent: SN-6
Verification: test — exec/timeout_terminates, exec/timeout_with_output, exec/timeout_ends_the_processes_the_test_started, exec/signal_ending_monarch_ends_the_tests
Status: implemented

---

TOR-MON-043: The timeout of a test shall be its `timeout_ms` value when
present, otherwise the value of the `--default-timeout-ms` option when
given, otherwise 60 000 ms.

Rationale: Every test has a finite timeout, so no run waits forever.
Parent: TOR-MON-042
Verification: test — exec/timeout_from_attribute, exec/timeout_from_option, exec/timeout_default
Status: implemented

---

TOR-MON-044: Monarch shall assign each executed test that does not
declare `expect_crash = true` exactly one status according to Table 5-1,
applying the first row whose condition holds.

Table 5-1 — Status determination

| Order | Status | Condition |
|---|---|---|
| 1 | `timeout` | The test did not complete within its timeout. |
| 2 | `crash` | The test ended by abort, by signal, or without delivering a complete result. |
| 3 | `panic` | The test body panicked, other than through a failed `verify!` or inside `assert_panics!`. |
| 4 | `fail` | At least one check failed. |
| 5 | `fail` | No check was executed. |
| 6 | `pass` | All other cases. |

A test whose process ends by exiting with status 125 without
delivering a complete result is given no status: TOR-MON-048 applies.

Rationale: The ordering makes the status unambiguous when conditions
overlap. Row 5 prevents a test that checks nothing from passing.
Parent: SN-4
Verification: test — status/row1_timeout, status/row2_abort, status/row2_signal, status/row2_no_result, status/row3_panic, status/row3_panic_after_failed_check, status/row4_failed_check, status/row5_no_checks, status/row6_pass, status/row2_sigterm, status/row2_double_panic, status/row3_non_string_payload, status/row2_sigkill, status/row2_unnamed_signal, exit/exit_125_is_an_environment_failure
Status: implemented

---

TOR-MON-045: Monarch shall record for each test the elapsed wall-clock
time in milliseconds from the start of that test's execution to the
determination of its status.

On the target, the test's execution starts when its start line arrives
and its status is determined when its end, panic, or crash line arrives,
when the runner process is found to have ended, or at its timeout
(TOR-MON-278, 279).

Rationale: Duration is part of the evidence and shows how close a test
came to its timeout.
Parent: SN-4
Verification: test — exec/duration_recorded, target/timeout
Status: implemented

---

TOR-MON-046: For a test executed on the host, Monarch shall determine
the status of the test no later than one second after the test's process
ends, including when a process the test started keeps the test's stdout
or stderr open.

Rationale: A background process left by a test must not stall the run
while Monarch waits for the end of the test's output.
Parent: SN-6
Verification: test — exec/grandchild_holds_output
Status: implemented

---

TOR-MON-047: For a test executed on the host, Monarch shall write the
backtrace of a panic in the test to that test's captured stderr when,
and only when, the `RUST_BACKTRACE` environment variable enables
backtraces.

Rationale: The backtrace locates a panic deep in the code under test;
leaving it off by default keeps the captured output deterministic.
Parent: SN-6
Verification: test — exec/panic_backtrace
Status: implemented

---

TOR-MON-048: When the process for a test cannot be started on the host,
or ends by exiting with status 125 without delivering a complete result,
Monarch shall start no further test, let each test already started end
and record it in execution order, write no record for the test
concerned, and exit with status 4.

Status 125 is the status with which a test's process ends when its
report cannot be written. Monarch cannot tell it from a test that
exits with 125 itself, so both are a failure of the test environment.
This takes precedence over Table 5-1 (TOR-MON-044) and Table 22-1
(TOR-MON-221): the test is given no status.

Rationale: Earlier tests have executed and are recorded, so status 2
would be false; status 4 separates a failed test environment from failed
tests, as for a target that does not start. Tests already running when
the failure occurs are evidence and are kept. A report that cannot be
written says nothing about the test; were it taken for an abnormal end,
an `expect_crash` test would pass on it.
Parent: SN-6
Verification: test — exit/start_failure_exit_4, exit/parallel_start_failure, exit/report_not_delivered_exit_4, exit/exit_125_is_an_environment_failure
Status: implemented

---

TOR-MON-049: Monarch shall keep the reports of child processes in a
directory that it creates for the run, that did not exist before, and
that grants access to its owner only (on Unix, mode 0700).

Rationale: A child's report decides its test's status. In a shared
temporary directory, a directory another user made, or one others can
write to, would let them read or replace the reports.
Parent: SN-6
Verification: test — exec/scratch_private
Status: implemented

---

## 6. Checks (§10.3.1.e)

TOR-MON-050: Each execution of `check!` shall add to the test's result
record a check entry containing the source file, line number, expression
text, and whether the check passed.

Rationale: Each check is an individual piece of evidence a reviewer
traces back to the source.
Parent: SN-4
Verification: test — checks/check_fields, checks/expression_text_inside_macro
Status: implemented

---

TOR-MON-051: When the expression of `check!` is a binary comparison, the
check entry shall also contain the operator and the `Debug`
representation of each operand.

Rationale: The observed values are what a reviewer needs to confirm or
explain a result.
Parent: TOR-MON-050
Verification: test — checks/operands_each_operator, checks/non_comparison_binary
Status: implemented

---

TOR-MON-052: `check!` shall evaluate each operand of its expression
exactly once.

Rationale: Re-evaluating an operand to print it would record a value
different from the one tested when the operand has side effects.
Parent: TOR-MON-050
Verification: test — checks/single_evaluation
Status: implemented

---

TOR-MON-053: After a `check!` fails, the test shall continue to execute
its subsequent statements.

Rationale: Reporting every failing check in one run shortens the
investigation of a defect.
Parent: SN-4
Verification: test — checks/check_continues
Status: implemented

---

TOR-MON-054: `verify!` shall produce check entries as defined for
`check!` by TOR-MON-050 through TOR-MON-052.

Rationale: `verify!` differs from `check!` only in what happens after a
failure.
Parent: SN-4
Verification: test — checks/verify_fields
Status: implemented

---

TOR-MON-055: After a `verify!` fails, the test shall execute no further
statements of its body.

Rationale: Later checks that depend on the failed precondition would
produce misleading evidence.
Parent: SN-4
Verification: test — checks/verify_stops
Status: implemented

---

TOR-MON-056: `assert_near!(a, b, tolerance)` shall record the check as
passed if and only if a, b, and tolerance are all not NaN, tolerance is
not negative, and the absolute value of a − b is less than or equal to
tolerance.

Rationale: The exact pass criterion, including NaN and negative
tolerance, must be stated because floating-point comparison is where
test frameworks most often differ.
Parent: SN-4
Verification: test — checks/near_inside, checks/near_on_boundary, checks/near_outside, checks/near_nan_value, checks/near_nan_tolerance, checks/near_negative_tolerance, checks/near_infinity
Status: implemented

---

TOR-MON-057: Each execution of `assert_near!` shall add a check entry
containing the source file, line number, expression text, the `Debug`
representation of a, b, tolerance, and of the absolute difference, and
whether the check passed.

Rationale: The difference shows the margin by which the check passed or
failed.
Parent: SN-4
Verification: test — checks/near_fields
Status: implemented

---

TOR-MON-058: In a test built for the host, `assert_panics!(expression)`
shall record the check as passed if and only if evaluating the
expression panics, other than by a failed `verify!`, which ends the test
as it does outside `assert_panics!` and records no `panics` check.

Rationale: Robustness tests confirm that invalid input is rejected. A
failed `verify!` is the test stopping, not the expression rejecting
input; taken as a panic, it would pass the check and let the test go on.
Parent: SN-2
Verification: test — checks/panics_when_panicking, checks/panics_when_not_panicking, checks/panics_around_a_failed_verify
Status: implemented

---

TOR-MON-059: In a test built for the host, when the panic caught by
`assert_panics!` carries a payload of type `&str` or `String`, the check
entry shall contain that payload as the panic message.

Rationale: The message identifies which rejection path fired.
Parent: TOR-MON-058
Verification: test — checks/panics_message_str, checks/panics_message_string, checks/panics_message_other_payload
Status: implemented

---

TOR-MON-060: Each execution of `capture!(expression)` shall add to the
test's result record the expression text and the `Debug` representation
of its value.

Rationale: Context values help explain a discrepancy without adding
checks.
Parent: SN-4
Verification: test — checks/capture_recorded
Status: implemented

---

TOR-MON-061: The check entries in a test's result record shall appear in
the order in which the checks executed.

Rationale: Order lets a reviewer reconstruct the test's progress from
the evidence alone.
Parent: SN-4
Verification: test — checks/entry_order
Status: implemented

---

TOR-MON-062: Each execution of `fail!` shall add to the test's result
record a failed check entry containing the source file, line number,
expression text, and the formatted message.

Rationale: Some failures are detected by the test's own logic rather
than by a comparison, and still need to be recorded as evidence with a
reason.
Parent: SN-4
Verification: test — checks/fail_fields
Status: implemented

---

TOR-MON-063: After a `fail!`, the test shall continue to execute its
subsequent statements.

Rationale: `fail!` records a failed check like `check!(false)`; stopping
is what `verify!` is for.
Parent: SN-4
Verification: test — checks/fail_continues
Status: implemented

---

## 7. Results file (§10.3.1.d)

TOR-MON-070: Monarch shall write results to the file named by the
`--results` option in JSON Lines format, one record per line.

Rationale: A file separate from stdout cannot be corrupted by output
printed from test bodies. One record per line keeps every completed
record readable if the run is interrupted.
Parent: SN-4
Verification: test — results/jsonl_well_formed
Status: implemented

---

TOR-MON-071: Every record in the results file shall conform to schema
`monarch-result/1` defined in Appendix A.

Rationale: The schema is the interface contract with consumers of the
evidence.
Parent: SN-4
Verification: test — results/schema_conformance
Status: implemented

---

TOR-MON-072: Monarch shall write and flush the record of each test as
soon as that test and every test before it in execution order have
completed.

Rationale: If the run is killed, every completed test's evidence that
precedes the first unfinished test is on disk, and the file is always in
execution order, whatever the number of jobs.
Parent: SN-6
Verification: test — results/flush_before_next, parallel/records_in_execution_order
Status: implemented

---

TOR-MON-073: Bytes written by a test body to stdout or stderr shall not
appear in the results file outside the `stdout` and `stderr` fields of
that test's record.

Rationale: Test output must never be mistaken for, or corrupt, a results
record.
Parent: SN-6
Verification: test — results/test_output_contained
Status: implemented

---

TOR-MON-074: The first record of the results file shall be a header
record containing the schema identifier, the Monarch version, the
version of rustc that compiled the test binary, the target triple, the
host operating system, the run mode, the configuration identifier and
environment when given, the UTC start time, and the number of registered
tests.

Rationale: The header identifies the conditions of the run, which the
Software Verification Results must record.
Parent: SN-7
Verification: test — results/header_fields
Status: implemented

---

TOR-MON-075: Each test record shall contain the test identity, source
file, line, requirement identifiers, test type, test method, coupling
identifiers, test case identifiers, timeout, status, duration, check
entries, captured values, stdout, and stderr.

Rationale: These are the fields SN-1 through SN-4 and SN-10 require to
be part of the evidence.
Parent: SN-4
Verification: test — results/test_record_fields
Status: implemented

---

TOR-MON-076: The last record of a results file from a run that completed
shall be a summary record containing the number of executed tests and
the number of tests with each status.

Rationale: A results file without a summary record is recognisable as
incomplete.
Parent: SN-6
Verification: test — results/summary_last, results/summary_absent_when_killed
Status: implemented

---

TOR-MON-077: The `stdout` and `stderr` fields of a test record shall
each hold the first 65 536 bytes the test wrote to that stream, with a
flag set when the stream exceeded that length.

Rationale: Test output often explains a failure, and the limit bounds
the file size while making truncation visible.
Parent: SN-4
Verification: test — results/output_below_limit, results/output_at_limit, results/output_truncated, results/output_invalid_utf8
Status: implemented

---

TOR-MON-078: Every record in the results file shall validate against the
JSON Schema `schema/monarch-result-1.schema.json`.

Rationale: A machine-readable schema lets a reviewer validate a results
file with any JSON Schema validator, independently of Monarch.
Parent: SN-4
Verification: test — results/json_schema_validation
Status: implemented

---

## 8. Requirements file and coverage listing (§10.3.1.c, §10.3.1.e)

TOR-MON-080: Monarch shall read the file named by the `--requirements`
option as one requirement identifier per line, after removing leading
and trailing whitespace, ignoring lines that are then empty or begin
with `#`.

Rationale: The requirements file is the set of requirements against
which tests are listed.
Parent: SN-5
Verification: test — reqfile/parse_basic, reqfile/comments_and_blanks, reqfile/crlf_line_endings
Status: implemented

---

TOR-MON-081: Monarch shall report a configuration error when the
requirements file cannot be read.

Rationale: A missing file must not silently produce an empty listing.
Parent: SN-9
Verification: test — reqfile/missing, reqfile/unreadable
Status: implemented

---

TOR-MON-082: Monarch shall report a configuration error when the
requirements file contains no identifier.

Rationale: An empty file is almost certainly the wrong file.
Parent: SN-9
Verification: test — reqfile/empty, reqfile/only_comments
Status: implemented

---

TOR-MON-083: Monarch shall report a configuration error when an
identifier appears more than once in the requirements file.

Rationale: Duplicates indicate an error in the requirements export.
Parent: SN-9
Verification: test — reqfile/duplicate
Status: implemented

---

TOR-MON-084: Monarch shall report a configuration error when an
identifier in the requirements file contains a whitespace character or a
comma.

Rationale: Identifiers follow the same rule as in test metadata
(TOR-MON-014).
Parent: SN-9
Verification: test — reqfile/inner_space, reqfile/comma
Status: implemented

---

TOR-MON-085: When a requirements file is given, Monarch shall report a
configuration error when any registered test cites an identifier that is
not in the file.

Rationale: A test that traces to a nonexistent requirement is a trace
error.
Parent: SN-1
Verification: test — reqfile/unknown_identifier_in_test
Status: implemented

---

TOR-MON-086: When a requirements file is given, Monarch shall write to
the results file, before the summary record, one coverage record per
identifier in the file, containing the identifier, the identities of the
executed tests that cite it, and the number of those tests with each
status.

Rationale: This listing is the input to requirements-based test coverage
analysis. An identifier with no tests is listed with an empty test list.
Parent: SN-5
Verification: test — reqfile/coverage_records, reqfile/uncovered_requirement_listed
Status: implemented

---

TOR-MON-087: Monarch shall not use the presence of requirements without
tests to determine its exit status.

Rationale: A requirement may be verified by review or analysis instead
of test. Whether that is acceptable is a decision for the coverage
analysis, not for the tool.
Parent: SN-5
Verification: test — reqfile/uncovered_does_not_fail
Status: implemented

---

## 9. Formal run (§10.3.1.e)

TOR-MON-090: When `--formal` is given, Monarch shall report a
configuration error when `--requirements` is not given.

Rationale: A formal run without a requirements file cannot produce the
coverage listing or detect trace errors.
Parent: SN-7
Verification: test — formal/requires_requirements
Status: implemented

---

TOR-MON-091: When `--formal` is given, Monarch shall report a
configuration error when `--config-id` is not given or its value is
empty or whitespace-only.

Rationale: The Software Verification Results identify the configuration
tested.
Parent: SN-7
Verification: test — formal/requires_config_id, formal/rejects_blank_config_id
Status: implemented

---

TOR-MON-092: When `--formal` is given, Monarch shall report a
configuration error when `--environment` is not given or its value is
empty or whitespace-only.

Rationale: Results are valid only for the environment in which they were
produced.
Parent: SN-7
Verification: test — formal/requires_environment, formal/rejects_blank_environment
Status: implemented

---

TOR-MON-093: When `--formal` is given, Monarch shall report a
configuration error when `--results` is not given.

Rationale: Console output is outside the qualified scope; a formal run
without a results file produces no evidence.
Parent: SN-7
Verification: test — formal/requires_results
Status: implemented

---

TOR-MON-094: When `--formal` is given, Monarch shall report a
configuration error when `--filter`, `--skip`, `--tag`, `--skip-tag`, or
`--ignored` is given.

Rationale: A formal run executes the complete test set; every option
that selects a subset is rejected.
Parent: SN-7
Verification: test — formal/rejects_filter, formal/rejects_other_selection_options
Status: implemented

---

TOR-MON-095: In a formal run, Monarch shall execute every registered
test.

Rationale: Completeness is shown by the header's registered-test count
equalling the summary's executed-test count.
Parent: SN-7
Verification: test — formal/all_tests_executed
Status: implemented

---

TOR-MON-096: When `--formal` is given, Monarch shall report a
configuration error when no source revision is available or the working
tree has uncommitted changes.

Rationale: A formal run produces evidence for a precisely identified
version (§11.14.b); a modified or unidentified tree is not one.
Parent: SN-7
Verification: test — formal/rejects_modified_tree, formal/rejects_no_revision
Status: implemented

---

## 10. Exit status and command line (§10.3.1.g, §10.3.1.h)

TOR-MON-100: Except as TOR-MON-048, TOR-MON-109, and TOR-MON-276
require, Monarch shall exit with status 0 when at least one test
executed and every executed test has status `pass`.

Rationale: Exit status 0 is the signal CI systems treat as success.
Parent: SN-4
Verification: test — exit/all_pass
Status: implemented

---

TOR-MON-101: Except as TOR-MON-048, TOR-MON-109, and TOR-MON-276
require, Monarch shall exit with status 1 when at least one test
executed and at least one executed test has a status other than `pass`.

Rationale: Any non-pass status is a result requiring attention.
Parent: SN-4
Verification: test — exit/one_fail, exit/one_panic, exit/one_timeout, exit/one_crash
Status: implemented

---

TOR-MON-102: Monarch shall exit with status 2 on a configuration error
without executing any test.

Rationale: Distinguishes "the tests failed" from "the tests were not
run".
Parent: SN-9
Verification: test — exit/config_error_runs_nothing, exit/scratch_unavailable
Status: implemented

---

TOR-MON-103: Monarch shall report a configuration error when no test is
selected for execution.

Rationale: A run that executes nothing must not look like a successful
run.
Parent: SN-9
Verification: test — exit/no_tests_registered, exit/filter_matches_nothing
Status: implemented

---

TOR-MON-104: Monarch shall report a configuration error when given an
unrecognised option, an option without its required value, an option
other than `--filter`, `--skip`, `--tag`, and `--skip-tag` more than
once, an empty value for `--filter`, `--skip`, `--tag`, or `--skip-tag`
or an empty plain-argument pattern, a `--default-timeout-ms` value that
is not an integer from 1 to 3 600 000, a `--format` value other than
`terse`, a `--format` without `--list`, a `--color` value other than
`auto`, `always`, and `never`, both `--jobs` and `--test-threads`, or a
`--results` path that cannot be created.

Rationale: A mistyped or repeated option would otherwise be ignored or
resolved silently, and the run would differ from the one intended. An
empty pattern matches every identity, so an unset variable given as
`--filter` would run every test and as `--skip` none. The timeout range
matches TOR-MON-018.
Parent: SN-9
Verification: test — cli/unknown_option, cli/missing_value, cli/duplicate_option, cli/default_timeout_invalid, cli/results_path_unwritable, cli/selection_options_repeatable, libtest/invalid_combinations, cli/results_path_is_directory, cli/empty_selection_value
Status: implemented

---

TOR-MON-105: When one or more `--filter` patterns are given, Monarch
shall execute only the tests whose identity matches at least one of
them, where a pattern containing `*` or `?` matches when it matches the
whole identity with `*` standing for any sequence of characters and `?`
for any one character, and a pattern containing neither matches when the
identity contains it.

Rationale: Selective execution during development. Glob patterns select
precisely; a plain pattern keeps the substring behaviour of earlier
versions.
Parent: SN-12
Verification: test — cli/filter, selection/glob_star, selection/glob_question, selection/substring_without_wildcards, selection/several_filters
Status: implemented

---

TOR-MON-106: When `--list` is given, Monarch shall write the identity of
each registered test to stdout, one per line in execution order, and
execute no test.

Rationale: The test inventory is reviewable without running tests.
Parent: SN-7
Verification: test — cli/list
Status: implemented

---

TOR-MON-107: When `--version` is given, Monarch shall write its name and
version to stdout and execute no test.

Rationale: Identifies the tool version for configuration management.
Parent: SN-7
Verification: test — cli/version
Status: implemented

---

TOR-MON-108: When `--help` is given, Monarch shall write a description
of every option to stdout and execute no test.

Rationale: User information required by DO-330 §10.3.1.g.
Parent: SN-9
Verification: review — cli/help_matches_tor
Status: implemented

---

TOR-MON-109: When writing to the results file, to the JUnit file or to
the evidence manifest fails, Monarch shall execute no further test and
exit with status 3.

The evidence manifest is written once every test has ended
(TOR-MON-308), so when writing it fails no test is left to execute.

Rationale: A run whose results cannot be recorded produces no evidence.
Status 3 distinguishes it from a failed test and from a configuration
error, after which no test has run.
Parent: SN-6
Verification: test — exit/results_write_failure, exit/junit_write_failure, target/evidence_manifest_written_whole, target/evidence_manifest_regular_files_only
Status: implemented

---

## 11. Determinism (§10.3.1.i)

TOR-MON-110: For the same test binary, options, inputs, operator, and
source revision, and tests whose own behaviour is deterministic, Monarch
shall produce results files that are identical except for the UTC start
and finish times, the duration fields, the `file`, `bytes`, and `sha256`
fields of each `coverage_profile`, and the `invocation` identifier that
a run with `--evidence` issues.

A profile's file name carries the identifier of the process that wrote
it, which differs from run to run, and its content may carry the
counters of code outside the test's own behaviour (TOR-MON-294, 295).

Rationale: A reviewer must be able to reproduce a formal run.
Parent: SN-8
Verification: test — determinism/repeat_run_identical, determinism/repeat_run_identical_with_coverage_profiles, determinism/repeat_run_identical_with_collected_profiles, target/evidence_repeat_run_identical
Status: implemented

---

## 12. Test cases, inventory, and trace data (§10.3.1.c, §10.3.1.d, §10.3.1.e)

TOR-MON-120: The `#[monarch_test]` macro shall apply to the `test_cases`
list the checks that TOR-MON-012, TOR-MON-013, and TOR-MON-014 apply to
the `req` list.

Rationale: Test case identifiers are trace data like requirement
identifiers and have the same failure modes: empty, blank, duplicated,
or ambiguous.
Parent: SN-13
Verification: test — compile_fail/test_cases_empty_list, compile_fail/test_cases_blank, compile_fail/test_cases_duplicate, compile_fail/test_cases_contains_space
Status: implemented

---

TOR-MON-121: Monarch shall read the file named by the `--test-cases`
option according to TOR-MON-080 through TOR-MON-084.

Rationale: The test cases file lists every test case of the Software
Verification Cases and Procedures, so the trace can be checked in both
directions.
Parent: SN-13
Verification: test — testcases/file_parsed, testcases/file_errors
Status: implemented

---

TOR-MON-122: When a test cases file is given, Monarch shall report a
configuration error when any registered test cites a test case
identifier that is not in the file.

Rationale: A procedure that traces to a nonexistent test case is a trace
error.
Parent: SN-13
Verification: test — testcases/unknown_identifier_in_test
Status: implemented

---

TOR-MON-123: When a test cases file is given, Monarch shall write to the
results file, before the summary record, one test case record per
identifier in the file, containing the identifier, the identities of the
executed tests that cite it, and the number of those tests with each
status.

Rationale: Lists, for each test case, the procedures that implement it;
a test case with no procedure appears with an empty list.
Parent: SN-13
Verification: test — testcases/records, testcases/case_without_procedure_listed
Status: implemented

---

TOR-MON-124: When `--formal` is given, Monarch shall report a
configuration error when `--test-cases` is not given.

Rationale: A formal run produces the trace between test cases and
procedures, which needs the full list of test cases.
Parent: SN-13
Verification: test — formal/requires_test_cases
Status: implemented

---

TOR-MON-125: When `--formal` is given, Monarch shall report a
configuration error when any registered test cites no test case
identifier.

Rationale: Every procedure in a formal run traces to at least one test
case.
Parent: SN-13
Verification: test — formal/rejects_test_without_test_case
Status: implemented

---

TOR-MON-126: When `--inventory` is given, Monarch shall write to the
named file a header record followed by one registered-test record per
registered test in execution order, and execute no test.

Rationale: Trace data for review before execution, without running the
tests.
Parent: SN-1
Verification: test — inventory/written_without_running
Status: implemented

---

TOR-MON-127: Each registered-test record of an inventory file shall
contain the test identity, source file, line, requirement identifiers,
test type, test method, coupling identifiers, test case identifiers, and
the declared timeout or its absence.

Rationale: These are the declared trace attributes of the procedure.
Parent: SN-1
Verification: test — inventory/record_fields
Status: implemented

---

TOR-MON-128: Monarch shall not use the presence of test cases without
tests to determine its exit status.

Rationale: Whether a test case may lack a procedure is a decision for
the trace review, not for the tool.
Parent: SN-13
Verification: test — testcases/uncovered_does_not_fail
Status: implemented

---

TOR-MON-129: Every record in an inventory file shall validate against
the JSON Schema `schema/monarch-inventory-1.schema.json`.

Rationale: As TOR-MON-078, for the inventory.
Parent: SN-1
Verification: test — inventory/json_schema_validation
Status: implemented

---

## 13. Couplings file and coupling listing (§10.3.1.c, §10.3.1.e)

TOR-MON-130: Monarch shall read the file named by the `--couplings`
option according to TOR-MON-080 through TOR-MON-084.

Rationale: The couplings file lists the data and control couplings
identified by the architecture analysis.
Parent: SN-15
Verification: test — couplings/file_parsed, couplings/file_errors
Status: implemented

---

TOR-MON-131: When a couplings file is given, Monarch shall report a
configuration error when any registered test cites a coupling identifier
that is not in the file.

Rationale: A test that claims to exercise a nonexistent coupling is a
trace error.
Parent: SN-15
Verification: test — couplings/unknown_identifier_in_test
Status: implemented

---

TOR-MON-132: When a couplings file is given, Monarch shall write to the
results file, before the summary record, one coupling record per
identifier in the file, containing the identifier, the identities of the
executed tests that cite it, and the number of those tests with each
status.

Rationale: Input to coupling coverage analysis; a coupling no test
exercises appears with an empty list.
Parent: SN-15
Verification: test — couplings/records, couplings/uncovered_listed
Status: implemented

---

TOR-MON-133: Monarch shall not use the presence of couplings without
tests to determine its exit status.

Rationale: A coupling may be shown exercised by analysis; that decision
belongs to the coverage analysis.
Parent: SN-15
Verification: test — couplings/uncovered_does_not_fail
Status: implemented

---

## 14. Run completeness (§10.3.1.d)

TOR-MON-140: The summary record shall contain the identities of the
registered tests that were not executed, in execution order.

Rationale: Names exactly what a filtered run left out.
Parent: SN-16
Verification: test — completeness/not_executed_listed
Status: implemented

---

TOR-MON-141: The summary record shall contain a completeness flag that
is true if and only if every registered test was executed.

Rationale: A one-field answer to whether the run covered the whole test
set.
Parent: SN-16
Verification: test — completeness/flag_true_when_all_executed, completeness/flag_false_when_filtered
Status: implemented

---

## 15. Discrepancy explanations (§10.3.1.c, §10.3.1.d)

TOR-MON-150: Monarch shall read the file named by the `--dispositions`
option as JSON Lines in which each line is an object with the string
fields `test`, `explanation`, `reviewer`, and `date`, the optional
string field `problem_report`, and no other field.

Rationale: Explanations are written by the reviewer in a separate file
and carried into a rerun's results by the tool, so the results file is
never edited by hand.
Parent: SN-14
Verification: test — dispositions/file_parsed, dispositions/crlf_line_endings
Status: implemented

---

TOR-MON-151: Monarch shall report a configuration error when the
dispositions file cannot be read, when a line is not an object as
defined by TOR-MON-150, when a line gives a field more than once, when a
field value is empty or whitespace-only, or when `date` is not a valid
calendar date written as YYYY-MM-DD.

Rationale: A malformed explanation would otherwise be silently dropped
or recorded incomplete. A field given twice would have one of its values
taken and the other dropped unseen.
Parent: SN-14
Verification: test — dispositions/unreadable, dispositions/malformed_line, dispositions/missing_field, dispositions/unknown_field, dispositions/blank_field, dispositions/invalid_date, dispositions/repeated_key
Status: implemented

---

TOR-MON-152: Monarch shall report a configuration error when the
dispositions file names the same test identity more than once or names
an identity that is not registered.

Rationale: Each explanation belongs to exactly one existing test.
Parent: SN-14
Verification: test — dispositions/duplicate_test, dispositions/unknown_test
Status: implemented

---

TOR-MON-153: When an executed test whose status is not `pass` has a
disposition, its test record shall contain that disposition.

Rationale: The explanation is recorded with the result it explains.
Parent: SN-14
Verification: test — dispositions/attached_to_failure
Status: implemented

---

TOR-MON-154: The summary record shall contain the number of executed
tests whose status is not `pass` and whose test record contains no
disposition.

Rationale: Zero means every discrepancy in this run is explained.
Parent: SN-14
Verification: test — dispositions/unexplained_counted
Status: implemented

---

TOR-MON-155: The summary record shall contain the identities of the
tests named in the dispositions file that passed or were not executed.

Rationale: An explanation for a test that now passes, or did not run, is
stale and needs review.
Parent: SN-14
Verification: test — dispositions/unused_listed
Status: implemented

---

TOR-MON-156: Monarch shall not use dispositions to determine its exit
status.

Rationale: An explained failure is still a failure.
Parent: SN-14
Verification: test — dispositions/do_not_change_exit_status
Status: implemented

---

## 16. Run identification (§10.3.1.c, §10.3.1.d)

TOR-MON-160: Without `--target-runner`, the header record shall contain
the path of the running test executable and the SHA-256 digest of its
contents.

Rationale: The digest identifies the exact Executable Object Code
tested, independently of the configuration identifier the user supplies.
Parent: SN-17
Verification: test — identification/executable_digest
Status: implemented

---

TOR-MON-161: The header record shall contain one input entry, with role,
path, size in bytes, and SHA-256 digest, for each requirements, test
cases, couplings, and dispositions file given and for each file listed
in the artifacts manifest.

Each of these files is read once: the identifiers or dispositions that
govern the run are parsed from the same bytes the digest is computed
from.

Rationale: Binds the results to the exact trace data, configuration
files, and test data files used.
Parent: SN-17
Verification: test — identification/input_digests, identification/inputs_read_once
Status: implemented

---

TOR-MON-162: When `--artifacts` is given, Monarch shall read the named
manifest as one file path per line, after removing leading and trailing
whitespace, ignoring lines that are then empty or begin with `#`, and
resolving relative paths against the manifest's directory.

Rationale: The manifest names the files the tests depend on, such as
configuration files, test data files, and board description files, which
Monarch cannot discover by itself.
Parent: SN-17
Verification: test — identification/manifest_parsed
Status: implemented

---

TOR-MON-163: Monarch shall report a configuration error when the
artifacts manifest cannot be read, lists no path, lists the same
resolved path more than once, or lists a path whose file cannot be read.

Rationale: An input that cannot be identified must not be silently left
out of the record.
Parent: SN-17
Verification: test — identification/manifest_errors, identification/manifest_unreadable_file
Status: implemented

---

TOR-MON-164: The header record shall contain the operator and the source
of that value: the `--operator` value when given, otherwise the
`GITHUB_ACTOR` environment variable when it is set and not empty,
otherwise the operating system user name. A `--operator` value without
text other than whitespace is a configuration error.

Rationale: Records who ran the tests. An explicit value takes
precedence; on GitHub Actions the account that started the run is
recorded. A blank name records no one, and is usually an unset variable.
Parent: SN-17
Verification: test — identification/operator_from_option, identification/operator_from_github, identification/operator_from_os, identification/operator_blank
Status: implemented

---

TOR-MON-165: The header record shall contain the source revision of the
current directory's Git working tree, as the commit identifier and
whether the tree has uncommitted changes, or a statement that no
revision is available.

Rationale: Identifies the version of the source the tests were built
from (§11.14.b); a tree with uncommitted changes is not a precisely
identified version.
Parent: SN-17
Verification: test — identification/revision_clean, identification/revision_modified, identification/revision_unavailable
Status: implemented

---

TOR-MON-166: When the environment variable `GITHUB_ACTIONS` has the
value `true`, the header record shall contain the values of
`GITHUB_REPOSITORY`, `GITHUB_WORKFLOW`, `GITHUB_RUN_ID`,
`GITHUB_RUN_ATTEMPT`, `GITHUB_REF`, `GITHUB_SHA`, and `GITHUB_ACTOR`.

Rationale: Links a results file produced in CI to the CI run that
produced it.
Parent: SN-17
Verification: test — identification/github_context, identification/no_github_context
Status: implemented

---

TOR-MON-167: The summary record shall contain a verdict that is `pass`
if and only if at least one test executed and every executed test has
status `pass`, and `fail` otherwise.

Rationale: DO-178C §11.14.a asks for the final pass/fail result in the
results, not only in the exit status.
Parent: SN-4
Verification: test — identification/verdict_pass, identification/verdict_fail
Status: implemented

---

TOR-MON-168: The summary record shall contain the UTC time at which the
run finished, in the format of the header's start time.

Rationale: Together with the start time, bounds when the evidence was
produced.
Parent: SN-17
Verification: test — identification/finish_time
Status: implemented

---

## 17. JUnit XML view (§10.3.1.d)

TOR-MON-170: When `--junit` is given, Monarch shall write, after the
results file's summary record, a JUnit XML file to the named path
containing one `testsuite` element with one `testcase` element per
registered test in execution order.

Rationale: CI systems display JUnit XML. The results file remains the
Software Verification Results; the JUnit file is a view derived from the
same run.
Parent: SN-18
Verification: test — junit/written_after_run
Status: implemented

---

TOR-MON-171: The JUnit file shall be well-formed XML 1.0 encoded in
UTF-8, with every character not permitted in XML 1.0 replaced by U+FFFD.

Rationale: Test output may contain control characters, which would
otherwise make the file unreadable.
Parent: SN-18
Verification: test — junit/well_formed_with_hostile_output, junit/attribute_escaping, junit/carriage_return_in_attribute
Status: implemented

---

TOR-MON-172: The `testsuite` element shall contain the counts of tests,
failures, errors, and skipped tests, the total time in seconds, and
properties holding the header record's identification fields and, when a
results file is written, the SHA-256 digest of the bytes Monarch wrote
to that results file.

Rationale: The digest proves which results file the JUnit view was
derived from. It is taken of the bytes as they are written, not by
reading the path back, which could name a file replaced since or block
on a FIFO.
Parent: SN-18
Verification: test — junit/suite_fields, junit/github_properties, junit/config_and_environment_properties, junit/results_digest_of_the_bytes_written
Status: implemented

---

TOR-MON-173: Each `testcase` element of an executed test shall contain
the test identity as `name`, the identity without its last
`::`-separated segment as `classname`, the source `file` and `line`, the
duration in seconds as `time`, and properties for each requirement, test
case, and coupling identifier, the test type, the test method, the
timeout, the Monarch status, and the disposition when present.

Rationale: Carries the trace data and outcome of the test into CI.
Parent: SN-18
Verification: test — junit/testcase_fields
Status: implemented

---

TOR-MON-174: A `testcase` element shall contain a `failure` element
listing the status message, when the record has one, and every failed
check with its location, expression, and recorded values when the status
is `fail`, an `error` element with the status as `type` and the status
message as `message` when the status is `panic`, `timeout`, or `crash`,
and neither when the status is `pass`.

Rationale: Maps Monarch's five statuses onto the JUnit distinction
between failures and errors without losing the status. An `expect_crash`
test can fail with no failed check, because it delivered a complete
result or its stderr lacked the text; its status message is then the
only reason given.
Parent: SN-18
Verification: test — junit/status_mapping, junit/near_failure_values, junit/failure_carries_the_status_message
Status: implemented

---

TOR-MON-175: A `testcase` element of a registered test that was not
executed shall contain a `skipped` element and properties for each
requirement, test case, and coupling identifier, the test type, and the
test method.

Rationale: Makes an incomplete run visible in CI, together with what the
untested procedures trace to.
Parent: SN-18
Verification: test — junit/not_executed_skipped
Status: implemented

---

TOR-MON-176: A `testcase` element of an executed test shall contain the
test's captured stdout in `system-out` and stderr in `system-err`, each
followed by a truncation notice when the stream was truncated.

Rationale: Output often explains a failure.
Parent: SN-18
Verification: test — junit/output_streams
Status: implemented

---

TOR-MON-177: Monarch shall report a configuration error when the
`--junit` path cannot be created.

Rationale: As TOR-MON-104 for the results file: a run whose JUnit file
cannot be written is detected before any test executes.
Parent: SN-9
Verification: test — junit/path_unwritable
Status: implemented

---

TOR-MON-178: When a test cases file is given, the `testsuite` properties
shall contain, for each identifier in the file, the identifier, the
identity of each executed test that cites it, and the number of those
tests with each status.

Rationale: Carries the trace from test cases to procedures and their
results (§6.5.b, §11.21.e) into the CI view; a test case with no
procedure appears with no tests.
Parent: SN-13
Verification: test — junit/test_case_listing
Status: implemented

---

## 18. Fixtures (§10.3.1.e)

TOR-MON-180: The `#[monarch_test]` macro shall emit a compile-time error
when `fixture` is given and its value is not a type path, or the
annotated function's first parameter is not declared with the type
`&mut` followed by that path.

Rationale: The fixture is passed to the test as its first parameter; any
other arrangement has no defined meaning.
Parent: SN-19
Verification: test — compile_fail/fixture_not_a_path, compile_fail/fixture_without_parameter, compile_fail/fixture_parameter_type_mismatch
Status: implemented

---

TOR-MON-181: For a test whose function declares a fixture, Monarch shall
construct the fixture by calling `Fixture::set_up` before the test body
executes.

Rationale: Every test starts from the state its fixture defines.
Parent: SN-19
Verification: test — fixtures/set_up_before_body
Status: implemented

---

TOR-MON-182: For a test whose function declares a fixture, Monarch shall
call `Fixture::tear_down` on that fixture after the test body returns
and, for a test executed on the host, also after a failed `verify!` and
after a panic in the test body.

Rationale: Tear-down releases what set-up acquired regardless of how the
test ended, so long as the test's process is still running.
Parent: SN-19
Verification: test — fixtures/tear_down_after_pass, fixtures/tear_down_after_verify_failure, fixtures/tear_down_after_panic, fixtures/default_tear_down, target/output_capture
Status: implemented

---

TOR-MON-183: Each test registered for a case, a leaf section, or a plain
function that declares a fixture shall construct its own fixture.

Rationale: No state passes between tests through a fixture.
Parent: SN-19
Verification: test — fixtures/fresh_per_case, fixtures/fresh_per_section
Status: implemented

---

TOR-MON-184: A check executed during `Fixture::set_up` or
`Fixture::tear_down` shall be recorded in the test's result record as if
it were executed in the test body.

Rationale: Set-up and tear-down checks are evidence of the test's
preconditions and postconditions.
Parent: SN-19
Verification: test — fixtures/checks_in_set_up_and_tear_down
Status: implemented

---

## 19. Parallel execution (§10.3.1.e)

TOR-MON-190: When `--jobs` is given with the value N, Monarch shall have
at most N tests executing at any time.

Rationale: N bounds the load the run places on the machine.
Parent: SN-20
Verification: test — parallel/at_most_n_at_once
Status: implemented

---

TOR-MON-191: While fewer than the permitted number of tests are
executing and a selected test has not started, Monarch shall start the
next such test in execution order.

Rationale: No slot stays idle while work remains, so N jobs shorten the
run.
Parent: SN-20
Verification: test — parallel/slots_kept_busy
Status: implemented

---

TOR-MON-192: When `--jobs` is not given, Monarch shall execute one test
at a time.

Rationale: Sequential execution stays the default; parallelism is an
explicit choice.
Parent: SN-20
Verification: test — parallel/default_one_at_a_time
Status: implemented

---

TOR-MON-193: Monarch shall report a configuration error when the
`--jobs` value is not an integer from 1 to 1024.

Rationale: As TOR-MON-104 for other values.
Parent: SN-9
Verification: test — parallel/jobs_invalid
Status: implemented

---

TOR-MON-194: For the same inputs, Monarch shall produce results files
that are identical, except for the fields TOR-MON-110 excludes, whatever
the `--jobs` value.

Rationale: Parallelism must not change the evidence.
Parent: SN-8
Verification: test — parallel/results_independent_of_jobs, parallel/crashes_under_parallelism
Status: implemented

---

## 20. Test selection (§10.3.1.h)

TOR-MON-200: When one or more `--skip` patterns are given, Monarch shall
not execute any test whose identity matches one of them, with matching
as TOR-MON-105 defines.

Rationale: Excludes tests without listing every other one.
Parent: SN-21
Verification: test — selection/skip
Status: implemented

---

TOR-MON-201: The `#[monarch_test]` macro shall apply to the `tags` list
the checks that TOR-MON-012, TOR-MON-013, and TOR-MON-014 apply to the
`req` list.

Rationale: Tags are matched exactly; an empty, blank, duplicated, or
ambiguous tag is an authoring error.
Parent: SN-21
Verification: test — compile_fail/tags_empty_list, compile_fail/tags_blank, compile_fail/tags_duplicate, compile_fail/tags_contains_space
Status: implemented

---

TOR-MON-202: When one or more `--tag` values are given, Monarch shall
execute only the tests that carry at least one of those tags.

Rationale: Selects a category of tests, such as hardware-free or
short-running ones.
Parent: SN-21
Verification: test — selection/tag
Status: implemented

---

TOR-MON-203: When one or more `--skip-tag` values are given, Monarch
shall not execute any test that carries one of those tags.

Rationale: Excludes a category of tests.
Parent: SN-21
Verification: test — selection/skip_tag
Status: implemented

---

TOR-MON-204: Monarch shall select a test for execution if and only if it
satisfies every selection option given under TOR-MON-105, TOR-MON-200,
TOR-MON-202, and TOR-MON-203.

Rationale: Defines how the options combine: inclusions narrow the set
and exclusions always win.
Parent: SN-21
Verification: test — selection/combined
Status: implemented

---

TOR-MON-205: The test record, the inventory record, and the JUnit
`testcase` element of each test shall contain the test's tags.

Rationale: Records why a test was or was not selected.
Parent: SN-21
Verification: test — selection/tags_recorded
Status: implemented

---

TOR-MON-206: Every test generated from a case or a leaf section shall
carry the tags of its function.

Rationale: Generated tests are selected with their function; per-case
tags are not provided.
Parent: SN-21
Verification: test — selection/tags_inherited
Status: implemented

---

## 21. Floating-point checks (§10.3.1.e)

TOR-MON-210: `assert_rel!(a, b, tolerance)` shall record the check as
passed if and only if none of a, b, and tolerance is NaN, tolerance is
not negative, and either a equals b or the relative difference, the
absolute value of a − b divided by the larger of the absolute values of
a and b, is less than or equal to tolerance.

The relative difference is computed without overflow, so finite values
as large as `f64::MAX` give their true relative difference. Equal
infinities are equal; an infinite operand with any other value fails.

Rationale: A relative tolerance scales with the value, so one tolerance
serves values of every magnitude. Equal values pass, including equal
infinities, for which the difference is undefined.
Parent: SN-22
Verification: test — checks/rel_inside, checks/rel_outside, checks/rel_equal_values, checks/rel_nan, checks/rel_negative_tolerance, checks/rel_extreme_values
Status: implemented

---

TOR-MON-211: Each execution of `assert_rel!` shall add a check entry of
kind `rel` containing the source file, line number, expression text, the
`Debug` representation of a, b, tolerance, and of the absolute
difference, and whether the check passed.

Rationale: As TOR-MON-057 for absolute tolerances.
Parent: SN-22
Verification: test — checks/rel_fields
Status: implemented

---

TOR-MON-212: `assert_ulps!(a, b, max_ulps)` shall record the check as
passed if and only if a and b are of the same type `f32` or `f64`,
neither is NaN, and the number of representable values of that type
between a and b, counting positive and negative zero as one value, is
less than or equal to max_ulps.

Rationale: Distance in units of least precision measures the error of a
floating-point computation independently of the values' magnitude.
Parent: SN-22
Verification: test — checks/ulps_adjacent, checks/ulps_signed_zero, checks/ulps_outside, checks/ulps_nan, checks/ulps_f32, checks/ulps_to_infinity, checks/ulps_negative_f32
Status: implemented

---

TOR-MON-213: Each execution of `assert_ulps!` shall add a check entry of
kind `ulps` containing the source file, line number, expression text,
the `Debug` representation of a, b, and max_ulps, the distance in units
of least precision or `undefined` when either value is NaN, and whether
the check passed.

Rationale: Records the margin by which the check passed or failed.
Parent: SN-22
Verification: test — checks/ulps_fields
Status: implemented

---

## 22. Tests that expect to end abnormally (§10.3.1.e)

TOR-MON-220: The `#[monarch_test]` macro shall emit a compile-time error
when `expect_crash` is not a boolean literal, when `expect_stderr` is
not a string literal containing a character other than whitespace, or
when `expect_stderr` is given without `expect_crash = true`.

Rationale: The expected stderr text only has a meaning for a test that
is expected to end abnormally.
Parent: SN-23
Verification: test — compile_fail/expect_crash_not_bool, compile_fail/expect_stderr_without_crash, compile_fail/expect_stderr_blank
Status: implemented

---

TOR-MON-221: Monarch shall assign each executed test that declares
`expect_crash = true` exactly one status according to Table 22-1,
applying the first row whose condition holds.

Table 22-1 — Status of a test that expects to end abnormally

| Order | Status | Condition |
|---|---|---|
| 1 | `timeout` | The test did not complete within its timeout. |
| 2 | `fail` | The test delivered a complete result: its body returned, failed a `verify!`, or panicked. |
| 3 | `fail` | `expect_stderr` is given and the captured stderr does not contain it. |
| 4 | `pass` | All other cases: the test ended by abort, by signal, or without delivering a complete result. |

A test whose process ends by exiting with status 125 without
delivering a complete result is given no status: TOR-MON-048 applies.

Rationale: An expected abnormal end is the passing outcome, so a test
whose body returns or merely panics has not shown the required
behaviour. The stderr text distinguishes the expected fault from an
unrelated crash.
Parent: SN-23
Verification: test — death/timeout_is_timeout, death/normal_completion_fails, death/panic_fails, death/stderr_mismatch_fails, death/abort_passes, death/signal_passes, death/exit_without_result_passes, death/stderr_match_passes, exit/exit_125_is_an_environment_failure
Status: implemented

---

TOR-MON-222: The test record, the inventory record, and the JUnit
`testcase` element of each test shall contain whether the test declares
`expect_crash = true` and, when given, its `expect_stderr` text.

Rationale: A reviewer must see that a passing status means the expected
abnormal end, not normal completion.
Parent: SN-23
Verification: test — death/recorded_fields
Status: implemented

---

## 23. Matchers and type-parameterised tests (§10.3.1.e)

TOR-MON-230: `check_contains!(collection, item)` shall record the check
as passed if and only if iterating a reference to the collection through
its `IntoIterator` implementation, or when there is none, a reference to
the value the collection dereferences to (such as the slice of `&[T]`),
yields an element equal to item, with a check entry whose comparison has
the operator `contains` and the `Debug` representations of the
collection and the item.

No method of the collection's own is called, whatever its name, so a
method that yields other elements than its `IntoIterator` implementation
cannot decide the check.

Rationale: A membership check that shows the collection's contents when
it fails.
Parent: SN-24
Verification: test — checks/contains_found, checks/contains_missing, checks/contains_borrowed_collection, checks/contains_uses_into_iterator
Status: implemented

---

TOR-MON-231: `check_str_contains!(text, part)` shall record the check as
passed if and only if the string text contains the string part, with a
check entry whose comparison has the operator `str_contains` and the
`Debug` representations of text and part.

Rationale: Substring checks on messages and output.
Parent: SN-24
Verification: test — checks/str_contains_found, checks/str_contains_missing
Status: implemented

---

TOR-MON-232: `check_matches!(value, pattern)` shall record the check as
passed if and only if value matches the Rust pattern, including an `if`
guard when given, as in `match value` without moving value, with a check
entry whose comparison has the operator `matches`, the `Debug`
representation of value, and the pattern as written.

Bindings in the pattern have the types they have in `match value`, so a
guard compares them directly (`Some(n) if n > 2`). A binding that would
move a value out of value is written with `ref`. The pattern as written
is the source text, comments and spacing included, after the comma that
ends value: value may itself contain commas, for example between generic
arguments or in literals.

Rationale: Checks the shape of an enum or structure without spelling out
every field.
Parent: SN-24
Verification: test — checks/matches_yes, checks/matches_no, checks/matches_guard, checks/matches_pattern_text_with_commas, checks/matches_pattern_after_generic_arguments, checks/matches_pattern_text_after_literals, checks/matches_pattern_text_keeps_comments
Status: implemented

---

TOR-MON-233: When a function annotated with `#[monarch_test]` carries
`#[types(T1, ..., Tn)]`, Monarch shall register one test per listed
type, each calling the function with that type as its type argument.

Rationale: One generic test body verifies several numeric or element
types.
Parent: SN-24
Verification: test — types/one_test_per_type
Status: implemented

---

TOR-MON-234: The identity of a test generated from `#[types]` shall be
the identity of the annotated function followed by `::` and the type as
written with whitespace removed.

Rationale: The type names the generated test, as a case name does for
`#[cases]`.
Parent: SN-24
Verification: test — types/identity
Status: implemented

---

TOR-MON-235: The `#[monarch_test]` macro shall emit a compile-time error
when `#[types]` lists no type, lists the same type twice, or lists a
type whose text contains `::`, when the function carrying it has generic
parameters other than exactly one type parameter, carries more than one
`#[types]`, carries `#[cases]`, or contains `section!`.

Rationale: Each rule keeps generated identities unique and unambiguous,
and keeps one expansion per function.
Parent: SN-9
Verification: test — compile_fail/types_empty, compile_fail/types_duplicate, compile_fail/types_path, compile_fail/types_not_generic, compile_fail/types_two_parameters, compile_fail/types_with_cases, compile_fail/types_with_sections, compile_fail/types_twice
Status: implemented

---

## 24. Compatibility with Rust test tooling (§10.3.1.h)

TOR-MON-240: Monarch shall treat each command-line argument that does
not begin with `-` as a `--filter` pattern.

Rationale: `cargo test -- NAME` passes the name as a plain argument.
Parent: SN-25
Verification: test — libtest/positional_filter
Status: implemented

---

TOR-MON-241: When `--exact` is given, a `--filter` pattern shall match
only an identity equal to it.

Rationale: Tools run one test at a time by its exact name.
Parent: SN-25
Verification: test — libtest/exact
Status: implemented

---

TOR-MON-242: When `--list` and `--format terse` are given, Monarch shall
write to stdout one line per registered test, in execution order,
consisting of the identity followed by `: test`, and execute no test.

Rationale: The test listing format that cargo-nextest reads.
Parent: SN-25
Verification: test — libtest/list_terse
Status: implemented

---

TOR-MON-243: When `--list` and `--ignored` are given, Monarch shall
write nothing to stdout and execute no test.

Rationale: Monarch has no ignored tests; cargo-nextest asks for them
with this listing.
Parent: SN-25
Verification: test — libtest/list_ignored
Status: implemented

---

TOR-MON-244: Monarch shall treat `--test-threads N` as `--jobs N`.

Rationale: The parallelism option of `cargo test`.
Parent: SN-25
Verification: test — libtest/test_threads
Status: implemented

---

TOR-MON-245: Monarch shall accept `--nocapture`, `--show-output`,
`--quiet`, `-q`, `--include-ignored`, and `--color` with a value of
`auto`, `always`, or `never`, with no effect on which tests execute or
on the results.

Rationale: Tools pass these to every test binary; Monarch always
captures output per test and has no ignored tests.
Parent: SN-25
Verification: test — libtest/accepted_without_effect
Status: implemented

---

TOR-MON-246: A test binary built with Monarch shall be listed and
executed by cargo-nextest with each test's outcome reported as Monarch's
status determines.

Rationale: End-to-end confirmation of TOR-MON-240 to 245 with the tool
itself.
Parent: SN-25
Verification: test — libtest/nextest_end_to_end
Status: implemented

---

TOR-MON-247: When `--ignored` is given without `--list`, `--inventory`,
or `--formal`, Monarch shall execute no test, write no results file, and
exit with status 0.

Rationale: In the Rust test protocol `--ignored` runs only ignored
tests. Monarch has none, so running the ordinary tests would answer a
different request; exiting 0 matches `cargo test -- --ignored` with no
ignored tests.
Parent: SN-25
Verification: test — libtest/ignored_runs_nothing
Status: implemented

---

## 25. Malformed input (§10.3.1.f)

TOR-MON-250: The `#[cases]` and `#[types]` attribute macros shall emit a
compile-time error when expanded on their own, that is, when not placed
below `#[monarch_test]` on the same function.

Rationale: On their own they have no meaning; silently ignoring them
would drop the intended tests.
Parent: SN-26
Verification: test — compile_fail/cases_above_monarch_test, compile_fail/types_above_monarch_test, compile_fail/cases_without_monarch_test
Status: implemented

---

TOR-MON-251: The `section!` macro shall emit a compile-time error when
expanded outside a function annotated with `#[monarch_test]`.

Rationale: A section outside a test would never run.
Parent: SN-26
Verification: test — compile_fail/section_outside_test
Status: implemented

---

TOR-MON-252: The `#[cases]`, `#[types]`, and `section!` macros shall
emit a compile-time error stating the expected form when their arguments
do not have that form.

Rationale: Points the author at the syntax rather than at an unrelated
compiler error.
Parent: SN-26
Verification: test — compile_fail/cases_malformed, compile_fail/types_malformed, compile_fail/section_malformed
Status: implemented

---

TOR-MON-253: The `#[monarch_test]` macro shall emit a compile-time error
when a `req`, `coupling`, `test_cases`, or `tags` value is not a list of
string literals.

Rationale: Covers the form of these values; TOR-MON-012, 017, 120, and
201 cover their content.
Parent: SN-26
Verification: test — compile_fail/req_not_a_list, compile_fail/req_element_not_string, compile_fail/tags_not_a_list, compile_fail/coupling_not_a_list
Status: implemented

---

TOR-MON-254: The check macros shall emit a compile-time error when
`assert_near!`, `assert_rel!`, or `assert_ulps!` is not given three
arguments, when `check_contains!` or `check_str_contains!` is not given
two, when `check_matches!` is given no pattern, and when `fail!` is
given no message.

Rationale: A check with missing or extra arguments has no defined
meaning.
Parent: SN-26
Verification: test — compile_fail/near_wrong_arity, compile_fail/rel_wrong_arity, compile_fail/ulps_wrong_arity, compile_fail/contains_wrong_arity, compile_fail/str_contains_wrong_arity, compile_fail/matches_no_pattern, compile_fail/fail_no_message
Status: implemented

---

TOR-MON-255: Monarch shall report a configuration error when a
command-line argument is not valid UTF-8.

Rationale: Options and patterns are text; an argument that is not text
cannot be interpreted.
Parent: SN-26
Verification: test — cli/non_utf8_argument
Status: implemented

---

TOR-MON-256: When the file named by `--inventory` cannot be created or
written, Monarch shall exit with status 2 and execute no test.

Rationale: As TOR-MON-104 for the results file.
Parent: SN-26
Verification: test — inventory/path_unwritable
Status: implemented

---

TOR-MON-257: Monarch shall ignore a UTF-8 byte order mark at the start
of a requirements, test cases, couplings, dispositions, or artifacts
manifest file.

Rationale: Files exported from spreadsheets and some editors begin with
a byte order mark, which would otherwise become part of the first
identifier, path, or JSON line.
Parent: SN-26
Verification: test — robustness/bom_requirements, robustness/bom_dispositions, robustness/bom_manifest
Status: implemented

---

TOR-MON-258: Monarch shall report a configuration error when `--results`
and `--junit` name the same file.

Two paths name the same file through any symbolic or hard link. The
outputs are compared before any of them is opened, a symbolic link by
the file it would create even when that file does not exist yet, so a
run refused for this creates nothing. Monarch follows a chain of links
one link at a time, at most 40 links as a Linux kernel does, both to
compare the outputs and to create them; through a longer chain no
output is created, and the run is refused when the output is opened
(TOR-MON-104). Names that one file system takes
as one file but that are spelled differently, such as names that
differ only in case where case is ignored, are found only once the
outputs are open: the run is refused then, and what it created is
removed.

Rationale: One file would overwrite the other, destroying the results.
Parent: SN-26
Verification: test — cli/same_output_path, cli/same_output_path_link_steps, target/evidence_manifest_collisions
Status: implemented

---

TOR-MON-259: Monarch shall report a configuration error when
`--results`, `--junit`, or `--inventory` names, through any path
including a symbolic or hard link, the test executable, the target
image, or a file given to `--requirements`, `--test-cases`,
`--couplings`, `--dispositions`, `--trace-versions`, or `--artifacts` or
listed in the artifacts manifest, or when such an output is given and
the artifacts manifest cannot be read or decoded.

Each output path is checked before it is opened, and each file opened is
checked before it is emptied: against the other outputs, and against the
identity each input had when Monarch read it, so a path that names
another file by the time it is opened is still rejected. For
`--inventory`, the artifacts manifest is read once, and it and the
target image keep the identity they had when read and staged; the other
inputs, which an inventory does not read, are identified when it is
written, without opening them; one that does not exist is not protected,
and a failure to identify any other is an error. On Unix, files are
identified by device and inode, and an output whose identity cannot be
read is rejected. On other platforms files have no such identity and
only the check by path applies.

Rationale: Opening an output empties it. An output that is also an input
would destroy the identified file and make its recorded digest refer to
bytes that no longer exist.
Parent: SN-26
Verification: test — cli/output_aliases_an_input, target/output_is_the_image, target/inventory_protects_the_image_as_staged, cli/inventory_identifies_inputs_without_reading_them_again, trace_versions/output_names_the_file, trace_versions/read_only_by_a_run_that_prepares_a_header
Status: implemented

---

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

TOR-MON-260: The `monarch-test` crate, built with its `target` feature
and without its default features, shall compile for a target that has
neither the Rust standard library nor a memory allocator.

Rationale: Bare-metal and partitioned targets often have neither.
Parent: SN-27
Verification: test — target/image_builds_without_std
Status: implemented

---

TOR-MON-261: When the target agent starts, it shall write a ready line
stating the protocol `monarch-target/1`, the Monarch version, the target
triple, the version of rustc that compiled the image, and the length of
the longest command it accepts, and then read one command line.

Rationale: The host learns what it is talking to before it sends
anything.
Parent: SN-27
Verification: test — target/ready_line
Status: implemented

---

TOR-MON-262: On the command `list`, the target agent shall write one
line for each registered test, in identity order, giving the test's
identity and the data listed in TOR-MON-127, TOR-MON-205, and
TOR-MON-222, followed by an end line.

Rationale: The registry is in the target image, so the host learns the
tests from the target.
Parent: SN-27
Verification: test — target/list_inventory
Status: implemented

---

TOR-MON-263: On the command `run` followed by a test identity, the
target agent shall execute the registered test with that identity and
write a start line, one line for each check and capture in the order
recorded, and an end line stating whether the test returned or a
`verify!` failed.

Rationale: Streaming each entry as it is made keeps every entry made
before a crash or hang.
Parent: SN-27
Verification: test — target/run_records_checks, target/verify_stops_test
Status: implemented

---

TOR-MON-264: When a test panics, the target agent shall write a panic
line stating the panic message and location.

Rationale: There is no unwinding on the target, so the panic ends the
test and is reported from the panic handler.
Parent: SN-27
Verification: test — target/panic_status, target/panic_in_the_channel
Status: implemented

---

TOR-MON-265: The target agent shall provide a function that writes a
crash line stating a reason given by the caller, for a board support
package's exception handler to call.

Rationale: Only the board support package owns the exception vectors.
Parent: SN-27
Verification: test — target/crash_line
Status: implemented

---

TOR-MON-266: Monarch shall emit a compile-time error when
`assert_panics!` is used in a test compiled with the `target` feature.

Rationale: The check needs unwinding, which the target does not have.
Parent: SN-27
Verification: test — target/assert_panics_rejected
Status: implemented

---

TOR-MON-267: The target agent shall write strings in its lines as JSON
strings, so that quotes, backslashes, control characters, and non-ASCII
characters in expressions, operands, and messages arrive unchanged.

Rationale: Operand values and messages are arbitrary text.
Parent: SN-27
Verification: test — target/hostile_text
Status: implemented

---

TOR-MON-268: The target agent shall begin each line it writes with the
record separator U+001E and `@monarch `, end it with a line feed, and
end a line that a panic or crash interrupts with the cancel character
U+0018 and a line feed instead.

Rationale: The separator keeps a protocol line distinct from output of
the code under test that does not end in a line feed. The cancel
character lets the host discard a record left incomplete when formatting
a value of the code under test panics, and still receive the panic line.
Parent: SN-27
Verification: test — target/panic_while_writing_a_line, target/output_capture
Status: implemented

---

TOR-MON-269: Monarch shall report a configuration error when the command
that runs a selected test is longer, in bytes, than the longest command
the target's ready line states: `run` and the test's identity, or, with
`--evidence`, `run-at`, the test's own ordinal and its identity.

Rationale: The agent has no allocator and reads a command into a fixed
buffer. Checking the length before any test runs turns a test the target
cannot be asked to run into a configuration error instead of a failed
test environment.
Parent: SN-27
Verification: test — target/ready_line, target/command_longer_than_target_accepts, target/evidence_command_length
Status: implemented

---

TOR-MON-270: When `--target-runner` is given, Monarch shall split the
runner command into a program and its arguments at each space,
discarding empty words, and then replace each `{image}` in each word
with the path of the copy of the image that TOR-MON-283 requires,
without a shell.

Rationale: Splitting before replacing keeps an image path that contains
spaces in one argument. Without a shell, no character in the command or
the path is interpreted.
Parent: SN-27
Verification: test — target/runner_command
Status: implemented

---

TOR-MON-271: Monarch shall report a configuration error when
`--target-runner` is given without `--target-image`, when
`--target-image` is given without `--target-runner`, or when the runner
command does not contain `{image}`.

Rationale: `{image}` ensures that the image Monarch identifies is the
image that runs.
Parent: SN-26
Verification: test — target/runner_options_checked
Status: implemented

---

TOR-MON-272: When `--target-runner` is given, Monarch shall obtain the
registered tests by starting the runner command once and sending `list`.

Rationale: The host executable's own registry is not the one under test.
Parent: SN-27
Verification: test — target/list_from_target
Status: implemented

---

TOR-MON-273: When a start of the runner command that lists the tests
fails in a way Table 26-1 lists, Monarch shall report a configuration
error.

Table 26-1 — Failures of a start of the runner

| Failure | While listing | While starting a test |
|---|---|---|
| The runner process cannot be started | exit 2 (TOR-MON-273) | exit 4 (TOR-MON-048 for the host, TOR-MON-276) |
| No ready line within the boot timeout, measured from starting the runner process | exit 2 | exit 4 |
| A ready line that TOR-MON-275 rejects | exit 2 | exit 4 |
| A ready line that differs from the one received while listing | — | exit 4 |
| A protocol line other than the ready line first, or a protocol line that cannot be interpreted | exit 2 | exit 4 |
| The command cannot be sent, or is not accepted by the boot timeout | exit 2 | exit 4 |
| The runner ends before the list is complete or before the start line | exit 2 | exit 4 |
| No `listed` line, or no `start` line, within the boot timeout, measured from sending the command | exit 2 | exit 4 |
| An `error` line, or any other line, in place of a `test`, `listed`, or `start` line | exit 2 | exit 4 |
| A `listed` line whose count differs from the `test` lines received | exit 2 | — |
| A `test` line that breaks a rule `#[monarch_test]` enforces on the test's metadata: an identity blank, with a control character, or listed twice; no requirement; a requirement, test case, or tag identifier empty, with whitespace, a comma, or a control character, or given twice; a blank coupling identifier; a blank `expect_stderr`, or one without `expect_crash`; a `timeout_ms` outside 1 to 3600000 | exit 2 | — |

Rationale: Without a list there is nothing to run, and no test has
executed. The table gives each failure the same classification in both
phases, so the exit status depends only on whether a test may already
have executed. The target's registry is compiled by the same macro as
the host's, so a `test` line that breaks its rules did not come from it,
and its record would not be a valid results record.
Parent: SN-27
Verification: test — target/list_boot_failure, target/version_mismatch, target/listed_metadata_invalid
Status: implemented

---

TOR-MON-274: When `--target-runner` is given, Monarch shall execute each
selected test by starting the runner command once for that test and
sending `run` with the test's identity, or, with `--evidence`, `run-at`
with the test's ordinal and identity (TOR-MON-306).

Rationale: One start per test isolates tests from each other on the
target, as a process does on the host.
Parent: SN-27
Verification: test — target/one_start_per_test, target/evidence_commands
Status: implemented

---

TOR-MON-275: Monarch shall reject a ready line whose protocol or Monarch
version differs from its own, or whose target triple or compiler version
is blank.

Rationale: A host and agent of different versions do not share the
protocol. The triple and compiler version identify what was tested in
the results header.
Parent: SN-27
Verification: test — target/version_mismatch
Status: implemented

---

TOR-MON-276: When a start of the runner command for a test fails in a
way Table 26-1 lists, or the target writes during the test a protocol
line that cannot be interpreted, that is not a check, capture, end,
panic, or crash line, or that is a check the results format does not
admit (Appendix A, judged on the line as written: a field it does not
define, a field given twice, a field that is `null` or of the wrong
type, a required field missing, an operator it does not list, tolerance
details on a check other than `near`, `rel`, or `ulps` or missing from
one, a message on a check other than `fail` or missing from one, a
`fail` check that passed, or a panic message on a check other than
`panics`), Monarch shall start no further test, let each test already
started end and record it in execution order, write no record for the
test concerned, and exit with status 4.

Rationale: A target that does not start, or whose channel fails, says
nothing about the test. Status 4 separates a failed test environment
from failed tests, and a protocol failure is never a crash that an
`expect_crash` test could pass on. A check the results format does not
admit was not made by `monarch-target`'s recorder, and recording it
would break the results file.
Parent: SN-27
Verification: test — target/boot_timeout_exit_4, target/parallel_start_failure, target/ready_line_differs_from_listing, target/malformed_line, target/runner_stops_reading_its_stdin, target/check_breaking_the_results_format, target/check_with_a_field_given_twice
Status: implemented

---

TOR-MON-277: Monarch shall take the boot timeout from
`--target-boot-timeout-ms`, an integer from 1 to 3600000, with a default
of 10000, and apply it once from starting the runner process to the
ready line and once from starting to send the command, including its
delivery to the runner, to the `listed` or `start` line.

Rationale: Boot time differs between an emulator and a board.
Parent: SN-27
Verification: test — target/boot_timeout_option, target/runner_stops_reading_its_stdin
Status: implemented

---

TOR-MON-278: Monarch shall determine the status of a test executed on
the target by Table 5-1, with the target's panic line as a panic, and
with a crash line, or the end of the runner process before the end line,
as a crash.

The runner process has ended when Monarch observes its exit before the
test's timeout, also when the timeout passes during the one second that
Monarch then waits for the rest of its output, or when its stdout closes
and its exit is observed before the test's timeout. When the runner
process exits and a process it started keeps its stdout open, Monarch
determines the status no later than one second after the exit.

Rationale: The same status table applies on the host and the target.
Parent: SN-27
Verification: test — target/status_table, target/runner_ends_early, target/runner_ends_while_its_child_holds_stdout
Status: implemented

---

TOR-MON-279: When the end, panic, or crash line of a test executed on
the target has not arrived by the test's timeout, measured from the
arrival of its start line, and Monarch has not observed the runner
process to end before then, Monarch shall terminate the runner process
and the processes in its process group, which Monarch starts it to lead,
and give the test the status `timeout`, also when the target writes
output or closes its stdout without ending before then.

Rationale: The host keeps the timer. A line that arrives after the
deadline is not accepted, so neither continuous output nor a late end
line extends the test. A runner observed to end before the deadline
ended the test, which TOR-MON-278 makes a crash.
Parent: SN-27
Verification: test — target/timeout, target/timeout_while_the_target_writes_output, target/runner_closes_stdout_and_keeps_running, target/timeout_ends_the_processes_the_runner_started
Status: implemented

---

TOR-MON-280: Monarch shall record as the test's stdout the bytes the
target writes outside protocol lines, unchanged and in order, up to the
limit of TOR-MON-077 applied as the bytes arrive, and the runner
process's stderr as the test's stderr.

A protocol line is the record separator U+001E, `@monarch `, and the
bytes up to a line feed, with one carriage return before the line feed
removed. A separator not followed by `@monarch ` is output, also when
the next byte is another separator or the stream ends. A protocol line
ended by the cancel character, a protocol line not ended before the next
separator or the end of the stream, and the rest of a line longer than 1
MiB are discarded; a line longer than 1 MiB is a protocol line that
cannot be interpreted.

Rationale: Output of the code under test is evidence, as on the host.
Parent: SN-27
Verification: test — target/output_capture
Status: implemented

---

TOR-MON-281: In a test record of a test executed on the target, Monarch
shall record the checks, captures, and messages with the fields defined
for host tests.

Rationale: Downstream tools need one results format.
Parent: SN-27
Verification: test — target/records_match_host_format
Status: implemented

---

TOR-MON-282: When `--target-runner` is given, the results header shall
contain an `execution` object stating the kind `target`, the runner
command as given, the target triple from the ready line, and the path
and SHA-256 digest of the host Monarch executable.

Rationale: The evidence must state that the target executed the tests
and through which command (DO-178C §4.4.3).
Parent: SN-27
Verification: test — target/header_execution
Status: implemented

---

TOR-MON-283: When `--target-runner` is given, Monarch shall read the
target image once, give every start of the runner command a read-only
copy of the bytes read, created as a new file in a directory that
Monarch creates for the run, that did not exist before, and that grants
access to its owner only (on Unix, mode 0700), and record in the results
header's `executable` the path given and the SHA-256 digest of those
bytes.

Rationale: Discovery, identification, and every test then refer to the
same bytes, even if the file at the given path changes during the run.
Parent: SN-27
Verification: test — target/header_executable_is_image, target/runner_command
Status: implemented

---

TOR-MON-284: Without `--target-runner`, the results header shall contain
an `execution` object stating the kind `host`.

Rationale: Every results file states where its tests executed.
Parent: SN-27
Verification: test — target/header_execution_host
Status: implemented

---

TOR-MON-285: Monarch shall report a configuration error when a test that
sets `expect_stderr` is selected for a run with `--target-runner`.

Rationale: A target has no stderr, so the expectation cannot be met.
Parent: SN-26
Verification: test — target/expect_stderr_rejected
Status: implemented

---

TOR-MON-286: When `--target-runner` is given, Monarch shall report a
configuration error unless a non-blank `--environment` is given.

Rationale: The runner command and the target triple do not distinguish a
board from an emulator when one script selects either. The environment
the user names is recorded in the header (TOR-MON-074) and identifies
the target computer or emulator the evidence comes from.
Parent: SN-27
Verification: test — target/environment_required
Status: implemented

---

TOR-MON-287: Monarch shall treat protocol lines from one start of the
runner command beyond 64 MiB in total as a protocol line that cannot be
interpreted.

Bytes are counted as they are classified as protocol lines, so the line
that would exceed the limit is not delivered, also when it arrives in
the same read as lines within it.

Rationale: Each line is limited (TOR-MON-280), but a faulty runner could
write lines without end and exhaust the host's memory before the
timeout. The limit is far above what the checks of one test write;
exceeding it is a failure of the test environment (TOR-MON-273, 276).
Parent: SN-27
Verification: test — target/protocol_lines_beyond_the_limit
Status: implemented

---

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

TOR-MON-288: When `--coverage-profiles` is given, Monarch shall create
the directory it names as a new directory before any test starts.

Monarch does not create missing parent directories. When a
configuration error is found after the directory is created, Monarch
removes the directory, which no test has written in.

Rationale: Creating a new directory succeeds for one caller only, so the
run that created it is the only Monarch run writing there, and nothing
in it predates the run.
Parent: SN-28
Verification: test — coverage_profiles/directory_created, coverage_profiles/removed_after_configuration_error, coverage_profiles/nothing_left_when_scratch_fails
Status: implemented

---

TOR-MON-289: Monarch shall report a configuration error when the
directory named by `--coverage-profiles` cannot be created as a new
directory, including when it already exists, or when `--results` or
`--junit` names a file in it or below it.

Rationale: An existing directory may hold profiles of another run, or be
in use by an overlapping run, and either would be recorded as this run's
coverage. The directory holds only the tests' directories, so a consumer
reading it finds nothing else there; whether an output is in it is
decided on the resolved paths, which neither `..` nor a symbolic link
changes.
Parent: SN-28
Verification: test — coverage_profiles/directory_exists, coverage_profiles/parent_missing, coverage_profiles/overlapping_runs, coverage_profiles/output_inside_the_directory
Status: implemented

---

TOR-MON-290: Monarch shall report a configuration error when the
absolute path of the coverage directory contains the character `%`.

The absolute path of the coverage directory is the value given when
that is absolute, and otherwise the value joined to Monarch's
working directory. Monarch uses that one path for every test
(TOR-MON-293) and in the header (TOR-MON-300). Monarch also reports a
configuration error when that absolute path is not valid UTF-8, as the
header records it as text.

Rationale: The LLVM profiling runtime expands `%` sequences in
`LLVM_PROFILE_FILE`, so a `%` in the directory would send profiles to a
path other than the one Monarch records. A relative value can gain a `%`
from the working directory, so the check is made on the absolute path.
Parent: SN-28
Verification: test — coverage_profiles/percent_in_value, coverage_profiles/percent_in_working_directory, coverage_profiles/relative_value, coverage_profiles/non_utf8_working_directory
Status: implemented

---

TOR-MON-291: Monarch shall report a configuration error when
`--coverage-profiles` is given together with `--target-runner`.

Rationale: A test on the target runs in a runner process, not in a child
process of the test binary whose environment Monarch sets. Per-test
coverage on the target is outside this revision of the requirements.
Parent: SN-28
Verification: test — coverage_profiles/target_runner_rejected
Status: implemented

---

TOR-MON-292: Before a test's child process starts, Monarch shall create
in the coverage directory a directory named by the lowercase hexadecimal
SHA-256 of the UTF-8 bytes of the test's identity.

When the directory cannot be created, the test's process cannot be
started, and TOR-MON-048 applies.

Rationale: Each test's profiles are kept in a directory of their own,
whose name is the same in every run (SN-8) and does not depend on
execution order or on the number of jobs.
Parent: SN-28
Verification: test — coverage_profiles/one_directory_per_test, coverage_profiles/parallel_jobs, coverage_profiles/test_directory_not_created
Status: implemented

---

TOR-MON-293: Monarch shall set the environment variable
`LLVM_PROFILE_FILE` of each test's child process to the absolute path of
the test's directory (TOR-MON-292) joined with `%p.profraw`.

A value of `LLVM_PROFILE_FILE` in Monarch's own environment is
replaced for the test's child process. The profile of Monarch's own
process is not recorded.

Rationale: The profiling runtime replaces `%p` with the identifier of
the process, as the process starts. The test's child process and any
program it starts that inherits the variable therefore write separate
files, and Monarch, which started the child, knows which file is the
child's. A process created by `fork` does not start anew: it keeps the
child's file name (TOR-MON-303).
Parent: SN-28
Verification: test — coverage_profiles/one_directory_per_test, coverage_profiles/inherited_variable_replaced, coverage_profiles/subprocess_profile_kept_apart, coverage_profiles/relative_value
Status: implemented

---

TOR-MON-294: After a test's child process ends, when
`--coverage-profiles` is given, Monarch shall record in that test's
record a `coverage_profile` object whose field `file` is the path of the
child's profile relative to the coverage directory and whose field
`state` is the outcome of collecting that file.

The relative path is the test's directory name, `/`, the decimal
process identifier of the test's child process, and `.profraw`. The
outcome is `collected` when a regular file exists at that path and
Monarch read it to its end, `absent` when nothing exists there, and
`unreadable` when what exists there is not a regular file or reading
it failed, including when it disappeared after it was found. Monarch
does not follow a symbolic link at that path. The path is resolved in
the coverage directory Monarch created, held open from its creation,
and in the test's directory, which Monarch holds open from its
creation until the profile is collected and reopens there, taking it
only when it is the directory held: a directory put in the place of
either while the run goes on, or made again after either is removed,
is not read.

Rationale: A relative path locates the profile wherever the coverage
directory is copied, for example a CI artifact downloaded on another
computer.
Parent: SN-28
Verification: test — coverage_profiles/one_directory_per_test, coverage_profiles/uninstrumented_binary, coverage_profiles/unreadable_profile, coverage_profiles/symbolic_link_not_followed, coverage_profiles/replaced_coverage_directory_not_read, coverage_profiles/substituted_test_directory_not_read, coverage_profiles/recreated_test_directory_not_read
Status: implemented

---

TOR-MON-295: When a test's `coverage_profile` has the state `collected`,
Monarch shall record in that object the number of bytes it read as
`bytes` and the SHA-256 of those bytes, as 64 lowercase hexadecimal
characters, as `sha256`.

Rationale: Size and digest are computed over the same bytes in one read,
so a consumer can show that the file it analyses is the one Monarch
collected, as the inputs of a run are identified (TOR-MON-161).
Parent: SN-28
Verification: test — coverage_profiles/digest_recorded
Status: implemented

---

TOR-MON-296: When a test's `coverage_profile` has the state
`unreadable`, Monarch shall record in that object a non-empty `reason`
that states why the file could not be collected.

Rationale: An unreadable profile is reported with its cause, so the loss
of that test's coverage can be explained.
Parent: SN-28
Verification: test — coverage_profiles/unreadable_profile
Status: implemented

---

TOR-MON-297: Monarch shall record in each `coverage_profile` the boolean
field `exited`, true when the test's child process ended by exiting and
false when it was ended by a signal, including the signal Monarch sends
at a timeout.

Rationale: The profiling runtime writes the profile as the process
exits. A process ended by a signal writes none, or may leave an
incomplete one, so a consumer must not take coverage from it.
Parent: SN-28
Verification: test — coverage_profiles/timeout_no_profile, coverage_profiles/signal_not_exited, coverage_profiles/panic_exited
Status: implemented

---

TOR-MON-298: Monarch shall record in each `coverage_profile` the number
of entries in the test's directory other than the child's profile, at
the time Monarch collected it, as `other_files`.

When the test's directory cannot be listed, or is no longer a
directory (a symbolic link or other file put in its place by the test),
the number is not known: the state is `unreadable`, the reason says
that the directory could not be listed or what is there, and
`other_files` is 0. A link would name files elsewhere, which are not
the test's.

Rationale: Profiles written by processes the test started are kept apart
and counted, but not attributed to the test, because Monarch cannot
establish which code those processes ran or whether they had ended.
Parent: SN-28
Verification: test — coverage_profiles/subprocess_profile_kept_apart, coverage_profiles/directory_not_listable, coverage_profiles/directory_replaced_by_a_link
Status: implemented

---

TOR-MON-299: Monarch shall determine the status of each test, the run's
verdict, and the exit status independently of the collection of coverage
profiles.

Rationale: Coverage is not a verdict. A test's status follows from its
execution and checks (§5), and an uninstrumented build or an unreadable
profile must give the same statuses, verdict, and exit status as a build
whose profiles are all collected.
Parent: SN-28
Verification: test — coverage_profiles/status_unchanged, coverage_profiles/unreadable_profile
Status: implemented

---

TOR-MON-300: When `--coverage-profiles` is given, Monarch shall record
in the header a `coverage_profiles` object whose field `directory` is
the absolute path of the coverage directory.

Rationale: The header identifies where the run's profiles were written,
on the computer that ran the tests.
Parent: SN-28
Verification: test — coverage_profiles/header_records_directory
Status: implemented

---

TOR-MON-301: When the run completes and `--coverage-profiles` is given,
Monarch shall record in the summary a `coverage_profiles` object with
the numbers of tests whose profile state is `collected`, `absent`, and
`unreadable`.

Rationale: A reviewer sees from the summary how much of the run's
coverage was collected, without reading every test record.
Parent: SN-28
Verification: test — coverage_profiles/summary_counts
Status: implemented

---

TOR-MON-302: When `--coverage-profiles` is not given, Monarch shall omit
the `coverage_profiles` fields of the header and the summary and the
`coverage_profile` field of every test record.

Rationale: A run without the option writes the same results file as
before the option existed, so existing consumers of `monarch-result/1`
are unaffected.
Parent: SN-28
Verification: test — coverage_profiles/absent_without_option
Status: implemented

---

TOR-MON-303: Monarch shall record in each `coverage_profile` the boolean
field `fork_free`, true only when the test's child process established
that it did not attempt to create a process by `fork` while the test
ran.

Before the test starts, the child registers a handler that runs in
the child itself just before each `fork` it makes, before the new
process exists, and sets a flag. No handler that runs in the new
process can therefore keep the attempt from being noted, and a
`fork` that then fails is noted too. After the test returns, the
child reads the flag and reports it with its result. `fork_free` is
false when the flag is set, when the handler cannot be registered,
and when the child delivers no complete result. A process started by
`posix_spawn`, as `std::process::Command` does where it can, or by
`vfork`, is not created by `fork`: it starts another program or ends
without writing a profile. A process created by `fork` that then
starts another program is also noted, as Monarch cannot tell it from
one that does not. A `fork` by a thread of the test after the test
has returned, and a process created by a system call that does not
run these handlers, are not seen. On a platform without `fork`,
`fork_free` is true for a child that delivered a complete result.

Rationale: The profiling runtime fixes a process's profile file name
when the process starts. A process created by `fork` keeps it, and
writes its own counters into the test's profile, so that profile shows
code that ran outside the test's process. Only a profile shown to be
free of that is attributed to the test (§2.2); a result Monarch could
not establish is not, and an attempt is enough to make it ineligible.
Parent: SN-28
Verification: test — coverage_profiles/fork_recorded, coverage_profiles/fork_seen_after_chdir_and_without_descriptors, coverage_profiles/no_result_is_not_fork_free, coverage_profiles/fork_seen_despite_earlier_handler, coverage_profiles/subprocess_profile_kept_apart
Status: implemented

---


## 29. Outputs of a refused run (§10.3.1.g)

Monarch opens `--results` and `--junit` before its last configuration
checks, so that those checks compare the files actually opened. A run
refused after that leaves the outputs as they were before it started, as
far as Monarch can establish what is its own, with one exception: outputs
are emptied one after another once every check has passed, and if emptying
one fails, an existing output emptied before it stays empty, as its
contents cannot be restored (DO-330 assessment §4).

TOR-MON-304: When Monarch reports a configuration error after opening
the `--results` or `--junit` output, it shall remove each output file it
created in that run, keep every file and symbolic link that existed at
the output's path before it opened it, and report in the configuration
error each file it created that it did not remove.

A file is one Monarch created when Monarch's own exclusive create
made it, at the output's path or at the end of a chain of symbolic
links that named nothing; the links are the caller's and are kept.
Monarch removes a file it created only while the name still holds
that file: it moves the entry, without replacing anything, into a
directory it creates beside it for the purpose, accessible to its
owner only and held open, and there compares it with the file it
opened and removes it. Processes of Monarch's own account are trusted
not to modify that directory (OC-19). An entry put in the file's
place is kept: it is moved back without replacing anything, or, when
something has
been put at the path meanwhile, left in that directory, and the
configuration error names where. When Monarch cannot make that
directory, or cannot establish what the name holds, it moves
nothing, keeps the entry, and reports it. A file Monarch created that
is no longer at the output's path, or that still has another name once
removed, is reported with the output's path and an unknown location,
unless its handle shows it has no name left. On a platform without an
exclusive rename, Linux and macOS excepted, no file is removed and
each is reported. The names Monarch uses do not depend on the
output's name.

Rationale: A refused run has executed nothing, so it should leave
nothing of its own and must not remove what another writer put at an
output's path. A name cannot be removed on condition of what it holds,
so the check and the removal are made where no other user can replace
the entry. The cases where the entry is replaced before or after it is
moved are exercised by the runner's unit tests
rollback_keeps_a_replaced_output and a_taken_entry_not_ours_is_put_back,
a file moved or linked elsewhere by a_moved_output_is_reported, and one
moved and replaced by a_renamed_and_replaced_output_reports_both, as no
run can be paused between opening its outputs and refusing.
Parent: SN-9
Verification: test — results/refused_run_removes_only_what_it_created, results/refused_run_removes_a_long_named_output
Status: implemented

---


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

TOR-MON-305: When `--evidence` names a directory, Monarch shall issue
one identifier of 32 hexadecimal digits for the run, record it in the
results header as `invocation`, and replace `{evidence}` by the
directory, `{invocation}` by the identifier and `{ordinal}` by the
ordinal of the test the start is for, or by 0 for the start that lists
the tests, in the runner command of every start of the target, in one
pass over the command as given, so that a value containing the text of a
placeholder is passed on as it is.

Rationale: A tool that observes the target, such as an emulator's trace
plugin, records one output for each start. The identifier and the
ordinal let the runner command name that output and label it with the
run it belongs to. The identifier is issued by Monarch for each run, so
two runs of the same tests on the same image are told apart.
Parent: SN-27
Verification: test — target/evidence_run, target/evidence_repeat_run_identical, target/evidence_commands, target/evidence_literal_placeholders
Status: implemented

---

TOR-MON-306: When `--evidence` names a directory, Monarch shall give
each executed test an ordinal, its place in the run counted from 1 and
at most 4294967295, record it in the test's record as `ordinal`, and
start the test with the command `run-at`, the ordinal and the test's
identity.

A run that selects more than 4294967295 tests with `--evidence` is a
configuration error: its later tests would have no ordinal.

Rationale: The ordinal is the one name for a test that the target can
pass on in a register, and that the results, the manifest and an
observation of the target all carry.
Parent: SN-27
Verification: test — target/evidence_run, target/boundary_calls, target/evidence_commands, target/evidence_command_length
Status: implemented

---

TOR-MON-307: On the command `run-at`, an ordinal and a test identity,
the agent shall call its function `monarch_test_boundary` with 0 and the
ordinal before it calls the test, and, when the test returns or a failed
`verify!` ends it, with 1 and the ordinal and then with 2 and 0, before
it writes the line that ends the test; on the command `run` it calls the
function at no time; and for an ordinal that is not a decimal number
from 1 to 4294967295 without a sign or a leading zero it reports an
error and starts no test.

Rationale: The calls mark, in the target's own execution, where the test
begins and ends and where the start of the target ends, for a tool that
observes that execution from outside. A test that the agent ends itself,
by its return or by a failed `verify!`, closes its window. A test that
panics or crashes leaves its window open, and the observer sees that it
did not end.
Parent: SN-27
Verification: test — target/boundary_calls, target/run_at_malformed, target/run_at_largest_ordinal
Status: implemented

---

TOR-MON-308: After a run with `--evidence`, once the results file is
complete, Monarch shall write `monarch-evidence.json` in the directory,
one JSON object of schema `monarch-evidence/1`, defined in Appendix D,
that validates against the JSON Schema
`schema/monarch-evidence-1.schema.json`, holding `schema`, the text
`monarch-evidence/1`; `invocation`, the run's identifier;
`results_sha256`, the SHA-256 digest of the results file, or null when
none was written; `tests`, the ordinal and identity of each executed
test in order; `files`, the name, SHA-256 digest and length in bytes of
every other file in the directory, ordered by name; and `seal`, the
SHA-256 digest of the object written with `seal` empty.

Every other entry in the directory is to be a regular file. An entry
of another kind (a directory, a symbolic link, a named pipe, a
device) makes writing the manifest fail (TOR-MON-109), and the
manifest is left empty: Monarch does not follow the link, descend
into the directory, or read from the pipe or the device.

Rationale: The manifest states which bytes the run left in the directory
and binds them to the run's identifier, its tests and its results file,
so results of one run cannot be paired with the observations of another.
The seal detects a manifest changed afterwards; it does not authenticate
who wrote it. The JSON Schema lets a reviewer validate a manifest with
any JSON Schema validator, independently of Monarch.
Parent: SN-27
Verification: test — target/evidence_run, target/evidence_manifest_schema, target/evidence_manifest_regular_files_only
Status: implemented

---

TOR-MON-309: Monarch shall report a configuration error when
`--evidence` is given without `--target-runner`, or names a path that is
not an existing directory.

Rationale: The directory holds what was put there for the run, such as a
trace plan, so Monarch does not create it; without a target there are no
starts to record.
Parent: SN-27
Verification: test — target/evidence_needs_a_target_and_a_directory
Status: implemented

---

TOR-MON-310: When `--evidence` names a directory, Monarch shall treat
its `monarch-evidence.json` as an output, checked against the other
outputs and the inputs and opened with them before any test starts, so
that a run whose manifest would be the same file as an output or an
input, by any path or link, is refused as TOR-MON-258 and TOR-MON-259
refuse it, and publish the manifest at the end of the run through that
file, publication being complete only when the manifest has been written
as the file's whole contents and synced to storage and the file at that
path is then still that file.

Opening the manifest empties it when the run starts, as with every
output. A run that ends before writing the manifest leaves it empty.
What is checked is the file at the path when the run ends and when
the manifest has been written and synced. When either is not the file
opened at the start (it was replaced or removed, during the run or
while the manifest was being written), Monarch writes nothing to the
replacement, leaves it as it is, and reports a failure (TOR-MON-109).
A replacement
that was undone before both checks is not seen; it does not change
what the published manifest is.

Rationale: The manifest is written last. Written to the results file, a
JUnit file or an input, it would replace them after the run; refused at
the start, nothing is changed.
Parent: SN-27
Verification: test — target/evidence_manifest_collisions, target/evidence_manifest_written_whole, target/evidence_publication_complete
Status: implemented

---


## 31. Versions of the trace records, and attempts (§10.3.1.c, §10.3.1.d, §10.3.1.e)

A tool that reads trace data credits a result to the versions of the test
cases and test procedures that held when the tests ran. Monarch does not
read trace data. With `--trace-versions` it records in the header the
versions such a tool computed when it prepared the run, as given, bound to
the file they came from. Every header also records that the run retried no
test, so that the one record of a test is known to be its only attempt.

TOR-MON-311: Monarch shall execute each selected test at most once in a
run, on the host and on a target, whatever its outcome, and record in
the header the field `retries` with the value 0.

A test that fails, panics, crashes, or times out is not executed
again in the same run. A test that is not executed, because it is not
selected or because the run stopped, has no attempt.

Rationale: A consumer that counts a pass only when every attempt of the
test passed can tell from the header that the one record of a test is
its only attempt: no attempt that failed was retried and left out.
Parent: SN-4
Verification: test — trace_versions/each_test_executed_once, trace_versions/header_states_no_retries, target/header_states_no_retries
Status: implemented

---

TOR-MON-312: When `--trace-versions` is given to a run that prepares a
results header, Monarch shall read the named file as one JSON object
with the fields `case_versions` and `procedure_versions`, each an object
that maps identifiers to SHA-256 digests written as 64 lowercase
hexadecimal digits, the optional string field `schema`, and no other
field.

A run prepares a results header when it is to execute the selected
tests, whether or not `--results` is given. A run that lists the tests
(`--list`), writes an inventory (`--inventory`), or executes no test
because `--ignored` is given (TOR-MON-247) prepares none, and does not
read the file: listing and `--ignored` do not use it, and an inventory
only identifies it, without opening it, so that no output overwrites
it (TOR-MON-259).

Rationale: The versions of the test cases and test procedures that the
trace data held when the run was prepared are computed by the tool that
reads the trace data, not by Monarch.
Parent: SN-17
Verification: test — trace_versions/file_read_and_copied, trace_versions/schema_optional, trace_versions/read_only_by_a_run_that_prepares_a_header
Status: implemented

---

TOR-MON-313: When `--trace-versions` is given, the header record shall
contain an input entry with role `trace_versions` for the named file,
and the field `trace_versions` holding the file's `schema`, when given,
and its `case_versions` and `procedure_versions`, as read.

The file is read once: the versions are copied from the same bytes its
digest is computed from. Monarch does not compare them with any trace
data and does not compute the digest of a record. Without the option
the header has neither the field nor the input entry.

Rationale: A consumer finds in one results file the versions that held
when the tests ran, bound to the file they came from.
Parent: SN-17
Verification: test — trace_versions/file_read_and_copied, trace_versions/input_entry, trace_versions/absent_without_the_option
Status: implemented

---

TOR-MON-314: When `--trace-versions` is given to a run that prepares a
results header, Monarch shall report a configuration error when the
named file cannot be read, is not one JSON object, lacks `case_versions`
or `procedure_versions`, has a field other than those two and `schema`,
gives a field or an identifier more than once, gives `schema` as a value
that is not a string, gives an empty identifier, or gives a digest that
is not 64 lowercase hexadecimal digits.

A file that is not valid UTF-8 cannot be read. A byte order mark at the
start is not ignored, as the file is written by a tool: such a file is
not one JSON object. A run that prepares no results header does not
read the file, and so does not check it (TOR-MON-312).

Rationale: A version that is not recorded exactly as given would credit
a result to a version of a test case or procedure that did not run.
Parent: SN-26
Verification: test — trace_versions/unreadable, trace_versions/not_one_object, trace_versions/field_rules, trace_versions/given_twice, trace_versions/identifier_and_digest_form, trace_versions/read_only_by_a_run_that_prepares_a_header
Status: implemented

---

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
