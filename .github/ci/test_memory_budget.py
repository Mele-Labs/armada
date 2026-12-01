"""Tests for memory_budget.py: python3 .github/ci/test_memory_budget.py"""

import io
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

sys.path.insert(0, os.path.dirname(__file__))
import memory_budget  # noqa: E402

LOG = (
    "fleet lib\t3145728\t\n"
    "fleet lib\t2097152\t\n"
    "fleet test session\t1048576\t\n"
    "xtask bin\t524288\t\n"
)
BUDGETS = '[linux]\n"fleet lib" = 3.5\n"fleet test session" = 1.0\n"fleet-router lib" = 6.0\n'


def run(log, budgets, platform="linux"):
    with tempfile.TemporaryDirectory() as d:
        log_path, budgets_path = os.path.join(d, "peaks.tsv"), os.path.join(d, "budgets.toml")
        if log is not None:
            with open(log_path, "w") as f:
                f.write(log)
        with open(budgets_path, "w") as f:
            f.write(budgets)
        out = io.StringIO()
        with redirect_stdout(out):
            code = memory_budget.main(["", log_path, budgets_path, platform])
        return code, out.getvalue()


class MemoryBudget(unittest.TestCase):
    def test_a_unit_over_its_budget_fails_naming_the_unit_and_its_peak(self):
        code, out = run(LOG, BUDGETS)
        self.assertEqual(code, 1)
        self.assertIn("::error title=Memory budget::fleet test session peaked at 1.07 GB, over its budget of 1.00 GB", out)

    def test_every_unit_under_its_budget_passes(self):
        code, out = run(LOG, BUDGETS.replace("= 1.0\n", "= 1.1\n"))
        self.assertEqual(code, 0)
        self.assertNotIn("::error", out)

    def test_a_unit_keeps_its_highest_peak(self):
        self.assertAlmostEqual(memory_budget.read_peaks(LOG, "linux")["fleet lib"], 3.221225472)

    def test_a_unit_with_no_budget_is_printed_and_never_fails(self):
        code, out = run("xtask bin\t9999999\t\n", BUDGETS)
        self.assertEqual(code, 0)
        self.assertIn("PEAK xtask bin: 10.24 GB, budget none", out)

    def test_a_budgeted_unit_not_compiled_is_skipped(self):
        code, out = run("fleet lib\t1048576\t\n", BUDGETS)
        self.assertEqual(code, 0)
        self.assertNotIn("fleet-router", out)

    def test_no_log_passes(self):
        code, out = run(None, BUDGETS)
        self.assertEqual(code, 0)
        self.assertIn("PEAK none", out)

    def test_macos_reads_the_footprint_against_its_own_budgets(self):
        log = "bridge-native bin\t2097152\t5242880\n"
        budgets = '[linux]\n"bridge-native bin" = 9.0\n[macos]\n"bridge-native bin" = 4.0\n'
        code, out = run(log, budgets, "macos")
        self.assertEqual(code, 1)
        self.assertIn("bridge-native bin peaked at 5.37 GB, over its budget of 4.00 GB", out)
        self.assertIn("PEAK bridge-native bin: 5.37 GB (resident 2.15 GB), budget 4.00 GB", out)


if __name__ == "__main__":
    unittest.main()
