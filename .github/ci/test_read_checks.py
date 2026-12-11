"""Self-test for read_checks.py. Run: python3 -m unittest discover -s .github/ci"""
import unittest

from read_checks import failures


def needs(**results):
    base = {"plan": "success", "build": "success", "native": "skipped", "native_abandoned": "skipped", "native_again": "skipped"}
    base.update(results)
    return {name: {"result": result, "outputs": {}} for name, result in base.items()}


class Reading(unittest.TestCase):
    def test_passed_and_skipped_checks_pass(self):
        self.assertEqual(failures(needs()), [])
        self.assertEqual(failures(needs(native="success")), [])

    def test_a_failed_plan_fails_even_with_nothing_else_run(self):
        self.assertEqual(failures(needs(plan="failure", build="skipped")), ["plan"])

    def test_a_skipped_plan_fails(self):
        self.assertEqual(failures(needs(plan="skipped")), ["plan"])

    def test_a_failed_or_cancelled_check_fails(self):
        self.assertEqual(failures(needs(build="failure")), ["build"])
        self.assertEqual(failures(needs(build="cancelled")), ["build"])

    def test_an_abandoned_native_passes_when_its_second_run_did(self):
        self.assertEqual(failures(needs(native="cancelled", native_abandoned="success", native_again="success")), [])

    def test_an_abandoned_native_fails_when_its_second_run_did(self):
        self.assertEqual(
            failures(needs(native="cancelled", native_abandoned="success", native_again="failure")), ["native", "native_again"]
        )

    def test_a_cancelled_native_with_no_second_run_fails(self):
        self.assertEqual(failures(needs(native="cancelled", native_abandoned="success")), ["native"])

    def test_a_failed_native_is_not_excused_by_a_second_run(self):
        self.assertEqual(failures(needs(native="failure", native_again="success")), ["native"])

    def test_a_failed_read_of_the_abandon_fails(self):
        self.assertEqual(failures(needs(native="cancelled", native_abandoned="failure")), ["native", "native_abandoned"])


if __name__ == "__main__":
    unittest.main()
