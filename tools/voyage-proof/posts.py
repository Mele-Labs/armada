"""Durable project-local signal inbox and Post subscriptions for the Fleet proof."""
import json

SCHEMA = """
CREATE TABLE IF NOT EXISTS signal(source TEXT, delivery TEXT, kind TEXT, summary TEXT,
    PRIMARY KEY(source, delivery));
CREATE TABLE IF NOT EXISTS subscription(post TEXT, kind TEXT, crew TEXT, active INTEGER,
    PRIMARY KEY(post, kind));
CREATE TABLE IF NOT EXISTS post_work(post TEXT, source TEXT, delivery TEXT, crew TEXT,
    PRIMARY KEY(post, source, delivery));
"""
OPS = ("post-start", "post-stop", "post-queue", "signal-deliver")


def handle(db, op, req, words):
    if op == "signal-deliver":
        values = tuple(words(req, k) for k in ("source", "delivery", "kind", "summary"))
        existing = db.execute("SELECT kind,summary FROM signal WHERE source=? AND delivery=?", values[:2]).fetchone()
        if existing and tuple(existing) != values[2:]:
            raise ValueError("delivery identity already used for different content")
        db.execute("INSERT OR IGNORE INTO signal VALUES(?,?,?,?)", values)
    else:
        name = words(req, "post")
        project = req.get("project", "default")
        if not isinstance(project, str) or not project.strip():
            raise ValueError("project requires text")
        # Existing proof stores used plain Post names for their default project.
        if chr(0) in name or chr(0) in project:
            raise ValueError("invalid Post or project name")
        post = name if project == "default" else project + chr(0) + name
        if op == "post-start":
            db.execute("INSERT INTO subscription VALUES(?,?,?,1) ON CONFLICT(post,kind) DO UPDATE "
                       "SET crew=excluded.crew, active=1", (post, words(req, "kind"), words(req, "crew")))
        if op == "post-stop":
            db.execute("UPDATE subscription SET active=0 WHERE post=?", (post,))
        if op == "post-queue":
            return [dict(r) for r in db.execute(
                "SELECT w.crew,s.* FROM post_work w JOIN signal s USING(source,delivery) "
                "WHERE w.post=? ORDER BY s.rowid", (post,))]
    db.execute("INSERT OR IGNORE INTO post_work SELECT p.post,s.source,s.delivery,p.crew "
               "FROM subscription p JOIN signal s USING(kind) WHERE p.active=1")
    if op == "signal-deliver":
        return {"source": values[0], "delivery": values[1]}
    return {"post": name, "project": project}
