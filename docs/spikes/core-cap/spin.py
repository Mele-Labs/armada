# Spins for argv[2] seconds, then prints its label and the share of one core it got; then sleeps so launchd does not restart it.
import sys, time
label, secs = sys.argv[1], float(sys.argv[2])
w, c = time.time(), time.process_time()
end = w + secs
while time.time() < end: pass
print(label, round((time.process_time() - c) / (time.time() - w), 2), flush=True)
if len(sys.argv) > 3: time.sleep(3600)
