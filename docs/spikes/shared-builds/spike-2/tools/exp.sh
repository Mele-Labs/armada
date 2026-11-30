#!/bin/zsh
# diagnose the SIGTERM: one build step, detached like the driver, with a sampler of the cargo group's mark
# usage: exp.sh LABEL [unset]   (unset: run with ARMADA_SPAWNED_BY removed)
S2=/tmp/armada-red/shared-builds/s2
D=/Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2
out=$D/diag-sigterm-$1.txt; : > $out
echo "mine: ${ARMADA_SPAWNED_BY:-unset}" >> $out
(
  for i in $(seq 1 120); do
    echo "--- t=$i $(date +%s)" >> $out
    ps -axo pid,ppid,pgid,stat,command | grep -E 'cargo build|armada check build' | grep -v grep | cut -c1-120 >> $out
    pid=$(pgrep -f 'cargo build --workspace' | head -1)
    [ -n "$pid" ] && ps eww -p $pid | tr ' ' '\n' | grep -E '^ARMADA_SPAWNED_BY=' >> $out
    sleep 1
  done
) &
if [ "$2" = unset ]; then
  env -u ARMADA_SPAWNED_BY $S2/tools/run.sh M p4104 1 5a0c99c26f af81593ba59e41ed1c5e077918764b605fda3c00 build >> $out 2>&1
else
  $S2/tools/run.sh M p4104 1 5a0c99c26f af81593ba59e41ed1c5e077918764b605fda3c00 build >> $out 2>&1
fi
echo "run finished $(date +%s)" >> $out
mv $D/M-p4104-r1-build.log $D/diag-sigterm-$1-build.log
wait
