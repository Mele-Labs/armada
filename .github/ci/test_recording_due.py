"""Self-test for the test_map job's step "Recorded in the last day" in checks.yml.
Run: python3 -m unittest discover -s .github/ci

The step runs before the checkout, so it stays inline in the workflow. This runs its script as
written, with `gh` and `date` stood in for, against one earlier push's test_map job."""
import json
import os
import pathlib
import stat
import subprocess
import tempfile
import textwrap
import unittest

WORKFLOW = pathlib.Path(__file__).resolve().parents[1] / "workflows" / "checks.yml"


def the_step_script():
    lines = WORKFLOW.read_text().splitlines()
    at = next(i for i, line in enumerate(lines) if line.strip() == "- name: Recorded in the last day")
    run = next(i for i in range(at, len(lines)) if lines[i].strip() == "run: |")
    body = []
    for line in lines[run + 1:]:
        if line.strip() and not line.startswith(" " * 10):
            break
        body.append(line)
    return textwrap.dedent("\n".join(body))


def stub(folder, name, script):
    path = folder / name
    path.write_text("#!/bin/bash\n" + script)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


def decides(job):
    """What the step writes for this push when the one earlier push's test_map job is `job`."""
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        (tmp / "jobs.json").write_text(json.dumps({"jobs": [job]}))
        stub(tmp, "date", 'echo 2026-12-06T00:00:00Z\n')
        stub(tmp, "gh", textwrap.dedent(f"""\
            if [ "$2" = list ]; then echo 100; exit 0; fi
            jq_filter=""
            while [ $# -gt 0 ]; do [ "$1" = --jq ] && jq_filter=$2; shift; done
            jq -r "$jq_filter" {tmp / "jobs.json"}
            """))
        output = tmp / "output"
        output.write_text("")
        env = dict(os.environ, PATH=f"{tmp}:{os.environ['PATH']}", GITHUB_OUTPUT=str(output),
                   GITHUB_RUN_ID="200", GITHUB_REPOSITORY="Mele-Labs/armada", GH_TOKEN="")
        subprocess.run(["bash", "-e", "-c", the_step_script()], env=env, check=True, capture_output=True)
        return output.read_text().strip()


def test_map(status, step_status, step_conclusion=None):
    return {"name": "test_map", "status": status,
            "steps": [{"name": "Record the laps", "status": step_status, "conclusion": step_conclusion}]}


class RecordedInTheLastDay(unittest.TestCase):
    def test_a_recording_that_passed_skips_this_push(self):
        self.assertEqual(decides(test_map("completed", "completed", "success")), "record=false")

    def test_a_recording_still_running_skips_this_push(self):
        self.assertEqual(decides(test_map("in_progress", "in_progress")), "record=false")

    def test_a_recording_that_failed_records_again(self):
        self.assertEqual(decides(test_map("completed", "completed", "failure")), "record=true")

    def test_a_recording_whose_runner_died_records_again(self):
        # armada-wos9: the runner died mid-recording, the job ended, and its step was left in_progress.
        self.assertEqual(decides(test_map("completed", "in_progress")), "record=true")


if __name__ == "__main__":
    unittest.main()
