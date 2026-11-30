"""watch.py ROOT_PID OUT: write the epoch at which ROOT_PID's tree first holds a cargo process.

`armada check` prints nothing until it ends, so when Fleet let the Check start is read off the
process table: the first cargo or cargo-nextest below ROOT_PID. Exits when ROOT_PID is gone.
"""
import os, subprocess, sys, time

root, out = int(sys.argv[1]), sys.argv[2]
seen = False
while True:
    ps = subprocess.run(["ps", "-axo", "pid=,ppid=,comm="], capture_output=True, text=True).stdout
    kids, comm = {}, {}
    for ln in ps.splitlines():
        p = ln.split(None, 2)
        if len(p) < 3:
            continue
        pid, ppid = int(p[0]), int(p[1])
        kids.setdefault(ppid, []).append(pid)
        comm[pid] = p[2]
    if root not in comm and not any(root in v for v in kids.values()):
        break
    if not seen:
        stack, found = [root], False
        while stack:
            q = stack.pop()
            for c in kids.get(q, []):
                name = os.path.basename(comm.get(c, ""))
                if name.startswith("cargo"):
                    found = True
                stack.append(c)
        if found:
            seen = True
            with open(out, "w") as fh:
                fh.write("%.3f\n" % time.time())
    time.sleep(0.5)
