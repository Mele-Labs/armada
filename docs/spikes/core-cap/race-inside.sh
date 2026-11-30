#!/bin/zsh
# The inside half: waits for go.<round>, then samples the cores for 40 s and runs six spinners from the Job's own shell,
# which shares Fleet's coalition.
B=/tmp/armada-red/spike3; S=$B/${1:-load}
for round in 1 2; do
  until [ -e $S/go.$round ]; do sleep 1; done
  $B/sampler 8 > $S/cores.r$round.tsv &
  for i in 1 2 3 4 5 6; do /usr/bin/python3 $B/spin.py in-r$round-$i 30 > $S/in.r$round.$i.log & done
  sleep 5
  for p in $(pgrep -f "spin.py in-r$round-") $$; do $B/coalition $p; done > $S/coalitions.in.r$round.tsv
  wait
  cat $S/in.r$round.*.log
done
