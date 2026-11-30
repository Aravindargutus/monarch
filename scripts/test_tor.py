#!/usr/bin/env python3
"""Self-test of scripts/tor.py's lint rules and rendering.

Run: .venv/bin/python -I scripts/test_tor.py
"""
import copy
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("tor", Path(__file__).with_name("tor.py"))
tor = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tor)


def lint(mutate):
    """The lint's errors for the real TOR after `mutate(doc)`."""
    doc = copy.deepcopy(tor.load())
    mutate(doc)
    errors, _, _ = tor.validate(doc, tor.template_sections(tor.template_lines()))
    return errors


def req(doc, rid):
    return next(r for r in doc["requirements"] if r["id"] == rid)


class Lint(unittest.TestCase):
    def test_the_real_tor_is_clean(self):
        self.assertEqual(lint(lambda d: None), [])

    def test_shall_is_counted_in_any_case(self):
        def two(doc):
            r = req(doc, "TOR-MON-010")
            r["statement"] = "Shall be. " + r["statement"]
        self.assertIn("TOR-MON-010: statement has 2 'shall' (rule 1)", lint(two))

    def test_a_cycle_of_parents_is_an_error(self):
        # the issue's reproduction: TOR-MON-020 and TOR-MON-021 parent each other
        def cycle(doc):
            req(doc, "TOR-MON-020")["parent"] = "TOR-MON-021"
            req(doc, "TOR-MON-021")["parent"] = "TOR-MON-020"
        errors = [e for e in lint(cycle) if "(rule 9)" in e]
        self.assertTrue(any(e.startswith("TOR-MON-020:") and "is a cycle" in e for e in errors), errors)
        self.assertTrue(any(e.startswith("TOR-MON-021:") for e in errors), errors)

    def test_a_requirement_its_own_parent_is_an_error(self):
        def self_parent(doc):
            req(doc, "TOR-MON-110")["parent"] = "TOR-MON-110"
        self.assertIn(
            "TOR-MON-110: its chain of parents does not reach a stakeholder need: TOR-MON-110 -> TOR-MON-110 is a cycle (rule 9)",
            lint(self_parent),
        )

    def test_a_chain_through_requirements_to_a_need_is_fine(self):
        def through(doc):
            req(doc, "TOR-MON-021")["parent"] = "TOR-MON-020"
        self.assertEqual([e for e in lint(through) if "(rule 9)" in e], [])


    def test_a_date_that_is_not_a_calendar_date_is_an_error(self):
        def february(doc):
            requirement = req(doc, "TOR-MON-010")
            requirement["status"] = "verified"
            requirement["verified"] = {
                "reviewer": "Example reviewer",
                "date": "2026-02-30",
                "evidence": "#1 " + "a" * 40,
            }
        self.assertIn("TOR-MON-010.verified.date: '2026-02-30' is not a calendar date", lint(february))

    def test_an_identifier_that_is_not_a_string_is_reported_not_raised(self):
        def number(doc):
            req(doc, "TOR-MON-010")["id"] = 10
        self.assertTrue(any("expected a string, got int" in e for e in lint(number)))


class Cases(unittest.TestCase):
    def test_only_a_test_function_is_a_case(self):
        self.assertEqual(tor.case_status("TOR-MON-272", "target/list_from_target")[0], "ok")
        # `image` is a helper of target.rs: a function, not a test
        self.assertIn("\nfn image() ", (tor.TESTS_DIR / "target.rs").read_text(encoding="utf-8"))
        self.assertEqual(tor.case_status("TOR-MON-272", "target/image")[0], "missing")


    def test_a_test_in_a_comment_or_literal_is_not_a_case(self):
        # lines that read as a test inside a comment or literal
        ghost = "#[test]\nfn ghost() {}\n"
        for hidden in [
            f"/* outer /* nested */\n{ghost}*/\n",
            f'const S: &str = r#"\n{ghost}"#;\n',
            f'const S: &str = "\n{ghost}";\n',
            "// #[test]\n// fn ghost() {}\n",
        ]:
            self.assertFalse(tor.has_test(hidden, "ghost"), hidden)
        self.assertTrue(tor.has_test(ghost, "ghost"))
        # attributes and doc comments may come between
        self.assertTrue(tor.has_test('#[test]\n/// why\n#[cfg(unix)]\nfn ghost() {}\n', "ghost"))
        # a comment after the attribute, which Rust accepts
        self.assertTrue(tor.has_test("#[test] // why\nfn ghost() {}\n", "ghost"))
        self.assertTrue(tor.has_test("#[test] /* why */\t\nfn ghost() {}\n", "ghost"))
        # a lifetime is not a character literal that swallows the test
        self.assertTrue(tor.has_test("fn f<'a>(_: &'a str) {}\n" + ghost, "ghost"))


    def test_a_compile_fail_case_needs_its_driver_compiled(self):
        # the fixture exists, but nothing runs it without the driver
        case = "compile_fail/unknown_parameter"
        self.assertEqual(tor.case_status("TOR-MON-010", case)[0], "ok")
        self.assertEqual(tor.case_status("TOR-MON-010", case, {})[0], "missing")
        self.assertEqual(tor.case_status("TOR-MON-010", case, {"compile_fail": {"compile_fail"}})[0], "ok")

    def test_the_compiled_inventory_decides_when_given(self):
        # a test the source defines but the build does not
        # register, as under #[cfg(any())], is missing
        self.assertEqual(tor.case_status("TOR-MON-272", "target/list_from_target")[0], "ok")
        self.assertEqual(tor.case_status("TOR-MON-272", "target/list_from_target", {"target": set()})[0], "missing")
        self.assertEqual(
            tor.case_status("TOR-MON-272", "target/list_from_target", {"target": {"list_from_target"}})[0], "ok"
        )


class Render(unittest.TestCase):
    def test_a_table_cell_keeps_its_row(self):
        self.assertEqual(tor.cell("a | b\nc"), "a \\| b c")

    def test_a_line_that_cannot_be_rendered_is_reported_not_raised(self):
        doc = copy.deepcopy(tor.load())
        # "Rationale: " and 61 characters fill the first 72-column line, so
        # the "-" starts the next, where it would render as a list item
        req(doc, "TOR-MON-010")["rationale"] = "x" * 61 + " - not a list"
        lines = tor.template_lines()
        _, needs, reqs = tor.validate(doc, tor.template_sections(lines))
        with self.assertRaises(SystemExit) as stop:
            tor.render_or_exit(needs, reqs, lines)
        self.assertEqual(stop.exception.code, 1)


if __name__ == "__main__":
    unittest.main()
