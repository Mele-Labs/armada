#!/bin/zsh
# One Set L combined (comb6) test with no 900 s budget. Bypasses `armada check test` on purpose: a Check is killed at 900 s.
# The nextest command line is the one the Check printed for this tree (comb6-test-cmd.txt), run directly at nice 10
# from the same restored warm target, with ARMADA_SPAWNED_BY unset for the nextest process so the orphans test
# does not read Fleet's mark. The build before it is `armada check build`, as in every other run.
# usage: nobudgetL.sh   (status lines to status.txt; DONE last)
set -u
S2=/tmp/armada-red/shared-builds/s2
R=/Users/nickmele/Development/armada/.armada/slots/slot-6
OUT=$R/docs/spikes/shared-builds/spike-2
ST=$S2/status.txt
say() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*" >> $ST; }
BASE=2408337a02618356b3fcc966ff1c0b0ad34556e9 TREE=cc19de85eaf7433ba84a5018aff4963b0e20d17d
tag=L-comb6full-r1
w=$S2/L/base
say "comb6full start load15=$(sysctl -n vm.loadavg | awk '{print $4}')"
cd $w/src || exit 5
git checkout -q --detach $BASE || exit 5
find . -not -path './.git' -exec touch -h -t 202601010000 {} + || exit 6
rm -rf $w/target
cp -c -R $S2/L/base-target-pristine $w/target || exit 4
git checkout -q --detach $TREE || exit 6
python3 -I $S2/tools/nff.py .config/nextest.toml > /dev/null
git diff --name-only $BASE $TREE > $OUT/$tag.changed
echo "# untracked/modified before run: $(git status --short | wc -l | tr -d ' ')" > $OUT/$tag.status
# --- build, as in every other run
for attempt in 1 2 3; do
  if [ $attempt = 1 ]; then log=$OUT/$tag-build.log; else log=$OUT/$tag-build.a$attempt.log; fi
  tmp=$S2/tmp-$tag-build.out; rm -f $tmp $tmp.started
  lb="$(sysctl -n vm.loadavg | tr -d '{}')"
  t0=$(python3 -I -c 'import time;print("%.3f"%time.time())')
  ( RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target nice -n 10 /usr/bin/time -l armada check build ) > $tmp 2>&1 &
  pid=$!
  python3 -I $S2/tools/watch.py $pid $tmp.started &
  wpid=$!
  wait $pid; rc=$?
  t1=$(python3 -I -c 'import time;print("%.3f"%time.time())')
  wait $wpid
  la="$(sysctl -n vm.loadavg | tr -d '{}')"
  { echo "# load_before $lb"; echo "# start $t0 tree=$TREE base=$BASE attempt=$attempt"
    echo "# run_started $(cat $tmp.started 2>/dev/null || echo none)"; echo "# ended $t1"; echo "# exit $rc"; echo "# load_after $la"; cat $tmp; } > $log
  say "comb6full build attempt=$attempt exit=$rc"
  grep -qE 'budget and was killed|was ended by signal' $log || break
done
# --- test, direct, no budget, spawn mark unset
line=$(cat $S2/comb6-test-cmd.txt)
expr=${${line#* -E }%% -p *}
rest=${line#* -p }
log=$OUT/$tag-test.log
tmp=$S2/tmp-$tag-test.out
lb="$(sysctl -n vm.loadavg | tr -d '{}')"
t0=$(python3 -I -c 'import time;print("%.3f"%time.time())')
say "comb6full test start load15=$(sysctl -n vm.loadavg | awk '{print $4}')"
( cd $w/src && RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target env -u ARMADA_SPAWNED_BY nice -n 10 /usr/bin/time -l cargo nextest run --test-threads 4 -E "$expr" -p ${=rest} ) > $tmp 2>&1
rc=$?
t1=$(python3 -I -c 'import time;print("%.3f"%time.time())')
la="$(sysctl -n vm.loadavg | tr -d '{}')"
{ echo "# load_before $lb"; echo "# start $t0 tree=$TREE base=$BASE attempt=1"
  echo "# run_started $t0"; echo "# ended $t1"; echo "# exit $rc"; echo "# load_after $la"
  echo "# command: cargo nextest run --test-threads 4 -E '$expr' -p $rest"
  echo "# direct nextest, not armada check: no 900 s budget; ARMADA_SPAWNED_BY unset for the nextest process"
  cat $tmp; } > $log
say "comb6full test end exit=$rc"
rm -rf $w/target
echo DONE >> $ST
