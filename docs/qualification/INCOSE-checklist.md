# TOR Review Checklist

Applies to every change to `requirements/tor.yaml` or
`requirements/tor.template.md`. Mechanical rules (TOR §0.2) are checked
by `scripts/tor.py check`, which must report 0 errors before review.
Review the YAML diff, and read the regenerated `TOR.md` for how it
reads as a document. This checklist covers what the lint cannot judge.

## Per requirement (INCOSE GtWR v4 characteristics)

| # | Characteristic | Reviewer question |
|---|---|---|
| C1 | Necessary | Does removing it weaken a stakeholder need in TOR §2.1? |
| C2 | Appropriate | Does it state observable behaviour, not a design choice (threads, processes, crates, algorithms)? |
| C3 | Unambiguous | Would two engineers write the same pass/fail test from it? |
| C4 | Complete | Are boundary and invalid inputs covered (empty, whitespace, duplicate, zero, maximum, NaN)? |
| C5 | Singular | Does it state one behaviour? A list of record fields is one behaviour; "accept, evaluate and record" is three. |
| C6 | Feasible | Can it be implemented on stable Rust within the dependency set? |
| C7 | Verifiable | Does each named verification case have a defined pass criterion? |
| C8 | Correct | Does it match the tool's behaviour, and does its parent's DO-178C reference match the licensed text? |
| C9 | Conforming | Does the lint pass? |

## Whole document

| # | Check |
|---|---|
| D1 | Every qualified function in TOR §1.3 has at least one requirement. |
| D2 | Every stakeholder need in TOR §2.1 has at least one requirement. |
| D3 | No requirement contradicts another (for example timeout handling against the execution model). |
| D4 | Appendix A schema contains every field a requirement says is recorded, and nothing else. |
| D5 | Terms are used consistently: "check", "test identity", "configuration error". |
| D6 | Open items in TOR §12.2 are still accurate. |
