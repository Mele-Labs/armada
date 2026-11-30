#!/bin/zsh
D=/Users/nickmele/Development/armada/.armada/slots/slot-6/docs/spikes/shared-builds/spike-2
until grep -q pause_end $D/pause.txt; do sleep 30; done
R=/tmp/armada-red/shared-builds/s2/tools/run.sh; B=5a0c99c26f
$R M p4107 1 $B 2311602bdd8c343f554a1ee531ae3d72f0090714
$R M comb 1 $B 9b788f79336040d6ce47af70826157c4d31a9a1f
$R M p4104 1 $B af81593ba59e41ed1c5e077918764b605fda3c00
$R M p4101 1 $B 0c905c6632e5416e33c057cfdffedb1cb6de7af0
$R M comb 2 $B 9b788f79336040d6ce47af70826157c4d31a9a1f
$R M p4105 1 $B 412cfacebe420bf6d8e9162d715ad419525013b9
$R M p4100 1 $B 2c9fe71cd7ef31dd20bdd20eb7316dfe68a65eb6
$R M p4102 1 $B 32a506fbad27df07cc3f96a7f1cb3cdd016691fe
$R M comb 3 $B 9b788f79336040d6ce47af70826157c4d31a9a1f
$R M p4106 1 $B 48375e271d052d92cdd98c5ec4db06f6b01628ee
$R M p4109 1 $B a6998f87dc4aceee93c9f42229c560f19a86da31
$R M p4106 2 $B 48375e271d052d92cdd98c5ec4db06f6b01628ee
$R M p4107 2 $B 2311602bdd8c343f554a1ee531ae3d72f0090714
$R M p4106 3 $B 48375e271d052d92cdd98c5ec4db06f6b01628ee
$R M p4107 3 $B 2311602bdd8c343f554a1ee531ae3d72f0090714
echo "driverM done"
