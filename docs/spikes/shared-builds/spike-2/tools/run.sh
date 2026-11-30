#!/bin/zsh
# usage: run.sh SET NAME REP BASE_SHA TREE_SHA [steps: build test]
# One measured run. Per set there is ONE worktree + target path ($S2/$SET/base/{src,target}) because
# crates/ipc/build.rs pins absolute paths into the target's fingerprints. Before each run:
#   1. src goes back to BASE and every file and directory gets an old mtime (2026-01-01)
#   2. target is restored from the pristine CoW clone of the warm base target
#   3. TREE is checked out over src, so only the files it changes are newer than the base build
# then `armada check build` and `armada check test --changed`, each under /usr/bin/time -l.
set -u
SET=$1 NAME=$2 REP=$3 BASE=$4 TREE=$5 STEPS=${6:-"build test"}
S2=/tmp/armada-red/shared-builds/s2
R=/Users/nickmele/Development/armada/.armada/slots/slot-6
OUT=$R/docs/spikes/shared-builds/spike-2
w=$S2/$SET/base
tag=$SET-$NAME-r$REP
avail=$(df -g /Users | awk 'NR==2{print $4}')
if [ "$avail" -lt 60 ]; then echo "STOP: only ${avail} GB free" ; exit 3; fi
[ -d $S2/$SET/base-target-pristine ] || cp -c -R $w/target $S2/$SET/base-target-pristine || exit 4
cd $w/src || exit 5
git checkout -q --detach $BASE || exit 5
find . -not -path './.git' -exec touch -h -t 202601010000 {} + || exit 6
rm -rf $w/target
cp -c -R $S2/$SET/base-target-pristine $w/target || exit 4
git checkout -q --detach $TREE || exit 6
python3 -I $S2/tools/nff.py .config/nextest.toml > /dev/null
git diff --name-only $BASE $TREE > $OUT/$tag.changed
echo "# untracked/modified before run: $(git status --short | wc -l | tr -d ' ')" > $OUT/$tag.status
for step in ${=STEPS}; do
  for attempt in 1 2 3 4 5; do
    if [ $attempt = 1 ]; then log=$OUT/$tag-$step.log; else log=$OUT/$tag-$step.a$attempt.log; fi
    tmp=$S2/tmp-$tag-$step.out; rm -f $tmp $tmp.started
    lb="$(sysctl -n vm.loadavg | tr -d '{}')"
    t0=$(python3 -I -c 'import time;print("%.3f"%time.time())')
    if [ $step = build ]; then
      ( RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target nice -n 10 /usr/bin/time -l armada check build ) > $tmp 2>&1 &
    else
      ( RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target nice -n 10 /usr/bin/time -l armada check test --changed < $OUT/$tag.changed ) > $tmp 2>&1 &
    fi
    pid=$!
    python3 -I $S2/tools/watch.py $pid $tmp.started &
    wpid=$!
    wait $pid; rc=$?
    t1=$(python3 -I -c 'import time;print("%.3f"%time.time())')
    wait $wpid
    la="$(sysctl -n vm.loadavg | tr -d '{}')"
    {
      echo "# load_before $lb"
      echo "# start $t0 tree=$TREE base=$BASE attempt=$attempt"
      echo "# run_started $(cat $tmp.started 2>/dev/null || echo none)"
      echo "# ended $t1"
      echo "# exit $rc"
      echo "# load_after $la"
      cat $tmp
    } > $log
    echo "$tag $step attempt=$attempt exit=$rc"
    # a Check ended by a budget kill or by a signal from outside is run again; the attempts are summed and counted
    grep -qE 'budget and was killed|was ended by signal' $log || break
    # a killed test run that had begun running tests starts them over on a retry: keep it as measured
    [ $step = test ] && grep -qE '^ +(PASS|FAIL) ' $log && break
  done
done
rm -rf $w/target
