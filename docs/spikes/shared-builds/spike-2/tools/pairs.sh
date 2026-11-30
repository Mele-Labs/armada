#!/bin/zsh
cd /tmp/armada-red/shared-builds/s2/L/prep
typeset -A T; T=(s7 d90c8230 s8 73cd5ca5 s10 704ec5a9 s11 fbb107dd s12 b5904186 s14 7da78ee7 s22 b33fd898)
ks=(s7 s8 s10 s11 s12 s14 s22)
out=/Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2/set-L-pairwise-conflicts.txt; : > $out
for i in {1..7}; do for j in {1..7}; do [ $j -le $i ] && continue; a=$ks[$i]; b=$ks[$j]
 if git merge-tree --write-tree $T[$a] $T[$b] >/tmp/mt.out 2>&1; then r=clean; else r="CONFLICT: $(grep -E '^CONFLICT' /tmp/mt.out | head -3 | tr '\n' ';')"; fi
 echo "$a+$b $r" | tee -a $out
done; done
