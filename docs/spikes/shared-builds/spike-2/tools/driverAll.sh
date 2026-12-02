#!/bin/zsh
# Restartable, detached: waits for the resume gate (15-min load < 20, at most one holder of check-slots),
# runs Set M in full, then Set L one rep each with every run gated. A run whose test log exists is skipped.
# One status line to status.txt when a run starts and when it ends; the last line is DONE.
S2=/tmp/armada-red/shared-builds/s2; T=$S2/tools; ST=$S2/status.txt
D=/Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2
say() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*" >> $ST; }
say "driver started, pid $$, waiting for the gate"
if ! grep -q pause_end $D/pause.txt; then
  $T/gatewait.sh M-start
  echo "pause_end $(date -u +%Y-%m-%dT%H:%M:%SZ) epoch=$(date +%s) loadavg=$(sysctl -n vm.loadavg)" >> $D/pause.txt
fi
done_already() { [ -f $D/$1-$2-r$3-test.log ]; }
runM() {
  done_already M $1 $2 && { say "M $1 r$2 skipped, already done"; return; }
  say "M $1 r$2 start load15=$(sysctl -n vm.loadavg | awk '{print $4}')"
  $T/run.sh M $1 $2 5a0c99c26f $3 > $S2/last-run.out 2>&1
  say "M $1 r$2 end: $(tr '\n' ' ' < $S2/last-run.out)"
}
runM p4107 1 2311602bdd8c343f554a1ee531ae3d72f0090714
runM comb 1 9b788f79336040d6ce47af70826157c4d31a9a1f
runM p4104 1 af81593ba59e41ed1c5e077918764b605fda3c00
runM p4101 1 0c905c6632e5416e33c057cfdffedb1cb6de7af0
runM comb 2 9b788f79336040d6ce47af70826157c4d31a9a1f
runM p4105 1 412cfacebe420bf6d8e9162d715ad419525013b9
runM p4100 1 2c9fe71cd7ef31dd20bdd20eb7316dfe68a65eb6
runM p4102 1 32a506fbad27df07cc3f96a7f1cb3cdd016691fe
runM comb 3 9b788f79336040d6ce47af70826157c4d31a9a1f
runM p4106 1 48375e271d052d92cdd98c5ec4db06f6b01628ee
runM p4109 1 a6998f87dc4aceee93c9f42229c560f19a86da31
runM p4106 2 48375e271d052d92cdd98c5ec4db06f6b01628ee
runM p4107 2 2311602bdd8c343f554a1ee531ae3d72f0090714
runM p4106 3 48375e271d052d92cdd98c5ec4db06f6b01628ee
runM p4107 3 2311602bdd8c343f554a1ee531ae3d72f0090714
say "set M done"
B=2408337a02618356b3fcc966ff1c0b0ad34556e9
if [ ! -f $S2/L/base-warm.done ]; then
  say "L base prep start (gated per Check)"; $T/warmL.sh; say "L base prep end"
fi
runL() {
  done_already L $1 1 && { say "L $1 r1 skipped, already done"; return; }
  say "L $1 r1 waiting for the gate"
  $T/gatewait.sh L-$1
  say "L $1 r1 start load15=$(sysctl -n vm.loadavg | awk '{print $4}')"
  $T/run.sh L $1 1 $B $2 > $S2/last-run.out 2>&1
  say "L $1 r1 end: $(tr '\n' ' ' < $S2/last-run.out)"
}
runL s7 d90c823032ece1cccedb289e8c9553fa4a68599c
runL s8 73cd5ca5267acc08fdaca8d9a5c986ed7514ef28
runL s10 704ec5a95ea555064320971f7cec2dd54af6a2e8
runL comb6 cc19de85eaf7433ba84a5018aff4963b0e20d17d
runL s11 fbb107dd6bb2e318ad40c2d74f462c9484a9df66
runL s12 b5904186d30b432633db605513580403f831a877
runL s14 7da78ee7db025109997de63d40d0863145c3c76d
runL s22 b33fd898eb9e5212964e261fbdd039bc935a1245
echo DONE >> $ST
