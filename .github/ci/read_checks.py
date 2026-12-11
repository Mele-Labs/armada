#!/usr/bin/env python3
"""Reads the jobs `ci` needs and passes when the Checks did.

    NEEDS='${{ toJSON(needs) }}' read_checks.py

The plan must have succeeded, so a change is never green because nothing was chosen. Every other
job passes when it succeeded or the plan skipped it. `native` may also have been cancelled, when
GitHub found it no runner and `native_again` passed in its place.
docs/practices/ci.md, *What `ci` is*.
"""
import json
import os
import sys

PASSED = ("success", "skipped")


def failures(needs):
    failed = []
    if needs.get("plan", {}).get("result") != "success":
        failed.append("plan")
    for name, job in needs.items():
        result = job.get("result")
        if name == "plan" or result in PASSED:
            continue
        if name == "native" and result == "cancelled" and needs.get("native_again", {}).get("result") == "success":
            continue
        failed.append(name)
    return failed


def main():
    needs = json.loads(os.environ["NEEDS"])
    for name, job in needs.items():
        print(f"{name} {job.get('result')}")
    failed = failures(needs)
    for name in failed:
        print(f"::error::{name} {needs.get(name, {}).get('result', 'missing')}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
