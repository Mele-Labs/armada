#!/bin/sh
# Watch line for the quiet control: passes once the 15-minute load is under 10.
l=$(sysctl -n vm.loadavg | awk '{print $4}')
if [ "$(echo "$l" | awk '{print ($1 < 10)}')" = 1 ]; then
  printf '{"state":"passed","finished":true,"says":"The 15-minute load is %s, under 10."}\n' "$l"
else
  printf '{"state":"waiting","finished":false,"says":"The 15-minute load is %s; the quiet run waits for under 10."}\n' "$l"
fi
