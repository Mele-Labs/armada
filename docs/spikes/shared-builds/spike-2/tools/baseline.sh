#!/bin/zsh
# whole-workspace test run on a base with fail-fast off: which tests fail with no change at all
S=$1; S2=/tmp/armada-red/shared-builds/s2; D=/Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2
cd $S2/$S/base/src
python3 -I $S2/tools/nff.py .config/nextest.toml >/dev/null
log=$D/$S-basefull-r1-test.log; tmp=$S2/tmp-$S-basefull; rm -f $tmp $tmp.started
lb="$(sysctl -n vm.loadavg | tr -d '{}')"; t0=$(python3 -I -c 'import time;print("%.3f"%time.time())')
( RUSTC_WRAPPER= CARGO_TARGET_DIR=$S2/$S/base/target /usr/bin/time -l armada check test ) > $tmp 2>&1 &
pid=$!; python3 -I $S2/tools/watch.py $pid $tmp.started & wpid=$!
wait $pid; rc=$?; t1=$(python3 -I -c 'import time;print("%.3f"%time.time())'); wait $wpid
{ echo "# load_before $lb"; echo "# start $t0 tree=base-full base=base attempt=1"; echo "# run_started $(cat $tmp.started 2>/dev/null || echo none)"; echo "# ended $t1"; echo "# exit $rc"; echo "# load_after $(sysctl -n vm.loadavg | tr -d '{}')"; cat $tmp; } > $log
rm -f $D/$S-base-baseline-test.log
echo "baseline $S exit=$rc"
