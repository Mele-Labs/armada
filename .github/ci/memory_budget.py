"""Fails a job when one of its compiles peaked over its memory budget.

Reads the peaks `rustc-peak.sh` wrote and the budgets in `memory-budgets.toml`,
prints every unit's peak, and names each unit over its budget with its peak.
A unit with no budget is printed and never fails; a budgeted unit this run did
not compile is skipped. Linux budgets read resident memory, macOS budgets the
peak footprint. docs/practices/ci.md, *Memory on the runner*.

    python3 .github/ci/memory_budget.py <peaks log> <budgets toml> linux|macos
"""

import os
import sys
import tomllib


def read_peaks(text, platform):
    """The highest peak, in GB of 10^9 bytes as the spike reads them, of each unit in the log."""
    peaks = {}
    for line in text.splitlines():
        parts = line.split("\t")
        if len(parts) < 2 or not parts[1].strip().isdigit():
            continue
        unit, rss = parts[0], int(parts[1])
        footprint = parts[2].strip() if len(parts) > 2 else ""
        kb = int(footprint) if platform == "macos" and footprint.isdigit() else rss
        peaks[unit] = max(peaks.get(unit, 0), kb * 1024 / 1e9)
    return peaks


def judge(peaks, budgets):
    """Rows of (unit, peak GB, budget GB or None), largest first, and the units over."""
    rows = sorted(((u, p, budgets.get(u)) for u, p in peaks.items()), key=lambda r: -r[1])
    over = [r for r in rows if r[2] is not None and r[1] > r[2]]
    return rows, over


def gb(value):
    return f"{value:.2f} GB"


def report(rows, over, platform):
    measure = "peak footprint" if platform == "macos" else "peak resident memory"
    lines = [f"### Memory: {measure} of each compile", "", "| Unit | Peak | Budget |", "|---|---|---|"]
    for unit, peak, budget in rows:
        mark = " **over**" if (unit, peak, budget) in over else ""
        lines.append(f"| `{unit}` | {gb(peak)} | {gb(budget) if budget is not None else 'none'}{mark} |")
    return "\n".join(lines) + "\n"


def main(argv):
    log_path, budgets_path, platform = argv[1], argv[2], argv[3]
    with open(budgets_path, "rb") as f:
        budgets = tomllib.load(f).get(platform, {})
    try:
        with open(log_path) as f:
            text = f.read()
    except FileNotFoundError:
        text = ""
    rows, over = judge(read_peaks(text, platform), budgets)
    resident = read_peaks(text, "linux")
    for unit, peak, budget in rows:
        also = f" (resident {gb(resident[unit])})" if platform == "macos" else ""
        print(f"PEAK {unit}: {gb(peak)}{also}, budget {gb(budget) if budget is not None else 'none'}")
    if not rows:
        print("PEAK none: this job compiled none of Armada's own crates")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary and rows:
        with open(summary, "a") as f:
            f.write(report(rows, over, platform))
    for unit, peak, budget in over:
        print(f"::error title=Memory budget::{unit} peaked at {gb(peak)}, over its budget of {gb(budget)} "
              f"in .github/ci/memory-budgets.toml")
    return 1 if over else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
