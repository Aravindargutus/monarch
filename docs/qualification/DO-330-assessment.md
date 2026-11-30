# DO-330 Qualification Assessment — Monarch

| Field | Value |
|---|---|
| Date | 2026-11-26 |
| Tool | Monarch 0.1.0 (pre-release) |
| TOR | MON-TOR-001 revision C |
| Author | Dhakshnamoorthy Durgaraj |
| Status | Assessment for the public source snapshot. Public V&V records and independent review records are pending. |

## 1. Classification

Criteria 3 (DO-178C §12.2.2): a defect in Monarch could cause a test
failure or a trace error to go undetected. Monarch produces no airborne
software, so Criteria 1 does not apply. Criteria 2 does not apply as
long as the PSAC claims only automated test execution, result
recording, and trace-metadata checking, and does not use Monarch output
to justify reducing any other verification activity.

Tool qualification level: TQL-5. The scope Monarch automates, and the
activities that stay manual, are stated in TOR §1.2.

## 2. Applicable objectives at TQL-5 (DO-330 Annex A)

| Table | Obj | Objective | Independence | Status |
|---|---|---|---|---|
| T-0 | 1 | Tool qualification need established | — | This document. Not yet confirmed in a PSAC. |
| T-0 | 2 | Tool Operational Requirements defined | — | TOR revision C. Each requirement records its review status (TOR §0.4); `scripts/tor.py status` lists them. |
| T-0 | 3 | Tool installed in operational environment | — | Not started. |
| T-0 | 5 | Tool operation complies with TOR | — | Partial. Every TOR requirement is implemented. `scripts/qualify.py` runs the operational V&V suite and writes a results record bound to a commit (`docs/qualification/vv-results/`). Public results records have yet to be generated. |
| T-0 | 6 | TOR sufficient and correct | — | Partial. DO-178C references checked against the text by the author (OI-1); independent confirmation pending. |
| T-0 | 7 | Software life-cycle process needs met | — | Not started. |
| T-8 | 1 | Configuration items identified | — | Partial: Git history, committed `Cargo.lock`, pinned toolchain. No release yet. |
| T-8 | 4 | Archive, retrieval, release | — | Not started. |
| T-9 | 2 | Processes comply with plans | Required | Not started. Independent reviewer identified; QA plan not written. |
| T-9 | 5 | Conformity review | Required | Not started. |
| T-10 | 1–4 | Liaison | — | Not started. |

T-0 objective 4 (TOR complete, accurate, verifiable, consistent) is not
required at TQL-5. The TOR is still written and linted to that standard
so that the data supports a later TQL-4 claim.

## 3. Gaps

### 3.1 Blocking

| Gap | Objective | Notes |
|---|---|---|
| Public Linux V&V record pending | T-0 obj 5 | Generate a public results record on native `x86_64-unknown-linux-gnu` as listed in TOR §3. |
| Public V&V results pending | T-0 obj 5, 6 | The suite and named verification cases are included. Generate results for the public revision. |
| DO-178C references not independently confirmed (TOR OI-1) | T-0 obj 6 | On 2026-11-26 the author checked every DO-178C reference in the TOR against the text (Annex A tables A-6, A-7; §6.4.2–§6.5; §11.13, §11.14, §11.21; §12.2.2 and Table 12-1). Corrections made: section references narrowed to the sub-paragraphs that apply; SN-7's environment reference moved from §11.14 to §11.13; SN-8 re-cited to DO-330 §2.0; an incorrect use of §6.4.2.2.e removed from TOR-MON-042; OC-5 added for §6.4.3.a. The independent reviewer has not yet confirmed them. |
| No QA plan | T-9 obj 2, 5 | An independent reviewer has been identified. The QA plan defining what they review, and when, does not exist yet. |

### 3.2 Before public release

| Gap | Notes |
|---|---|
| Name | "Monarch" was checked on 2026-11-26. No avionics or test-equipment use was found. The `monarch` crate is taken (a dormant 2019 testing utility), so the crates are `monarch-test`, `monarch-macros`, and `monarch-runner`. Meta's PyTorch Monarch (Rust backend) shares the name in the Rust ecosystem. Several MONARCH trademarks exist in software classes, none in aviation. |

### 3.3 Non-blocking

- Release process: tags, changelog, release notes listing the verified
  environments and compiler.
- QA plan.
- PSAC/SAS/SECI template sections for user projects.
- CI job running `scripts/tor.py check`, `cargo test`, `cargo clippy`.

## 4. Feasibility notes that constrain the design

These follow from the TOR and are recorded here so that design work does
not reopen them:

- TOR-MON-040 and TOR-MON-042 require that a hung or aborting test not
  affect the others. On stable Rust a thread cannot be terminated, so
  tests run in child processes.
- TOR-MON-073 requires that test output never corrupt the results file,
  so results go to a file named by `--results`, not to stdout.
- Test registration uses `linkme` (link-section collection, no code
  executed before `main`), chosen over `inventory`, which relies on
  life-before-main constructors. It is part of the qualified dependency
  set and pinned by `Cargo.lock`.
- Operational constraint OC-1: built-in `#[test]` functions in a
  `harness = false` target are silently not compiled. Monarch cannot
  detect them, so the user's review has to.
- TOR §27.1 records two constraints: OC-16, that a process
  leaving the test's process group by `setsid` or `setpgid` is not ended
  with it, and OC-17, that `fork_free` sees only the C library's `fork`.
- Outputs are emptied one after another once every check has passed. If
  emptying one fails, an existing output emptied before it stays empty: its
  contents cannot be restored. The run is refused and writes nothing in it.
  This is accepted; emptying a regular file opened for writing fails only on
  an I/O error.
- TOR §27.1 records, as OC-18, that the header's revision is that of the
  working tree Monarch is started in, and that a host test's report is
  bounded only by memory.
- The target protocol shares the runner's stdout with the code under test
  and the BSP: output that writes U+001E followed by `@monarch ` is read as
  a protocol line. TOR §27.1 records this as operational constraint OC-13.
  A channel of its own, with separation enforced, would need a protocol
  revision (`monarch-target/2`); framing chosen per start would only make
  an accidental collision unlikely, since code that can see the channel
  can use it.

## 5. Sequence

The public snapshot includes the implementation of TOR §4–§26 and the named
verification cases. Requirement entries start at `implemented` in the public
repository. Public review records can be added after independent review
(TOR §0.4).

Remaining:
1. Independent confirmation of OI-1.
2. V&V results records for the public revision on the operational platforms,
   including native `x86_64-unknown-linux-gnu`.
3. QA plan, release process (tags, changelog, release notes listing the
   verified environments and compiler), conformity review.
4. Installation report procedure (T-0 obj 3) and PSAC/SAS/SECI template
   sections for user projects.

No effort estimate is given here. The previous revision's estimate was
not based on anything measured.
