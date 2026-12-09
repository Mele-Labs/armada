"""Project-scoped Voyage discovery for clients choosing a Voyage by name."""

DESCRIPTION = "List Voyages in this project in creation order, newest first."
FIELDS = {"project": {"type": "string", "minLength": 1},
          "before": {"type": "string", "description": "Opaque cursor returned by the preceding page."}}
ROW = {"type": "object", "required": ["voyage", "title", "paused"],
       "properties": {"voyage": {"type": "string"}, "title": {"type": "string"}, "paused": {"type": "boolean"}}}
SPEC = {"description": DESCRIPTION,
        "inputSchema": {"type": "object", "properties": FIELDS, "required": ["project"]},
        "outputSchema": {"type": "object", "required": ["voyages", "next"],
                         "properties": {"voyages": {"type": "array", "items": ROW}, "next": {"type": ["string", "null"]}}}}


def listing(db, request, words):
    project = words(request, "project")
    before = None
    if "before" in request:
        cursor = db.execute("SELECT rowid FROM voyage_project WHERE project=? AND voyage=?",
                            (project, words(request, "before"))).fetchone()
        if cursor is None:
            raise ValueError("unknown Voyage cursor for this project")
        before = cursor[0]
    rows = db.execute("SELECT p.voyage,c.title,c.paused FROM voyage_project p "
                      "LEFT JOIN voyage_controls c ON p.voyage=c.voyage "
                      "WHERE p.project=? AND (? IS NULL OR p.rowid<?) ORDER BY p.rowid DESC LIMIT 51",
                      (project, before, before)).fetchall()
    voyages = [{"voyage": r["voyage"], "title": r["title"] or "Untitled Voyage",
                "paused": bool(r["paused"])} for r in rows[:50]]
    return {"voyages": voyages, "next": voyages[-1]["voyage"] if len(rows) > 50 else None}
