#!/bin/zsh
# build and test-warm Set L's base (origin/main 2408337a02): untimed preparation, each Check started only with the gate open
S2=/tmp/armada-red/shared-builds/s2; R=/Users/nickmele/Development/armada/.armada/slots/slot-6
D=$R/docs/spikes/shared-builds/spike-2; w=$S2/L/base; BASE=2408337a02618356b3fcc966ff1c0b0ad34556e9
if [ ! -d $w/src ]; then
  mkdir -p $w
  git -C $R worktree add --detach $w/src 5a0c99c26f >/dev/null 2>&1
  (cd $w/src && find . -not -path './.git' -exec touch -h -t 202601010000 {} +)
  cp -c -R $S2/M/base-target-pristine $w/target
  (cd $w/src && git checkout -q --detach $BASE && python3 -I $S2/tools/nff.py .config/nextest.toml >/dev/null)
fi
cd $w/src
for i in 1 2 3 4 5 6; do
  $S2/tools/gatewait.sh L-base-build
  ( RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target nice -n 10 /usr/bin/time -l armada check build ) > $D/L-base-warm-build-$i.log 2>&1
  grep -qE 'budget and was killed|was ended by signal' $D/L-base-warm-build-$i.log || break
done
for i in 1 2 3 4 5 6; do
  $S2/tools/gatewait.sh L-base-test
  ( RUSTC_WRAPPER= CARGO_TARGET_DIR=$w/target nice -n 10 /usr/bin/time -l armada check test ) > $D/L-base-warm-test-$i.log 2>&1
  grep -qE 'budget and was killed|was ended by signal' $D/L-base-warm-test-$i.log || break
  grep -qE '^ +(PASS|FAIL) ' $D/L-base-warm-test-$i.log && break
done
echo warmed > $S2/L/base-warm.done
