# Spike: Would one combined build and test of several Jobs' branches cost less than one each, and how often would it be red?

**Answer: the build is cheaper combined, by 3 to 6 times in CPU, and the test could not be measured to the end, because no combined tree finished inside the 900 second Check budget.**
Set M's 8 pull requests build separately in 1499 s wall and 1044 CPU seconds, and combined in 313 s and 350 CPU seconds (mean of 3).
Set L's 6 mergeable branches build separately in 2611 s and 3205 CPU seconds, and combined in 582 s and 536 CPU seconds (one run).
Every combined test run was killed at 900 s with 49% to 81% of its tests run, so the combined test costs at least 900 s and 1055 CPU seconds (M) and 1229 CPU seconds (L), and the real figure is not known.
The red rate in the merge queue is p = 0.26 per attempt, which makes a batch of 4 red 70% of the time and a batch of 8 red 91% of the time if branches fail independently.
No combined build in this spike was red, and no combined test reached a verdict on a branch fault, so the batch red rate is computed from the queue and not measured from batches.

Measured on 28 Nov 2026 (UTC) on an 18-core Mac that also carried about 20 live Jobs.
The 15-minute load average read 7 to 47 across the runs, so wall time here is mostly a statement about the load and CPU seconds are the comparison, as the owner ruled.
Raw logs, the CI query outputs and the scripts are in `docs/spikes/shared-builds/spike-2/`; `runs.csv` has one row per run and step.

## Combined against separate

### Set M, 8 merged pull requests, base `5a0c99c26f`

Build is `armada check build`; test is `armada check test --changed` with the diff's paths.
CPU is user plus system from `/usr/bin/time -l`, which counts only waited children, so a killed run's CPU is a lower bound.

| Tree | Build wall s | Build CPU s | Crates | Test wall s | Test CPU s | Tests run |
|---|---|---|---|---|---|---|
| #4100 | 89 | 86 | 5 | 154 | 155 | 53 |
| #4101 | 351 | 94 | 4 | 369 | 207 | 25 |
| #4102 | 244 | 236 | 11 | 325 | 312 | 41 |
| #4104 | 186 | 115 | 4 | 475 | 228 | 62 |
| #4105 | 0.3 | 0.8 | 1 | 0.1 | 0.1 | 0 |
| #4106, mean of 3 (test: 2 that finished) | 498 | 404 | 9 | 709 | 591 | 140 |
| #4107, mean of 3 | 0.2 | 0.7 | 0 | 0.2 | 0.1 | 0 |
| #4109 (does not compile alone) | 130 | 108 | 4 | 173 | 156 | 0 |
| **Sum of separate** | **1499** | **1044** | **38** | **2205** | **1649** | **321** |
| **Combined, mean of 3** | **313** | **350** | **12** | **at least 900** | **at least 1055** | **3760, 6264, 5729 of 7696** |

| | Separate sum | Combined | Ratio |
|---|---|---|---|
| Build wall | 1499 s | 313 s | 4.8 to 1 |
| Build CPU | 1044 s | 350 s | 3.0 to 1 |
| Build plus test wall | 3704 s | at least 1213 s | at most 3.1 to 1 |
| Build plus test CPU | 2693 s | at least 1405 s | at most 1.9 to 1 |

Spread between repetitions, which is how far to trust the means:

| Run | Wall s | CPU s |
|---|---|---|
| Combined build, reps 1 to 3 | 243, 310, 385 | 423, 279, 349 |
| Combined test, reps 1 to 3 | 900, 900, 900 (killed) | 1157, 985, 1023 |
| #4106 build, reps 1 to 3 | 626, 399, 469 | 433, 368, 412 |
| #4106 test, reps 1 to 3 | 875, 900 (killed at 113 of 140), 542 | 685, 705, 497 |

Run to run the same tree moves 20% in CPU and 60% in wall, so only the build ratios and the "at least" bounds are larger than the noise.
Two of the 8 pull requests (#4105, #4107) touch only `crates/bridge-native`, a workspace the root Checks do not build, so they cost nothing separately and nothing extra inside the batch.
#4109 does not compile on B0 alone (E0599: `GoalMet`, and no field `goal` or `orchestrator` on `KeptSubProject`), because it was cut on top of #4106.
It is in the separate sum as a red build at 130 s, and it is the one red branch in either set.

### Set L, 7 live Job branches, base `2408337a02`, one run each

All 7 do not merge: slot 8 and slot 14 conflict in `crates/store/src/lib.rs`.
The combined tree is the 6 without slot 14.
Every L run is one repetition, at `nice -n 10`.

| Tree | Build wall s | Build CPU s | Crates | Test wall s | Test CPU s | Tests run | Test result |
|---|---|---|---|---|---|---|---|
| slot 7 | 579 | 555 | 11 | 761 | 804 | 137 of 137 | green |
| slot 8 | 571 | 547 | 11 | 1812 | at least 697 | 4451 of 6159 | killed twice at 900 s; 7 tests failed in the second try |
| slot 10 | 375 | 525 | 11 | 547 | 859 | 150 of 150 | green |
| slot 11 | 429 | 546 | 11 | 900 | at least 1074 | 3720 of 4941 | killed |
| slot 12 | 314 | 505 | 11 | 900 | at least 1064 | 3603 of 4802 | killed |
| slot 14 | 345 | 522 | 11 | 900 | at least 1198 | 3431 of 5658 | killed; 1 failure, the base's |
| slot 22 | 343 | 525 | 11 | 900 | at least 1000 | 3132 of 4813 | killed; 1 failure, the base's |
| **Sum of the 6 that merge** (all but 14) | **2611** | **3205** | | **at least 5819** | **at least 5498** | | |
| **Combined, 6** | **582** | **536** | **11** | **at least 900** | **at least 1229** | **3326 of 6329** | killed |

| | Separate sum, 6 | Combined | Ratio |
|---|---|---|---|
| Build wall | 2611 s | 582 s | 4.5 to 1 |
| Build CPU | 3205 s | 536 s | 6.0 to 1 |
| Test CPU | at least 5498 s | at least 1229 s | at most 4.5 to 1 |

Every Set L branch changes a crate that the rest of the workspace sits on, so each one rebuilds the same 11 crates, about 525 CPU seconds each.
Six builds are six times that, and the combined tree pays it once.
That is the whole of the build saving, and it is why the CPU ratio is near the number of branches: the saving is the shared rebuild, not the branches' own code.
The same holds for the test step, where the test binaries of those crates compile first.
The combined tree plans 6329 tests against 6159 for slot 8 alone, so merging 6 branches added 3% more tests than the largest branch has.

## What a killed test run is, and is not

Of the 24 test runs, 11 hit the 900 second budget: the 4 combined trees, 5 of Set L's separate trees, the base alone and one #4106 repetition.
A killed run is not a red run.
The whole suite at the unchanged base was killed too (5937 of 9137 tests, `M-basefull-r1-test.log`), so the cap belongs to a Check at this load, not to merging.
What the combined test did in its 900 seconds was mostly compile test binaries, then run tests at about 1 to 3 per second.
`armada check` keeps only the last 500 lines of output, so a killed run's test count is the highest index in that tail, and a failure earlier than the tail is not seen.

Test names that failed:

| Test | Where | Reading |
|---|---|---|
| `fleet tests::session_auto::every_slot_the_session_holds_is_its_own_for_an_edit_and_a_shell_line` | The base alone (5821 of 9137), Set M combined rep 3, slot 14, slot 22 | Fails with no branch's help, so it is a base failure; whether it is flaky is not known |
| `adapters` `loadout_item::an_agent_and_a_style_are_their_markdown_file_by_file_name_or_front_matter` (the Terse.md test) | The base, first runs | Expects `terse.md`, gets `Terse.md` on a case-insensitive disk; left alone, as instructed |
| 5 `fleet tests::story::` tests and 2 `tests::session_terminal::` tests that hit the 180 s test limit | Slot 8's second try only | Not at the base and not on any other tree; not told apart between slot 8's own change and the load, because slot 8 was run once |

## Red rate

From `gh run list --workflow checks --event merge_group --limit 300` (23 Nov 22:07 to 28 Nov 01:07 UTC) and the last 100 merged pull requests.

| | Count |
|---|---|
| Merge-queue runs | 300 |
| Green | 169 |
| Red | 59 |
| Cancelled (a group rebuilt behind a failure) | 70 |
| p, red over red plus green | 59 / 228 = 0.259 |
| p counting a cancelled run as not green | 129 / 298 = 0.433 |
| The 100 merged pull requests that failed the queue at least once | 27 |
| Red `ci` on a merged pull request's final head, on the pull request | 0 of 100 |

| Batch of N | Red if each member is red with p = 0.26, independently |
|---|---|
| 1 | 26% |
| 2 | 45% |
| 4 | 70% |
| 5 | 78% |
| 8 | 91% |

Independence is assumed and is probably wrong in both directions: a queue attempt already stacks up to five entries, so p is a rate for small batches and not for one branch; and a batch of Jobs touching the same crate fails together more than apart.
What the 59 red runs failed on, by the job that was red (`ci-failure-jobs.out`):

| Failed job set | Runs |
|---|---|
| A Rust unit-test shard | 26 |
| `native` | 12 |
| `acceptance` | 7 |
| Only the `ci` roll-up | 5 |
| `foundations` | 4 |
| A shard and another job | 4 |
| Desktop or node | 1 |

What this spike's own runs add:

| | Runs | Red |
|---|---|---|
| Combined builds (3 M, 1 L) | 4 | 0 |
| Separate builds (12 M, 7 L) | 19 | 1 (#4109 alone, a cherry-pick artefact) |
| Combined tests | 4 | 0 verdicts; all 4 killed at 900 s |
| Batches that do not merge | Set L, all 7 | 1: slot 8 with slot 14, found by `git merge` in a second |

Two readings follow.
A red pull request-time `ci` is nearly absent (0 of 100), because a pull request runs only the Checks that compile; every red here is the queue's, which is the run a combined batch would replace.
The 8 pull requests of Set M were queued 2, 5, 2, 5, 2, 1, 2 and 1 times, with a red run for #4100, #4102 and #4106.

## Bisect cost

Computed, not measured, because no combined run came back red from a branch.
For a batch of N with one bad branch and no interaction between branches, a halving bisect needs ceil(log2 N) further runs: 2 for N = 4 and 3 for N = 8.
Each further run is a combined build and test of half, then a quarter, then one branch, so the three together cost about as much as testing 7 of the 8 branches again (4 + 2 + 1).
With two bad branches the count roughly doubles.
A conflict like slot 8 and slot 14 needs no run to find, but it still costs a human or a rule a decision about which branch leaves.
A combined test that cannot finish in 900 s cannot bisect either, so any batch bigger than the budget allows needs its Check budget raised or its tests sharded before bisecting is a real option.

## What it took to measure this, and what it found

| Finding | Evidence |
|---|---|
| A Check has a 900 second budget, and the cold build of `cargo build --workspace` ran past it under this load | `M-warm-base-build.log`: killed at 900 s, 1143 s real including the queue |
| The whole `test` Check does not finish in 900 s either: 5937 of 9137 tests ran by then | `M-basefull-r1-test.log` |
| A killed Check loses its CPU: `/usr/bin/time -l` reads 0.3 s user for a run that compiled for 900 s, because the rustc it started is not waited for | base-test attempts 2 and 3 |
| `crates/ipc/build.rs` writes one absolute `rerun-if-changed` path per operation file, so a target warmed at one worktree path is dirty at any other and `ipc` and everything above it rebuilds | `diag-ipc-fingerprint.log`; a branch that only touched `bridge-native` rebuilt 9 workspace crates in 14 min 27 s (`discarded/`) |
| nextest stops at the first failure, and the Terse.md test fails on this Mac with no change | `M-warm-base-test-4.log` |
| `armada check test --changed` on a change that only touches `crates/bridge-native` is "narrowed to nothing it runs" in 0.2 s | `M-p4107-r2-test.log` |
| `armada check` prints nothing until the Check ends and then only its last 500 lines, so wall time is read from the process table and a killed run's test count from the highest index | `watch.py`, `parse_runs.py` |
| A Check slot is taken one at a time: "a Check started in the last 60 seconds, and one starts at a time" | every run's log header |

Three of these change what the numbers mean.
The 900 second budget caps any run that a Job would also see killed; the harness records a kill and its retry, and the CPU of a killed attempt is a lower bound.
Every run starts from a clone of a warm target restored at one fixed path, so a run pays for its own changes and not for moving the target.
Fail-fast is turned off in the scratch worktrees' `.config/nextest.toml`, which is not a file under `crates/`, so that a red test at the base does not end every run in a minute.

## Method, as it ran

The brief's method changed in four places, each by a decision on 28 Nov.

| Change | Why |
|---|---|
| One fixed worktree and target path per set (`M/base/src`, `L/base/src`), with the target restored from a pristine clone before each run, in place of one worktree per run | The `ipc` build script above makes any other path rebuild the workspace |
| #4107 and #4109 use their own commits cherry-picked onto B0 (`2311602bdd`, `a6998f87dc`), not their heads merged | Their heads carry #4102, #4100, #4106 and others; the other six are merged as written, and the combined tree equals `main` at #4109 |
| Set L runs once each, with no extras | The coordinator's call, to spare the Mac |
| The gate was dropped at 16:37:05 UTC: every remaining run goes one at a time at `nice -n 10` whatever the load, compared on CPU seconds | The owner's rule; the earlier gate (15-minute load under 20, one holder of the check slots) never held for long enough to finish Set L |

Runs and their nice level:

| Runs | Nice | Load, 15 minutes |
|---|---|---|
| Set M, all but two | none | 7 to 34 |
| Set M #4106 rep 3's test, and #4107 rep 3 | 10 | 24 to 31 |
| Set L, all | 10 | 27 to 47 |

So the Set M comparison is unniced against unniced, and the Set L comparison is niced against niced; the two sets are not compared with each other.
Set M's rows before the rule change ran on a loaded Mac, and the CSV's `load1` and `load15` columns say how loaded.

Set M ran the combined tree 3 times, the 8 separate trees once, and #4106 (the largest) and #4107 (the smallest) 3 times each.
Set L ran 7 separate trees and the batch of 6 once each.

## The pause, the rule change, and the failed first pass

The owner asked on 28 Nov for every timed build to be held, because the builds added to the load that kept nine Jobs' Checks queued.
The hold started at 04:35 UTC (`pause.txt`); the 15-minute load average was 25.4 and Fleet's check slots had 11 holders.
The gate opened at 11:10 UTC, and the detached driver then ran Set M's first rep.
That first pass ended with exit 1 on nearly every build and test, about 60 s into each step, with Fleet's SIGTERM on the Check (`failed-first-pass/`, 95 files).
It happened only while my turn was idle; once I stayed active polling, the same runs worked.
The cause is not proven.
The orphan sweep in `crates/fleet/src/orphans.rs` was ruled out by a probe (`probe-sweep.out`, `diag-sigterm-inherited.txt`), and none of the first pass's rows are in `runs.csv`.
The owner dropped the load gate at 16:37:05 UTC; `pause.txt` has the line, and each Set L run logged `gate_dropped_for` with its load.

## Not measured

| What | Why |
|---|---|
| A combined test that finishes | All four combined tests were killed at the 900 s budget; the cost above is a lower bound, and nothing was run with a larger budget |
| Combined against separate wall time as a person would see it | The Mac was at load 7 to 47; wall is noise at that load, CPU is the comparison |
| Bisect cost by running it | No combined run came back red from a branch; the cost above is computed |
| Repetitions for Set L | None, by the coordinator's decision: one run each |
| A batch of all 7 Set L branches | It does not merge: slot 8 and slot 14 conflict, so there is nothing to build |
| Whether slot 8's 7 test failures are its own | One run, and a loaded Mac |
| Whether `session_auto::every_slot_the_session_holds_...` is flaky | It failed everywhere it ran and was not run alone |
| Failures earlier than the last 500 lines of a killed run | `armada check` drops them |
| The `crates/bridge-native` workspace | It is a workspace of its own that `armada check build` does not build, so changes to it cost the root Checks nothing; 3 of Set M's 8 pull requests touch it |
| Queue wait inside `armada check` | Read off the process table to the second, not from Fleet's own record |
| Whether Fleet's own batching would choose what this spike's trees choose | Not looked at |
| Whether the cause of the first pass's SIGTERM was Fleet | Unproven; see above |

## Worktrees left in place

| Path | At |
|---|---|
| `/tmp/armada-red/shared-builds/s2/M/base/src` | `5a0c99c26f`, the working tree every Set M run uses |
| `/tmp/armada-red/shared-builds/s2/L/base/src` | `2408337a02`, the working tree every Set L run uses |
| `/tmp/armada-red/shared-builds/s2/M/prep`, `L/prep` | the merged trees, as detached commits |
| `/tmp/armada-red/shared-builds/s2/M/comb-r1/src`, `M/p4107-r1/src`, `M/discarded-p4107-src`, `M/dbg/src` | left by the first attempts; their targets are removed |
| `/tmp/armada-red/shared-builds/s2/M/base-target-pristine`, `L/base-target-pristine` | the warm targets each run is restored from |

No dependency was added to `core-model` or `adapter-traits`, and nothing under `crates/` changed.
