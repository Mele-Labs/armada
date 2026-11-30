#!/bin/sh
# Watch line for the cluster-power test: passes once the 15-minute load is 20 or more.
l=$(sysctl -n vm.loadavg | awk '{print $4}')
if [ "$(echo "$l" | awk '{print ($1 >= 20)}')" = 1 ]; then
  printf '{"state":"passed","finished":true,"says":"The 15-minute load is %s, 20 or more."}\n' "$l"
else
  printf '{"state":"waiting","finished":false,"says":"The 15-minute load is %s; the cluster-power test waits for 20 or more."}\n' "$l"
fi
