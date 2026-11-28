#!/bin/zsh
# print status lines not yet shown; wait up to ~110 s for a new one
ST=/tmp/armada-red/shared-builds/s2/status.txt; M=/tmp/armada-red/shared-builds/s2/.polled
n=$(cat $M 2>/dev/null || echo 0)
for i in $(seq 1 22); do
  t=$(wc -l < $ST)
  [ $t -gt $n ] && break
  sleep 5
done
t=$(wc -l < $ST); [ $t -gt $n ] && tail -n +$((n+1)) $ST | cut -c1-200; echo $t > $M
