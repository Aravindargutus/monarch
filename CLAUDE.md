# CLAUDE.md

Do not add Co-Authored-By, Claude-Session, or "Generated with Claude Code" lines to commits or PRs.

## Monarch

Rust test harness for DO-178C verification. The Tool Operational
Requirements are the source of truth for behaviour.

- No behaviour without a TOR requirement; no TOR requirement without a
  named verification case.
- Requirements live in `requirements/tor.yaml`, surrounding prose in
  `requirements/tor.template.md`. `docs/qualification/TOR.md` is
  generated: never edit it by hand. After any change run
  `.venv/bin/python -I scripts/tor.py render`, then `... tor.py check`.
  After changing `scripts/tor.py`, run its self-test,
  `.venv/bin/python -I scripts/test_tor.py`.
- `tor.py cases` reports which verification cases exist; a compile-fail
  `.stderr` must cite the requirement that names it. Regenerate snapshots
  with `TRYBUILD=overwrite cargo test -p monarch-vv --test compile_fail`
  and read every changed `.stderr` before committing.
- Set up the venv with `uv venv --python 3.13 .venv && uv pip install
  --python .venv/bin/python -r scripts/requirements.txt`.
- Never hand-write a requirement count anywhere; `tor.py lint` reports it.
- V&V results record: commit first, then `.venv/bin/python -I scripts/qualify.py`
  (writes `docs/qualification/vv-results/`); `--dry-run` on a modified tree
  writes nothing. Commit the record it produces.
- The V&V suite needs `git`, `mkfifo`, cargo-nextest (`libtest/nextest_end_to_end`
  runs it on `crates/monarch-vv/nextest-sample`, a project outside the workspace),
  `qemu-system-aarch64`, and the `aarch64-unknown-none-softfloat` rustup target
  (`tests/target.rs` builds `crates/monarch-vv/target-fixture`, a bare-metal image
  with its own minimal QEMU virt board support, and runs it under QEMU).
- Results and inventory schemas live in `schema/`; Appendix A/B of the TOR and
  the JSON Schema files must change together.
- Requirement status (TOR §0.4): new requirements are `proposed`; set
  `implemented` when code and all verification cases exist and pass; only
  the independent reviewer's approval makes one `verified`, with a
  `verified` record. Never mark `verified` on the author's own say-so.
  Changing a statement resets it to `proposed`. `tor.py status` lists them.
- DO-178C references live only in TOR §2.1 (stakeholder needs);
  requirements trace to SN-n, not directly to objectives.
- Prefer compile-time errors over runtime checks.

Crates: `monarch-macros` (proc macros), `monarch-core` (no_std types shared by
host and target), `monarch-runner` (host execution and results, including the
host side of target execution), `monarch-target` (no_std, allocation-free target
agent), `monarch-cli` (the `monarch` command), `monarch-test` (re-export facade
with `host` and `target` features, outside qualified scope), `monarch-vv`
(operational V&V suite and its fixture binaries; not published).
