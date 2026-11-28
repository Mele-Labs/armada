# Spike: Can a slot reuse one warm build of `main` across worktree paths, and what does it save?

**Answer: yes, once two build scripts are fixed, and then a one-line `fleet` edit rebuilds 2 crates for 294 CPU seconds instead of 824 cold; against a slot's own stale target it saves nothing measurable.**
Today, with `crates/ipc/build.rs` and `crates/store/build.rs` as they are, a target warmed at one worktree path rebuilds nine workspace crates at any other path, because both scripts print `rerun-if-changed` with absolute paths.
With those two scripts patched in a scratch worktree, a clone of the warm base built at a second path compiled 0 of 295 units in 0.7 s, and building back at the first path compiled 0 again, so there was no ping-pong.
Cargo's metadata hashes never contained the worktree path, so nothing else stood in the way in these runs.

| One-line edit in `fleet` | Crates compiled | CPU s (user+sys) | Wall s | Load1 |
|---|---|---|---|---|
| Clone of the warm base, scripts patched | 2 (`fleet`, `armada`) | 294 | 188 | 12.2 |
| Clone of the warm base, scripts as they are | 9 | 485 | 331 | 9.9 |
| Slot's own target, warm at `main~30`, moved to `main` | 12 | 261 | 271 | 5.4 |
| Empty target (cold build of `main`, no edit) | 295 | 824 | 1612 | 19.7 |
| Empty target (cold build at `main~30`, no edit) | 295 | 714 | 398 | 19.0 |

- **Against cold**, the patched base saves 530 CPU seconds, 64% of a cold build of `main`.
- **Against the unpatched base**, patching saves 191 CPU seconds, 39%.
- **Against a slot's own target**, the patched base cost 33 CPU seconds more (13%) in one run, which is inside the run-to-run spread measured below, so this spike found no saving there.
- **Wall time** is not comparable across these rows: the load ran from 5 to 27 and each row ran once.
- **The slot's target was 30 commits stale and rebuilt 12 crates for less CPU than the unpatched base needed for 9.** The logs do not say why; see *The stale slot*.

Measured on 27 and 28 Nov 2026 on an 18-core Mac with 48 GiB (`hw.memsize` 51539607552) shared with about 20 live Jobs, from `bc6018a03f` (`origin/main`), with `main~30` being `3a4f8b8aad`.
Everything is `cargo build --workspace --locked -v` under `nice -n 10`, with `RUSTC_WRAPPER=` set empty (no `sccache`) except E3.
`spike-3/runs.csv` holds every run, with the load beside it, and `spike-3/` one log per run.

## Method, and what departs from the brief

- **Every run was one run.** The brief asked for three on timed comparisons; each took 3 to 27 minutes and the owner held new builds for a night.
No number here has a spread of its own.
- **`nice -n 10 cargo build` replaced `armada check build`.** `armada check build` honoured `CARGO_TARGET_DIR`, but it queued 26 minutes for a Check slot at a 15-minute load of 24 to 25 with 8 of 8 slots held, and its 30-minute background limit stopped it before it compiled (`E0-armada-check-queue-aborted.log`).
That is a wait, not a refusal, and it would have cost 26 minutes or more before every run.
- **The `sccache` wrapper is in `~/.cargo/config.toml`, not the repository's `.cargo/config.toml`.** `RUSTC_WRAPPER=` overrides it, and the `-v` logs name no wrapper.
- **CPU, not wall, is the figure to compare.** `/usr/bin/time -l` counts the waited-for descendants of cargo, and with `sccache` off that includes rustc.
The same 9-crate rebuild took 649 s at load 9.5 and 2248 s at load 26.8.
- **The pause.** The owner held every new timed build from 23:37 EST on 27 Nov (04:37Z on 28 Nov).
The gate (15-minute load under 20, at most one holder of check-slots) opened at 11:10Z on 28 Nov.
E0, E1 and E2 ran before the pause on a Mac at load 10 to 60.
E3, E5 and E6 ran from 13:46Z to 15:09Z at load 5 to 19, and the driver waited 49 minutes at 14:04Z for the gate to reopen before the slot run of E5(c).
So the two groups ran on differently loaded Macs.
- **The second repetitions were skipped.** The gate was closed at 15:09Z (15-minute load 8.7 but two holders), so the driver logged a SKIP for each.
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
It compiled 12 crates for 261 CPU seconds, where the unpatched base compiled 9 for 485.

- **The 12 are real source changes, not paths.** The fingerprint log names `adapter-traits/src/event.rs`, `ipc/src`, `store/migrations`, `fleet/src/tests` and `xtask/src/rules_unsafe.rs` as changed, and the rest as `dependency was rebuilt`.
`git diff --stat 3a4f8b8aad bc6018a03f` over `fleet`, `ipc`, `store` and `adapter-traits` is 102 files.
- **Incremental compilation was on in every `fleet` compile.** All four logs show `-C incremental=<target>/debug/incremental` for `fleet`, the incremental directory is named `fleet-2adwwe5vgqq93` in every target, and each target held a prior session for it (0.9 GB in the `main~30` target, 1.9 GB in clones of the warm base).
So each build had something to reuse.
- **No log says whether the compiler reused it.** Per-crate timings were not recorded.
- **The same 9 crates cost 329, 466, 485, 492 and 566 CPU seconds across five runs.** Those runs were at load 11.4, 19.9, 9.9, 9.5 and 26.8, and the cost does not follow the load.
The gap between the stale slot and the unpatched base is 224 seconds, inside a 237-second spread for one workload.
- **The slot's run had the lowest load of all, 5.4.**

**Same-path incremental reuse is a candidate and is not measured.**
The lowest nine-crate cost (329) was patched A built at A over a target whose last `fleet` session was A's, and the slot rebuilt at its own path.
But the 566-second run was also A at A, so one run each cannot separate it from load and from noise.
The control is the same edit at the same path with `CARGO_INCREMENTAL=0`, or with `debug/incremental/fleet-*` removed, three times each.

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

## Not measured

- **A second run of anything.** Every figure is one run.
- **`CARGO_INCREMENTAL=0`, in E3 and as the control for the stale slot.**
- **A slot's own target warm at `main` itself**, with only the edit to build.
The slot compared here was 30 commits behind.
- **The `fleet` test-harness build (`armada check test`).** It was not scheduled.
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
