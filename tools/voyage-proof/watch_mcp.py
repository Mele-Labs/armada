"""Stdio MCP adapter for the proof daemon's watch catalog."""
import json
from pathlib import Path
import socket
import sys

import voyage_directory
from watches import CATALOG, contract


def dispatch(directory, method, params):
    if method == "initialize":
        return {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                "serverInfo": {"name": "fleet-watch-proof", "version": "1"}}
    if method == "ping":
        return {}
    if method == "tools/list":
        return {"tools": [{"name": name.replace("-", "_"), **spec}
                          for name, spec in {**contract()["operations"], "voyage-list": voyage_directory.SPEC}.items()]}
    if method != "tools/call":
        raise LookupError("unknown method")
    if not isinstance(params.get("name"), str) or not isinstance(params.get("arguments"), dict):
        raise ValueError("tools/call requires a tool name and an arguments object")
    op = params["name"].replace("_", "-")
    if op not in CATALOG and op != "voyage-list":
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


def error(request_id, code, message):
    return {"jsonrpc": "2.0", "id": request_id, "error": {"code": code, "message": message}}


def answer(directory, line):
    try:
        request = json.loads(line)
    except ValueError:
        return error(None, -32700, "Invalid JSON")
    if not isinstance(request, dict) or request.get("jsonrpc") != "2.0" or not isinstance(request.get("method"), str):
        return error(None, -32600, "Invalid JSON-RPC request")
    if "id" not in request:
        return None
    request_id = request["id"]
    params = request.get("params", {})
    if not isinstance(params, dict):
        return error(request_id, -32602, "Expected a parameters object")
    try:
        result = dispatch(directory, request["method"], params)
    except LookupError as exc:
        return error(request_id, -32601, str(exc))
    except ValueError as exc:
        return error(request_id, -32602, str(exc))
    except OSError as exc:
        return error(request_id, -32603, f"Fleet connection failed: {exc}")
    return {"jsonrpc": "2.0", "id": request_id, "result": result}


def main():
    directory = Path(sys.argv[1])
    for line in sys.stdin:
        response = answer(directory, line)
        if response is not None:
            print(json.dumps(response), flush=True)


if __name__ == "__main__":
    main()
