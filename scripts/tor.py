#!/usr/bin/env python3
"""Tool Operational Requirements: validate requirements/tor.yaml and render TOR.md.

  lint    check schema and the INCOSE mechanical rules (TOR §0.2)
  render  write docs/qualification/TOR.md from the YAML and the template
  check   lint, then fail if TOR.md differs from what render would write
  trace   print the need -> requirement -> verification case matrix
  status  list requirements with their status, grouped by section
  cases   report which verification cases exist as tests; fail if a
          compile-fail snapshot does not cite the requirement naming it
"""

import argparse
import datetime
import json
import re
import subprocess
import sys
import textwrap
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
YAML_PATH = ROOT / "requirements" / "tor.yaml"
TEMPLATE_PATH = ROOT / "requirements" / "tor.template.md"
TOR_PATH = ROOT / "docs" / "qualification" / "TOR.md"

GENERATED_NOTE = (
    "<!-- Generated from requirements/tor.yaml and requirements/tor.template.md "
    "by scripts/tor.py. Do not edit. -->"
)
WIDTH = 72

NEED_ID = re.compile(r"^SN-\d+$")
REQ_ID = re.compile(r"^TOR-MON-\d{3}$")
SECTION = re.compile(r"^\d+(\.\d+)?$")
CASE = re.compile(r"^[a-z0-9_]+(/[a-z0-9_]+)+$")
PLACEHOLDER = re.compile(r"^<!-- (needs|requirements (\S+)) -->$")
MODAL = re.compile(r"\b(will|must|may|can|some|several|many|few)\b", re.I)
BANNED = re.compile(
    r"\betc\.|\be\.g\.|\band/or\b|\bas appropriate\b|\bif possible\b|\bnormally\b"
    r"|\btypically\b|\buser-friendly\b|\bfast\b|\befficient(ly)?\b|\bflexible\b"
    r"|\brobust\b|\bTBD\b|\bTBC\b",
    re.I,
)
METHODS = ("test", "review", "analysis")
NEED_KEYS = {"id": True, "text": True, "reference": True}
REQ_KEYS = {
    "id": True,
    "section": True,
    "statement": True,
    "detail": False,
    "rationale": True,
    "parent": True,
    "verification": True,
    "status": False,
    "verified": False,
}
VERIF_KEYS = {"method": True, "cases": True}
STATUSES = ("proposed", "implemented", "verified")
VERIFIED_KEYS = {"reviewer": True, "date": True, "evidence": True}
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
EVIDENCE = re.compile(r"#\d+\b.*\b[0-9a-f]{40}\b")
MARKDOWN_BLOCK_START = re.compile(r"^([-*+] |#|\d+[.)] |>|\|)")


class StrictLoader(yaml.SafeLoader):
    pass


def _no_duplicate_keys(loader, node, deep=False):
    seen = set()
    for key_node, _ in node.value:
        key = loader.construct_object(key_node, deep=deep)
        if key in seen:
            raise yaml.constructor.ConstructorError(
                None, None, f"duplicate key '{key}'", key_node.start_mark
            )
        seen.add(key)
    return loader.construct_mapping(node, deep)


StrictLoader.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, _no_duplicate_keys)


def load():
    with YAML_PATH.open(encoding="utf-8") as f:
        return yaml.load(f, Loader=StrictLoader)


def check_mapping(obj, spec, where, errors):
    if not isinstance(obj, dict):
        errors.append(f"{where}: expected a mapping")
        return False
    for key in obj.keys() - spec.keys():
        errors.append(f"{where}: unknown field '{key}'")
    for key, required in spec.items():
        if required and key not in obj:
            errors.append(f"{where}: missing field '{key}'")
    return True


def calendar_date(text):
    try:
        datetime.date.fromisoformat(text)
    except ValueError:
        return False
    return True


def cell(text):
    """Text for one cell of a Markdown table: a `|` would end the cell and a
    line break the row."""
    return " ".join(str(text).split()).replace("|", "\\|")


def check_text(value, where, errors, pattern=None):
    if not isinstance(value, str):
        errors.append(f"{where}: expected a string, got {type(value).__name__} (quote it)")
        return False
    if not value.strip():
        errors.append(f"{where}: empty")
        return False
    if pattern and not pattern.match(value):
        errors.append(f"{where}: '{value}' has the wrong format")
        return False
    return True


def validate(doc, template_sections):
    errors = []
    if not check_mapping(doc, {"needs": True, "requirements": True}, "document", errors):
        return errors, [], []
    needs = doc.get("needs") or []
    reqs = doc.get("requirements") or []

    need_ids = []
    for i, n in enumerate(needs):
        where = f"needs[{i}]"
        if not check_mapping(n, NEED_KEYS, where, errors):
            continue
        if check_text(n.get("id"), f"{where}.id", errors, NEED_ID):
            where = n["id"]
            if n["id"] in need_ids:
                errors.append(f"{where}: duplicate identifier")
            need_ids.append(n["id"])
        check_text(n.get("text"), f"{where}.text", errors)
        check_text(n.get("reference"), f"{where}.reference", errors)

    req_ids = []
    prev = -1
    for i, r in enumerate(reqs):
        where = f"requirements[{i}]"
        if not check_mapping(r, REQ_KEYS, where, errors):
            continue
        if check_text(r.get("id"), f"{where}.id", errors, REQ_ID):
            where = r["id"]
            num = int(where[-3:])
            if where in req_ids:
                errors.append(f"{where}: duplicate identifier (rule 7)")
            elif num <= prev:
                errors.append(f"{where}: identifier not ascending (rule 7)")
            req_ids.append(where)
            prev = num
        if check_text(r.get("section"), f"{where}.section", errors, SECTION):
            if r["section"] not in template_sections:
                errors.append(f"{where}: section {r['section']} has no placeholder in the template")
        if check_text(r.get("statement"), f"{where}.statement", errors):
            s = r["statement"]
            # in any case: "Shall" is the same word
            shalls = len(re.findall(r"\bshall\b", s, re.I))
            if shalls != 1:
                errors.append(f"{where}: statement has {shalls} 'shall' (rule 1)")
            for w in MODAL.findall(s):
                errors.append(f"{where}: statement contains '{w}' (rule 2)")
        if "detail" in r:
            check_text(r["detail"], f"{where}.detail", errors)
        check_text(r.get("rationale"), f"{where}.rationale", errors)
        for field in ("statement", "rationale"):
            if isinstance(r.get(field), str):
                for w in BANNED.finditer(r[field]):
                    errors.append(f"{where}: {field} contains banned word '{w.group(0)}' (rule 3)")
        check_text(r.get("parent"), f"{where}.parent", errors)
        v = r.get("verification")
        if check_mapping(v, VERIF_KEYS, f"{where}.verification", errors):
            if v.get("method") not in METHODS:
                errors.append(f"{where}: verification method must be one of {', '.join(METHODS)} (rule 6)")
            cases = v.get("cases")
            if not isinstance(cases, list) or not cases:
                errors.append(f"{where}: verification cases must be a non-empty list")
            else:
                for c in cases:
                    check_text(c, f"{where}.verification.cases", errors, CASE)
                if len(set(map(str, cases))) != len(cases):
                    errors.append(f"{where}: duplicate verification case")
        check_status(r, where, errors)

    known = set(need_ids) | set(req_ids)
    for r in reqs:
        if isinstance(r, dict) and isinstance(r.get("parent"), str) and r["parent"] not in known:
            errors.append(f"{r.get('id')}: parent '{r['parent']}' is not a defined need or requirement (rule 5)")
    errors += chain_errors(reqs, set(need_ids))
    parents = {r.get("parent") for r in reqs if isinstance(r, dict)}
    for n in need_ids:
        if n not in parents:
            errors.append(f"{n}: no requirement traces to this stakeholder need (rule 8)")

    order = [r.get("section") for r in reqs if isinstance(r, dict)]
    collapsed = [s for i, s in enumerate(order) if i == 0 or s != order[i - 1]]
    if collapsed != [s for s in template_sections if s in collapsed] or len(collapsed) != len(set(collapsed)):
        errors.append("requirements are not grouped by section in template order")
    for s in template_sections:
        if s not in order:
            errors.append(f"template section {s} has no requirements")
    return errors, needs, reqs


def chain_errors(reqs, need_ids):
    """Rule 9: every requirement's chain of parents ends at a
    stakeholder need. A chain that revisits a requirement (a cycle, a
    requirement its own parent among them) never does, and `trace` would
    leave the requirements on it out of the matrix. A parent that is no
    need or requirement is rule 5's error, not repeated here."""
    parent = {r["id"]: r.get("parent") for r in reqs if isinstance(r, dict) and isinstance(r.get("id"), str)}
    errors = []
    for rid in parent:
        seen = [rid]
        node = parent[rid]
        while isinstance(node, str) and node in parent:
            if node in seen:
                loop = " -> ".join(seen[seen.index(node):] + [node])
                errors.append(f"{rid}: its chain of parents does not reach a stakeholder need: {loop} is a cycle (rule 9)")
                break
            seen.append(node)
            node = parent[node]
    return errors


def status_of(r):
    return r.get("status", "proposed")


def check_status(r, where, errors):
    """Status rules in TOR §0.4."""
    status = status_of(r)
    if status not in STATUSES:
        errors.append(f"{where}: status must be one of {', '.join(STATUSES)}")
        return
    record = r.get("verified")
    if status == "verified":
        if check_mapping(record, VERIFIED_KEYS, f"{where}.verified", errors):
            check_text(record.get("reviewer"), f"{where}.verified.reviewer", errors)
            if check_text(record.get("date"), f"{where}.verified.date", errors, DATE) and not calendar_date(record["date"]):
                errors.append(f"{where}.verified.date: '{record['date']}' is not a calendar date")
            if check_text(record.get("evidence"), f"{where}.verified.evidence", errors) and not EVIDENCE.search(
                record["evidence"]
            ):
                errors.append(
                    f"{where}.verified.evidence: must name a pull request (#n) and a full commit hash (§0.4)"
                )
    elif record is not None:
        errors.append(f"{where}: has a `verified` record but status is {status}")
    v = r.get("verification")
    # An identifier that is not a string is reported by its own check.
    if status == "proposed" or not isinstance(v, dict) or v.get("method") != "test" or not isinstance(r.get("id"), str):
        return
    for case in v.get("cases") or []:
        if not isinstance(case, str) or "/" not in case:
            continue
        result, detail = case_status(r["id"], case)
        if result != "ok":
            errors.append(f"{where}: status is {status} but verification case {case} is {result}: {detail}")


def template_lines():
    return TEMPLATE_PATH.read_text(encoding="utf-8").splitlines()


def template_sections(lines):
    return [m.group(2) for line in lines if (m := PLACEHOLDER.match(line)) and m.group(2)]


def wrap(text):
    lines = textwrap.wrap(text, width=WIDTH, break_on_hyphens=False, break_long_words=False)
    for line in lines[1:]:
        if MARKDOWN_BLOCK_START.match(line):
            raise ValueError(f"wrapped line would render as Markdown structure: {line!r}")
    return lines


def render_requirement(r):
    out = wrap(f"{r['id']}: {r['statement']}")
    if "detail" in r:
        out += ["", *r["detail"].splitlines()]
    out += [""]
    out += wrap(f"Rationale: {r['rationale']}")
    out += [f"Parent: {r['parent']}"]
    v = r["verification"]
    out += [f"Verification: {v['method']} — {', '.join(v['cases'])}"]
    out += [f"Status: {status_of(r)}"]
    if "verified" in r:
        rec = r["verified"]
        out += wrap(f"Verified: {rec['reviewer']}, {rec['date']}, {rec['evidence']}")
    out += ["", "---", ""]
    return out


def render(needs, reqs, lines):
    out = [GENERATED_NOTE, ""]
    for line in lines:
        m = PLACEHOLDER.match(line)
        if not m:
            out.append(line)
        elif m.group(1) == "needs":
            out += [f"| {cell(n['id'])} | {cell(n['text'])} | {cell(n['reference'])} |" for n in needs]
        else:
            for r in reqs:
                if r["section"] == m.group(2):
                    out += render_requirement(r)
    return "\n".join(out) + "\n"


def lint_or_exit():
    lines = template_lines()
    try:
        doc = load()
    except yaml.YAMLError as e:
        print(f"{YAML_PATH.relative_to(ROOT)}: {e}")
        sys.exit(1)
    errors, needs, reqs = validate(doc, template_sections(lines))
    for e in errors:
        print(e)
    by_status = {s: sum(status_of(r) == s for r in reqs if isinstance(r, dict)) for s in STATUSES}
    summary = ", ".join(f"{n} {s}" for s, n in by_status.items())
    print(f"{len(reqs)} requirements ({summary}), {len(needs)} stakeholder needs, {len(errors)} errors")
    if errors:
        sys.exit(1)
    return needs, reqs, lines


def cmd_lint(_):
    lint_or_exit()


def render_or_exit(needs, reqs, lines):
    """The rendered TOR, or the reason it cannot be rendered, reported as the
    lint reports an error rather than as a traceback."""
    try:
        return render(needs, reqs, lines)
    except ValueError as e:
        print(f"cannot render {TOR_PATH.relative_to(ROOT)}: {e}")
        sys.exit(1)


def cmd_render(_):
    needs, reqs, lines = lint_or_exit()
    TOR_PATH.write_text(render_or_exit(needs, reqs, lines), encoding="utf-8")
    print(f"wrote {TOR_PATH.relative_to(ROOT)}")


def cmd_check(_):
    needs, reqs, lines = lint_or_exit()
    expected = render_or_exit(needs, reqs, lines)
    actual = TOR_PATH.read_text(encoding="utf-8") if TOR_PATH.exists() else ""
    if actual != expected:
        print(f"{TOR_PATH.relative_to(ROOT)} is out of date: run scripts/tor.py render")
        sys.exit(1)
    print(f"{TOR_PATH.relative_to(ROOT)} is up to date")


def cmd_trace(_):
    needs, reqs, _ = lint_or_exit()
    children = {}
    for r in reqs:
        children.setdefault(r["parent"], []).append(r)

    def walk(node_id, depth):
        for r in children.get(node_id, []):
            v = r["verification"]
            print(f"{'  ' * depth}{r['id']}  {status_of(r):<11} [{v['method']}] {', '.join(v['cases'])}")
            walk(r["id"], depth + 1)

    for n in needs:
        print(f"{n['id']}  {n['reference']}")
        walk(n["id"], 1)


TESTS_DIR = ROOT / "crates" / "monarch-vv" / "tests"


def case_status(req_id, case, compiled=None):
    """('ok' | 'missing' | 'wrong', detail) for one verification case. With
    `compiled`, the inventory of the compiled suite (`inventory`), a test is
    present when the build registers it; without, when the source defines it,
    which no `#[cfg]` is evaluated for."""
    group, name = case.split("/", 1)
    # A compile-fail case is a fixture its driver test runs: without the
    # driver registered in the build, nothing exercises it.
    if group == "compile_fail" and compiled is not None and "compile_fail" not in compiled.get("compile_fail", set()):
        return "missing", "the compile_fail driver test in the compiled compile_fail target"
    if group == "compile_fail":
        src = TESTS_DIR / "compile_fail" / f"{name}.rs"
        stderr = src.with_suffix(".stderr")
        if not src.exists() or not stderr.exists():
            return "missing", f"{src.relative_to(ROOT)} or its .stderr"
        if req_id not in stderr.read_text(encoding="utf-8"):
            return "wrong", f"{stderr.relative_to(ROOT)} does not cite {req_id}"
        return "ok", ""
    src = TESTS_DIR / f"{group}.rs"
    if compiled is not None:
        if name not in compiled.get(group, set()):
            return "missing", f"test {name} in the compiled {group} target"
        return "ok", ""
    # A test function: `#[test]` at the start of a line, then any other
    # attributes, then the function, in the source with its comments and
    # literals blanked, so that none of them can name a test that is not
    # there.
    if not src.exists() or not has_test(src.read_text(encoding="utf-8"), name):
        return "missing", f"#[test] fn {name} in {src.relative_to(ROOT)}"
    return "ok", ""


def has_test(source, name):
    """Whether Rust `source` defines the test function `name`."""
    # What follows the attribute on its line is blank once comments are, so
    # `#[test] // why` is the attribute alone.
    test = rf"(?m)^#\[test\][ \t]*\n(?:[ \t]*(?:#\[.*\])?[ \t]*\n)*(?:pub )?fn {re.escape(name)}\("
    return re.search(test, rust_code(source)) is not None


RAW_STRING = re.compile(r'(?:br|cr|r)(#*)"')


def rust_code(text):
    """Rust source with every comment and string, byte string, raw string,
    and character literal replaced by spaces, keeping line breaks, so the
    lines left are code. Comments nest; a lifetime is not a literal."""
    out = []
    i, n = 0, len(text)

    def blank(start, end):
        out.append(re.sub(r"[^\n]", " ", text[start:end]))

    while i < n:
        c = text[i]
        ident_before = i > 0 and (text[i - 1].isalnum() or text[i - 1] == "_")
        if text.startswith("//", i):
            end = text.find("\n", i)
            end = n if end < 0 else end
            blank(i, end)
            i = end
        elif text.startswith("/*", i):
            depth, j = 0, i
            while j < n:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                    if depth == 0:
                        break
                else:
                    j += 1
            blank(i, j)
            i = j
        elif not ident_before and (m := RAW_STRING.match(text, i)):
            close = '"' + m.group(1)
            end = text.find(close, m.end())
            end = n if end < 0 else end + len(close)
            blank(i, end)
            i = end
        elif c == '"' or (not ident_before and text.startswith(('b"', 'c"'), i)):
            j = i + (1 if c == '"' else 2)
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i, min(j + 1, n))
            i = j + 1
        elif c == "'" or (not ident_before and text.startswith("b'", i)):
            j = i + (1 if c == "'" else 2)
            m = re.compile(r"(?:\\(?:u\{[0-9a-fA-F]*\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'").match(text, j)
            if m:
                blank(i, m.end())
                i = m.end()
            else:
                # a lifetime or label
                out.append(text[i:j])
                i = j
        else:
            out.append(c)
            i += 1
    return "".join(out)


def inventory():
    """{target: test names} of the V&V suite as compiled for this platform:
    what libtest registers, after every `#[cfg]`."""
    built = subprocess.run(
        ["cargo", "test", "-p", "monarch-vv", "--no-run", "--message-format=json"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if built.returncode != 0:
        print(f"cannot build the V&V suite:\n{built.stderr[-3000:]}")
        sys.exit(1)
    names = {}
    for line in built.stdout.splitlines():
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        target = msg.get("target") or {}
        if msg.get("reason") != "compiler-artifact" or target.get("kind") != ["test"] or not msg.get("executable"):
            continue
        listed = subprocess.run(
            [msg["executable"], "--list", "--format", "terse"],
            cwd=TESTS_DIR.parent,
            capture_output=True,
            text=True,
        )
        if listed.returncode != 0:
            print(f"cannot list the tests of {target['name']}:\n{listed.stderr[-2000:]}")
            sys.exit(1)
        names[target["name"]] = {l[: -len(": test")] for l in listed.stdout.splitlines() if l.endswith(": test")}
    return names


def cmd_cases(_):
    """The verification cases against the compiled suite: the authority on
    which exist on this platform. The lint's check of the source is the
    quick one, which a `#[cfg]` can mislead."""
    _, reqs, _ = lint_or_exit()
    compiled = inventory()
    counts = {"ok": 0, "missing": 0, "wrong": 0}
    complete = total = 0
    for r in reqs:
        v = r["verification"]
        if v["method"] != "test":
            continue
        total += 1
        statuses = [(c, *case_status(r["id"], c, compiled)) for c in v["cases"]]
        for case, status, detail in statuses:
            counts[status] += 1
            if status != "ok":
                print(f"{status.upper():7} {r['id']}  {case}: {detail}")
        complete += all(s == "ok" for _, s, _ in statuses)
    print(
        f"{counts['ok']} cases present, {counts['missing']} missing, "
        f"{counts['wrong']} citing the wrong requirement; "
        f"{complete} of {total} test-verified requirements fully covered"
    )
    if counts["wrong"] or counts["missing"]:
        sys.exit(1)


def cmd_status(_):
    _, reqs, _ = lint_or_exit()
    section = None
    for r in reqs:
        if r["section"] != section:
            section = r["section"]
            print(f"\n§{section}")
        line = f"  {r['id']}  {status_of(r)}"
        if "verified" in r:
            rec = r["verified"]
            line += f"  ({rec['reviewer']}, {rec['date']}, {rec['evidence']})"
        print(line)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    for name, fn in (
        ("lint", cmd_lint),
        ("render", cmd_render),
        ("check", cmd_check),
        ("trace", cmd_trace),
        ("cases", cmd_cases),
        ("status", cmd_status),
    ):
        sub.add_parser(name).set_defaults(fn=fn)
    args = parser.parse_args()
    args.fn(args)


if __name__ == "__main__":
    main()
