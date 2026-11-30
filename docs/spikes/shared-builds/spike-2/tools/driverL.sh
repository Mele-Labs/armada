#!/bin/zsh
# Set L, one rep each, no extras. Starts after Set M is done, and each run starts only with the gate open.
S2=/tmp/armada-red/shared-builds/s2; B=2408337a02618356b3fcc966ff1c0b0ad34556e9
until grep -q 'driverM done' $S2/driverM.out 2>/dev/null; do sleep 60; done
$S2/tools/warmL.sh
runL() { $S2/tools/gatewait.sh L-$1; $S2/tools/run.sh L $1 1 $B $2; }
runL s7 d90c823032ece1cccedb289e8c9553fa4a68599c
runL s8 73cd5ca5267acc08fdaca8d9a5c986ed7514ef28
runL s10 704ec5a95ea555064320971f7cec2dd54af6a2e8
runL comb6 cc19de85eaf7433ba84a5018aff4963b0e20d17d
runL s11 fbb107dd6bb2e318ad40c2d74f462c9484a9df66
runL s12 b5904186d30b432633db605513580403f831a877
runL s14 7da78ee7db025109997de63d40d0863145c3c76d
runL s22 b33fd898eb9e5212964e261fbdd039bc935a1245
echo "driverL done"
