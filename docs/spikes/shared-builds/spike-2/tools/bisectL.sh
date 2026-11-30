#!/bin/zsh
# Bisect runs of the Set L comb6 batch: build the given tree, then run the SAME test selection the combined Check ran
# (comb6-test-cmd.txt, a superset of what a half would be narrowed to, so every run sees the same tests),
# directly with nextest, no 900 s budget, nice 10, ARMADA_SPAWNED_BY unset for nextest. One run at a time.
# usage: bisectL.sh TAG TREE [TAG TREE ...]   (status lines to status.txt; DONE last)
set -u
S2=/tmp/armada-red/shared-builds/s2
R=/Users/nickmele/Development/armada/.armada/slots/slot-6
OUT=$R/docs/spikes/shared-builds/spike-2
ST=$S2/status.txt
say() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*" >> $ST; }
BASE=2408337a02618356b3fcc966ff1c0b0ad34556e9
w=$S2/L/base
while [ $# -ge 2 ]; do
tagname=$1 TREE=$2; shift 2
tag=L-$tagname-r1
say "$tagname start load15=$(sysctl -n vm.loadavg | awk '{print $4}')"
cd $w/src || exit 5
git checkout -q --detach $BASE || exit 5
find . -not -path './.git' -exec touch -h -t 202601010000 {} + || exit 6
rm -rf $w/target
cp -c -R $S2/L/base-target-pristine $w/target || exit 4
git checkout -q --detach $TREE || exit 6
python3 -I $S2/tools/nff.py .config/nextest.toml > /dev/null
git diff --name-only $BASE $TREE > $OUT/$tag.changed
echo "# untracked/modified before run: $(git status --short | wc -l | tr -d ' ')" > $OUT/$tag.status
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
  say "$tagname build attempt=$attempt exit=$rc"
  grep -qE 'budget and was killed|was ended by signal' $log || break
done
line=$(cat $S2/comb6-test-cmd.txt)
expr=${${line#* -E }%% -p *}
rest=${line#* -p }
log=$OUT/$tag-test.log
tmp=$S2/tmp-$tag-test.out
lb="$(sysctl -n vm.loadavg | tr -d '{}')"
t0=$(python3 -I -c 'import time;print("%.3f"%time.time())')
say "$tagname test start load15=$(sysctl -n vm.loadavg | awk '{print $4}')"
( cd $w/src && RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target env -u ARMADA_SPAWNED_BY nice -n 10 /usr/bin/time -l cargo nextest run --test-threads 4 -E "$expr" -p ${=rest} ) > $tmp 2>&1
rc=$?
t1=$(python3 -I -c 'import time;print("%.3f"%time.time())')
la="$(sysctl -n vm.loadavg | tr -d '{}')"
{ echo "# load_before $lb"; echo "# start $t0 tree=$TREE base=$BASE attempt=1"
  echo "# run_started $t0"; echo "# ended $t1"; echo "# exit $rc"; echo "# load_after $la"
  echo "# command: cargo nextest run --test-threads 4 -E '$expr' -p $rest"
  echo "# direct nextest, not armada check: no 900 s budget; ARMADA_SPAWNED_BY unset; bisect run, same test selection as comb6"
  cat $tmp; } > $log
say "$tagname test end exit=$rc"
done
rm -rf $w/target
echo DONE >> $ST
