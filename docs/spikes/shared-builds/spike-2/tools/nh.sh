#!/bin/zsh
cargo-nextest nextest run --help | grep -i -B1 -A3 'fail-fast'
