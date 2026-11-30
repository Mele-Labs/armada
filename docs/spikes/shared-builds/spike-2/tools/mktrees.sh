#!/bin/zsh
# usage: mktrees.sh <prepdir> <base> <outfile> ; reads lines "name args..." on stdin
cd "$1" || exit 1; B0=$2; out=$3; : > $out
while read -r name args; do
  git switch -q --detach $B0 2>/dev/null || git checkout -q --detach $B0
  git reset -q --hard $B0
  ok=ok
  for h in ${=args}; do
    case $h in
      cp:*) r=${h#cp:}; if ! git cherry-pick $r >/dev/null 2>&1; then ok=CONFLICT:$h; git cherry-pick --abort >/dev/null 2>&1; break; fi;;
      *) if ! git merge --no-edit $h >/dev/null 2>&1; then ok=CONFLICT:$h; git merge --abort >/dev/null 2>&1; break; fi;;
    esac
  done
  echo "$name $ok $(git rev-parse HEAD)" | tee -a $out
done
