# Spike: Would one combined build and test of several Jobs' branches cost less than one each, and how often would it be red?

**Answer: combined is cheaper in CPU in both sets, 2.2 times less in Set M and about 6 times less in Set L, and a combined batch that is red can be traced to its branch, at the price of about 7 more runs.**
Set M's 8 pull requests build and test separately in 3704 s wall and 2693 CPU seconds, and combined in 669 s and 1237 CPU seconds, from one run with no 900 s budget.
Set M's combined run was red only from two failures the base also has (the Terse.md test and `session_auto::every_slot_the_session_holds_...`) and one artefact of running outside `armada check`, so nothing was bisected there.
Set L's 6 mergeable branches build and test separately in at least 8430 s and 8703 CPU seconds under the budget at load 25 to 47, and combined in 668 s and 1283 CPU seconds from one run with no budget at load 3.
Set L's combined run was red from a branch: slot 8 fails `fleet session_host::page_sealed::tests::the_native_mock_page_is_sealed_as_fleet_seals_it` and `ipc tests::shape::every_agent_body_reads_as_an_object_of_named_fields`, both alone and in the batch.
Finding that took 7 more runs, 5432 s wall and 9757 CPU seconds, which is 7.6 times the combined run's CPU.
Both combined runs were one repetition at load 3, against separate runs at load 14 to 47, so read the CPU ratios and discount the wall ratios.
Under the 900 s Check budget at load 25 or more, all 3 combined Set M tests and the combined Set L test were killed with 49% to 81% of their tests run, so a Check at that load could not have run either batch.
The red rate in the merge queue is p = 0.26 per attempt, which makes a batch of 4 red 70% of the time and a batch of 8 red 91% of the time if branches fail independently; the one batch in this spike that was red from a branch had 1 bad branch in 6.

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
| **Combined, mean of 3, under the Check's 900 s budget** | **313** | **350** | **12** | **at least 900** | **at least 1055** | **3760, 6264, 5729 of 7696 (killed)** |
| **Combined, once, no budget, load 3** | **95** | **216** | **12** | **574** | **1021** | **7696 of 7696, 3 failed** |

| | Separate sum | Combined | Ratio |
|---|---|---|---|
| Build wall | 1499 s | 313 s | 4.8 to 1 |
| Build CPU | 1044 s | 350 s | 3.0 to 1 |
| Build plus test wall, combined run with no budget | 3704 s | 669 s | 5.5 to 1 |
| Build plus test CPU, combined run with no budget | 2693 s | 1237 s | 2.2 to 1 |
| Test CPU alone, combined run with no budget | 1649 s | 1021 s | 1.6 to 1 |
| Build plus test under the 900 s budget, 3 reps | 3704 s and 2693 s | killed, at least 1213 s and 1405 s | not a ratio |

Spread between repetitions, which is how far to trust the means:

| Run | Wall s | CPU s |
|---|---|---|
| Combined build, reps 1 to 3 | 243, 310, 385 | 423, 279, 349 |
| Combined test, reps 1 to 3 | 900, 900, 900 (killed) | 1157, 985, 1023 |
| #4106 build, reps 1 to 3 | 626, 399, 469 | 433, 368, 412 |
| #4106 test, reps 1 to 3 | 875, 900 (killed at 113 of 140), 542 | 685, 705, 497 |

Run to run the same tree moves 20% in CPU and 60% in wall at load 14 to 34.
The no-budget run's build used 216 CPU seconds against 279 to 423 in the loaded reps, so it flatters the combined side by 20% to 50% on CPU; the loaded reps' test CPU of 985 to 1157 was for 49% to 81% of the tests.
Taking the loaded build mean (350 s) in its place, the combined total is about 1370 CPU seconds and the ratio about 2.0 to 1.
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
| **Combined, 6, under the budget** | **582** | **536** | **11** | **at least 900** | **at least 1229** | **3326 of 6329** | killed |
| **Combined, 6, once, no budget, load 3** | **110** | **279** | **11** | **558** | **1004** | **6329 of 6329** | 4 failed; see below |

| | Separate sum, 6 | Combined | Ratio |
|---|---|---|---|
| Build wall | 2611 s | 582 s | 4.5 to 1 |
| Build CPU | 3205 s | 536 s | 6.0 to 1 |
| Test CPU | at least 5498 s | at least 1229 s | at most 4.5 to 1 |
| Build plus test wall, combined run with no budget | at least 8430 s | 668 s | at least 12.6 to 1 |
| Build plus test CPU, combined run with no budget | at least 8703 s | 1283 s | at least 6.8 to 1 |

Every Set L branch changes a crate that the rest of the workspace sits on, so each one rebuilds the same 11 crates, about 525 CPU seconds each.
Six builds are six times that, and the combined tree pays it once.
That is the whole of the build saving, and it is why the CPU ratio is near the number of branches: the saving is the shared rebuild, not the branches' own code.
The same holds for the test step, where the test binaries of those crates compile first.
The combined tree plans 6329 tests against 6159 for slot 8 alone, so merging 6 branches added 3% more tests than the largest branch has.

### The combined test with no budget

The coordinator asked for one combined Set M test run with the Check's 900 s budget out of the way, so `tools/nobudget.sh` ran it.
It bypassed `armada check test`, because a Check is killed at 900 s and this one never finishes inside that at load 25 or more.
It ran the Check's own command line (`comb-test-cmd.txt`, printed identically by reps 1 to 3): `cargo nextest run --test-threads 4 -E 'test(/(^|::)(?:...)(::|$)/)' -p adapter-traits -p adapters -p api -p config -p fleet -p ipc`.
The union of `--changed` paths is the combined tree's diff against B0 (`M-combfull-r1.changed`).
It ran directly at `nice -n 10`, after an `armada check build` of the same tree from the same restored warm target, with nothing else running.
Its rows are `combfull` in `runs.csv`: build 94.9 s wall and 216 CPU seconds, 12 crates; test 573.5 s wall and 1021 CPU seconds, 9 crates compiled, 7696 tests run, 3 failed, 1 leaky, 32 skipped.
Load was 3 at its start and end, against 13 to 47 for every other run, so its wall time is not comparable with theirs, and its CPU is comparable only to the extent that contention changes CPU, which it does by 20% to 50% in the build.

| Failed test | Reading |
|---|---|
| `adapters loadout_item::an_agent_and_a_style_are_their_markdown_file_by_file_name_or_front_matter` (the Terse.md test) | Known base failure; left alone |
| `fleet tests::session_auto::every_slot_the_session_holds_is_its_own_for_an_edit_and_a_shell_line` | Known base failure; it failed on the unchanged base |
| `fleet tests::orphans::a_process_nothing_marked_is_left_alone` | An artefact of the bypass: the test spawns a process and expects no spawn mark, but the direct run inherited `ARMADA_SPAWNED_BY=91255:Sat_Nov_28_08:01:52_2026`, Fleet's own mark, and the test read exactly that (`left: Some((91255, ...))`) |

None of the 8 pull requests changes `orphans`, and a Check run by Fleet does not carry the mark, which is why the same test was not red in a Check.
The leaky pass is `fleet tests::session_gate::a_slot_is_read_through_the_keeper_when_fleet_holds_no_pid_for_the_agent`.
Every failure is the base's or the bypass's, so the combined run is red only from known base failures and was not bisected.
The inherited mark is also a candidate for the first pass's SIGTERM (below), which the earlier probe did not settle.

### Set L's combined test with no budget, and its bisect

The coordinator asked for the same for Set L, with `ARMADA_SPAWNED_BY` unset for the nextest process so the orphans artefact does not repeat (`tools/nobudgetL.sh`).
It bypassed `armada check test`, ran the combined Check's command line (`comb6-test-cmd.txt`: `-p api -p checks-runner -p fleet -p ipc -p store`) directly at `nice -n 10` after an `armada check build`, alone, at load 3 to 4.
Its rows are `comb6full` in `runs.csv`: build 109.8 s wall and 279 CPU seconds, 11 crates; test 558.1 s wall and 1004 CPU seconds, 8 crates compiled, 6329 tests run, 4 failed, 1 leaky, 6 skipped.
The orphans test did not fail this time, and neither did the Terse.md test, which depends on what an earlier run left behind.
Slot 8's 5 `story::` failures and 2 `session_terminal` timeouts from the loaded run did not reproduce here, in the bisect, or in slot 8 alone, so they were load and are dropped.

Four tests failed.
`session_auto::every_slot_the_session_holds_...` and `checks-runner build_slots::a_build_with_no_pool_gets_a_width_and_one_with_a_pool_gets_nothing` fail on the unchanged base with the same selection, so they are not the branches'.
The other two, `page_sealed::the_native_mock_page_is_sealed_as_fleet_seals_it` and `ipc shape::every_agent_body_reads_as_an_object_of_named_fields`, are red from a branch, so the batch was bisected.

Every bisect run uses the combined Check's test selection, which is a superset of what a half would be narrowed to, so every run sees the same 6283 to 6329 tests and a failure belongs to the tree.
Each is a build by `armada check build`, then a direct nextest at `nice -n 10` with the mark unset, one at a time, at load 3 to 5.

| Run | Tree | Build s / CPU | Test s / CPU | Failed | Reading |
|---|---|---|---|---|---|
| comb6full | slots 7, 8, 10, 11, 12, 22 | 110 / 279 | 558 / 1004 | build_slots, page_sealed, session_auto, shape | Red from a branch |
| bisA | slots 7, 8, 10 | 109 / 276 | 567 / 1005 | the same 4 | The branch is in this half |
| bisB | slots 11, 12, 22 | 110 / 282 | 571 / 999 | build_slots, session_auto | Clean of branch failures |
| base | `2408337a02` | 108 / 275 | 574 / 1019 | build_slots, session_auto, scouting `a_scout_stopped_from_its_node_ends_stopped_with_its_cost` | The base's own; scouting appears nowhere else, so it is flaky |
| s7only | slot 7 | 116 / 292 | 577 / 989 | build_slots, session_auto | Clean of branch failures |
| bisC | slots 8, 10 | 111 / 282 | 604 / 1036 | the same 4 | The branch is in this pair |
| s8only | slot 8 | 115 / 289 | 602 / 1031 | the same 4 | Slot 8 alone reproduces both |
| s10only | slot 10 | 159 / 365 | 1109 / 1617 | build_slots, session_auto, `orphans::a_pid_that_came_round_as_another_process_is_a_fleet_that_is_gone`, and 2 `session_terminal` timeouts at 180 s | Not seen in bisC, which carries slot 10; load or flake, not attributed |

The bad branch is slot 8, found in 7 runs: 5432 s wall and 9757 CPU seconds, against 668 s and 1283 CPU seconds for the batch.
A strict halving needs ceil(log2 6) = 3 runs; this took 7 because three tests failed at once, and two of them were the base's, so a base run and a second level of halves were needed to tell them apart.
s10only's 1109 s test, twice the others, is the loaded Mac of the run's last minutes and is kept in the sum.

Separate against combined on the same quiet Mac and the same selection: one branch alone costs 682 to 717 s and 1281 to 1320 CPU seconds (base, slots 7 and 8), and the batch of six costs 668 s and 1283 CPU seconds, about the same as one branch.
Six separate runs at that price would be about 7800 CPU seconds, which is an estimate from three measured runs, and the loaded separate runs read at least 8703.

## What a killed test run is, and is not

Of the 24 test runs, 11 hit the 900 second budget: the 4 combined trees, 5 of Set L's separate trees, the base alone and one #4106 repetition.
A killed run is not a red run.
The whole suite at the unchanged base was killed too (5937 of 9137 tests, `M-basefull-r1-test.log`), so the cap belongs to a Check at this load, not to merging.
The combined test needed 574 s at load 3 and was killed at 900 s at load 25 or more, so the cap bites by the load, not by the size of the batch.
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
| Combined builds (4 M, 2 L) | 6 | 0 |
| Separate builds (12 M, 7 L) | 19 | 1 (#4109 alone, a cherry-pick artefact) |
| Combined tests under the budget (3 M, 1 L) | 4 | 0 verdicts; all 4 killed at 900 s |
| Combined test with no budget (L) | 1 | 1, red from slot 8 (2 tests) plus 2 base failures |
| Combined test with no budget (M) | 1 | 1, from 2 base failures and 1 artefact of the bypass; 0 from a branch |
| Batches that do not merge | Set L, all 7 | 1: slot 8 with slot 14, found by `git merge` in a second |

Two readings follow.
A red pull request-time `ci` is nearly absent (0 of 100), because a pull request runs only the Checks that compile; every red here is the queue's, which is the run a combined batch would replace.
The 8 pull requests of Set M were queued 2, 5, 2, 5, 2, 1, 2 and 1 times, with a red run for #4100, #4102 and #4106.

## Bisect cost

Measured for Set L, computed for Set M.
Set M's one finished combined run failed only on the base's two tests and on a bypass artefact, so there was nothing to bisect; the halving cost below is what it would have been.
Set L's was bisected by running it, and the measured cost is above: 7 runs for 1 bad branch of 6, where halving alone would need 3.
For a batch of N with one bad branch and no interaction between branches, a halving bisect needs ceil(log2 N) further runs: 2 for N = 4 and 3 for N = 8.
Each further run is a combined build and test of half, then a quarter, then one branch, so the three together cost about as much as testing 7 of the 8 branches again (4 + 2 + 1).
With two bad branches the count roughly doubles.
A conflict like slot 8 and slot 14 needs no run to find, but it still costs a human or a rule a decision about which branch leaves.
The no-budget run took 574 s of test at load 3 and was not killed at 900 s only because the Mac was quiet; at load 25 or more it is killed, so a bisect of a batch this size under the budget needs its tests sharded or its budget raised.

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

The brief's method changed in six places, each by a decision on 28 Nov.

| Change | Why |
|---|---|
| One fixed worktree and target path per set (`M/base/src`, `L/base/src`), with the target restored from a pristine clone before each run, in place of one worktree per run | The `ipc` build script above makes any other path rebuild the workspace |
| #4107 and #4109 use their own commits cherry-picked onto B0 (`2311602bdd`, `a6998f87dc`), not their heads merged | Their heads carry #4102, #4100, #4106 and others; the other six are merged as written, and the combined tree equals `main` at #4109 |
| Set L runs once each, with no extras | The coordinator's call, to spare the Mac |
| A combined Set L test and 7 bisect tests ran directly with `nextest` the same way, with `ARMADA_SPAWNED_BY` unset | The coordinator's call, after the Set M run; the unset mark stopped the orphans artefact from repeating |
| One combined Set M test ran directly with `nextest`, bypassing `armada check test` and its 900 s budget | The coordinator's call: three Check runs were killed before finishing; the direct run inherited Fleet's spawn mark, which `armada check` scrubs, and one test failed for that reason |
| The gate was dropped at 16:37:05 UTC: every remaining run goes one at a time at `nice -n 10` whatever the load, compared on CPU seconds | The owner's rule; the earlier gate (15-minute load under 20, one holder of the check slots) never held for long enough to finish Set L |

Runs and their nice level:

| Runs | Nice | Load, 15 minutes |
|---|---|---|
| Set M, all but two | none | 7 to 34 |
| Set M #4106 rep 3's test, and #4107 rep 3 | 10 | 24 to 31 |
| Set L, all | 10 | 27 to 47 |
| Set M combined, no budget | 10 | 3 |
| Set L combined, no budget, and the 7 bisect runs | 10 | 3 to 5 |

So the Set M comparison is unniced against unniced, and the Set L comparison is niced against niced; the two sets are not compared with each other.
Set M's rows before the rule change ran on a loaded Mac, and the CSV's `load1` and `load15` columns say how loaded.

Set M ran the combined tree 3 times under the budget and once without it, the 8 separate trees once, and #4106 (the largest) and #4107 (the smallest) 3 times each.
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
| A combined Set M test that finishes under the 900 s budget | It finished only with the budget removed, at load 3, once |
| A combined Set L test that finishes under the 900 s budget | It finished only with the budget removed, at load 3, once |
| The no-budget combined run under load | One repetition at load 3 against separate runs at 14 to 34; its wall is not comparable and its CPU is flattered by 20% to 50% |
| Bisect of Set M | Its one finished combined run was red only from base failures and a bypass artefact |
| A bisect repeated | One pass of 7 runs, one repetition each; the 4 failing tests were not rerun alone to rule out flakes beyond the base run |
| What slot 8 changed that fails the two tests | Not looked at; the bisect names the branch, not the line |
| Combined against separate wall time as a person would see it | The Mac was at load 7 to 47; wall is noise at that load, CPU is the comparison |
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
