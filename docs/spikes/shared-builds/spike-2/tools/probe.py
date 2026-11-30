"""Which of three group-leading sleepers does Fleet end within 130 s? A: inherited env. B: ARMADA_SPAWNED_BY removed.
C: inherited env but parent kept alive in the foreground group (not a group leader)."""
import os, subprocess, sys, time

env_b = {k: v for k, v in os.environ.items() if k != "ARMADA_SPAWNED_BY"}
sleeper = ["python3", "-I", "-c", "import time; time.sleep(130)"]
procs = {
    "A_inherited_env_group_leader": subprocess.Popen(sleeper, start_new_session=True),
    "B_mark_removed_group_leader": subprocess.Popen(sleeper, env=env_b, start_new_session=True),
    "C_inherited_env_not_leader": subprocess.Popen(sleeper),
}
t0 = time.time()
alive = dict.fromkeys(procs, True)
while time.time() - t0 < 140 and any(alive.values()):
    time.sleep(1)
    for k, p in procs.items():
        if alive[k] and p.poll() is not None:
            alive[k] = False
            print("%s ended after %.0fs with return code %s" % (k, time.time() - t0, p.returncode), flush=True)
for k, v in alive.items():
    if v:
        print("%s still alive at %.0fs" % (k, time.time() - t0), flush=True)
