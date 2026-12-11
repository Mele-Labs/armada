#!/usr/bin/env python3
"""Dates every tracked file the cached build already compiled, so cargo reuses what it built.

    source_times.py restore <dir>   date each file whose blob matches <dir>/blobs back to 2020
    source_times.py record <dir>    write this checkout's blobs to <dir>/blobs

Cargo judges a path crate fresh when no source it read is newer than its last build, and a
checkout dates every file now, so every path crate rebuilt on every run. A file's commit time
is no answer: a branch's commit can be older than the build `main` cached since, and the stale
artifact would then pass as fresh. So `native` records the blob of every tracked file beside the
cache it saves, and a later run dates back only the files whose blob is the same. A changed or
new file keeps its checkout time and is rebuilt. docs/practices/ci.md, *The native cache*.
"""
import os
import subprocess
import sys

# Before any build a cache holds, and after nothing that matters.
LONG_AGO = 1577836800  # 2020-01-01

# Regular files only: a symlink's own time is not what cargo reads, and a submodule is no file.
FILE_MODES = ("100644", "100755")


def tracked():
    """Each tracked file's path and blob, as `git ls-files -s` names them."""
    out = subprocess.run(["git", "ls-files", "-s", "-z"], check=True, capture_output=True).stdout
    blobs = {}
    for entry in out.split(b"\0"):
        if not entry:
            continue
        meta, path = entry.split(b"\t", 1)
        mode, blob, _stage = meta.split(b" ")
        if mode.decode() in FILE_MODES:
            blobs[path.decode()] = blob.decode()
    return blobs


def read(path):
    blobs = {}
    with open(path) as lines:
        for line in lines:
            blob, _, name = line.rstrip("\n").partition(" ")
            blobs[name] = blob
    return blobs


def unchanged(now, then):
    """The files whose content is what the cached build compiled."""
    return sorted(path for path, blob in now.items() if then.get(path) == blob)


def restore(directory):
    path = os.path.join(directory, "blobs")
    if not os.path.exists(path):
        print("SOURCES no record beside the cache, so every file keeps its checkout time")
        return 0
    now = tracked()
    same = unchanged(now, read(path))
    for name in same:
        os.utime(name, (LONG_AGO, LONG_AGO))
    print(f"SOURCES {len(same)} of {len(now)} tracked files as the cache's build had them, dated back")
    return 0


def record(directory):
    os.makedirs(directory, exist_ok=True)
    now = tracked()
    with open(os.path.join(directory, "blobs"), "w") as out:
        for name in sorted(now):
            out.write(f"{now[name]} {name}\n")
    print(f"SOURCES recorded {len(now)} tracked files beside the cache")
    return 0


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ("restore", "record"):
        print(__doc__, file=sys.stderr)
        return 2
    return {"restore": restore, "record": record}[sys.argv[1]](os.path.expanduser(sys.argv[2]))


if __name__ == "__main__":
    sys.exit(main())
