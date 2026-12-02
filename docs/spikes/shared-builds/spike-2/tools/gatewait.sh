#!/bin/zsh
# the owner dropped the load gate on 28 Nov: runs go one at a time at nice -n 10, whatever the load
echo "gate_dropped_for $1 $(date -u +%Y-%m-%dT%H:%M:%SZ) load15=$(sysctl -n vm.loadavg | awk '{print $4}')" >> /Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2/pause.txt
exit 0
