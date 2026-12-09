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
                voyage = call(directory, "create", project="Chariot", brief="Share the setup guide")["ok"]["voyage"]
                for task in ["Draft the guide", "Verify both links"]:
                    call(directory, "propose", voyage=voyage, task=task, acceptance=["Both links open the same guide"],
                         scope=["docs/"], inputs=["fixture://guide/revision/1"])
                assert "error" in call(directory, "approve", voyage=voyage, revision=1)
                assert "error" in call(directory, "worker-brief", voyage=voyage)
                reviewed = call(directory, "status", voyage=voyage)["ok"]["plan"]
                assert reviewed["acceptance"] == ["Both links open the same guide"]
                assert call(directory, "rename", voyage=voyage, title="Project guides")["ok"]["voyage"] == voyage
                assert call(directory, "pause", voyage=voyage)["ok"]["paused"]
                receipt = call(directory, "approve", voyage=voyage, revision=2)["ok"]
                assert "error" in call(directory, "claim", voyage=voyage, worker="Claude", version=0)
                assert not call(directory, "resume", voyage=voyage)["ok"]["paused"]
                assert "ok" in call(directory, "claim", voyage=voyage, worker="Claude", version=0)
                assert "error" in call(directory, "claim", voyage=voyage, worker="Codex", version=0)
                saved = call(directory, "checkpoint", voyage=voyage, worker="Claude", version=1,
                             note="Check running", evidence="fixture://checks/42")["ok"]
                prs = [{"pr": f"app#{n}", "requires": []} for n in range(41, 51)]
                prs[1]["requires"] = [{"pr": "app#41", "kind": "deployed", "environment": "staging"}]
                prs[2]["requires"] = [{"pr": "app#42", "kind": "merged"}]
                assert "ok" in call(directory, "landing-configure", voyage=voyage, prs=prs)
                def observe(**fact):
                    return call(directory, "landing-observe", voyage=voyage, pr="app#41", **fact)["ok"]
                observe(id="merge", kind="merged", commit="abc")
                observe(id="unrelated", kind="deployment", commit="xyz", environment="staging", result="passed")
                target = dict(voyage=voyage, pr="app#41", commit="abc", environment="staging")
                rpc = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                       "params": {"name": "watch_start", "arguments": target}}
                adapter = Path(__file__).with_name("watch_mcp.py")
                response = subprocess.run([sys.executable, adapter, directory], input=json.dumps(rpc) + "\n",
                                          text=True, capture_output=True, check=True)
                contract = call(directory, "watch-contract")["ok"]
                discovery = subprocess.run([sys.executable, adapter, directory],
                                           input=json.dumps({**rpc, "method": "tools/list"}) + "\n",
                                           text=True, capture_output=True, check=True)
                tools = json.loads(discovery.stdout)["result"]["tools"]
                assert contract["version"] == 1
                assert [tool for tool in tools if tool["name"].startswith("watch_")] == [{"name": name.replace("-", "_"), **spec}
                                 for name, spec in contract["operations"].items()]
                tracked = json.loads(response.stdout)["result"]["structuredContent"]
                assert tracked["state"] == "waiting"
                held = observe(id="failed", kind="deployment", commit="abc", environment="staging", result="failed")
                assert held[1]["state"] == "waiting" and held[3]["state"] == "dependencies met"
                child = subprocess.run([sys.executable, "-c", "import os; print(os.getpid())"],
                                       text=True, capture_output=True, check=True)
                for kind, detail in [("process", "exited 0"), ("log", child.stdout.strip())]:
                    assert "ok" in call(directory, "report-runtime", voyage=voyage, worker="Claude",
                                        kind=kind, source=child.stdout.strip(), detail=detail)
                watch = dict(project="Armada", post="Cleanup", kind="armada.bug", crew="Carpenter")
                assert "ok" in call(directory, "post-start", **watch)
                assert "ok" in call(directory, "post-stop", project="Armada", post="Cleanup")
                report = dict(voyage=voyage, request="retry-key", summary="Fleet lost its window connection")
                report_receipt = call(directory, "report_armada_issue", **report)["ok"]
                assert call(directory, "post-queue", project="Armada", post="Cleanup")["ok"] == []
                call(directory, "pause", voyage=voyage)
                snapshot = call(directory, "debug", voyage=voyage)["ok"]
                assert snapshot["watches"] == [{**tracked, "provider": "external", "next_read_unix": None,
                                                 "last_provider_error": None}]
                assert snapshot["landing"] == held and len(snapshot["plans"]) == 2
                events = call(directory, "events", voyage=voyage)["ok"]
            else:
                assert call(directory, "approve", voyage=voyage, revision=2)["ok"] == receipt
                assert call(directory, "status", voyage=voyage)["ok"]["assignment"] == receipt
                assert [e["kind"] for e in events].count("assignment.queued") == 1
                assert call(directory, "events", voyage=voyage)["ok"] == events
                assert call(directory, "events", voyage=voyage, after=events[-2]["position"])["ok"] == events[-1:]
                assert call(directory, "status", voyage=voyage)["ok"]["checkpoint"] == saved
                assert call(directory, "debug", voyage=voyage)["ok"] == snapshot
                records = call(directory, "debug-runtime", voyage=voyage, through=snapshot["runtime"]["through"])["ok"]
                assert [r["payload"]["kind"] for r in records] == ["process", "log"]
                other = call(directory, "create", project="Independent", brief="Separate voyage")["ok"]["voyage"]
                directory_page = call(directory, "voyage-list", project="Chariot")["ok"]
                assert directory_page == {"voyages": [{"voyage": voyage, "title": "Project guides", "paused": True}], "next": None}
                assert "error" in call(directory, "voyage-list", project="Chariot", before=other)
                assert call(directory, "debug", voyage=other)["ok"]["watches"] == []
                assert call(directory, "debug-runtime", voyage=other)["ok"] == []
                assert snapshot["paused"] and snapshot["title"] == "Project guides"
                assert "error" in call(directory, "handoff", voyage=voyage, version=2, worker="Claude", to="Codex")
                call(directory, "resume", voyage=voyage)
                transfer = call(directory, "handoff", voyage=voyage, version=2, worker="Claude", to="Codex")["ok"]
                brief = call(directory, "worker-brief", voyage=voyage)["ok"]
                assert brief["instructions"] == reviewed and brief["assignment"] == receipt
                assert brief["resume"] == transfer
                assert transfer == {**saved, "version": 3, "worker": "Codex"}
                assert "error" in call(directory, "checkpoint", voyage=voyage, worker="Claude", version=3,
                                       note="Late update", evidence="fixture://checks/41")
                assert call(directory, "status", voyage=voyage)["ok"]["checkpoint"] == transfer
                assert call(directory, "landing-status", voyage=voyage)["ok"] == held
                success = dict(id="success", kind="deployment", commit="abc", environment="staging", result="passed")
                assert call(directory, "watch-start", **target)["ok"] == tracked
                cancelled = call(directory, "watch-start", **{**target, "environment": "production"})["ok"]
                scope = {"voyage": voyage, "watch": cancelled["watch"]}
                stopped = call(directory, "watch-stop", **scope)["ok"]
                assert stopped == {**cancelled, "state": "stopped"}
                assert call(directory, "watch-stop", **scope)["ok"] == stopped
                late = {**scope, "pr": target["pr"], "commit": "abc", "environment": "production",
                        "id": "in-flight-at-stop", "result": "passed"}
                assert call(directory, "watch-observe", **late)["ok"] == stopped
                assert call(directory, "landing-status", voyage=voyage)["ok"] == held
                delivery = {**target, "watch": tracked["watch"], "id": "success", "result": "passed"}
                for changed in ({"commit": "other"}, {"environment": "production"}, {"pr": "app#42"}):
                    assert "error" in call(directory, "watch-observe", **{**delivery, **changed})
                assert call(directory, "landing-status", voyage=voyage)["ok"] == held
                completed = call(directory, "watch-observe", **delivery)["ok"]
                assert call(directory, "watch-observe", **delivery)["ok"] == completed
                assert "error" in call(directory, "watch-observe", **{**delivery, "result": "failed"})
                released = call(directory, "landing-status", voyage=voyage)["ok"]
                assert released[1]["state"] == "dependencies met" and released[2]["state"] == "waiting"
                assert observe(**success) == released
                history = call(directory, "events", voyage=voyage)["ok"]
                reading = call(directory, "watch-get", voyage=voyage, watch=tracked["watch"])["ok"]
                via_flags = subprocess.run([sys.executable, fleet, directory, "watch-get", "--voyage", voyage,
                                            "--watch", tracked["watch"]], stdin=subprocess.DEVNULL, text=True,
                                           capture_output=True, check=True)
                assert json.loads(via_flags.stdout)["ok"] == reading
                assert reading == {**tracked, "state": "passed", "evidence": "success"}
                assert call(directory, "debug", voyage=voyage)["ok"]["watches"][0]["evidence"] == reading["evidence"]
                assert sum(e["kind"] == "watch.stopped" for e in history) == 1
                completions = [e for e in history if e["kind"] == "watch.finished"]
                assert [e["payload"] for e in completions] == [reading]
                matches = [e["payload"] for e in history if e["kind"] == "landing.observed"
                           and e["payload"]["id"] == reading["evidence"]]
                assert matches == [{**success, "pr": target["pr"]}]
                assert sum(e["kind"] == "landing.dependencies-met" for e in history) == 1
                assert call(directory, "report_armada_issue", **report)["ok"] == report_receipt
                assert "ok" in call(directory, "post-start", **watch)
                queue = call(directory, "post-queue", project="Armada", post="Cleanup")["ok"]
                assert len(queue) == 1 and queue[0]["delivery"] == report_receipt["receipt"]
                assert queue[0]["crew"] == "Carpenter" and voyage not in json.dumps(queue)
                assert call(directory, "post-queue", project="Chariot", post="Cleanup")["ok"] == []
        finally:
            daemon.kill()
            daemon.wait()
print("PASS: stale approval rejected; one queued assignment and stable receipt across restart; ordered replay resumes at cursor.")
print("PASS: competing claim rejected; checkpoint and evidence survive restart and transfer; stale worker update rejected.")
print("PASS: ten-PR queue preserves deployment holds across restart and releases the dependent PR once.")
print("PASS: one Fleet delivers a destination-free report to a project-owned Post once after restart.")
print("PASS: MCP starts a deploy watch; CLI reads its stable ID after restart; duplicate deployment emits one completion.")
