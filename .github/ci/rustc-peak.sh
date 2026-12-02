#!/bin/sh
# RUSTC_WORKSPACE_WRAPPER for the jobs that compile Fleet, armada and the native
# Bridge: runs each of Armada's own compiles under /usr/bin/time and appends one
# line to $RUSTC_PEAK_LOG, `unit<TAB>resident KB<TAB>footprint KB`, which
# `memory_budget.py` reads against `memory-budgets.toml`. Footprint is macOS only.
# docs/practices/ci.md, *Memory on the runner*.
set -eu
rustc=$1
shift

crate= src= test= emit=link prev=
for arg in "$@"; do
  case $prev in
    --crate-name) crate=$arg ;;
    --emit) emit=$arg ;;
  esac
  case $arg in
    --test) test=1 ;;
    --emit=*) emit=${arg#--emit=} ;;
    *.rs) src=$arg ;;
  esac
  prev=$arg
done

# `rustc -vV` and the `___` probe, which cargo asks before it compiles anything.
if [ -z "$src" ] || [ "$crate" = ___ ]; then exec "$rustc" "$@"; fi

pkg=${CARGO_PKG_NAME:-$crate}
case $src in
  build.rs | */build.rs) kind=build ;;
  tests/* | */tests/*) kind="test $crate" ;;
  */src/main.rs | src/main.rs | */src/bin/*) kind=bin ;;
  *) kind=lib ;;
esac
if [ -n "$test" ] && [ "${kind%% *}" != test ]; then kind="$kind test"; fi
case $emit in *link*) ;; *) kind="$kind check" ;; esac
unit="$pkg $kind"

out=$(mktemp)
status=0
if [ "$(uname)" = Darwin ]; then
  /usr/bin/time -l -o "$out" "$rustc" "$@" || status=$?
  rss=$(awk '/maximum resident set size/ {print int($1 / 1024)}' "$out")
  footprint=$(awk '/peak memory footprint/ {print int($1 / 1024)}' "$out")
else
  /usr/bin/time -f '%M' -o "$out" "$rustc" "$@" || status=$?
  rss=$(tail -n 1 "$out")
  footprint=
fi
printf '%s\t%s\t%s\n' "$unit" "$rss" "$footprint" >> "${RUSTC_PEAK_LOG:?RUSTC_PEAK_LOG names the log the peaks go to}"
rm -f "$out"
exit "$status"
