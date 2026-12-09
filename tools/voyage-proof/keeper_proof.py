"""Exercise the installed terminal keeper with a disposable Fleet store and shell."""
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time

from report import call


def wait_for(predicate):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.02)
    raise TimeoutError("keeper proof did not reach its checkpoint")


def send(stream, kind, payload):
    stream.sendall(struct.pack(">cI", kind, len(payload)) + payload)


def attach(path):
    stream = socket.socket(socket.AF_UNIX)
    stream.settimeout(8)
    stream.connect(str(path))
    send(stream, b"A", struct.pack(">Q", 262144))
    return stream


def frames(stream):
    with stream.makefile("rb") as source:
        while header := source.read(5):
            kind, size = struct.unpack(">cI", header)
            assert size <= 65536
            data = source.read(size)
            assert len(data) == size
            yield kind, data


def start_fleet(root):
    return subprocess.Popen([sys.executable, Path(__file__).with_name("fleet.py"), root, "serve"])


def available(root, voyage):
    try:
        return call(root, "status", voyage=voyage)["voyage"] == voyage
    except subprocess.CalledProcessError:
        return False


with tempfile.TemporaryDirectory(dir="/tmp") as directory:
    root = Path(directory)
    fleet = start_fleet(root)
    wait_for(lambda: (root / "fleet.sock").exists())
    voyage = call(root, "create", brief="Check terminal continuity")["voyage"]
    endpoint = root / (voyage + ".term")
    keeper = subprocess.Popen([shutil.which("armada") or "armada", "terminal-keep", endpoint,
                               root / "output", "20", "80", "24", root],
                              env={**os.environ, "SHELL": "/bin/sh", "HOME": directory},
                              start_new_session=True)
    try:
        wait_for(lambda: (root / "fleet.sock").exists() and endpoint.exists())

        with attach(endpoint) as stream:
            for kind, data in frames(stream):
                if kind == b"Y":
                    original_pid = data[:4]
                    break
            call(root, "terminal-register", voyage=voyage, pid=int.from_bytes(original_pid, "big"))
            send(stream, b"I", b"echo started >> launches; while [ ! -f proceed ]; do sleep .05; done; echo ran-offline; exit 17\n")
            wait_for((root / "launches").exists)
        fleet.kill()
        fleet.wait()
        (root / "proceed").touch()
        wait_for(lambda: b'\nran-offline\r\n' in (root / "output").read_bytes())
        fleet = start_fleet(root)
        wait_for(lambda: fleet.poll() is None and available(root, voyage))
        assert call(root, "status", voyage=voyage)["brief"] == "Check terminal continuity"
        wait_for(lambda: call(root, "terminal-status", voyage=voyage)["state"] == "exited")
        result = call(root, "terminal-status", voyage=voyage)
        assert result["pid"] == int.from_bytes(original_pid, "big")
        assert result["exit_code"] == 17 and "\nran-offline\r\n" in result["output"]
        assert (root / "launches").read_text() == "started\n"
    finally:
        fleet.kill()
        fleet.wait()
        keeper.terminate()
        keeper.wait(timeout=8)
print("PASS: same terminal keeper, one shell command, offline output and exit 17 recovered.")
