#!/bin/zsh
S2=/tmp/armada-red/shared-builds/s2; R=/Users/nickmele/Development/armada/.armada/slots/slot-6; d=$S2/M/dbg
rm -rf $d; mkdir -p $d
cp -c -R $S2/M/base/target $d/target
git -C $R worktree add --detach $d/src 5a0c99c26f >/dev/null 2>&1
cd $d/src && find . -not -path './.git' -exec touch -h -t 202601010000 {} + && git checkout -q --detach 2311602bdd8c343f554a1ee531ae3d72f0090714
python3 -I $S2/tools/nff.py .config/nextest.toml > /dev/null
RUSTC_WRAPPER= CARGO_TARGET_DIR=$d/target CARGO_LOG=cargo::core::compiler::fingerprint=info nice -n 10 cargo build -p ipc --locked > $S2/dbg-ipc.log 2>&1
grep -E 'dirty|Dirty|stale|Stale|rerun|changed' $S2/dbg-ipc.log | cut -c1-400 | head -20
