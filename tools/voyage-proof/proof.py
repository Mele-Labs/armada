"""Drive the real proof socket through independent CLI processes and a daemon restart."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

fleet = str(Path(__file__).with_name("fleet.py"))


def call(directory, operation, **fields):
    result = subprocess.run([sys.executable, fleet, directory, operation],
                            input=json.dumps(fields), text=True, capture_output=True)
    return json.loads(result.stdout)


with tempfile.TemporaryDirectory(dir="/tmp") as directory:
    for attempt in range(2):
        daemon = subprocess.Popen([sys.executable, fleet, directory, "serve"])
        try:
            for _ in range(100):
                try:
                    call(directory, "status", voyage="probe")
                    break
                except json.JSONDecodeError:
                    time.sleep(0.02)
            if attempt == 0:
                voyage = call(directory, "create", brief="Share the setup guide")["ok"]["voyage"]
                for task in ["Draft the guide", "Verify both links"]:
                    call(directory, "propose", voyage=voyage, task=task, acceptance=["Both links open the same guide"],
                         scope=["docs/"], inputs=["fixture://guide/revision/1"])
                assert "error" in call(directory, "approve", voyage=voyage, revision=1)
                assert "error" in call(directory, "worker-brief", voyage=voyage)
                reviewed = call(directory, "status", voyage=voyage)["ok"]["plan"]
                assert reviewed["acceptance"] == ["Both links open the same guide"]
                receipt = call(directory, "approve", voyage=voyage, revision=2)["ok"]
                assert "ok" in call(directory, "claim", voyage=voyage, worker="Claude", version=0)
                assert "error" in call(directory, "claim", voyage=voyage, worker="Codex", version=0)
                saved = call(directory, "checkpoint", voyage=voyage, worker="Claude", version=1,
                             note="Check running", evidence="fixture://checks/42")["ok"]
                events = call(directory, "events", voyage=voyage)["ok"]
            else:
                assert call(directory, "approve", voyage=voyage, revision=2)["ok"] == receipt
                assert call(directory, "status", voyage=voyage)["ok"]["assignment"] == receipt
                assert [e["kind"] for e in events].count("assignment.queued") == 1
                assert call(directory, "events", voyage=voyage)["ok"] == events
                assert call(directory, "events", voyage=voyage, after=events[-2]["position"])["ok"] == events[-1:]
                assert call(directory, "status", voyage=voyage)["ok"]["checkpoint"] == saved
                transfer = call(directory, "handoff", voyage=voyage, version=2, worker="Claude", to="Codex")["ok"]
                brief = call(directory, "worker-brief", voyage=voyage)["ok"]
                assert brief["instructions"] == reviewed and brief["assignment"] == receipt
                assert brief["resume"] == transfer
                assert transfer == {**saved, "version": 3, "worker": "Codex"}
                assert "error" in call(directory, "checkpoint", voyage=voyage, worker="Claude", version=3,
                                       note="Late update", evidence="fixture://checks/41")
                assert call(directory, "status", voyage=voyage)["ok"]["checkpoint"] == transfer
        finally:
            daemon.kill()
            daemon.wait()
print("PASS: stale approval rejected; one queued assignment and stable receipt across restart; ordered replay resumes at cursor.")
print("PASS: competing claim rejected; checkpoint and evidence survive restart and transfer; stale worker update rejected.")
