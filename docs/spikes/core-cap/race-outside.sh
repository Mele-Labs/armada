#!/bin/zsh
# The outside half of the race: six spinners started by launchd, each a job of its own and so outside Fleet's coalition.
# Run from Terminal. Each round touches go.<round>, which starts the inside half in the Job at the same moment.
B=/tmp/armada-red/spike3; S=$B/${1:-load}
mkdir -p $S
for round in 1 2; do
  for i in 1 2 3 4 5 6; do
    launchctl submit -l armada.spike3.r$round.$i -o $S/out.r$round.$i.log -e $S/out.r$round.$i.err -- /usr/bin/python3 $B/spin.py out-r$round-$i 30 hold
  done
  touch $S/go.$round
  sleep 10
  for p in $(pgrep -f "spin.py out-r$round-"); do $B/coalition $p; done > $S/coalitions.out.r$round.tsv
  sleep 25
  cat $S/out.r$round.*.log
  for i in 1 2 3 4 5 6; do launchctl remove armada.spike3.r$round.$i; done
  sleep 10
done
echo done
