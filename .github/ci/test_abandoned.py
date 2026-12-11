"""Self-test for abandoned.py. Run: python3 -m unittest discover -s .github/ci"""
import unittest

from abandoned import again

# Job 149647038935, run 48685392761, 11 Dec 2026: cancelled 15 minutes after it was queued.
NO_RUNNER = {"name": "native", "conclusion": "cancelled", "steps": [], "runner_name": ""}
NOT_ACQUIRED = [
    {"annotation_level": "failure", "message": "The job was not acquired by Runner of type hosted even after multiple attempts"},
    {"annotation_level": "notice", "message": "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times."},
]
CANCELLED_BY_GROUP = [
    {"annotation_level": "failure", "message": "Canceling since a higher priority waiting request for native-queue-4575 exists"},
]
RUN = 48685392761


def queue_run(run_id, pr):
    return {"databaseId": run_id, "headBranch": f"gh-readonly-queue/main/pr-{pr}-86f154456bc5370a7e962f8c7dcd2e13c730d34d"}


class Deciding(unittest.TestCase):
    def test_a_job_github_found_no_runner_runs_again(self):
        self.assertTrue(again([NO_RUNNER], NOT_ACQUIRED, [], RUN, "")[0])

    def test_a_queue_run_nothing_replaced_runs_it_again(self):
        runs = [queue_run(RUN, "4575"), queue_run(RUN - 5, "4575"), queue_run(RUN + 9, "4571")]
        self.assertTrue(again([NO_RUNNER], NOT_ACQUIRED, runs, RUN, "4575")[0])

    def test_a_rebuilt_group_keeps_the_newer_runs_native(self):
        runs = [queue_run(RUN, "4575"), queue_run(RUN + 1, "4575")]
        self.assertFalse(again([NO_RUNNER], NOT_ACQUIRED, runs, RUN, "4575")[0])

    def test_a_job_its_concurrency_group_cancelled_does_not(self):
        self.assertFalse(again([NO_RUNNER], CANCELLED_BY_GROUP, [], RUN, "")[0])

    def test_a_job_cancelled_after_it_started_does_not(self):
        started = dict(NO_RUNNER, steps=[{"name": "Set up job", "conclusion": "success"}], runner_name="GitHub Actions 1001")
        self.assertFalse(again([started], NOT_ACQUIRED, [], RUN, "")[0])

    def test_a_failed_job_does_not(self):
        self.assertFalse(again([dict(NO_RUNNER, conclusion="failure")], NOT_ACQUIRED, [], RUN, "")[0])

    def test_a_run_with_no_native_job_does_not(self):
        self.assertFalse(again([dict(NO_RUNNER, name="native again")], NOT_ACQUIRED, [], RUN, "")[0])


if __name__ == "__main__":
    unittest.main()
