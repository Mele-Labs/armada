"""Stdio MCP adapter for the proof daemon's watch catalog."""
import json
from pathlib import Path
import socket
import sys

from watches import CATALOG, contract


def dispatch(directory, method, params):
    if method == "initialize":
        return {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                "serverInfo": {"name": "fleet-watch-proof", "version": "1"}}
    if method == "ping":
        return {}
    if method == "tools/list":
        return {"tools": [{"name": name.replace("-", "_"), **spec}
                          for name, spec in contract()["operations"].items()]}
    if method != "tools/call":
        raise LookupError("unknown method")
    op = params["name"].replace("_", "-")
    if op not in CATALOG:
        raise ValueError("unknown watch tool")
    with socket.socket(socket.AF_UNIX) as client:
        client.connect(str(directory / "fleet.sock"))
        client.sendall(json.dumps({**params["arguments"], "op": op}).encode() + b"\n")
        reply = json.loads(client.makefile("rb").readline())
    value = reply.get("ok", reply)
    result = {"content": [{"type": "text", "text": json.dumps(value)}], "isError": "error" in reply}
    if "ok" in reply:
        result["structuredContent"] = value
    return result


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = dispatch(Path(sys.argv[1]), request["method"], request.get("params", {}))
        except (OSError, ValueError, KeyError, TypeError, LookupError) as exc:
            response["error"] = {"code": -32601 if type(exc) is LookupError else -32602, "message": str(exc)}
        print(json.dumps(response), flush=True)


if __name__ == "__main__":
    main()
