# Spike: Can a slot reuse one warm build of `main` across worktree paths, and what does it save?

**Answer: yes, once two build scripts are fixed, and then a one-line `fleet` edit rebuilds 2 crates at 205 CPU seconds on average (140 to 294 over 3 runs) against 262 (255 to 271) for a slot's own target that is 30 commits stale.**
That is 22% less than the slot's own target on the mean, and 39% less on the two runs made at load 5 or under (161 against 262), but the three patched runs overlap the slot's three, so the saving against a slot's own target is suggestive and not settled.
Today, with `crates/ipc/build.rs` and `crates/store/build.rs` as they are, a target warmed at one worktree path rebuilds nine workspace crates at any other path, because both scripts print `rerun-if-changed` with absolute paths.
With those two scripts patched in a scratch worktree, a clone of the warm base built at a second path compiled 0 of 295 units in 0.7 s, and building back at the first path compiled 0 again, so there was no ping-pong.
Cargo's metadata hashes never contained the worktree path, so nothing else stood in the way in these runs.
**CPU seconds move with load: the same 2-crate rebuild cost 294 at load 12.2, 181 at 4.8 and 140 at 1.9.**
So the 824 for a cold build, measured at load 19.7 and not repeated, overstates the saving against cold, and every CPU figure from before the pause is inflated by an unknown amount.

| One-line edit in `fleet`, 3 runs each | Crates compiled | CPU s (user+sys), by run | Mean | Spread (sample sd) | Load1, by run |
|---|---|---|---|---|---|
| Clone of the warm base, scripts patched | 2 (`fleet`, `armada`) | 294, 140, 181 | 205 | 80 | 12.2, 1.9, 4.8 |
| Slot's own target, warm at `main~30`, moved to `main` | 12 | 261, 255, 271 | 262 | 8 | 5.4, 3.0, 4.6 |
| Clone of the warm base, scripts as they are (1 run) | 9 | 485 | | | 9.9 |
| Empty target, cold build of `main`, no edit (1 run) | 295 | 824 | | | 19.7 |
| Empty target, cold build at `main~30`, no edit (1 run) | 295 | 714 | | | 19.0 |
| Control, `CARGO_INCREMENTAL=0`, patched base (1 run) | 15 | 253 | | | 4.4 |
| Control, `CARGO_INCREMENTAL=0`, slot's own target (1 run) | 15 | 254 | | | 4.5 |

- **Against cold**, the patched base's mean of 205 is 25% of the cold build's 824, but the cold build ran at load 19.7 and was not repeated, so the saving is not measured at equal load.
- **Against the unpatched base**, patching saved 191 CPU seconds (485 against 294) in the one pair that ran at similar load, 9.9 and 12.2.
That pair was not repeated.
- **Against a slot's own target**, the mean saving is 57 CPU seconds, with 80 seconds of spread on the patched side.
- **Wall time**, at low load: 76 and 84 s for the patched base against 106 and 109 s for the stale slot, in the two runs at load 5 or under.
- **The stale slot's rebuild was not incremental reuse.** See *The stale slot*.

Measured on 27 and 28 Nov 2026 on an 18-core Mac with 48 GiB (`hw.memsize` 51539607552) shared with about 20 live Jobs, from `bc6018a03f` (`origin/main`), with `main~30` being `3a4f8b8aad`.
Everything is `cargo build --workspace --locked -v` under `nice -n 10`, with `RUSTC_WRAPPER=` set empty (no `sccache`) except E3.
`spike-3/runs.csv` holds every run, with the load beside it, and `spike-3/` one log per run.

## Method, and what departs from the brief

- **Most runs were single runs.** The E5(a) patched and E5(c) rows have three runs each; every other figure is one run.
Each took 2 to 27 minutes, and the owner held new builds for a night.
- **The last six runs went one at a time under the owner's rule, with no load gate.** Runs 2 and 3 of each E5 row and the two controls ran on 28 Nov from 20:05 EST, at load 2 to 5, with nothing else of mine running.
- **`nice -n 10 cargo build` replaced `armada check build`.** `armada check build` honoured `CARGO_TARGET_DIR`, but it queued 26 minutes for a Check slot at a 15-minute load of 24 to 25 with 8 of 8 slots held, and its 30-minute background limit stopped it before it compiled (`E0-armada-check-queue-aborted.log`).
That is a wait, not a refusal, and it would have cost 26 minutes or more before every run.
- **The `sccache` wrapper is in `~/.cargo/config.toml`, not the repository's `.cargo/config.toml`.** `RUSTC_WRAPPER=` overrides it, and the `-v` logs name no wrapper.
- **CPU is a better figure than wall, and it is still not load-free.** `/usr/bin/time -l` counts the waited-for descendants of cargo, and with `sccache` off that includes rustc.
The same 9-crate rebuild took 649 s of wall time at load 9.5 and 2248 s at load 26.8, and the same 2-crate rebuild took 294 CPU seconds at load 12.2 and 140 at load 1.9.
- **The pause.** The owner held every new timed build from 23:37 EST on 27 Nov (04:37Z on 28 Nov).
The gate (15-minute load under 20, at most one holder of check-slots) opened at 11:10Z on 28 Nov.
E0, E1 and E2 ran before the pause on a Mac at load 10 to 60.
E3, E5 run 1 and E6 ran from 13:46Z to 15:09Z at load 5 to 19, and the driver waited 49 minutes at 14:04Z for the gate to reopen before the slot run of E5(c).
So the groups ran on differently loaded Macs.
- **E4 was skipped on the coordinator's word.** `-Z trim-paths` is nightly only and was not measured either.

## Why a warm base does not carry across paths today

Cargo reuses a workspace crate's output across paths, and it hashes the same way at both.
`-C metadata` and `-C extra-filename` of every workspace crate are identical at A and B (`fleet` is `-3811231cca97f512` in both, and one `libfleet-*.rlib` exists afterwards).
Cargo runs rustc from the workspace root with `crates/fleet/src/lib.rs` as a relative path, and hashes a workspace member's path relative to the root.

| Run, B into a target A warmed | Crates compiled | CPU s | Wall s | Load1 |
|---|---|---|---|---|
| Shared `CARGO_TARGET_DIR` | 9 | 492 | 649 | 9.5 |
| Copy-on-write clone (`cp -c -R`) | 9 | 466 | 1228 | 19.9 |
| Then A into the shared directory again | the same 9 | 566 | 2248 | 26.8 |

The fingerprint log names the cause.
`ipc` and `store` are `Dirty: the rerun-if-changed instructions changed`, and `adapters`, `config`, `api`, `fleet`, `pocket`, `armada` and `testkit` follow with `info of dependency ... changed`.
In the stored list, the files under `operations/` and `migrations/` are `/private/tmp/.../A/crates/ipc/operations/x.toml`, because `ipc/build.rs` line 77 and `store/build.rs` lines 13 and 17 print a path built from `CARGO_MANIFEST_DIR`.
Kept fresh at B: every third-party crate, `core-model`, `adapter-traits`, `verification` and `checks-runner`.
Sharing one directory ping-pongs, because the stored fingerprint names whichever tree built last.

- **A shared directory serialises builds.** A and B each ran `cargo build -p` with a one-line edit (in `pocket` and `testkit`) at the same moment on one target.
A printed `Blocking waiting for file lock on build directory` and waited for all of B's build, which ended at 2187 s at load 20 to 38.
The lock is the whole invocation.
- **`-p` is not warm against a `--workspace` base.** Those two builds compiled 105 and 76 crates, because `-p` narrows feature unification and the third-party crates hash differently.
- **Source mtimes decide freshness.** B's checkout was older than A's outputs, so the four crates above stayed fresh.
After `touch` on every B source file they rebuilt (`the file ... has changed ... after last build`).
A slot created after its base was built has every source newer than the base.
- **`fleet` also watches `packages/mods`.** The unpatched run's first dirty reason for `fleet` was `crates/fleet/../../packages/mods has changed`, an mtime on a directory outside `crates/`.
- **The clone is cheap.** `cp -c -R` of a 9.9 GB target took 9.3 s and kept mtimes.
`df` rose by 0.98 GB, which includes other Jobs' writes.
- **A first no-op rebuild is not a no-op.** `crates/fleet/build.rs` writes `src/tests/mods.inc` and watches `src/tests`, so the next build recompiles `fleet` and `armada` (20 CPU s).
Later no-ops cost 0.4 s.

## E6: the two scripts patched

The patch is `spike-3/E6-scratch-relative-rerun.patch`, applied only in the scratch worktrees under `/tmp`, never under `slot-6/crates`.
It prints `rerun-if-changed=migrations/<name>` and `operations/<name>`, relative to the package, in place of the absolute paths.
The base is patched A built into a clone of the old target, which rebuilt the same 9 crates once (329 CPU s, load 11.4).

| Run | Crates compiled | Units Fresh | CPU s | Wall s |
|---|---|---|---|---|
| Patched B into a clone of the base | 0 | 295 | 0.5 | 0.69 |
| Patched A into that same target afterwards | 0 | all | 0.5 | 0.55 |

No unit was `Dirty` in either run.
`store/build.rs` still passes absolute migration paths to `include_str!`, and it did not block reuse here.
A stale `include_str!` path at B was not tested.

## The stale slot

The slot's own target was built at `main~30` in worktree `O`, then `O` was moved to `main` with the `fleet` edit and built into the same target.
Each of the three runs started from a fresh clone of the same `main~30` target.
It compiled 12 crates for 261, 255 and 271 CPU seconds, where the unpatched base compiled 9 for 485 in its one run at load 9.9.

**The cheap rebuild was not incremental reuse.**
The control is the same edit with `CARGO_INCREMENTAL=0`, which gives every unit a different hash, so cargo found no fingerprint and compiled all 15 workspace crates from scratch with no incremental session.
That cost 254 CPU seconds in the slot's target and 253 in the patched base's, at load 4.5 and 4.4.
The slot's incremental rebuild of 12 crates cost 255 to 271 at load 3 to 5.4, about the same as 15 crates from scratch, so incremental reuse showed no saving there.

**The earlier gap came from load.**
The same 2-crate patched rebuild cost 294 CPU seconds at load 12.2 and 140 at load 1.9, so a 224-second gap between the unpatched base (485 at load 9.9) and the slot (261 at load 5.4) is well inside what load alone moves.
The slot's three runs were steady, 255 to 271, because all three ran at load 3 to 5.4.
The unpatched base was not repeated at low load, so whether a 9-crate rebuild costs more than the slot's 12 is not measured.

- **The 12 are real source changes, not paths.** The fingerprint log names `adapter-traits/src/event.rs`, `ipc/src`, `store/migrations`, `fleet/src/tests` and `xtask/src/rules_unsafe.rs` as changed, and the rest as `dependency was rebuilt`.
`git diff --stat 3a4f8b8aad bc6018a03f` over `fleet`, `ipc`, `store` and `adapter-traits` is 102 files.
- **Incremental compilation was on in the normal runs.** The `fleet` compile carries `-C incremental=<target>/debug/incremental` in all of them, and the incremental directory is named `fleet-2adwwe5vgqq93` in every target.
  The `CARGO_INCREMENTAL=0` logs carry no `incremental=` flag.
- **What the control does not isolate.** It rebuilds 15 crates and the normal run 12 (it also rebuilds `core-model`, `verification` and `acceptance`), and the patched base's 2 crates cost less than the 15 from scratch because they are fewer.
  So it shows that incremental reuse did not make the slot's rebuild cheap, and it does not give the saving incremental reuse makes on `fleet` alone.

## E3: `sccache` across paths

Private server on port 4299 with its own cache, started empty, with stats zeroed between the two builds.
A0 built into an empty target, then B0 (a second worktree of the same commit) into another empty target, both with default incremental.
The server runs the compiles, so `/usr/bin/time` does not see them; the table is the server's own counts.

| | A0 into an empty target | B0 into another empty target |
|---|---|---|
| Compile requests | 580 | 580 |
| Hits | 0 | 52 (assembler 11 of 11, C/C++ 41 of 216) |
| Misses | 492 (Rust 265, C/C++ 216, assembler 11) | 440 (Rust 265, C/C++ 175) |
| Rust hits | 0 | **0** |
| Non-cacheable calls | 79 | 79 |
| Wall s, cold build | 310 (load 5.7) | 361 (load 8.0) |

- **Across paths, `sccache` hit no Rust compile.** Leaf crates with no dependencies, such as `cfg_if`, missed at B after missing at A.
The 52 hits are C and assembler compiles from build scripts.
The cache grew from 185 MiB to 369 MiB.
- **The debug log does not say why the Rust keys differed.** Two things changed between the runs, the worktree (the working directory of rustc) and the target directory, and this run did not separate them.
The driver kept only a filtered log (`E3-default-sccache-log-filtered.txt`) and removed the 4.8 MB original, so the key inputs are not available.
That is not measured.
- **Non-cacheable reasons, from the server's stats:** `crate-type` 58, `incremental` 14, `-` 3, `-o` 2, `missing input` 2, the same in both runs.
- **The 14 `incremental` refusals are the workspace library crates:** `core_model`, `adapter_traits`, `verification`, `checks_runner`, `ipc`, `store`, `adapters`, `config`, `api`, `fleet`, `pocket`, `testkit`, `armada` and `acceptance`.
The log line is `CannotCache(incremental)` for each, in both runs.
- **The `crate-type, bin` refusals the log kept are the workspace's binaries:** `armada` (`crates/armada/src/main.rs`), `xtask`, and the build scripts of `fleet`, `ipc` and `store`.
The other 48 of the 58 are build scripts and proc-macros of third-party crates, which the filtered log did not keep.
- **`CARGO_INCREMENTAL=0` was not run,** so whether the 14 library crates would hit across paths with incremental off is not measured.
- **The `sccache` wall times** are cold builds with every Rust compile a miss, so they are the cost of a cold build at load 6 to 8 plus the server's overhead, not a saving.

## The Check bay, on real cars

Measured on 4 Dec 2026 on the owner's Fleet with `features.checkBay` on, at a one-minute load of 15 to 36, from the line Fleet writes for each car (`the Check bay checked a car`).
**A one-line `fleet` edit came back 28 s after the push on a warm bay, 18 s of it spent waiting for the bay.**
Push to verdict runs from the push the mod heard to the notice the Job was sent.
The wait runs from the push to the bay's place, so it holds the queue behind other cars as well as the place's own wait.
Each car runs `bay_check` and `bay_check_native`, `cargo check --all-targets --locked` over the workspace and over the native app, in `.armada/check-bay`.

| Car | Job | Against the bay's last car | Wait s | Push to verdict s |
|---|---|---|---|---|
| `171fd27` | App UX and Life | the first car in the log | 0.05 | 203 |
| `f7c24b2` | App UX and Life | its own next push | 0.06 | 22 |
| `c7caf24` | Block schema | another Job's branch | 0.08 | 486 |
| `a6c215e` | Check bay | a one-line `fleet` edit on `main`, after `c7caf24` | 274 | 773 |
| `85f6db6` | Check bay | the same tree as `a6c215e` | 0.04 | 12 |
| `08d69f0` | Check bay | `a6c215e` with the line undone | 18 | 28 |

- **A car costs what differs from the bay's last car, not what differs from `main`.**
  `a6c215e`, a one-line edit, followed another Job's branch on an older base and ran 499 s once its wait was over.
  Its undo, one line from the car before it, ran 10 s.
  So Jobs whose branches stand on different bases rebuild each other's differences in turn, and how often that happens was not measured.
- **12 s is the floor.** A car whose tree the bay had just checked ran both commands and found everything fresh.
- **A refused push was heard as a push.** `85f6db6` never reached the remote, and the bay checked it anyway; it is reported as an Armada bug.
- **Every car passed**, so a red car's time and its errors' file and line on a real car were not seen here; the parser's tests cover the lines.
- **Not measured:** CPU seconds per car, which Fleet does not log, and the same cars against each Job building in its own slot.

## Not measured

- **A second run of anything but the E5(a) patched and E5(c) rows.** Every other figure is one run, including the unpatched base, the cold builds and E1 to E3.
- **`CARGO_INCREMENTAL=0` in E3,** which is whether the 14 library crates would hit across paths with incremental off.
- **A slot's own target warm at `main` itself**, with only the edit to build.
The slot compared here was 30 commits behind.
- **The `fleet` test-harness build (`armada check test`).** It was not scheduled.
- **A cold build and an unpatched base at low load.** Their CPU figures (824, 714, 485) were taken at load 10 to 20 and are inflated by an unknown amount.
- **E4, `--remap-path-prefix`.** Skipped.
E1 bears on it: workspace members compile with relative source paths and their `-C metadata` holds no worktree path, so a remap is not what stands between two paths and reuse.
- **A `config` edit.** Only a `fleet` edit was measured.
- **`-Z trim-paths`** (nightly only), and **`bridge-native`**, which has its own target.
- **Whether the patch is right for the repository.** It was applied to two scratch worktrees to answer whether the scripts are the cause.
It was not run through the repository's checks, and `ipc/build.rs` and `xtask`'s protocol-id rule share `wire_hash.rs`, which it does not touch.
- **`cargo xtask verify-docs --write`.** It compiles `xtask`, so it was not run.
The file is not yet in `docs/INDEX.md`.

## Scratch left in place

- Worktrees `/tmp/armada-red/shared-builds/s3/` `A`, `B` (both patched), `A0`, `B0` and `O`, listed in `spike-3/worktrees.txt`.
- Targets `TA`, `TP` and `TO0`, 19 GB, 23 GB and 9.7 GB by `du`, mostly shared clone blocks, and `bin/` with the harness scripts.
