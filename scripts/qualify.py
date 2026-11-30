#!/usr/bin/env python3
"""Runs the operational V&V suite and records the results (DO-330 §10.3.4).

Writes docs/qualification/vv-results/<version>-<target>-<commit>.{md,json}
recording, for every TOR requirement, the outcome of each verification case.
Refuses to run on a working tree with uncommitted changes unless --dry-run is
given, because a results record must identify exactly what was tested; a dry
run writes nothing.

Each integration test target runs in its own `cargo test` invocation, so a
test line belongs to the target that invocation ran, and the record lists
every invocation with its exit status.

Exit status: 0 when every test-verified requirement passed, every
supplementary test passed, and every invocation exited 0; 1 otherwise.
"""

import argparse
import datetime
import json
import os
import platform
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tor  # noqa: E402

ROOT = tor.ROOT
OUT_DIR = ROOT / "docs" / "qualification" / "vv-results"
ANSI = re.compile(r"\x1b\[[0-9;]*m")
LIBTEST = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)")
TRYBUILD = re.compile(r"^test tests/compile_fail/(\S+)\.rs \.\.\. (ok|error)")


def sh(*args):
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def cargo_test(*selection):
    proc = subprocess.run(
        ["cargo", "test", "-p", "monarch-vv", "--color", "never", *selection, "--", "--test-threads=1"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        env={**os.environ, "RUST_BACKTRACE": "0"},
    )
    return proc.returncode, ANSI.sub("", proc.stdout), ANSI.sub("", proc.stderr)


def test_targets():
    meta = json.loads(sh("cargo", "metadata", "--no-deps", "--format-version", "1"))
    (vv,) = [p for p in meta["packages"] if p["name"] == "monarch-vv"]
    return sorted(t["name"] for t in vv["targets"] if t["kind"] == ["test"])


def run_suite():
    """Returns ({'group/name': 'pass'|'fail'}, [{'command', 'exit'}], output).

    One invocation per integration test target: the group of a test
    line is the target its invocation ran, never inferred from the order of
    cargo's stderr and the test binary's stdout. The binaries' own unit tests
    run once more, for their exit status only."""
    built = subprocess.run(["cargo", "test", "-p", "monarch-vv", "--no-run"], cwd=ROOT, capture_output=True, text=True)
    if built.returncode != 0:
        sys.exit("qualify: the V&V suite does not build:\n" + built.stderr[-4000:])
    outcomes, invocations, output = {}, [], []
    for selection in [["--test", t] for t in test_targets()] + [["--bins"]]:
        code, out, err = cargo_test(*selection)
        invocations.append({"command": " ".join(["cargo test -p monarch-vv", *selection]), "exit": code})
        output += [out, err]
        group = selection[1] if selection[0] == "--test" else None
        for line in (out + err).splitlines():
            if m := TRYBUILD.match(line):
                outcomes[f"compile_fail/{m.group(1)}"] = "pass" if m.group(2) == "ok" else "fail"
            elif group and (m := LIBTEST.match(line)) and m.group(2) != "ignored":
                outcomes[f"{group}/{m.group(1)}"] = "pass" if m.group(2) == "ok" else "fail"
    return outcomes, invocations, "".join(output)


def environment(commit, dirty, note):
    rustc = dict(
        line.split(": ", 1) for line in sh("rustc", "-vV").splitlines()[1:] if ": " in line
    )
    version = re.search(r'(?m)^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text()).group(1)
    return {
        "tool": "monarch",
        "tool_version": version,
        "commit": commit,
        "working_tree": "modified" if dirty else "clean",
        "rustc": sh("rustc", "--version"),
        "target": rustc["host"],
        "host_os": f"{platform.system()} {platform.release()}",
        "date_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "machine": platform.machine(),
        "environment_note": note or "none",
    }


def evaluate(reqs, outcomes):
    rows = []
    for r in reqs:
        v = r["verification"]
        if v["method"] != "test":
            rows.append({"id": r["id"], "status": tor.status_of(r), "method": v["method"],
                         "cases": {c: "not executed (review)" for c in v["cases"]}, "verdict": "review"})
            continue
        cases = {c: outcomes.get(c, "missing") for c in v["cases"]}
        verdict = "pass" if all(o == "pass" for o in cases.values()) else "fail"
        rows.append({"id": r["id"], "status": tor.status_of(r), "method": "test", "cases": cases, "verdict": verdict})
    named = {c for r in reqs for c in r["verification"]["cases"]}
    supplementary = {k: v for k, v in sorted(outcomes.items()) if k not in named}
    return rows, supplementary


def markdown(env, rows, supplementary, invocations):
    passed = sum(r["verdict"] == "pass" for r in rows)
    failed = [r["id"] for r in rows if r["verdict"] == "fail"]
    exits = [i for i in invocations if i["exit"] != 0]
    reviews = [r["id"] for r in rows if r["verdict"] == "review"]
    lines = [
        f"# Operational V&V results — {env['tool']} {env['tool_version']}",
        "",
        "Generated by `scripts/qualify.py`. Do not edit.",
        "",
        "| Item | Value |",
        "|---|---|",
        *[f"| {k} | {tor.cell(v)} |" for k, v in env.items()],
        "",
        "## Summary",
        "",
        f"- Test-verified requirements passed: {passed} of {passed + len(failed)}",
        f"- Requirements failed: {', '.join(failed) if failed else 'none'}",
        f"- Requirements verified by review (not executed here): {', '.join(reviews) if reviews else 'none'}",
        f"- Supplementary tests failed: {sum(v != 'pass' for v in supplementary.values())}",
        f"- `cargo test` invocations: {len(invocations)}, of which exited other than 0: "
        + (", ".join(f"`{i['command']}` ({i['exit']})" for i in exits) if exits else "none"),
        "",
        "## Results by requirement",
        "",
        "| Requirement | TOR status | Verdict | Cases |",
        "|---|---|---|---|",
    ]
    for r in rows:
        cases = "<br>".join(tor.cell(f"{c}: {o}") for c, o in r["cases"].items())
        lines.append(f"| {r['id']} | {r['status']} | {r['verdict']} | {cases} |")
    lines += ["", "## Supplementary tests (not TOR verification cases)", ""]
    lines += [f"- {k}: {v}" for k, v in supplementary.items()] or ["- none"]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry-run", action="store_true", help="allow a modified working tree; write nothing")
    parser.add_argument(
        "--environment-note",
        default="",
        help="facts about the environment not visible from inside it, for example emulation",
    )
    args = parser.parse_args()

    # The record names the commit the suite started from: it is
    # taken now, and a checkout that changes while the suite runs gets no
    # record.
    commit = sh("git", "rev-parse", "HEAD")
    dirty = bool(sh("git", "status", "--porcelain"))
    if dirty and not args.dry_run:
        sys.exit("qualify: the working tree has uncommitted changes; commit first or use --dry-run")
    needs, reqs, lines = tor.lint_or_exit()
    # The record cites the TOR by revision, so it must be the one the
    # requirements file renders (tor.py check).
    if tor.TOR_PATH.read_text(encoding="utf-8") != tor.render_or_exit(needs, reqs, lines):
        sys.exit("qualify: docs/qualification/TOR.md is out of date: run scripts/tor.py render")
    outcomes, invocations, output = run_suite()
    if not outcomes:
        sys.exit("qualify: no test outcomes parsed; output was:\n" + output[-2000:])
    after = sh("git", "rev-parse", "HEAD")
    if after != commit:
        sys.exit(f"qualify: HEAD moved from {commit} to {after} while the suite ran; no record written")
    if not dirty and sh("git", "status", "--porcelain"):
        sys.exit("qualify: the working tree changed while the suite ran; no record written")
    env = environment(commit, dirty, args.environment_note)
    rows, supplementary = evaluate(reqs, outcomes)
    failed = [r for r in rows if r["verdict"] == "fail"]
    for r in failed:
        bad = {c: o for c, o in r["cases"].items() if o != "pass"}
        print(f"FAIL {r['id']}: {bad}")
    extra = [k for k, v in supplementary.items() if v != "pass"]
    exits = [i for i in invocations if i["exit"] != 0]
    for k in extra:
        print(f"FAIL supplementary {k}")
    for i in exits:
        print(f"FAIL `{i['command']}` exited {i['exit']}")
    summary = f"{sum(r['verdict'] == 'pass' for r in rows)} passed, {len(failed)} failed"
    if extra or exits:
        summary += f"; {len(extra)} supplementary failed, {len(exits)} invocations exited other than 0"
    if args.dry_run:
        print(f"dry run: {summary}; nothing written")
    else:
        OUT_DIR.mkdir(parents=True, exist_ok=True)
        stem = f"{env['tool_version']}-{env['target']}-{env['commit'][:10]}"
        record = {"environment": env, "requirements": rows, "supplementary": supplementary, "invocations": invocations}
        (OUT_DIR / f"{stem}.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        (OUT_DIR / f"{stem}.md").write_text(markdown(env, rows, supplementary, invocations), encoding="utf-8")
        print(f"{summary}; wrote {(OUT_DIR / stem).relative_to(ROOT)}.{{md,json}}")
    sys.exit(1 if failed or extra or exits else 0)


if __name__ == "__main__":
    main()
