#!/bin/zsh
# Run with sudo while the Mac is under load (15-minute load 20 or more).
# Three 30-second phases, each with per-cluster use (sampler) and powermetrics' per-cluster frequency and residency:
#   base: nothing added;  spin: 12 spinners;  hold: 12 spinners with kern.suspend_cluster_powerdown=1.
# It puts kern.suspend_cluster_powerdown back as it found it, even if stopped.
B=/tmp/armada-red/spike3; S=$B/power; mkdir -p $S
was=$(sysctl -n kern.suspend_cluster_powerdown)
trap 'sysctl -q kern.suspend_cluster_powerdown=$was >/dev/null' EXIT INT TERM
sysctl -n vm.loadavg > $S/load-at-start.txt
phase() {
  $B/sampler 6 > $S/cores.$1.tsv &
  powermetrics --samplers cpu_power,thermal -i 5000 -n 6 > $S/powermetrics.$1.txt 2>&1 &
  if [ "$1" != base ]; then
    for i in $(seq 1 12); do sudo -u "$SUDO_USER" /usr/bin/python3 $B/spin.py $1-$i 30 >> $S/shares.$1.txt & done
  fi
  wait
}
phase base
phase spin
sysctl -q kern.suspend_cluster_powerdown=1 >/dev/null
phase hold
sysctl -q kern.suspend_cluster_powerdown=$was >/dev/null
chown -R "$SUDO_USER" $S
for p in base spin hold; do echo "== $p"; cat $S/cores.$p.tsv; [ -f $S/shares.$p.txt ] && sort $S/shares.$p.txt | tr '\n' ' '; echo; done
echo done
