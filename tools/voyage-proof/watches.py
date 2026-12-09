"""Deployment watches in the local Fleet proof. Observations are immutable provider facts."""
import json

# This catalog supplies the socket operation names, CLI choices and MCP input schemas.
CATALOG = {
    "watch-start": ("Watch for a successful deployment of this PR commit.",
                    ("voyage", "pr", "commit", "environment")),
    "watch-get": ("Read the watch state and its matching deployment evidence.", ("voyage", "watch")),
}
WATCH_RESULT = {
    "type": "object",
    "properties": {
        **{field: {"type": "string"} for field in ("voyage", "watch", "pr", "commit", "environment")},
        "state": {"enum": ["waiting", "passed"]},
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
            "events": {"watch.started": WATCH_RESULT, "watch.finished": WATCH_RESULT}}


SCHEMA = """
CREATE TABLE IF NOT EXISTS deploy_watch (
    id TEXT PRIMARY KEY, voyage TEXT NOT NULL, pr TEXT NOT NULL, sha TEXT NOT NULL,
    environment TEXT NOT NULL, evidence TEXT, UNIQUE(voyage,pr,sha,environment));
"""


def result(row):
    return {"watch": row["id"], "voyage": row["voyage"], "pr": row["pr"], "commit": row["sha"],
            "environment": row["environment"], "state": "passed" if row["evidence"] else "waiting",
            "evidence": row["evidence"]}


def observe(db, voyage, fact, emit):
    if fact.get("kind") != "deployment" or fact.get("result") != "passed":
        return
    for row in db.execute("UPDATE deploy_watch SET evidence=? WHERE voyage=? AND pr=? AND sha=? "
                          "AND environment=? AND evidence IS NULL RETURNING *",
                          (fact["id"], voyage, fact["pr"], fact["commit"], fact["environment"])):
        emit(db, voyage, "watch.finished", result(row))


def operate(db, op, req, identifier, emit):
    fields = CATALOG[op][1]
    if any(not isinstance(req.get(k), str) or not req[k].strip() for k in fields):
        raise ValueError("required watch fields: " + ", ".join(fields))
    voyage = req["voyage"]
    if op == "watch-start":
        keys = tuple(req[k] for k in fields)
        row = db.execute("SELECT * FROM deploy_watch WHERE voyage=? AND pr=? AND sha=? AND environment=?", keys).fetchone()
        if not row:
            row = db.execute("INSERT INTO deploy_watch VALUES(?,?,?,?,?,NULL) RETURNING *",
                             (identifier(), *keys)).fetchone()
            emit(db, voyage, "watch.started", result(row))
            for fact, in db.execute("SELECT payload FROM event WHERE voyage=? AND kind='landing.observed' ORDER BY position", (voyage,)):
                observe(db, voyage, json.loads(fact), emit)
        watch = row["id"]
    else:
        watch = req["watch"]
    row = db.execute("SELECT * FROM deploy_watch WHERE voyage=? AND id=?", (voyage, watch)).fetchone()
    if not row:
        raise ValueError("unknown watch in this Voyage")
    return result(row)
