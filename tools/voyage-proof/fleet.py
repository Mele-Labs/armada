"""Local Voyage proof. Serve a private directory or call an operation with JSON on stdin."""
import landing
import posts
import terminals
import watches
import voyage_directory
import watch_scheduler
import argparse
import fcntl
import json
import os
from pathlib import Path
import socket
import socketserver
import sqlite3
import sys
import uuid


def identifier():
    return str(uuid.uuid4())


SCHEMA = """
CREATE TABLE IF NOT EXISTS voyage (id TEXT PRIMARY KEY, brief TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS voyage_controls (voyage TEXT PRIMARY KEY, title TEXT NOT NULL, paused INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS voyage_project (voyage TEXT PRIMARY KEY, project TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS report_receipt (voyage TEXT, request TEXT, receipt TEXT UNIQUE, summary TEXT NOT NULL, PRIMARY KEY(voyage,request));
CREATE TABLE IF NOT EXISTS plan (voyage TEXT, revision INTEGER, task TEXT NOT NULL,
    PRIMARY KEY(voyage, revision));
CREATE TABLE IF NOT EXISTS assignment (voyage TEXT PRIMARY KEY, revision INTEGER,
    id TEXT UNIQUE, receipt TEXT UNIQUE);
CREATE TABLE IF NOT EXISTS plan_context (voyage TEXT, revision INTEGER, body TEXT NOT NULL, PRIMARY KEY(voyage, revision));
CREATE TABLE IF NOT EXISTS checkpoint (voyage TEXT PRIMARY KEY, version INTEGER,
    worker TEXT NOT NULL, note TEXT NOT NULL, evidence TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS event (position INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT UNIQUE, voyage TEXT, kind TEXT, payload TEXT);
"""


def emit(db, voyage, kind, payload):
    db.execute("INSERT INTO event(id,voyage,kind,payload) VALUES(?,?,?,?)",
               (identifier(), voyage, kind, json.dumps(payload)))


def words(request, key):
    value = request.get(key)
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{key} requires text")
    return value


def handle(db, request):
    op = words(request, "op")
    if op == "voyage-list":
        return voyage_directory.listing(db, request, words)
    if op == "watch-contract":
        return watches.contract()
    if op in posts.OPS:
        return posts.handle(db, op, request, words)
    if op == "create":
        voyage = identifier()
        brief = words(request, "brief")
        db.execute("INSERT INTO voyage VALUES(?,?)", (voyage, brief))
        if "project" in request:
            db.execute("INSERT INTO voyage_project VALUES(?,?)", (voyage, words(request, "project")))
        if "title" in request:
            db.execute("INSERT INTO voyage_controls VALUES(?,?,0)", (voyage, words(request, "title")))
        emit(db, voyage, "voyage.created", {"brief": brief})
        return {"voyage": voyage}

    voyage = words(request, "voyage")
    row = db.execute("SELECT brief FROM voyage WHERE id=?", (voyage,)).fetchone()
    if row is None:
        raise ValueError("unknown voyage")
    if op in watches.CATALOG:
        return watches.operate(db, op, request, identifier, emit)
    controls = db.execute("SELECT title,paused FROM voyage_controls WHERE voyage=?", (voyage,)).fetchone()
    title = controls["title"] if controls else "Untitled Voyage"
    paused = bool(controls["paused"]) if controls else False
    if op in ("rename", "pause", "resume"):
        next_title = words(request, "title") if op == "rename" else title
        next_paused = paused if op == "rename" else op == "pause"
        if (title, paused) != (next_title, next_paused):
            db.execute("INSERT OR REPLACE INTO voyage_controls VALUES(?,?,?)", (voyage, next_title, next_paused))
            emit(db, voyage, "voyage." + op, {"title": next_title, "paused": next_paused})
        return {"voyage": voyage, "title": next_title, "paused": next_paused}
    if paused and op in ("claim", "handoff"):
        raise ValueError("Voyage paused; resume before dispatch")
    if op == "terminal-register":
        terminals.register(db, voyage, request.get("pid"))
        return terminals.status(db, voyage)
    if op == "terminal-status":
        return terminals.status(db, voyage)
    if op == "report_armada_issue":
        key, summary = words(request, "request"), words(request, "summary")
        existing = db.execute("SELECT receipt,summary FROM report_receipt WHERE voyage=? AND request=?", (voyage,key)).fetchone()
        if existing and existing["summary"] != summary:
            raise ValueError("report request already used for different content")
        receipt = existing["receipt"] if existing else identifier()
        if not existing:
            db.execute("INSERT INTO report_receipt VALUES(?,?,?,?)", (voyage,key,receipt,summary))
            posts.handle(db, "signal-deliver", {"source":"armada-reporter","delivery":receipt,
                         "kind":"armada.bug","summary":summary}, words)
            emit(db, voyage, "issue.reported", {"receipt": receipt})
        return {"receipt": receipt}
    plan = db.execute("SELECT revision,task FROM plan WHERE voyage=? ORDER BY revision DESC LIMIT 1",
                      (voyage,)).fetchone()
    assignment = db.execute("SELECT revision,id,receipt FROM assignment WHERE voyage=?", (voyage,)).fetchone()
    checkpoint = db.execute("SELECT version,worker,note,evidence FROM checkpoint WHERE voyage=?",
                            (voyage,)).fetchone()
    def read_plan(revision):
        entry = db.execute("SELECT p.task, c.body FROM plan p LEFT JOIN plan_context c "
                           "ON p.voyage=c.voyage AND p.revision=c.revision "
                           "WHERE p.voyage=? AND p.revision=?", (voyage, revision)).fetchone()
        result = {"revision": revision, "task": entry["task"]}
        if entry["body"]:
            result.update(json.loads(entry["body"]))
        return result

    if op == "debug":
        revisions = db.execute("SELECT revision FROM plan WHERE voyage=? ORDER BY revision", (voyage,))
        maximum = db.execute("SELECT COALESCE(MAX(position),0) FROM event WHERE voyage=?", (voyage,)).fetchone()[0]
        plans = [read_plan(r["revision"]) for r in revisions]
        return {"schema": 1, "voyage": voyage, "title": title, "paused": paused, "brief": row["brief"], "plans": plans,
                "assignment": dict(assignment) if assignment else None,
                "checkpoint": dict(checkpoint) if checkpoint else None,
                "watches": watches.debug(db, voyage),
                "landing": landing.operate(db, voyage, "landing-status", request, emit),
                "events": {"operation": "events", "after": 0, "through": maximum},
                "runtime": {"operation": "debug-runtime", "through": maximum},
                "coverage": "Runtime records come from reporting clients. Missing records mean unknown."}
    if op == "report-runtime":
        kind = words(request, "kind")
        if kind not in ("process", "log", "session", "file"):
            raise ValueError("expected process, log, session or file")
        if not checkpoint or words(request, "worker") != checkpoint["worker"]:
            raise ValueError("runtime report requires the current worker")
        report = {"kind": kind, "worker": checkpoint["worker"], "source": words(request, "source"),
                  "detail": words(request, "detail"), "assignment": assignment["id"]}
        emit(db, voyage, "runtime." + kind, report)
        return report
    if op == "worker-brief":
        if assignment is None:
            raise ValueError("worker brief requires an approved plan")
        return {"voyage": voyage, "brief": row["brief"], "assignment": dict(assignment),
                "instructions": read_plan(assignment["revision"]),
                "resume": dict(checkpoint) if checkpoint else None}
    if op in ("claim", "checkpoint", "handoff"):
        if assignment is None:
            raise ValueError("approve a plan before claiming work")
        previous = checkpoint["version"] if checkpoint else 0
        expected = request.get("version")
        if type(expected) is not int or expected != previous:
            raise ValueError("checkpoint changed; read current status")
        worker = words(request, "worker")
        if op == "claim":
            if checkpoint:
                raise ValueError("assignment already claimed")
            note, evidence = "", ""
        else:
            if not checkpoint or worker != checkpoint["worker"]:
                raise ValueError("assignment belongs to another worker")
            if op == "handoff":
                worker = words(request, "to")
                note, evidence = checkpoint["note"], checkpoint["evidence"]
            else:
                note, evidence = words(request, "note"), words(request, "evidence")
        state = dict(version=previous + 1, worker=worker, note=note, evidence=evidence)
        db.execute("INSERT OR REPLACE INTO checkpoint VALUES(?,?,?,?,?)",
                   (voyage, state["version"], worker, note, evidence))
        emit(db, voyage, "assignment." + op, state)
        return state
    if op == "status":
        return {"voyage": voyage, "title": title, "paused": paused, "brief": row["brief"], "plan": read_plan(plan["revision"]) if plan else None,
                "checkpoint": dict(checkpoint) if checkpoint else None,
                "assignment": dict(assignment) if assignment else None}
    if op == "propose":
        if assignment:
            raise ValueError("initial plan already approved")
        revision = plan["revision"] + 1 if plan else 1
        task = words(request, "task")
        db.execute("INSERT INTO plan VALUES(?,?,?)", (voyage, revision, task))
        context = {}
        for key in ("acceptance", "inputs", "rules", "scope"):
            if key in request:
                values = request[key]
                if not isinstance(values, list) or not all(isinstance(v, str) and v.strip() for v in values):
                    raise ValueError(f"{key} requires a list of nonempty strings")
                context[key] = values
        db.execute("INSERT INTO plan_context VALUES(?,?,?)", (voyage, revision, json.dumps(context)))
        emit(db, voyage, "plan.proposed", read_plan(revision))
        return {"revision": revision}
    if op == "approve":
        revision = request.get("revision")
        if type(revision) is not int or not plan or plan["revision"] != revision:
            raise ValueError("read the current plan revision before approval")
        if assignment:
            return dict(assignment)
        result = {"revision": revision, "id": identifier(), "receipt": identifier()}
        db.execute("INSERT INTO assignment VALUES(?,?,?,?)",
                   (voyage, revision, result["id"], result["receipt"]))
        emit(db, voyage, "assignment.queued", result)
        return result
    if op in ("landing-configure", "landing-observe", "landing-status"):
        result = landing.operate(db, voyage, op, request, emit)
        if op == "landing-observe":
            watches.observe(db, voyage, request, emit)
        return result
    if op in ("events", "debug-runtime"):
        after = request.get("after", 0)
        if type(after) is not int or after < 0:
            raise ValueError("after must be a nonnegative event position")
        through = request.get("through", 2**63 - 1)
        if type(through) is not int or not 0 <= after <= through <= 2**63 - 1:
            raise ValueError("invalid cursor range")
        clause = " AND kind LIKE 'runtime.%'" if op == "debug-runtime" else ""
        rows = db.execute("SELECT position,id,kind,payload FROM event WHERE voyage=? AND position>? AND position<=?"
                          + clause + " ORDER BY position LIMIT 100", (voyage, after, through))
        return [{**dict(r), "payload": json.loads(r["payload"])} for r in rows]
    raise ValueError("unknown operation")


class Requests(socketserver.StreamRequestHandler):
    def handle(self):
        try:
            request = json.loads(self.rfile.readline(65537))
            if not isinstance(request, dict):
                raise ValueError("expected a JSON object")
            with self.server.db as db:
                if request.get("op") == "debug":
                    db.execute("BEGIN")  # Pin all snapshot reads to the same event cursor.
                result = {"ok": handle(db, request)}
        except (ValueError, TypeError) as exc:
            result = {"error": str(exc)}
        self.wfile.write(json.dumps(result).encode() + b"\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    commands = parser.add_subparsers(dest="operation", required=True)
    for operation in ["voyage-list", "watch-contract", *watches.CATALOG, *posts.OPS, "serve", "terminal-register", "terminal-status", "rename", "pause", "resume", "report_armada_issue", "create", "propose", "approve", "status", "events", "debug", "debug-runtime", "report-runtime", "landing-configure", "landing-observe", "landing-status", "worker-brief", "claim", "checkpoint", "handoff"]:
        if operation == "voyage-list":
            command = commands.add_parser(operation, help=voyage_directory.DESCRIPTION)
            for field in voyage_directory.FIELDS:
                command.add_argument("--" + field)
        elif operation in watches.CATALOG:
            description, fields = watches.CATALOG[operation]
            command = commands.add_parser(operation, help=description, description=description)
            for field in fields:
                command.add_argument("--" + field)
        else:
            commands.add_parser(operation)
    args = parser.parse_args()
    address = str(args.directory / "fleet.sock")
    if args.operation == "serve":
        os.umask(0o077)
        args.directory.mkdir(mode=0o700, exist_ok=True)
        if args.directory.stat().st_mode & 0o077:
            parser.error("choose a private directory (mode 700)")
        lock = (args.directory / "fleet.lock").open("a")
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        Path(address).unlink(missing_ok=True)
        with socketserver.UnixStreamServer(address, Requests) as server:
            try:
                server.db = sqlite3.connect(args.directory / "voyages.sqlite")
                server.db.row_factory = sqlite3.Row
                server.db.executescript(SCHEMA + watches.SCHEMA + posts.SCHEMA + terminals.SCHEMA)
                watches.migrate(server.db)
                terminals.reconnect_all(args.directory, server.db)
                scheduler = watch_scheduler.start(args.directory / "voyages.sqlite", emit, identifier)
                try:
                    server.serve_forever()
                finally:
                    scheduler.set()
            finally:
                os.unlink(address)
        return
    request = {key: value for key, value in vars(args).items()
               if key not in ("directory", "operation") and value is not None}
    if not request:
        request = {} if args.operation == "watch-contract" else json.load(sys.stdin)
    with socket.socket(socket.AF_UNIX) as client:
        client.connect(address)
        client.sendall(json.dumps({**request, "op": args.operation}).encode() + b"\n")
        response = json.load(client.makefile("rb"))
    print(json.dumps(response))
    sys.exit(int("error" in response))


if __name__ == "__main__":
    main()
