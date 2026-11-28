#!/bin/zsh
# warm the test profile of a base: whole `armada check test`, repeated until it is not killed by the 900s budget
cd /tmp/armada-red/shared-builds/s2/$1/base/src
for i in 1 2 3 4; do
  ( RUSTC_WRAPPER= CARGO_TARGET_DIR=/tmp/armada-red/shared-builds/s2/$1/base/target /usr/bin/time -l armada check test ) > /tmp/armada-red/shared-builds/s2/$1/base-test-$i.log 2>&1
  grep -q 'budget and was killed' /tmp/armada-red/shared-builds/s2/$1/base-test-$i.log || break
done
echo done > /tmp/armada-red/shared-builds/s2/$1/base-warm.done
