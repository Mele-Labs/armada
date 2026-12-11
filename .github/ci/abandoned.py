#!/usr/bin/env python3
"""Says whether `native` runs once more, as `again=true` or `again=false` for $GITHUB_OUTPUT.

    abandoned.py jobs.json annotations.json queue-runs.json

GitHub cancels a `macos-15` job it found no runner for about 15 minutes after it was queued, with
no step run, no runner named, and the annotation `The job was not acquired by Runner of type hosted
even after multiple attempts`. Only that job runs again, and only once: a job cancelled any other
way, or a queue run a rebuilt group has replaced, does not.
docs/practices/ci.md, *A native job GitHub never starts runs once more*.

`RUN_ID` is this run's id and `QUEUED_PR` the pull request a queue run tests, empty otherwise.
"""
import json
import os
import sys

from queued_pr import queued_pr

NOT_ACQUIRED = "was not acquired by Runner"


def abandoned(job, annotations):
    """GitHub gave up finding the job a runner, as opposed to anything else cancelling it."""
    return (
        job.get("conclusion") == "cancelled"
        and not job.get("steps")
        and not job.get("runner_name")
        and any(NOT_ACQUIRED in (note.get("message") or "") for note in annotations)
    )


def superseded(runs, run_id, pr):
    """A newer queue run of the same pull request, whose own `native` the retry would cancel."""
    return bool(pr) and any(
        run["databaseId"] > run_id and queued_pr(run.get("headBranch") or "") == pr for run in runs
    )


def again(jobs, annotations, runs, run_id, pr, name="native"):
    job = next((job for job in jobs if job.get("name") == name), None)
    if job is None:
        return False, f"no job named {name} in this run"
    if not abandoned(job, annotations):
        return False, f"{name} ended {job.get('conclusion')}, not abandoned for want of a runner"
    if superseded(runs, run_id, pr):
        return False, f"a newer queue run of #{pr} runs {name} itself"
    return True, f"GitHub found {name} no runner, so it runs once more"


def main():
    jobs, annotations, runs = (json.load(open(path)) for path in sys.argv[1:4])
    answer, why = again(jobs, annotations, runs, int(os.environ["RUN_ID"]), os.environ.get("QUEUED_PR", ""))
    print(f"ABANDONED {why}", file=sys.stderr)
    print(f"again={'true' if answer else 'false'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
