# Spike: What holds runnable work on this Mac to one six-core cluster under load?

**Answer: the cap is machine-wide, and it comes with load.**
Under load, everything on the Mac shares about 7 to 11 of its 18 cores, whoever started it.
Twelve spinners added to a Mac with about 10 idle cores added no busy cores at all.
On a quiet Mac, eighteen spinners started from a Job filled all 18 cores.
On top of the cap, work in Fleet's coalition gets less of it: under load its spinners got 2.4 to 4.6 times less than spinners in coalitions of their own.
What does the capping under load was not found; the next test is written and was not run (*Not measured*).

Measured on 28 Nov 2026 on the owner's Mac: Apple M5 Pro, 18 cores as three clusters of six (`hw.perflevel0` 6 Super cores, `hw.perflevel1` 12 Performance cores), on mains power, macOS 27 (Darwin 27.0.0), with the edge scheduler (`kern.sched: edge`).
Each figure below carries the one-minute load it was read at; the load counts runnable threads, so a load of 25 is 25 threads wanting a core.
Every file named here is beside this, in `core-cap/`.

## The tools

| File | What it does |
|---|---|
| `sampler.c` | One line every 5 s: one-minute load, busy cores, each six-core block's busy share (`host_processor_info`), `kern.sched_recommended_cores`, `kern.memorystatus_vm_pressure_level` |
| `coalition.c` | Each pid's resource and jetsam coalition ids (`proc_pidinfo` flavor 20) |
| `spin.py` | Spins for a number of seconds and prints the share of one core it got |
| `race-outside.sh` | Six spinners per round through `launchctl submit`, each a launchd job and so a coalition of its own; run from the owner's Terminal, since a Job's sandbox refuses `launchctl submit` |
| `race-inside.sh` | Waits for the outside half's signal, then six spinners from the Job's own shell, inside Fleet's coalition |
| `cluster-power.sh` | The next test, not run: `powermetrics` per cluster, and the spinners again with `kern.suspend_cluster_powerdown=1`; needs `sudo` and a load of 20 or more |
| `percore.c` | The load gate Job's sampler, copied from `armada/session-86c4b731` |

## Coalitions

Fleet's launchd job (`com.armada.fleet`, pid 85413) is resource coalition 4405.
The Job's shell and every spinner it started were in 4405 too (`under-load/coalitions.in.r*.tsv`).
Each spinner `launchctl submit` started had a coalition of its own, 4434 to 4456 (`under-load/coalitions.out.r*.tsv`).

## Under load

| UTC, 28 Nov | One-minute load | What ran | Share of a core, each | Busy cores of 18 |
|---|---|---|---|---|
| 16:39:12 to 16:39:27 | 27.6 to 30.1 | nothing added | | 8.1 to 8.5 |
| 16:39:46 to 16:39:56 | 22.1 to 24.0 | 6 spinners inside Fleet's coalition, alone | 0.49 to 0.50 | 8.7 to 9.6 |
| 17:03:34 to 17:03:59 | 14.8 to 22.0 | round 1: 6 inside and 6 outside together | inside 0.29, outside 0.71 | 7.8 to 11.3 |
| 17:04:18 to 17:04:44 | 20.6 to 27.9 | round 2: 6 inside and 6 outside together | inside 0.15, outside 0.66 | 7.1 to 7.3 |

In round 2, `cpu0-5` ran at 93 to 100% while `cpu6-11` sat at 3 to 10% and `cpu12-17` at 10 to 21% (`under-load/cores.r2.tsv`).
In round 1 the busy block moved from `cpu6-11` to `cpu0-5` to `cpu12-17` within 30 s (`under-load/cores.r1.tsv`).
In every sample all 18 cores were recommended (`0x3ffff`) and memory pressure was normal (level 1).
`pmset -g therm` had recorded no thermal or CPU power warning.

Two things follow.
The cap is not Fleet's process tree: spinners outside it starved too, at 0.66 to 0.71 of a core while about 10 cores were idle.
The coalition is a second, smaller effect: the same spinner got 0.15 to 0.29 inside Fleet's coalition against 0.66 to 0.71 outside it, in the same 30 s.
A pure spinner touches no memory, so memory stalls are not what kept it off a core; they may still slow `rustc`, which this did not measure.

## On a quiet Mac

| UTC, 28 Nov | One-minute load | What ran | Share of a core, each | Busy cores of 18 |
|---|---|---|---|---|
| 22:14:51 to 22:14:56 | 1.8 to 2.0 | nothing added | | 0.9 to 2.1 |
| 22:15:06 to 22:15:11 | 4.3 to 6.0 | 18 spinners inside Fleet's coalition | 0.89 to 0.90 | 17.9 to 18.0 |

All three blocks ran at 99 to 100% (`quiet/cores.inside-18.tsv`, `quiet/inside-18.txt`).
So the chip, a fixed scheduler setting and Fleet's coalition do not cap work on their own: the cap appears with load.

## What a quiet race would settle

The planned quiet race, six spinners inside against six outside, was not run.
It would not have told the two sides apart: twelve spinners on eighteen idle cores each get a full core wherever they start.
A quiet race with more spinners than cores, such as 18 inside against 18 outside, would settle whether the coalition costs its threads a share when the Mac is quiet, or only under load.

## Not measured

- What does the capping under load.
  Untested candidates: macOS powering whole clusters down while work is queued, the power controller choosing one cluster per thread group, and per-cluster clock limits.
  `cluster-power.sh` reads per-cluster frequency and residency and holds cluster powerdown off; it needs the owner's `sudo` at a load of 20 or more, and the load stayed under 10 from 22:00 on 28 Nov to 04:36 on 30 Nov.
- Whether `rustc` behaves as a spinner does: only spinners were raced.
- Memory stalls on real builds. The load gate Job saw memory pressure at warn on the night of 27 Nov; it was normal for every sample here.
- A load between 8 and 14, and the shape of the cap as load rises.
- Any other Mac or chip: one M5 Pro, one OS.
