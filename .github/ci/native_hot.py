#!/usr/bin/env python3
"""Whether a change can break the native Bridge's build with `--features hot`. Prints true or false.

    native_hot.py < changed-paths

The feature only adds gpui's hot-reload hook and `dioxus-devtools`, and gates code with
`feature = "hot"`. So only a change to what cargo resolves, or to a file that names the
feature, compiles differently under it; any other change is checked by the build without it.
docs/practices/ci.md, *The hot-reload check*.
"""
import os
import subprocess
import sys

# What cargo resolves the feature's dependencies from.
CARGO_FILES = ("Cargo.toml", "Cargo.lock")
CARGO_PATHS = (".cargo/config.toml", "rust-toolchain", "rust-toolchain.toml")

GATED = r'feature *= *"hot"'


def gated():
    """The files under the crate that name the feature, as they are in this checkout."""
    out = subprocess.run(
        ["git", "grep", "-lE", GATED, "--", "crates/bridge-native"], capture_output=True, text=True
    )
    # git grep exits 1 when nothing matches.
    if out.returncode not in (0, 1):
        raise SystemExit(f"git grep failed: {out.stderr.strip()}")
    return set(out.stdout.split())


def needs_hot(changed, gated_files):
    for path in changed:
        if os.path.basename(path) in CARGO_FILES or path in CARGO_PATHS or path in gated_files:
            return True
    return False


def main():
    changed = [line.strip() for line in sys.stdin if line.strip()]
    print("true" if needs_hot(changed, gated()) else "false")
    return 0


if __name__ == "__main__":
    sys.exit(main())
