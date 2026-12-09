"""Recover one registered terminal per Voyage from the local keeper's bounded replay."""
from pathlib import Path
import socket
import sqlite3
import struct
import threading

SCHEMA = """CREATE TABLE IF NOT EXISTS terminal (
    voyage TEXT PRIMARY KEY, pid INTEGER NOT NULL, state TEXT NOT NULL,
    output BLOB NOT NULL DEFAULT X'', exit_code INTEGER);"""
TAIL = 262144


def register(db, voyage, pid):
    if type(pid) is not int or not 0 < pid <= 2**32 - 1:
        raise ValueError("invalid shell PID")
    db.execute("INSERT OR IGNORE INTO terminal(voyage,pid,state) VALUES(?,?,'registered')", (voyage, pid))
    if status(db, voyage)["pid"] != pid:
        raise ValueError("another terminal is already registered")


def status(db, voyage):
    row = db.execute("SELECT pid,state,output,exit_code FROM terminal WHERE voyage=?", (voyage,)).fetchone()
    if row is None:
        raise ValueError("no registered terminal")
    return {**dict(row), "output": row["output"].decode(errors="replace")}


def recover(root, voyage, pid):
    with sqlite3.connect(root / "voyages.sqlite") as db:
        try:
            with socket.socket(socket.AF_UNIX) as stream:
                stream.connect(str(root / (voyage + ".term")))
                stream.sendall(struct.pack(">cIQ", b"A", 8, TAIL))
                with stream.makefile("rb") as source:
                    attached = False
                    output = bytearray()
                    while header := source.read(5):
                        kind, size = struct.unpack(">cI", header)
                        if size > 65536:
                            raise ValueError("invalid frame")
                        data = source.read(size)
                        if len(data) != size:
                            raise ValueError("truncated frame")
                        if kind == b"Y":
                            if int.from_bytes(data[:4], "big") != pid:
                                raise ValueError("terminal identity changed")
                            attached = True
                            db.execute("UPDATE terminal SET state='attached' WHERE voyage=?", (voyage,))
                        elif attached and kind == b"O":
                            output.extend(data)
                            del output[:-TAIL]
                            db.execute("UPDATE terminal SET output=? WHERE voyage=?", (bytes(output), voyage))
                        elif attached and kind == b"X":
                            code = struct.unpack(">i", data[1:])[0] if data[:1] == b"\x01" else None
                            db.execute("UPDATE terminal SET state='exited',exit_code=? WHERE voyage=?", (code, voyage))
                            db.commit()
                            return
                        db.commit()
        except (OSError, ValueError, struct.error):
            pass
        db.execute("UPDATE terminal SET state='unknown' WHERE voyage=?", (voyage,))


def reconnect_all(root, db):
    with db:
        db.execute("UPDATE terminal SET state='reconnecting' WHERE state!='exited'")
    for voyage, pid in db.execute("SELECT voyage,pid FROM terminal WHERE state='reconnecting'"):
        threading.Thread(target=recover, args=(Path(root), voyage, pid), daemon=True).start()
