"""Project observed merge and deployment facts onto an immutable Voyage dependency graph."""
import json
from graphlib import CycleError, TopologicalSorter


def validate(rows):
    if not isinstance(rows, list) or not rows:
        raise ValueError("supply a nonempty list of PRs")
    graph = {}
    for row in rows:
        if not isinstance(row, dict) or not isinstance(row.get("pr"), str) or not row["pr"]:
            raise ValueError("each PR needs a repository-qualified identifier")
        pr = row["pr"]
        if pr in graph or not isinstance(row.get("requires"), list):
            raise ValueError("duplicate PR or missing requirements")
        graph[pr] = []
        for dep in row["requires"]:
            if not isinstance(dep, dict) or not isinstance(dep.get("pr"), str):
                raise ValueError("dependency must name a PR")
            if dep.get("kind") not in ("merged", "deployed"):
                raise ValueError("unknown dependency kind")
            if dep["kind"] == "deployed" and not valid_text(dep.get("environment")):
                raise ValueError("deployment needs an environment")
            graph[pr].append(dep["pr"])
    if any(p not in graph for deps in graph.values() for p in deps):
        raise ValueError("unknown prerequisite PR")
    try:
        tuple(TopologicalSorter(graph).static_order())
    except CycleError as exc:
        raise ValueError("cyclic PR dependencies") from exc


def valid_text(value):
    return isinstance(value, str) and bool(value.strip())


def view(rows, facts):
    merges = {f["pr"]: f for f in facts if f["kind"] == "merged"}
    result = []
    for row in rows:
        blockers = []
        for dep in row["requires"]:
            merged = merges.get(dep["pr"])
            if not merged:
                blockers.append({**dep, "reason": "awaiting merge"})
            elif dep["kind"] == "deployed":
                match = next((f for f in reversed(facts) if f["kind"] == "deployment"
                              and f["pr"] == dep["pr"] and f["commit"] == merged["commit"]
                              and f["environment"] == dep["environment"] and f["result"] == "passed"), None)
                if not match:
                    blockers.append({**dep, "reason": "awaiting successful deployment", "commit": merged["commit"]})
        state = "merged" if row["pr"] in merges else "waiting" if blockers else "dependencies met"
        result.append({"pr": row["pr"], "state": state, "blockers": blockers})
    return result


def operate(db, voyage, op, req, emit):
    history = db.execute("SELECT kind,payload FROM event WHERE voyage=? AND kind IN "
                         "('landing.configured','landing.observed') ORDER BY position", (voyage,))
    rows, facts = [], []
    for kind, payload in history:
        if kind == "landing.configured":
            rows = json.loads(payload)["prs"]
        else:
            facts.append(json.loads(payload))
    if op == "landing-configure":
        validate(req.get("prs"))
        if rows and rows != req["prs"]:
            raise ValueError("dependency graph already configured")
        if not rows:
            rows = req["prs"]
            emit(db, voyage, "landing.configured", {"prs": rows})
    if op == "landing-observe":
        kind = req.get("kind")
        keys = ["id", "kind", "pr", "commit"]
        if kind == "deployment":
            keys.extend(["environment", "result"])
            if req.get("result") not in ("passed", "failed"):
                raise ValueError("unknown deployment result")
        elif kind != "merged":
            raise ValueError("unknown observed fact")
        fact = {k: req.get(k) for k in keys}
        if not all(valid_text(v) for v in fact.values()) or fact["pr"] not in {r["pr"] for r in rows}:
            raise ValueError("invalid fact or unknown PR")
        previous = next((f for f in facts if f["id"] == fact["id"]), None)
        if previous and previous != fact:
            raise ValueError("observation ID already used")
        if not previous:
            if kind == "merged" and any(f["kind"] == kind and f["pr"] == fact["pr"] and
                                        f["commit"] != fact["commit"] for f in facts):
                raise ValueError("conflicting merge commit")
            before = view(rows, facts)
            emit(db, voyage, "landing.observed", fact)
            facts.append(fact)
            for old, new in zip(before, view(rows, facts)):
                if old["state"] == "waiting" and new["state"] == "dependencies met":
                    emit(db, voyage, "landing.dependencies-met", {"pr": new["pr"], "observation": fact["id"]})
    return view(rows, facts)
