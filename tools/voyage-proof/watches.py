"""Deployment watches in the local Fleet proof. Observations are immutable provider facts."""
import json

import landing
from github_deployment import github_repository

# This catalog supplies the socket operation names, CLI choices and MCP input schemas.
CATALOG = {
    "watch-start": ("Watch for a successful deployment of this PR commit.",
                    ("voyage", "pr", "commit", "environment")),
    "watch-start-github": ("Start Fleet polling GitHub deployment statuses for this target.",
                           ("voyage", "pr", "commit", "environment")),
    "watch-observe": ("Record a provider deployment result for the exact target of this watch.",
                      ("voyage", "watch", "pr", "commit", "environment", "id", "result")),
    "watch-stop": ("Stop collecting evidence for this watch and keep its history.", ("voyage", "watch")),
    "watch-get": ("Read the watch state and its matching deployment evidence.", ("voyage", "watch")),
}
WATCH_RESULT = {
    "type": "object",
    "properties": {
        **{field: {"type": "string"} for field in ("voyage", "watch", "pr", "commit", "environment")},
        "state": {"enum": ["waiting", "passed", "stopped"]},
        "evidence": {"type": ["string", "null"], "description": "ID of the matching landing.observed fact."},
    },
    "required": ["voyage", "watch", "pr", "commit", "environment", "state", "evidence"],
}


def contract():
    operations = {}
    for name, (description, fields) in CATALOG.items():
        operations[name] = {"description": description,
                            "inputSchema": {"type": "object", "required": list(fields),
                                            "properties": {field: {"type": "string"} for field in fields}},
                            "outputSchema": WATCH_RESULT}
    return {"version": 1, "operations": operations,
            "events": {"watch.started": WATCH_RESULT, "watch.finished": WATCH_RESULT, "watch.stopped": WATCH_RESULT}}


SCHEMA = """
CREATE TABLE IF NOT EXISTS deploy_watch (
    id TEXT PRIMARY KEY, voyage TEXT NOT NULL, pr TEXT NOT NULL, sha TEXT NOT NULL,
    environment TEXT NOT NULL, evidence TEXT, UNIQUE(voyage,pr,sha,environment));
CREATE TABLE IF NOT EXISTS github_watch_schedule (watch TEXT PRIMARY KEY, due INTEGER NOT NULL);
"""


def migrate(db):
    if "stopped" not in {row[1] for row in db.execute("PRAGMA table_info(deploy_watch)")}:
        db.execute("ALTER TABLE deploy_watch ADD COLUMN stopped INTEGER NOT NULL DEFAULT 0")


def result(row):
    return {"watch": row["id"], "voyage": row["voyage"], "pr": row["pr"], "commit": row["sha"],
            "environment": row["environment"], "state": "stopped" if row["stopped"] else "passed" if row["evidence"] else "waiting",
            "evidence": row["evidence"]}


def debug(db, voyage):
    rows = db.execute("SELECT w.*, s.due FROM deploy_watch w LEFT JOIN github_watch_schedule s "
                      "ON w.id=s.watch WHERE w.voyage=? ORDER BY w.rowid", (voyage,))
    failures = {}
    for position, payload in db.execute("SELECT position,payload FROM event WHERE voyage=? "
                                        "AND kind='watch.provider-error' ORDER BY position", (voyage,)):
        error = json.loads(payload)
        failures[error["watch"]] = {"position": position, "message": error["message"]}
    return [{**result(row), "provider": "github" if row["due"] is not None else "external",
             "next_read_unix": row["due"] if row["evidence"] is None and not row["stopped"] else None,
             "last_provider_error": failures.get(row["id"])} for row in rows]


def observe(db, voyage, fact, emit):
    if fact.get("kind") != "deployment" or fact.get("result") != "passed":
        return
    for row in db.execute("UPDATE deploy_watch SET evidence=? WHERE voyage=? AND pr=? AND sha=? "
                          "AND environment=? AND evidence IS NULL AND stopped=0 RETURNING *",
                          (fact["id"], voyage, fact["pr"], fact["commit"], fact["environment"])):
        emit(db, voyage, "watch.finished", result(row))


def operate(db, op, req, identifier, emit):
    fields = CATALOG[op][1]
    if any(not isinstance(req.get(k), str) or not req[k].strip() for k in fields):
        raise ValueError("required watch fields: " + ", ".join(fields))
    voyage = req["voyage"]
    if op in ("watch-start", "watch-start-github"):
        if op == "watch-start-github":
            github_repository(req["pr"])
        keys = tuple(req[k] for k in fields)
        row = db.execute("SELECT * FROM deploy_watch WHERE voyage=? AND pr=? AND sha=? AND environment=?", keys).fetchone()
        if not row:
            row = db.execute("INSERT INTO deploy_watch(id,voyage,pr,sha,environment) VALUES(?,?,?,?,?) RETURNING *",
                             (identifier(), *keys)).fetchone()
            emit(db, voyage, "watch.started", result(row))
            for fact, in db.execute("SELECT payload FROM event WHERE voyage=? AND kind='landing.observed' ORDER BY position", (voyage,)):
                observe(db, voyage, json.loads(fact), emit)
        watch = row["id"]
        if op == "watch-start-github":
            db.execute("INSERT OR IGNORE INTO github_watch_schedule VALUES(?,0)", (watch,))
    else:
        watch = req["watch"]
    row = db.execute("SELECT * FROM deploy_watch WHERE voyage=? AND id=?", (voyage, watch)).fetchone()
    if not row:
        raise ValueError("unknown watch in this Voyage")
    if op == "watch-stop":
        changed = db.execute("UPDATE deploy_watch SET stopped=1 WHERE id=? AND stopped=0 AND evidence IS NULL RETURNING *",
                             (watch,)).fetchone()
        if changed:
            emit(db, voyage, "watch.stopped", result(changed))
            return result(changed)
    if op == "watch-observe" and row["stopped"]:
        return result(row)
    if op == "watch-observe":
        if (row["pr"], row["sha"], row["environment"]) != (req["pr"], req["commit"], req["environment"]):
            raise ValueError("deployment does not match the watch target")
        fact = {**req, "kind": "deployment"}
        landing.operate(db, voyage, "landing-observe", fact, emit)
        observe(db, voyage, fact, emit)
        row = db.execute("SELECT * FROM deploy_watch WHERE voyage=? AND id=?", (voyage, watch)).fetchone()
    return result(row)
