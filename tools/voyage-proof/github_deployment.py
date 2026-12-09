"""Read GitHub deployment evidence once for a Voyage watch. Invoke again to refresh."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import urlencode


def pages(endpoint):
    response = subprocess.check_output(
        ["gh", "api", "--method", "GET", "--paginate", "--slurp", endpoint], text=True)
    for page in json.loads(response):
        yield from page


def observations(target, read=pages):
    pr = re.fullmatch(r"([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)#[1-9][0-9]*", target["pr"])
    if not pr or any(part in (".", "..") for part in pr[1].split("/")):
        raise ValueError("GitHub deployment watches need an owner/repository#number PR")
    base = f"repos/{pr[1]}/deployments"
    filters = urlencode({"sha": target["commit"], "environment": target["environment"], "per_page": 100})
    for deployment in read(f"{base}?{filters}"):
        if deployment["sha"] != target["commit"] or deployment["environment"] != target["environment"]:
            continue
        endpoint = f"{base}/{int(deployment['id'])}/statuses"
        for status in read(f"{endpoint}?per_page=100"):
            outcome = {"success": "passed", "failure": "failed", "error": "failed"}.get(status["state"])
            if outcome and status.get("environment", deployment["environment"]) == target["environment"]:
                yield {"id": f"https://api.github.com/{endpoint}/{int(status['id'])}", "result": outcome}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--voyage", required=True)
    parser.add_argument("--watch", required=True)
    args = parser.parse_args()
    fleet = Path(__file__).with_name("fleet.py")

    def call(operation, **fields):
        request = {"voyage": args.voyage, "watch": args.watch, **fields}
        reply = subprocess.run([sys.executable, fleet, args.directory, operation],
                               input=json.dumps(request), text=True, capture_output=True)
        data = json.loads(reply.stdout)
        if "error" in data:
            raise ValueError(data["error"])
        return data["ok"]

    target = call("watch-get")
    if target["state"] == "waiting":
        for observation in observations(target):
            target = call("watch-observe", **{k: target[k] for k in ("pr", "commit", "environment")},
                          **observation)
            if target["state"] == "passed":
                break
    print(json.dumps(target))


if __name__ == "__main__":
    main()
