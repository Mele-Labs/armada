#!/bin/zsh
# resume gate: 15-minute load under 20 and at most one holder of Armada's check-slots
D=/Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2
while true; do
  l15=$(sysctl -n vm.loadavg | awk '{print $4}')
  holders=$(lsof +D "$HOME/Library/Application Support/Armada/check-slots" 2>/dev/null | awk 'NR>1{print $2}' | sort -u | wc -l | tr -d ' ')
  if [ $(echo "$l15 < 20" | bc) = 1 ] && [ "$holders" -le 1 ]; then
    echo "pause_end $(date -u +%Y-%m-%dT%H:%M:%SZ) epoch=$(date +%s) loadavg=$(sysctl -n vm.loadavg) holders=$holders" >> $D/pause.txt
    echo "gate open: load15=$l15 holders=$holders"; exit 0
  fi
  sleep 60
done
