# Spike: Where does a CI test shard's compile go, and would sccache or a nextest archive shorten it?

**Answer: neither pays on landing time, so neither was taken.**
The compile of the whole `test` Check is 278 seconds of wall time, and 212 of them are one unit: `fleet`'s own test harness, which starts at 66 seconds and ends the build.
sccache caches only rlib and staticlib compiles, so at best it takes off the libraries before that unit; a nextest archive saves runner time but puts a second job, and a second wait for a runner, on the queue's path.
What it did find: a pull request's `test_compile` never restored `main`'s cache, and compiled every third-party crate on 5 of 6 pull requests; restoring it saved crates compiled, not time.
What did pay, on 6 Nov: type-checking Armada's own crates on four threads with no debug info takes 31% off `fleet`'s test harness (*Four threads and no debug info*).
The four threads were dropped on 28 Nov: with them the compile ran the 16 GB runner out of memory and the runner died (*Memory*).
What did not, on 6 Nov: splitting `fleet`, measured as a prototype that took 13 s off a shard's 265 s compile (*Splitting fleet*).
On a developer Mac on 30 Nov, a cold `fleet` test harness compile peaked at 13.3 to 19 GB whatever the profile or thread count, and at 6.3 GB after a one-line edit (*Memory on a developer Mac*).
On 1 Dec, moving retro, the Logbook and the system map into crates of their own took `fleet`'s library from 4.87 to 4.66 GB, and each new crate compiles under 0.3 GB (*Fleet's subsystems in crates of their own*).
On the runner every `fleet` compile now peaks under 4 GB, and each has a budget of its peak plus 25% that fails `ci` (*The memory budget*).
On 2 Dec the native Bridge's app moved into its library, the first step of splitting it into crates, at the same 7.4 GB peak (*The native Bridge split into crates*).

Measured on 5 Nov 2026 on a 4-core, 16 GB `ubuntu-latest` runner, run 42111453908, from a branch that was never merged.
The job was named `test` so rust-cache restored `main`'s own entry, `ci1-test-test-Linux-x64-0fb4cc59-4b1d9d8e`, as a queue shard does.
`ci-test-compile-units.csv` beside this holds every unit cargo's `--timings` report named; `ci-test-compile-links.log` every link.

## The compile

`cargo test --workspace --exclude acceptance --no-run --locked --timings`: the test binaries of the whole `test` Check.

| | Seconds |
|---|---|
| Wall time | 278 |
| Units compiled | 38, every one a workspace crate. No third-party crate compiled: rust-cache holds all of them |
| Test harnesses (`lib (test)`, `bin (test)`, `test`) | 576 of compile time across units |
| Libraries and the `armada` binary | 300 |
| Build scripts | 2 |
| Linking, 22 executables | 14.6 in all; the longest, `armada`'s test binary, 3.3 |

| Unit | Starts | Takes |
|---|---|---|
| `fleet` lib (test) | 66 | 212, and ends the build at 278 |
| `armada` lib (test) | 131 | 111 |
| `armada` lib | 111 | 110 |
| `api` lib (test) | 84 | 78 |
| `fleet` lib | 58 | 73 |
| `ipc` lib (test) | 7 | 64 |

From 131 seconds on, `fleet`'s test harness is nearly the only thing compiling on four cores.

## sccache

sccache refuses any Rust compile that is not an rlib or a staticlib (`src/compiler/rust.rs`, `crate-type`), so a test harness is never a hit.
Warm, it could take the libraries before `fleet`'s test harness, at most the first 66 seconds.
Its entries also have to be written where a merge group can read them, which is `main`'s scope only, and after #3308 a push to `main` the queue already passed compiles nothing.
Not taken.

## A nextest archive

`cargo nextest archive` of the same set wrote 371 MB, 19 binaries, and uploaded in 5 seconds.
A queue shard on 5 Nov 2026 spent its 427-second Check about 162 seconds compiling and 265 running 941 tests.

| Per queue run | Today | One compile job, four shards from the archive |
|---|---|---|
| Path to the last test | one shard, about 7.6 min | compile job about 3.4 min, a wait for a runner, then a shard about 4.8 min |
| Runner time on `test` | about 30 min | about 23 min |

It saves runner time and lengthens the path a landing waits on, by about 0.6 minutes and a runner wait, which was a median 5.3 minutes before #3308.
Not taken: the brief was a faster landing.
Worth measuring again if runner waits fall after #3308 lands.

## What was found instead

`test_compile`, a pull request's job, passed `key: test` to rust-cache, which adds the job's id to the key.
It looked for `ci1-test-test_compile-…`, which no run on `main` writes, and printed `No cache found` on 5 of the 6 pull requests before 5 Nov 2026; its Check took 281 to 352 seconds.
It now restores `ci1-test-test-…` (`docs/practices/ci.md`, *What runs when*), and compiles 61 crates where it compiled 318, but no faster (*After*).

## After

Read on 5 Nov 2026 from the real runs either side of #3308 and #3310, every one green.

| | Before | After |
|---|---|---|
| A push to `main`: jobs that ran | 23, on each of 6 pushes | 6, on each of 2 pushes |
| A push to `main`: `ci` green after it started | 820 to 941 s | 181 and 196 s |
| A queue run's `plan` | 121 to 194 s, 18 runs | 28 to 31 s, 3 runs; the two started before `main`'s binary was saved built it, 140 and 147 s |
| A pull request's `plan` | 125 to 182 s | 25 s, #3314 |
| A queue run's slowest `test` shard | 116 to 704 s, 14 runs | 607 and 698 s, 2 runs. Nothing here changed the shards |
| `test_compile`, whole workspace and `acceptance` | 281 s cold, 318 crates, run 42111811461 | 366 s warm, 61 crates, run 42113789320 |

The test compile inside those two `test_compile` runs took 229 s cold and 284 s warm, and the timing trial's 278 s warm: the same work varies by a minute from runner to runner, and the third-party crates compile beside `fleet`'s harness rather than before it.
A narrowed `test_compile` with the cache has not run yet.

## Four threads and no debug info

Measured on 6 Nov 2026 on the same runner, runs 42136994178 and 42138933640, from a branch never merged.
Each variant touched `crates/fleet/src/lib.rs` and ran `cargo rustc -p fleet --lib --profile test` with every dependency warm, three times each, interleaved.

| `fleet`'s test harness alone | Mean s | Runs s |
|---|---|---|
| As `main` builds it | 134.6 | 135.3, 133.3, 135.2 |
| `-Cdebuginfo=0` | 119.8 | 127.2, 114.3, 117.8 |
| `-Zthreads=4` | 105.0 | 115.6, 97.5, 102.0 |
| Both | 92.9 | 89.9, 90.7, 98.2 |
| `-Ccodegen-units=16`, one run | 111.1 against 104.0 | Slower; not taken |

`-Ztime-passes` on one run of 112 s: type checking 28, borrow checking 18, coherence 15, the monomorphization walk 25, codegen 56 of which LLVM 28, linking 2.
The front end runs on one thread unless told otherwise, which is why four threads pay on a four-core runner.

So `test` and `test_compile` set `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0`, and `RUSTC_WORKSPACE_WRAPPER` to `.github/ci/rustc-threads.sh`, which adds `-Zthreads=4` and `RUSTC_BOOTSTRAP=1` for Armada's own crates only.
A third-party build script never sees `RUSTC_BOOTSTRAP`, so none switches to nightly-only code.
A failing test's panic still names its file and line; a backtrace in CI loses its line numbers.
A person's machine and the shipped build are unchanged.

Two other levers were measured and not taken.
`TMPDIR` on `/dev/shm`: the store and `fleet` suites went from 255 to 212 s, and 8 tests failed; the runner's disk is ext4 with `nobarrier` and `data=writeback`, so a sync is already cheap.
The slowest test, `a_numbered_file_converts_at_every_count_the_old_list_had` at 55 to 101 s, was cut instead by #3323.

## Memory

Measured on 28 Nov 2026 on 4-core, 16 GB `ubuntu-latest` runners, from a branch never merged.
Each variant ran `cargo nextest run --workspace --exclude acceptance --no-run` with `main`'s `test` cache restored, and sampled `free -m` and the five largest processes every 5 s.

| Variant | Run, job | Least free | Largest compiles | Compile |
|---|---|---|---|---|
| Four threads, as `test` had it | 46104038611, 140852663366 | ran out | | The runner died 4 min in; the job hung to its 40 min limit with no log |
| One thread | 46104038611, 140852663073 | 1,828 MB | `fleet` 7.4 GB, `armada` 3.6 and 3.4 GB | 6 min 28 s |
| One thread, again | 46107669759, 140863953071 | 1,260 MB | `fleet` 7.7 GB, `armada` 3.8 and 3.7 GB | 6 min 51 s |
| Four threads, `CARGO_BUILD_JOBS=2` | 46104038611, 140852663312 | 2,376 MB | `fleet` 9.8 GB, `armada` 3.8 GB | 6 min 34 s |
| One thread, `CARGO_BUILD_JOBS=2` | 46107669759, 140863952927 | 2,841 MB | `fleet` 9.9 GB, `armada` 3.5 GB | 8 min 17 s |
| One thread and 8 GB more swap, as `test` has it now, three runs | 46109342855 | 2,036, 1,600 and 1,474 MB, at most 384 MB of swap | | 5 min 22 s, 6 min 42 s, 6 min 55 s |

An earlier run, 46103000549, ran the four test shards whole with four threads and streamed output.
All four passed, with 893 to 1,965 MB free at least, all of it during the compile; the tests themselves held about 1 GB.
A trace of every TERM, KILL, INT, HUP and QUIT signal found none sent to the runner's own processes, and the kernel log named no out-of-memory kill.

`CARGO_BUILD_JOBS` is not a ceiling under `armada check`, which sets it to the runner's width (`crates/checks-runner/src/build_slots.rs`), so the two-job rows are not what a Check would do without a change to the runner.
That one-thread `fleet` read 9.9 GB with two jobs and 7.7 GB without is not explained; a 5 s sample may catch a different moment of the same compile.

## Memory on a developer Mac

**No profile setting and no thread count takes a cold `fleet` test harness compile under 8 GB on a Mac: the least was 13.3 GB.**
After a one-line edit, with incremental on, every variant peaked at 6.2 to 6.3 GB, so the memory is the size of the one compile and not how many threads run it.

Measured on 30 Nov 2026 on the owner's 12-core, 32 GB Mac, rustc 1.99.1, one build at a time, from a branch never merged.
Each variant touched `crates/fleet/src/lib.rs`, removed `fleet`'s incremental folder, and ran `cargo test -p fleet --lib --no-run` with every dependency warm (*cold*); then added one function to `crates/fleet/src/daemon.rs` and ran it again (*edit*).
Profile variants were passed as `--config profile.test.package.fleet.<key>=<value>`.
A `RUSTC_WORKSPACE_WRAPPER` timed only `fleet`'s compiles with `/usr/bin/time -l`, and before each build waited until no other rustc held 2 GB and at least 8 GB was free or reclaimable.
Builds took tokens from Fleet's compiler pool of 8, except the thread rows, which gave the harness's rustc a jobserver of its own with that many tokens.
Peak is the macOS *peak memory footprint*, which counts pages the compressor holds; resident memory read 5 to 10 GB for the same builds, because the compressor was squeezing them.
`ci-test-compile-mac.log` beside this holds every line the wrapper wrote.

| `fleet`'s test harness | Cold, s | Cold peak | Edit, s | Edit peak |
|---|---|---|---|---|
| As `main` builds it | 282 | 14.7 GB | 37 | 6.3 GB |
| As `main` builds it, again | 258 | 14.9 GB | 37 | 6.3 GB |
| `incremental = false` | 202 | 14.3 GB | 276 | 14.1 GB |
| `codegen-units = 16` | 311 | 15.0 GB | 41 | 6.3 GB |
| `codegen-units = 1` | 550 | 19.0 GB | 77 | 6.3 GB |
| `debug = 0` | 473 | 13.7 GB | 72 | 6.2 GB |
| One thread | 912 | 13.3 GB | 76 | 6.3 GB |
| Two threads | 303 | 13.7 GB | 35 | 6.3 GB |
| Four threads | 297 | 14.6 GB | 37 | 6.3 GB |

`fleet`'s library alone, not its tests, compiled in 72 s at a 3.8 GB peak.
`-Zno-parallel-llvm`, to run code generation on one thread, is gone from rustc 1.99 (`unknown unstable option`).
Swap stood at 6.5 to 10 GB through the runs, from the Mac's other work, so the cold times vary more than the peaks; the `debug = 0` cold time is not a cost of the setting.

`-Ztime-passes` on one cold harness build, read as resident memory, put 3.1 GB on the frontend by the end of borrow checking.
The monomorphization collector then added 1.6 GB in 70 s and generating LLVM IR another 1.4 GB in 56 s, which is `Fleet` built again for the fakes.
Coherence checking took 36 s, across `Fleet`'s 503 `impl<H, V, W>` blocks.

## Splitting fleet

Measured on 6 Nov 2026 on the same runner with the shards' settings, runs 42161928164, 42164177926 and 42168375559, from branches never merged.

Splitting `fleet`'s code into crates was ruled out from its shape.
144 of its 220 modules form one cycle through `daemon`, and 139 modules, 84% of its code, add methods to `Fleet`, which cannot leave `Fleet`'s crate.

`fleet`'s harness compiled in 106 s, and in 14 s with `src/tests/` taken out, so its 88,800 lines of tests cost about 92 s.
`cargo llvm-lines` found why the rest of `fleet` costs so little there: `Fleet<H, V, W>` is generic over its three adapters, so its methods are generated only where the types are named.
`armada` generated 3.5 M lines of `Fleet` for the real adapters, the harness 3.3 M for the fakes, and `fleet`'s library none.

So the prototype, `armada/proto-dyn-fleet`, held the adapters as trait objects (`3f8737581e`) and then moved `src/tests/` to `crates/fleet/tests/suite` (`cbe9730709`).

| Seconds, two runs each | `main` | Trait objects | Trait objects, suite out |
|---|---|---|---|
| A shard's whole compile | 260, 271 | 258, 250 | 252, 253 |
| Every `fleet` test target | 122, 121 | 122, 123 | 113, 115 |
| `fleet`'s harness, or the suite once moved | 107, 109 | 107, 109 | 103, 105 |
| `armada` | 73, 83 | 70, 77 | 80, 78 |
| What `armada check test` rebuilds after a `daemon.rs` edit, incremental | 35.1 | 33.7 | 37.5 |

Trait objects moved 1.6 M generated lines from `armada` into `fleet`'s library, and neither compile moved beyond the 10 to 18 s two runs of one build differ by.
Moving the suite out took 3.7 M generated lines and 4 s off it.
The time is in the test code itself, wherever it compiles, and what in it costs most was not counted.

Memory was not measured then.
On 30 Nov, on the Mac and by the method of *Memory on a developer Mac*, the prototype's largest compile peaked at 5.6 GB against 8.3 GB for the commit it was cut from:

| 30 Nov, owner's Mac | Cold, s | Peak |
|---|---|---|
| `aaacebe710`'s harness, its first build | 131 | 8.3 GB |
| The prototype's `fleet` library | 32 | 2.8 GB |
| The prototype's `suite` | 188 | 5.6 GB |

A second build of `aaacebe710`'s harness, after removing its incremental folder, took 16 s at 3.8 GB, which no cold build can, so it is left out.

`fleet`'s source has grown from 221,000 lines then to 336,000, and its harness's peak to 14.7 GB.
Not taken then, so `docs/practices/rust.md`'s rule that unit tests live beside their code stood until *Fleet's tests out of its library*.

## Fleet over trait objects

**Holding the adapters as trait objects took `fleet`'s library to 4.7 GB and left its test harness at 14.8 GB, because the harness compiles the whole crate again whatever `Fleet`'s shape.**
Before, the harness built generic `Fleet` once, for the fakes, and `armada` built it for the real adapters, so neither compile held it twice.
After, every `Fleet` method is compiled once in the library and once more in the harness, reachable from a test or not.
The harness's peak falls only when the tests leave the crate and link the library, which is armada-b6yr.2.

Measured on 1 Dec 2026 on an 18-core, 48 GB Mac, rustc 1.98.1, one build at a time, by the method of *Memory on a developer Mac*, with no wait for quiet: Fleet paused and resumed the builds when memory ran short, so the times include pauses and are not compared.
`main` is `2e93fbbec8`; the change is armada-b6yr.1's branch on it.

| `fleet`, peak footprint | `main` | Trait objects |
|---|---|---|
| Library, cold | 4.14 GB | 4.69 GB |
| Test harness, first build | 15.4 GB | — |
| Test harness, cold | 3.9 GB, see below | 14.8 GB |

`main`'s cold harness read 3.9 GB footprint against 11.4 GB resident: Fleet paused it partway, and a footprint below resident is not a reading, so its first build, which had no incremental folder either, stands for it.

## Fleet's tests out of its library

**Moving `fleet`'s 5,074 tests into eight test programs took its largest test compile from 15.1 GB to 3.5 GB, and every program compiles under 1.7 GB.**
The harness had compiled the whole library again under `cfg(test)` beside the tests.
A program links the library already built and compiles only its own tests, in 4 to 10 seconds.
One compile stays over 5 GB: `api::router` built over `Fleet`, which `armada` builds too.

Measured on 30 Nov 2026 on the 18-core, 48 GB Mac of *Fleet over trait objects*, rustc 1.98.1, by the method of *Memory on a developer Mac*: one `cargo` build at a time, cold (the crate's incremental folder removed, `lib.rs` touched) with every dependency warm, and `ci-test-compile-programs.log` beside this holds every line the wrapper wrote.
The load average was 2 to 4; nothing waited for quiet.
`main` is `1054531358`, step 1 merged; the change is armada-b6yr.2's branch on it.

| `fleet`, peak footprint, cold | `main` | Tests as programs |
|---|---|---|
| Library, as `armada` builds it | 4.82 GB, 39 s | 4.94 GB, 37 s |
| Library, with `test-support` | — | 4.87 GB, 41 s |
| Test harness: the library under `cfg(test)` | 15.13 GB, 121 s | 3.46 GB, 25 s, its inline tests only |
| `fleet-support`, the fixtures the programs share | — | 0.59 GB, 3 s |
| `fleet-router`, the router over `Fleet` | — | 6.13 GB, 36 s |
| `session` program, 1,041 tests | — | 1.61 GB, 10 s |
| `project`, 442 | — | 1.21 GB, 7 s |
| `fleet`, 881 | — | 1.13 GB, 10 s |
| `operator`, 656 | — | 1.08 GB, 6 s |
| `job`, 486 | — | 0.95 GB, 5 s |
| `feature`, 381 | — | 0.90 GB, 5 s |
| `pull`, 495 | — | 0.83 GB, 4 s |
| `workflow`, 454 | — | 0.76 GB, 5 s |

**The router is the weight the tests carried.**
`fleet-support` first held the two helpers that build `api::router` over a Fleet, and peaked at 6.3 GB; with them stubbed it peaked at 1.1 GB.
`api::router` is generic over the daemon, so the crate that names `Fleet` builds every route again: `armada`'s own library, which builds the same instantiation, peaked at 6.40 GB on the same Mac.
`fleet-router` holds that one instantiation so its cost is one crate's, and taking it under 5 GB is a change to `api`, not to `fleet`'s tests.

The library peaks at 4.8 to 4.9 GB with or without the feature, so opening its modules to the programs cost it nothing measurable; two builds of one commit differ by 0.1 GB.
The test programs' footprints sit below their resident memory, unlike the harness's: they map `fleet`'s metadata from disk, which resident memory counts and the footprint does not.

Every test name on `main` is on the branch, once: 5,074 each, counted as `cargo nextest list -p fleet` counts them, from each test binary's `--list --format terse`.

## Fleet's subsystems in crates of their own

**Moving retro, the Logbook and the system map out of `fleet` took its library's cold peak from 4.87 to 4.66 GB, and each new crate compiles cold under 0.3 GB.**
The three are about 8,700 lines of `fleet`'s 336,000; 1,800 lines of them stay in `fleet` as glue, where they reach session hosting, the repositories served or tracking.
What moved is cheap to compile on its own: the largest new crate peaks at 0.26 GB.
`fleet`'s library falls only as the code that leaves it, so its 3 GB target in armada-b6yr.3 waits on the larger subsystems: lifecycles, autopilot, the Operator, the feature library and, last, session hosting.

Measured on 1 Dec 2026 on the 18-core, 48 GB Mac of *Fleet over trait objects*, rustc 1.98.1, by the method of *Memory on a developer Mac*: one `cargo build -p <crate> --lib` at a time, cold (the crate's incremental folder removed, its `lib.rs` touched) with every dependency warm.
`main` is `74882be43d`, armada-b6yr.2 merged; the change is armada-b6yr.3's first part on it.
The load average was 2 to 7; nothing waited for quiet.
`ci-test-compile-crates.log` beside this holds every line the wrapper wrote; each new crate was built twice, alone and then under `fleet`'s features, and both are in it.

| Peak footprint, cold | `main` | Subsystems out |
|---|---|---|
| `fleet` library | 4.89 GB, 38 s; 4.85 GB, 43 s | 4.66 GB, 40 s; 4.65 GB, 39 s |
| `fleet-context`: the store lock, the clock, the model-call runner, the prompts table | — | 0.11 GB, under 1 s |
| `fleet-retro` | — | 0.14 GB, 1 s |
| `fleet-system-map`, with the module and file readers the feature library shares | — | 0.26 GB, 1 s |
| `fleet-logbook` | — | 0.19 GB, 1 s |

**The shape the other parts reuse.**
A subsystem's crate holds a struct with a `fleet_context::Context` (the store, the clock, the run id), and every method that reaches only those and its own state.
What else it needs of Fleet, such as the prompts in force or a model to ask, Fleet hands it per call; what reaches a subsystem still in `fleet` stays in `fleet` as a thin `impl Fleet` that calls the struct.

## Lifecycles and autopilot in crates of their own

**Moving lifecycles and autopilot out of `fleet` took its library's cold peak from 4.66 to 4.60 GB, and each new crate compiles cold at 0.13 GB or less.**
About 3,350 lines moved, and `fleet`'s library source went from 185,400 lines to 182,500.
3,450 lines stay in `fleet` as glue, where they publish, start Sessions, or reach the repositories, the trackers, the forge and session hosting.
Neither needed more of Fleet than the `Context` part 1 made: a book method that needs something of Fleet's, such as a Job's lifecycles or the pass's memory, is handed it per call.

The 0.06 GB is no more than two sittings of one build differ by.
Before the rebase onto part 1's Logbook, the same change read 4.74 and 4.72 GB against 4.74 and 4.72 GB for its base.
`fleet`'s peak falls with the code that leaves it, about 1.5% of it here, so the 3 GB target waits on the feature library and session hosting.

Measured on 1 Dec 2026 on the same Mac, rustc 1.98.1, by the method of *Fleet's subsystems in crates of their own*, both sides in one sitting.
The base is `ebed990c71`, part 1's tip; the change is `ab9dd3ecdb`, armada-b6yr.3's second part on it, measured before its rebase onto `main` left its tree unchanged.
The load average was 3 to 6; nothing waited for quiet.
`ci-test-compile-crates.log` holds both sittings, after part 1's lines.

| Peak footprint, cold | Part 1's tip | Lifecycles and autopilot out |
|---|---|---|
| `fleet` library | 4.65 GB, 45 s; 4.67 GB, 41 s | 4.60 GB, 43 s; 4.60 GB, 44 s |
| `fleet-lifecycles` | — | 0.11 to 0.12 GB over four builds, under 1 s |
| `fleet-autopilot` | — | 0.13 GB over four builds, under 1 s |

## The feature library in a crate of its own

**Moving the feature library out of `fleet` took its library's cold peak from 4.61 to 4.65 GB down to 4.49 to 4.51 GB, and the new crate compiles cold at 0.30 GB.**
6,790 lines are in `fleet-feature-library`, and `fleet`'s library source went from 182,500 lines to 176,400.
4,130 lines stay in `fleet` as glue, where they ask a model, reach a hosted Session, the Operator, the forge or picture capture, or read the request environments.
The `Context` did not widen: the `Library` is built with it and Fleet's id mint, and is handed the projects held per call.

**`fleet`'s library is still over the 3 GB target, and session hosting is what takes it under next.**
Over parts 1, 2 and this one the peak fell 0.02 to 0.03 GB for each thousand lines that left, about the 0.025 GB that `fleet`'s 182,500 lines at 4.6 GB average.
At that rate 3 GB is about 120,000 lines, 56,000 fewer than now.
Session hosting is 45,900 of them and the Operator, which another change deletes, 5,200; the two together read as about 3.2 GB.

Measured on 1 Dec 2026 on the same Mac, rustc 1.98.1, by the method of *Fleet's subsystems in crates of their own*, both sides in one sitting.
The base is `ccc69d683a`, `main` with part 2 merged; the change is `0b7f51d4e5`, armada-b6yr.3's fourth part on it.
The load average was 3 to 5; nothing waited for quiet.
`ci-test-compile-crates.log` holds the sitting, after part 2's lines.

| Peak footprint, cold | `main` | Feature library out |
|---|---|---|
| `fleet` library | 4.65 GB, 35 s; 4.61 GB, 34 s | 4.49 GB, 33 s; 4.51 GB, 33 s |
| `fleet-feature-library` | — | 0.29 to 0.30 GB over four builds, 1 to 2 s |

## The memory budget

**On the runner every `fleet` compile now peaks under 4 GB resident and `armada`'s library at 4.2 GB, and the native Bridge's test harness at 8.6 GB footprint, so each takes a budget of its own figure plus 25%.**
A shard had 5.8 to 6.1 GB free at least and used no swap, where on 28 Nov it had 1.3 to 1.8 GB (*Memory*).
The largest compiles are `armada`'s library, `fleet`'s and `fleet-router`, at 4.20, 3.90 and 3.77 GB.
Every `fleet` test program peaks at 1.9 to 2.7 GB on the runner, against 0.8 to 1.6 GB footprint on a Mac: they map `fleet`'s metadata, which resident memory counts and the footprint does not (*Fleet's tests out of its library*).

**Two runs of the same source read 2 to 9% apart, every unit in the same direction.**
The second read higher on every unit, by 0.06 GB for `fleet`'s library and 0.35 GB for `armada`'s, on the same runner image, `ubuntu-26.04` 20261122.9.1, and the same rustc, 1.100.1.
Within one run the four shards agree to 0.21 GB.
Why two runs differ was not found, so each budget is the higher run's figure plus 25%, and a unit near its budget may need a third reading before it is called a regression.

Measured on 1 Dec 2026 by two dispatches of the workflow, from branches never merged.
Run 46598667350 is on `a1b1926648`, `main` at `ccc69d683a` with armada-b6yr.3's fourth part and this change merged.
Run 46601162363 is on `ced4a05ee4`, the same tree with two budgets lowered to prove the step fails, which it did: `fleet lib peaked at 3.90 GB, over its budget of 3.00 GB` on each shard and `bridge-native bin test peaked at 8.61 GB, over its budget of 6.00 GB` on `native`, with every test passed.
The four `test` shards ran on 4-core, 16 GB `ubuntu-latest` runners with the shards' settings, one rustc thread, no debug info and no incremental; `native` ran on `macos-15`.
`.github/ci/rustc-peak.sh` timed every compile of Armada's own crates with `/usr/bin/time`, `%M` on Linux and `-l` on the Mac, and the *Memory budget* step printed each unit's peak.

| Peak on the runner, most of four shards | First run | Second run | Budget |
|---|---|---|---|
| `armada` library | 3.85 GB | 4.20 GB | 5.25 GB |
| `fleet` library | 3.84 GB | 3.90 GB | 4.88 GB |
| `fleet-router` | 3.57 GB | 3.77 GB | 4.72 GB |
| `fleet` under `cfg(test)`, its inline tests | 3.09 GB | 3.34 GB | 4.18 GB |
| `fleet` test programs: `project`, `fleet`, `operator`, `job`, `workflow` | 2.23 to 2.50 GB | 2.40 to 2.69 GB | 3.00 to 3.37 GB |
| `fleet` test programs: `session`, `feature`, `pull` | 1.87 to 1.93 GB | 2.00 to 2.08 GB | 2.50 to 2.60 GB |
| `fleet-support` | 0.87 GB | 0.93 GB | 1.17 GB |
| Each `fleet-*` crate armada-b6yr.3 made, library, inline tests and test programs | 0.31 to 0.49 GB | 0.33 to 0.53 GB | 0.42 to 0.67 GB |

`.github/ci/memory-budgets.toml` holds every unit's budget with both figures beside it.
`ci-test-compile-budget.log` beside this holds every unit's least and most peak of each run's four shards, the `native` jobs' lines and the Mac's.

**The native Bridge, 321,000 lines in one binary crate, peaks at 8.0 GB as its app and 10.6 GB as its test harness on a Mac.**
On the `macos-15` runner the harness peaked at 8.16 and 8.61 GB footprint, compiling and running its tests in 8 minutes, and takes a budget of 10.77 GB.
Its resident peak there read 3.34 GB, as the runner's compressor held the rest, which is why the Mac budget reads the footprint.
CI never compiles the app on its own (`docs/practices/ci.md`, *The native Bridge compiles once*), so its binary has no budget; the harness holds the app's code and its tests.
The Mac reads the harness higher than the runner; the Mac's rustc is 1.98.1 and the runner's 1.100.1, and the two were not compared further.

Measured on 1 Dec 2026 on the 18-core, 48 GB Mac of *Fleet over trait objects*, by the method of *Memory on a developer Mac*: one `cargo` build at a time, cold (the crate's incremental folder removed, `src/main.rs` touched), every dependency warm, at `6d8d27434a`.
The load average was 3 to 5; nothing waited for quiet.

| Native Bridge, cold, owner's Mac | Peak footprint | Peak resident | Seconds |
|---|---|---|---|
| App binary, `cargo build` | 7.98 GB; 7.93 GB | 8.39 GB; 8.34 GB | 66; 66 |
| Test harness, `cargo test --no-run` | 10.57 GB; 10.58 GB | 10.98 GB; 10.99 GB | 85; 85 |

## The router over a trait object

**Holding the daemon as a `dyn` took `fleet-router`'s cold peak from 6.1 to 1.7 GB and `armada`'s library's from 6.3 to 2.4 GB, and `api`, which now compiles every route, peaks at 3.6 GB.**
`api::router` and its 727 handlers were generic over the daemon, so each crate that named `Fleet` compiled every route again.
Now `Served` holds an `Arc<dyn DynDaemon>`, and each daemon trait has an object-safe twin, written by `api`'s own `#[twin]`, whose futures are boxed.
A crate that serves `Fleet` builds only the vtable: one forwarding method for each of the 730 trait methods, which box `Fleet`'s future.
Fleet's impls did not change.

Measured on 1 Dec 2026 on the 18-core, 48 GB Mac of *Fleet over trait objects*, rustc 1.98.1, by the method of *Memory on a developer Mac*.
Each sitting removed the incremental folders of `api`, `fleet-router` and `armada`, touched `api`'s `lib.rs` and ran `cargo build -p fleet-router -p armada --lib` with every dependency warm.
The wrapper let one measured compile run at a time.
`main` is `3a8deeec92`; the change is its first commit on it, and then with the accessors of the last paragraph, two more sittings.
The load average was 6 to 12, from the Mac's other work; nothing waited for quiet.
`ci-test-compile-router.log` beside this holds every line the wrapper wrote.

| Peak footprint, cold, two sittings | `main` | Router over a `dyn` | With an accessor per surface |
|---|---|---|---|
| `api` library | 0.52 GB, 7 s; 0.54 GB, 3 s | 3.63 GB, 31 s; 3.63 GB, 31 s | 3.62 GB, 49 s; 3.64 GB, 40 s |
| `fleet-router` | 6.02 GB, 45 s; 6.10 GB, 76 s | 1.74 GB, 13 s; 1.75 GB, 13 s | 1.73 GB, 20 s; 1.75 GB, 16 s |
| `armada` library | 6.34 GB, 83 s; 6.22 GB, 52 s | 2.44 GB, 19 s; 2.42 GB, 26 s | 2.34 GB, 26 s; 2.33 GB, 23 s |
| `api-twin`, the proc-macro | — | 0.06 GB, under 1 s | — |

`main`'s figures agree with *Fleet's tests out of its library*, 6.13 and 6.40 GB.
A handler named the surface it called as a bound, `D: Queries`; it now names it at the call, through `Served`'s accessor for that surface, `served.queries()`, and no accessor reaches the whole daemon.

**On the runner `fleet-router` reads 1.6 GB and `armada`'s library 2.1 GB, from 3.77 and 4.20, and `api` 2.75 GB, 3.67 under `cfg(test)`.**
The `fleet-*` crates' tests went from 0.33 to 0.48 GB to 0.47 to 0.83 GB, as each links `api` for its types and now links the compiled router with it.
A crate of `api`'s types alone, with no router, would take that back; it was not built here.

Measured on 1 Dec 2026 by two dispatches of the workflow on this change's branch at `e2a5e1ee7e`, runs 46659948252 and 46659953447, four `test` shards each on the runners and settings of *The memory budget*.
The two runs read within 0.07 GB of each other on every unit below.

| Peak on the runner, most of four shards | Before | First run | Second run | Budget |
|---|---|---|---|---|
| `api` under `cfg(test)`, its inline tests | — | 3.67 GB | 3.60 GB | 4.59 GB |
| `api` library | — | 2.75 GB | 2.75 GB | 3.44 GB |
| `armada` library | 4.20 GB | 2.11 GB | 2.06 GB | 2.64 GB |
| `fleet-router` | 3.77 GB | 1.58 GB | 1.59 GB | 1.99 GB |
| Tests of `fleet-autopilot`, `-feature-library`, `-lifecycles`, `-logbook`, `-retro`, `-system-map` | 0.33 to 0.48 GB | 0.77 to 0.83 GB | 0.77 to 0.83 GB | 0.97 to 1.04 GB |
| `fleet-context` under `cfg(test)` | 0.38 GB | 0.54 GB | 0.54 GB | 0.68 GB |

The `fleet-lifecycles` library under `cfg(test)` read 0.47 GB, at its old budget, and takes 0.59 GB.

## What Fleet's library costs before its own code

**Nothing worth counting: `fleet`'s library has no 3 GB base, and its 4.4 GB peak grows with its own code in every pass.**
A crate root that loads all 27 of `fleet`'s dependencies peaks at 0.02 GB, and rustc holds 0.67 GB once `fleet`'s 176,000 lines are parsed, expanded and resolved, before any type is checked.
The parts that moved out cost 0.022 to 0.025 GB for each thousand lines, about the 0.025 GB `fleet`'s lines average, so that rate carried down to zero lines ends near 0.4 GB, not 3 GB.
3 GB is where `fleet`'s library lands at that rate with about 120,000 lines (*The feature library in a crate of its own*), not a floor under it.

**The causes, ranked, as resident memory each pass added on one cold build that peaked at 4.35 GB resident and 4.42 GB footprint:**

| Pass | Adds | Holds after it | How sure |
|---|---|---|---|
| Type checking, coherence and well-formedness checks | 1.62 GB, 23 s | 2.29 GB | Sure of the size. Most of it lands under *coherence checking*, which also runs the well-formedness checks; that it is the type check of `fleet`'s 2,983 async bodies is inferred, not measured |
| Optimized MIR, metadata encoding and the monomorphization collector | 0.85 GB | 3.74 GB | Sure of the size; the three run side by side and were not split |
| Parsing, macro expansion, name resolution and lowering | 0.63 GB, of which expansion 0.31 GB | 0.67 GB | Sure |
| LLVM IR and LLVM's passes | 0.61 GB | 4.35 GB | Sure |
| Borrow checking | 0.60 GB, 8 s | 2.89 GB | Sure |
| Loading the dependencies | 0.02 GB alone | — | Sure of the floor; the metadata `fleet`'s code decodes from them is counted in the passes above and was not separated |

A check build, which stops before MIR is optimized, peaked at 2.75 GB footprint, so code generation costs `fleet` 1.67 GB and everything before it 2.75 GB.
Rustc frees almost nothing between passes, so each pass's memory stays to the end and the peak is their sum.

**Two changes would take the library under 3 GB, and only the first is measured:**

1. **Move session hosting out, as armada-b6yr.3 plans, and delete the Operator**: about 51,000 lines, which at 0.022 to 0.025 GB a thousand takes the peak to about 3.2 GB.
   Every pass above scales with `fleet`'s own code, so this is the lever that moves all of them.
   It costs the largest of the crate moves, 45,900 lines of session hosting with the glue that stays.
2. **Then build `fleet` with `debug = 0` in the dev profile**: 4.13 GB against 4.42 GB on `main`, so about 0.3 GB, which would take 3.2 GB under 3. It costs line numbers in `fleet`'s frames of a dev or test backtrace.
   CI's test shards already build with no debug info, which is part of why the runner reads `fleet` at 3.9 GB (*The memory budget*).

Code generation settings do not help: `codegen-units = 16` read 4.56 GB, `codegen-units = 1` 6.69 GB, and turning incremental off 4.55 GB, all above the dev profile's 256 units at 4.42 GB.

**Most of the code `fleet` generates is other crates' generics, and the one change tried there freed nothing.**
Of 214,944 monomorphized items, 32,484 are `fleet`'s own functions. std, tokio, alloc and core make up 153,000, most of them instantiated over `fleet`'s closures and futures.
In LLVM IR, `fleet`'s own functions are 17.4% of 9.3 M lines.
Instances that deserialize through serde, most of them for `ipc`'s types, are 22.2%. tokio's task harness is 7.2%, and the `BlockingTask` copies of `fleet`'s 291 `spawn_blocking` sites are 6.5%.
Sending the 289 `tokio::task::spawn_blocking` calls through one helper that boxes the closure removed 7,800 items, 7,767 of them `BlockingTask` copies, and the peak read 4.44 and 4.48 GB against 4.42 GB in the same sitting.
LLVM's memory follows how many codegen units run at once and how large they are, as the `codegen-units = 1` row shows, more than how much IR there is in all, so a few percent fewer items does not move the peak.
Making the serde instances shared, by having `ipc` build `decode::<T>` for the types `fleet` decodes, could take some of the 0.85 and 0.61 GB with it.
It was not tried, and by this experiment it would take less than its 22% share of IR.

Measured on 1 Dec 2026 on the 18-core, 48 GB Mac of *Fleet over trait objects*, rustc 1.98.1, at `3a8deeec92`.
Each run was cargo's own `rustc` command for `fleet`'s library with every dependency warm, run straight under `/usr/bin/time -l` with a new output and incremental folder (*cold*), one at a time; the unstable flags ran under `RUSTC_BOOTSTRAP=1`.
The load average was 5 to 15; nothing waited for quiet, and two baseline runs read 4.41 and 4.44 GB, a third 4.42 GB.
The empty crate root was `extern crate` for each of `fleet`'s dependencies; the boxed `spawn_blocking` ran from a copy of `fleet`'s source in a scratch folder.
`ci-test-compile-base.log` beside this holds every run, the `-Ztime-passes` lines, the item and IR counts and the macro counts.

| `fleet` library, cold | Peak footprint | Peak resident | Seconds |
|---|---|---|---|
| As `main` builds it, three runs | 4.41, 4.44, 4.42 GB | 4.71, 4.74, 4.71 GB | 41, 39, 40 |
| A crate root that loads only the dependencies | 0.02 GB | 0.09 GB | under 1 |
| Check only, `--emit=metadata` | 2.75 GB | 2.97 GB | 22 |
| `-C debuginfo=0` | 4.13 GB | 4.16 GB | 60 |
| Incremental off | 4.55 GB | 4.84 GB | 59 |
| `codegen-units = 16` | 4.56 GB | 4.86 GB | 65 |
| `codegen-units = 1` | 6.69 GB | 6.76 GB | 93 |
| `spawn_blocking` boxed, two runs | 4.44, 4.48 GB | 4.73, 4.77 GB | 42, 52 |

## The native Bridge split into crates

**The native Bridge's app is its library now, and `src/main.rs` only starts it, so the crates armada-le0t splits out have a library to link; its peak did not move, 7.42 GB against 7.50 to 7.53 GB.**
The same 311,000 lines compile as one unit, under `cfg(test)`, and `native` tests with `--lib` so the library is still compiled once in CI.
2,905 tests passed, and the compile took 10 minutes 41 seconds.

Measured on the `macos-15` runner of `native`, from `rustc-peak.sh`'s footprint, on 2 Dec 2026.
The base is three merge groups of `main` with `[profile.dev] debug = "line-tables-only"` in (#4228): jobs 143166724344, 143167354295 and 143168817001.
The change is #4238's commit `1e9deb5dd9`, run 46801123505, job 143189496815; the Mac was not used, by the owner's word that day.
`ci-test-compile-budget.log` holds each run's `PEAK` lines.

| Native Bridge, `macos-15` runner | Unit | Peak footprint |
|---|---|---|
| `main`, three merge groups | `bridge-native bin test` | 7.53, 7.53, 7.50 GB |
| The app in its library | `bridge-native lib test` | 7.42 GB |

**Moving the window tests out first was dropped.**
Its 939 `gpui::test` functions are about 15,100 lines in 123 files, about 0.4 GB at Fleet's 0.025 GB a thousand lines.
Each crate takes its own tests when it moves out instead (decided 2 Dec 2026).

**What is tangled, read from the source at `a49d045402`.**
295,000 of the 311,000 lines are modules that reach one another, through job view, settings, the title bar, the Fleet connection and the look.
About 37,000 lines of shared pieces, the look, labels, widgets, the transport and the web view among them, reach above themselves in eleven places, each a helper kept in a screen's module.
Job view, 105,000 lines and about half the crate's commits since 15 Nov, reaches 62 other modules, and 20 reach into it.

## What was not measured

| Not measured | Why |
|---|---|
| A shard's run from the archive | The trial's shard job wrote its start time to `GITHUB_ENV` without an `=` and failed before running a test |
| Why `cargo nextest archive` recompiled for 196 seconds after `cargo test --no-run` had built the same set | It relinked `fleet`'s and `armada`'s test binaries under the same hashes, so something in the fingerprint differed between the two |
| sccache on a runner | Ruled out from its source and the unit split, not run |
| Which of `fleet`'s functions cost most to type-check and borrow-check, and how much of the 1.62 GB is dependency metadata decoded on the way | `-Ztime-passes` reads whole passes; it needs `-Zself-profile` read with measureme's `summarize`, which is not installed here |
| Whether `ipc` building the serde instances `fleet` decodes would lower the peak | Not tried; the `spawn_blocking` experiment says less than its 22% share of IR |
