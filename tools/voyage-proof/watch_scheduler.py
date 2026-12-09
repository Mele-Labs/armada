"""Read due GitHub watches off the socket thread and record facts in the Fleet store."""
import sqlite3
import subprocess
import threading

from github_deployment import observations
import watches


def start(path, emit, identifier):
    def run():
        db = sqlite3.connect(path)
        db.row_factory = sqlite3.Row
        try:
            while not stopped.is_set():
                row = db.execute("SELECT w.* FROM github_watch_schedule s JOIN deploy_watch w ON w.id=s.watch "
                                 "WHERE w.evidence IS NULL AND w.stopped=0 AND s.due<=unixepoch() ORDER BY s.due,w.id LIMIT 1").fetchone()
                if row is None:
                    stopped.wait(1)
                    continue
                target = watches.result(row)
                with db:
                    db.execute("UPDATE github_watch_schedule SET due=unixepoch()+60 WHERE watch=?", (row["id"],))
                try:
                    for fact in observations(target):
                        with db:
                            db.execute("BEGIN IMMEDIATE")
                            state = watches.operate(db, "watch-observe", {**target, **fact}, identifier, emit)
                        if state["state"] != "waiting":
                            break
                except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
                    with db:
                        emit(db, row["voyage"], "watch.provider-error",
                             {"watch": row["id"], "message": str(exc)})
        finally:
            db.close()

    stopped = threading.Event()
    threading.Thread(target=run, name="github-watch-scheduler", daemon=True).start()
    return stopped
