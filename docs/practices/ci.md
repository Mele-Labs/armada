# CI

**Kind:** practice. **Covers:** `.github/workflows/checks.yml` and `.github/ci/`, the
workflow that runs this repository's Checks and `cargo xtask verify-foundations` on
GitHub, and with pull requests it replaces the local merge line. Why, and what was
measured: `.claude/decisions/2026-10-06-ci-and-pull-requests-replace-the-merge-line.md`.
The workflow reports and gates nothing itself: a ruleset on `main` that requires
`ci` does the gating. The repository allows merge commits only and auto-merge is
enabled. The same ruleset holds a merge queue: merge method MERGE, grouping
ALLGREEN, up to five entries built and merged together, and 60 minutes for `ci`
to answer a group. Set 7 Oct 2026; the free plan allows it on a public
repository. The owner, as admin, bypasses the ruleset.

## What runs when

| Trigger | For | Runs |
|---|---|---|
| `pull_request` into `main` | An early warning before the branch joins the queue | Of what `armada covers` names for the diff, the Checks that compile: `build` and `typecheck`; the test code of `test` and `acceptance`, compiled and not run; and those the merge queue last failed it on |
| `merge_group` | The queue's test of a branch merged onto `main` | What `armada covers` names for the group, every one |
| `push` to `main` | Seeing a red `main`, saving the caches pull requests restore, and gating the release | Every Check in CI, unless the merge queue already passed this commit (*A push the queue already passed*). `test_map` is turned off (*The test map's laps*) |
| `workflow_dispatch` | Asking for everything by hand | Every Check in CI |

**The suite runs once, in the merge queue.** A pull request's run keeps the Checks in `QUICK` in `.github/ci/plan.py` and names the rest in its job summary as left to the queue; `ci` passes on those.
The queue's run is the one that decides, so a pull request that also ran the whole suite paid for it twice, back to back: 8 to 20 minutes on the pull request, then 6 to 16 in the queue, measured over the 60 runs before 17 Oct 2026. A branch that breaks a test is now caught in the queue and dropped from it, and Fleet tells its holder (`docs/concepts/fleet.md`, *Telling the owner of a pull request*); the other entries of its group wait one run more.
Decided by the owner, 17 Oct 2026, keeping the Checks that compile on the pull request so most breakage stops before the queue.
`workflow_dispatch` on a branch runs everything, for a change that wants the whole answer first.

**The native Bridge's tests run in `native`, on `macos-15`, for a change that reaches `crates/bridge-native` or the three things it reads: `crates/ipc`, `crates/core-model` and `packages/tokens`.**
gpui builds on no Linux runner, so no other job runs them.
`plan.py` reads the native workspace's `test` key from `armada covers` into its `native` output, which `native` waits on, and `ci` needs `native`.
The three it reads are added in the workflow, not the crate's manifest, so a local pre-PR run still builds gpui only for a change to the crate. #3443 renamed a wire field and merged with the native tests not compiling.
The job is skipped for any other change and `ci` reads a skipped job as a pass, so only a change to the crate waits on it.
A pull request runs it only for a change to one of the three, because a native test that fails in the queue takes the entries behind it.
A pull request whose change is inside the crate skips it: the local pre-PR Check ran the native tests, and the queue runs them again on the commit that lands.
Decided by the owner, 16 Nov 2026, when each run held a `macos-15` runner for 9 to 15 minutes, 12 of them compiling the crate, and the organisation's Mac runners were what PR runs queued behind.
The release does not repeat it: `release` waits on `ci`, and a push to main runs `native` like any other Check.
Its `timeout-minutes` is 90: on 25 Nov 2026 the crate compiled in 21 to 39 minutes across 11 runs, and two runs hit the old 60 on a slow Mac.

**The native Bridge compiles once.** The tests that play a walk or a shot check start the app as a process of its own, since gpui's Mac platform must be made on the main thread and a test thread is not.
They were integration tests in the crate's tests folder and started `CARGO_BIN_EXE_bridge-native`, so cargo built the crate twice, once as the app and once as the unit tests' harness, both at once on the runner's three cores.
They are now in `crates/bridge-native/src/as_app/` and start the test binary itself with `BRIDGE_NATIVE_AS_APP` set; a hook in `crates/bridge-native/src/as_app.rs` runs the app's `run` before libtest's own main reads the command line.
The app is the crate's library, and `src/main.rs` only calls `run`, so `native` tests with `--lib` and never builds the library a second time for `main.rs`.
Measured on 25 to 27 Nov 2026, over 43 successful queue runs: the step took 22 to 50 minutes, the crate's compile 41 of the 46 on PR 4091's run, and its 2,750 tests 4. The third-party cache hit every time.
Decided by the owner, 27 Nov 2026, over debug info off, a larger Mac runner and caching the crate's own build.
Nearly every pull request that runs `native` changes the crate itself, 41 of 43 in that window, so running it less often would have saved nothing.

**A rebuilt queue group cancels its old native job.**
When an entry fails, the queue rebuilds every group behind it, and each pull request comes back on a new branch, `gh-readonly-queue/main/pr-<n>-<base sha>`.
GitHub cancels nothing of the abandoned runs, and the workflow's concurrency group is keyed by commit, so their `native` jobs kept their Mac runners for most of an hour.
On 25 Nov 2026 three such runs held Mac runners while the live groups' `native` jobs waited 10 to 30 minutes or were never picked up, and each of those failures rebuilt the groups behind it again, so four pull requests sat in the queue for hours.
`plan` reads `<n>` with `.github/ci/queued_pr.py` into its `queued_pr` output, and `native` keys a concurrency group on it with `cancel-in-progress`, so the newer run of a pull request cancels the older one.
Any other run keys on its own run id and cancels nothing.

**A native job GitHub never starts runs once more.**
GitHub cancels a `macos-15` job it found no runner for about 15 minutes after queueing it, with no step run, no runner named and the annotation *The job was not acquired by Runner of type hosted even after multiple attempts*.
It is neither the job's `timeout-minutes` nor its concurrency group: jobs 148462068661, 149501505511, 149513571465 and 149647038935 on 9 to 11 Dec 2026 each ended 15 minutes to the second after they were queued, with that annotation (armada-onav).
`ci` then failed, and the pull request or the queue stalled until someone ran `gh run rerun --failed`.
A rerun after the run fails comes too late for a merge group, since a failed `ci` drops the pull request from the queue, so the second try is inside the same run.
`native_abandoned` runs when `native` ended cancelled, and `.github/ci/abandoned.py` reads the job and its annotations: only a job with no step, no runner and that annotation counts, so one its concurrency group cancelled does not.
In a merge group it also counts only while no newer queue run of the same pull request exists, since `native_again` shares `native`'s concurrency group and would cancel that run's `native`.
`native_again` then runs `native`'s steps, a YAML anchor of them, on a new Mac, once: nothing reruns it.
`ci` reads the results with `.github/ci/read_checks.py`, which passes a cancelled `native` only when `native_again` passed.

**The native cache.** Only a push to `main` saves it; a pull request and a merge group restore `main`'s newest entry and save none.
Before, every run saved one of its own: on 10 Dec 2026 `main`'s entry was 1.56 GB and PR 4580's another 1.69 GB, in a repository holding 10.69 GB of caches against GitHub's 10 GB.
The entry keeps the crate's own build (`cache-workspace-crates`), which rust-cache otherwise drops, so a run that restores it compiles only what changed.
That adds the test harness, 457 MB on a developer Mac, and the hot-reload check's metadata: about 1.8 to 2.0 GB an entry, estimated and not yet measured.
rust-cache saves nothing when its key matched exactly, and the key hashes `.cargo/config.toml` and the lockfiles but no commit.
So on `main`, `native` appends a comment naming the commit to `.cargo/config.toml` before rust-setup: each push gets a key of its own, and the prefix every run restores by, which stops before that hash, still finds the newest.
Nothing restores an older entry, so GitHub's least-recently-used eviction takes those first; deleting them would need `actions: write` on a job that runs third-party build scripts.
A push the queue already passed runs no Check (*A push the queue already passed*), so `main` would seldom save one.
Such a push whose change reaches the crate or the three it reads still runs `native`: it builds the tests with `--no-run`, runs the hot-reload check, and runs no test.

**A checkout dates every file now, and cargo rebuilds a path crate with a source newer than its build.**
`.github/ci/source_times.py` records the blob of every tracked file in `~/.cache/armada-native-sources`, which rust-setup's `directories` saves in the same entry.
A later run dates back to 2020 each file whose blob is unchanged, so `crates/bridge-native`, `crates/ipc` and `crates/core-model` rebuild only where they changed.
A file's commit time is not used: a branch's commit can be older than the build `main` cached since, and a changed file would then look older than that build and pass it as fresh.
The record is written only when every step passed on `main`, and `main` deletes the one it restored before it builds, so a failed run, which rust-cache still saves, carries no record vouching for its build.

**The hot-reload check.** `native` also runs `cargo check --features hot`, which compiles the crate a second time with gpui's hot-reload hook and `dioxus-devtools`.
The feature changes nothing else, so a change compiles differently under it only when it touches what cargo resolves, a `Cargo.toml`, a `Cargo.lock`, `.cargo/config.toml` or the toolchain file, or a file under `crates/bridge-native` that names `feature = "hot"`.
`.github/ci/native_hot.py` reads the change `native` itself is decided on, the branch's own on a pull request and the group's in the queue, into the plan's `native_hot` output, and the step runs only when it is `true`.
A merge group filters too, since its changed set is known.
A push to `main` and `workflow_dispatch` always run it: their changed set is the whole tree, and the build it leaves is what `main`'s native cache holds for a later run that needs it.

**The native build's timings.** Each of `native`'s builds passes `--timings`, which `cargo nextest run` hands to cargo, so cargo's report of what compiled when comes out of the build the job runs anyway, with no second build.
`native` uploads the `cargo-timings` folder of the crate's own target, an HTML report per build, as the artifact `cargo-timings-<job>-<attempt>`, kept 7 days, and does so when a step failed too.
rust-cache deletes the reports before it saves, so a run uploads only its own.

**A pull request compiles the test code it leaves to the queue.** `cargo build` compiles no test target, so a change that broke a test's code passed its pull request and first failed in the queue, taking the entries behind it with it: 4 of 16 failed queue runs on 30 and 31 Oct 2026, each a compile error in a test.
The job `test_compile` runs `armada check test --changed` and `armada check acceptance` with a `cargo` ahead on `PATH` that adds `--no-run` to `nextest run`, so it compiles the crates the queue's run narrows to and runs no test.
`plan.py` names the keys in `compile`, the Rust Checks in `COMPILE` that the plan left to the queue; a Check the pull request runs itself, because the queue last failed it, is not compiled twice.
Its cache is `test`'s, so it starts from what `main` last compiled.
rust-cache adds the job's id to its key, so the job passes `shared: test-test` to `rust-setup` to restore `ci1-test-test-…`.
Without it, it looked for `ci1-test-test_compile-…`, which `main` never writes, found none on 5 of the 6 pull requests before 5 Nov 2026, and compiled every third-party crate: 318 crates against 61 warm.
It saved no time that was measured: the third-party crates compile beside the long `fleet` test harness, and one runner differs from the next by more (`docs/spikes/ci-test-compile.md`, *After*).

**A pull request the queue dropped runs again, on its own run, the Checks the queue failed.** Without it, a fix for that failure read green on a pull request that never ran the Check, and its first real answer came after another wait in the queue.
The plan reads the newest queue run for the pull request that passed or failed, from its branch `gh-readonly-queue/main/pr-<n>-…`; a cancelled one says nothing.
When that run failed, its failed jobs are turned back into Check keys (`test 2/4` is `test`) and `plan.py --rerun` keeps them past `--quick`.
The grouped job (`node checks`) does not say which of its keys failed, so its name stands for every key `plan.py` puts in that group, and the run keeps the ones the pull request's own plan names.
The job summary names each one.
They run on every push until the queue runs the pull request again.
The whole Check runs, not the one test that failed: a shard's build is most of its six minutes, and the tests in it took under a second on 29 Oct 2026.
A read of the runs that fails warns and leaves the quick plan, so the forge's API never blocks a pull request.
The plan job holds `actions: read` for it.
Decided by the owner, 29 Oct 2026, after a fix went back into the queue twice untested on its own run.

**A pull request runs a Check when `armada covers` matches what the branch changed or what landed on `main` since it was cut, either side.** It is the rule the merge line uses (`git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *Choosing what reruns*).
The plan checks out the merge GitHub tests, takes `git merge-base HEAD^1 HEAD^2`, and joins the diff from there to the branch with the diff from there to `main`.

**A branch whose own change hits no Check runs none.** Its merge into `main` leaves `main`'s code as it was, and `main` was checked when that code landed, so rerunning what `main` changed proves nothing new.
The `main` side is joined in only when the branch's own change hits at least one Check, which keeps the case the rule exists for: a change on `main` that breaks the branch only in combination.
Decided by the owner, 6 Oct 2026, after a docs-only pull request ran the Rust and Electron Checks because `main` had moved.

**The event's own base commit is not used.** It is the commit `main` had when the pull request was opened and does not move. Measured.

A merge group's diff runs from its base commit to its head commit.

`foundations` runs on every trigger in the table, whatever `armada covers` names.

A pull request run is cancelled by the next push to it. A merge group and a push
to `main` are keyed by their own commit and never cancelled.

## A push the queue already passed

**A push to `main` whose commit passed `ci` in a `merge_group` run runs no Check again, and `ci` passes on that run.**
The queue merges by moving `main` to the commit it tested, so the push's `headSha` is the queue run's: 3 of 3 pairs checked on 5 Nov 2026 (288a3bd606, 30e0910dc5, ccbf0f43e0).
Run again, the push spent about 23 jobs and 14 minutes of runner time a landing repeating the queue, on an account that runs 20 jobs at once.
The plan's step *The queue's run of this commit* asks the API for the `merge_group` runs of `checks` on the sha and reads each one's `ci` job; a read that fails warns and runs every Check.
The plan then names no Check, so every Check job skips and `ci` passes; the job summary links the queue's run.

**It skips only while `main` holds every cache its Check jobs save.**
Pull requests and the queue restore `main`'s caches, and only a push's own jobs write them, since a cache written in a pull request or a merge group is seen by no other.
`.github/actions/main-caches` looks up, without downloading, the entries `build`, `test`, `acceptance`, `xtask_test` and `node_modules` would write, under the very keys those jobs compute.
rust-cache adds the job's id to `key`, so the lookup passes `<key>-<job>` and turns that off.
One missing, after a change to `Cargo.lock`, `pnpm-lock.yaml` or a new stable `rustc`, and the push runs every Check as before, saving it.

**What still runs on such a push:**

| Job | Why |
|---|---|
| `plan` | Decides, and saves `main`'s `armada` when the push changed a crate |
| `foundations` | Saves `main`'s reading for the next pull request (*Foundations*). Not a Check |
| `format` | Not a Check, and about a minute |
| `native` | Only when the push reaches the crate or the three it reads: builds and runs no test, so `main`'s native cache keeps up (*The native cache*) |
| `test_map` | Turned off (*The test map's laps*) |
| `ci`, then `release` | `ci` passes on the queue's result, so the release follows sooner |

**`main` no longer gets a whole run after every merge.** The queue's run is narrowed by `armada covers` to what the group changed, and that is now the run that stands for the commit.
A push the queue did not test, such as the owner's bypass, still runs every Check, and `workflow_dispatch` on `main` runs everything by hand.

## The test map's laps

**`test_map` is turned off.** The owner turned it off on 8 Dec 2026: from 2 Dec every recording but one hit the 360-minute limit, and a cancelled job marks the whole run cancelled, which reads as a red `main`.
Its `if:` is `false`; the condition it had stays beside it in `checks.yml`, so turning it back on is one line.
Fleet carries on with the last laps it had.
What follows is how it ran.

**`test_map` ran on a push to `main` and nowhere else, at most once a day, and gated nothing.** It builds the workspace again with coverage on, runs every test of the Check `test`, and uploads which files each test reached as the artifact `test-map-<sha>`, kept three days (`armada test-map record`, `docs/practices/rust.md`).
Fleet downloads it for the commit `main` moved to and keeps the laps as edges of that commit (`docs/concepts/test-map.md`, *How it stays current*).
The job's first step lists the pushes to `main` of the last day and records only when none of their `test_map` jobs recorded or is still recording, read from its step *Record the laps*.
A step left unfinished in a job that ended is a runner that died, and the push records again (armada-wos9).
A push in between skips every other step, uploads nothing, and Fleet carries on with the last laps it had.
Decided by the owner, 31 Oct 2026 (armada-r1tz): run on every push, it was cancelled at its 180-minute limit on 59 of 60 pushes from 30 Oct 05:26 UTC, so no laps were uploaded, every run read as a red `main`, and each push held a runner for three hours that the merge queue needed.
A pull request and a merge group never run it: it is a cold instrumented build of every member, and the map's own rule puts that on the forge's runner after a merge, never on a shared machine.

| | |
|---|---|
| Not in `ci`'s `needs` | A slow or red `test_map` never holds a merge, and `ci` never waits for it |
| `continue-on-error` | A failure there does not turn the run red, so `main` is not read as broken for it. The job's own log says what failed |
| No concurrency group | A group that cancelled the older run would mark the whole run cancelled, which reads as a red `main`. The first step's reading keeps two recordings from overlapping instead |
| `actions: read` | To list the earlier pushes' runs |
| Needs `llvm-tools-preview` and `cargo-nextest` | The job installs both; the cache key is its own, `test_map` |

The first run took 1 h 54 min (`docs/spikes/test-map-seed.md`) and the one that finished on 31 Oct 2026 took 175 minutes, so its `timeout-minutes` is 360, a hosted job's limit.

## How a Check is chosen

```
changed paths ──> armada covers ──> plan.py ──> checks (JSON array of keys) ──> root name: a static job, `if:` its name is in it
                  reads armada.yml     sorts keys    matrix                  ──> workspace key: one of the grouped `workspace_check` entries
                  `when:` lists        fails on one
                                       it cannot place
                                                                          ci  (needs plan + every Check job + the grouped jobs)
```

**A Check is a key.** A root Check is its bare name (`build`, `test`, `acceptance`, `typecheck`, `hooks_test`, `preview_test`, `sync_mod_test`, `keep_build_test`, `format_catch_up_test`, `mod_test`).
A workspace Check is `<dir>:<name>` (`pocket_test` of `apps/pocket`), as `armada covers` prints it and `armada check <key>` takes it.

**The plan job pipes the changed paths into `armada covers`**, with `main`'s last built `armada` or one it builds (*Only `plan` builds `armada`*).
It is the same answer the merge line and Fleet's gate ask
(`git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *Choosing what reruns*), so a path hits the
same Checks here as there. A change that hits no Check runs none and `ci` passes.

**A plan that cannot be made fails the job.** `armada covers` failing, or the
build of `armada` failing, is red, never an empty plan.

**`.github/ci/plan.py` places every key, and fails the plan on one it cannot.** A key is run, or named in `EXCLUDED` with its reason, which the plan writes to the job summary.
A Check added to a manifest that is neither makes `plan` red, so it is never skipped by omission.
Its tests run in `foundations` with the others in `.github/ci/`.

**A workspace Check that runs a root Check's command runs as that root job**, through `AS_ROOT` in `plan.py`.
The root never sees a path a workspace owns, yet xtask's rules read every `.rs` under `crates/`, the native Bridge's too.
So `crates/bridge-native/armada.yml` names `xtask_test` itself, and a change there alone runs it.
Without it #4328 put a second declaration of one error code on main, and the next pull request that reached xtask failed on it.

**A change under `.github/` hits the Checks that exercise every job shape in the workflow:** every root Check, and the workspace Checks that reach the grouped job.
`.github/**` is in each root `when` and in that workspace's `depends_on`.
The other workspaces would repeat the grouped job.

`test` and `build` run `armada check <name> --changed`, so the Manifest's own
`narrow` applies: `run-check` sets `ARMADA_SOLE_TENANT=1`, which keeps the reading
of every crate the paths name, where an agent's terminal gets only the tests the
change touched. Every other Check runs whole. A workspace Check runs as `armada check <key>`, whole, in its directory.

**Only `plan` builds `armada`.** `build`, the four `test` jobs and `acceptance` download the binary it uploads, `armada-bin`, and put it ahead on `PATH`.
Each of those six jobs spent 2.0 minutes building it again, the median of 48 merge queue runs on 30 and 31 Oct 2026.

**`plan` builds it only when the change reaches the code `armada covers` and `armada check` run.**
Everything else waited on that build: step *Build armada* took 96 to 135 seconds, and the whole job 125 to 182, measured 5 Nov 2026.
A push to `main` that builds saves the binary and the commit it was built from as the cache entry `armada-bin-v1-<sha>`, and every run restores the newest one.

| Run | Builds when the diff from that commit touches |
|---|---|
| Pull request, merge group | `crates/config` (reads `when:` lists), `crates/checks-runner` (runs and narrows Checks), `crates/armada` (the CLI), `crates/core-model`, `Cargo.lock` |
| Push to `main`, dispatch | Any crate, `Cargo.toml` or `Cargo.lock`, so `main`'s binary never falls behind `main` |

The three verbs also call small helpers in `fleet`, `adapters`, `ipc` and `store`: the kit manifest's path, the settings, the test map's collector.
A pull request changing only those runs `main`'s binary on its own run, and `main` rebuilds once it lands.
Watching every crate the binary links would rebuild on 86 of the last 150 merges; the list above, on 33.
A commit the cached entry names that is not in the checkout, or no entry at all, builds.

## What `ci` is

| Name | Passes when | Failed by |
|---|---|---|
| `ci` | The plan succeeded and no Check job, `native`, `test_compile`, `format` or `foundations` failed or was cancelled, except a `native` GitHub never started whose `native_again` passed | A failed Check, a cancelled one, a failed plan, test code that does not compile, an unformatted file, a new failing foundations line |

`ci` needs `workspace_check`, the matrix job, whose entries are the groups below.

**A Check the plan skipped counts as passed.** `ci` is the one name the ruleset
requires for the Checks below.

## Where each Check runs

| Check | Runner | Command | Cache |
|---|---|---|---|
| `build` | `ubuntu-latest` | `armada check build --changed`, whole on `main` and dispatch | rust-cache |
| `test` | `ubuntu-latest`, four jobs `test 1/4` to `test 4/4` | `armada check test --changed`, whole on `main` and dispatch, each job a quarter of it: a `cargo` ahead on `PATH` adds `--partition slice:<n>/4 --no-tests=pass` to `nextest run` | rust-cache, cargo-nextest |
| `acceptance` | `ubuntu-latest` | `armada check acceptance` | rust-cache, cargo-nextest |
| `typecheck` (root) | `ubuntu-latest` | `pnpm typecheck` | node_modules |
| `node checks`: every workspace key whose name is in `MATRIX` (`typecheck`, `pocket_test`, `store_test`, `bundle_current`) | `ubuntu-latest`, one grouped job | `armada check <key>` for each key in turn, with the `armada` the plan built. A key that fails does not stop the next; the job fails if any did | node_modules |
| `hooks_test` | `ubuntu-latest` | `python3 .claude/hooks/test_guard_merge.py` | none |
| `preview_test` | `ubuntu-latest` | `python3 -m unittest scripts/test_preview.py scripts/test_restart_detach.py` | none |
| `sync_mod_test` | `ubuntu-latest` | `python3 scripts/test_sync_mod.py` | none |
| `keep_build_test` | `ubuntu-latest` | `python3 scripts/test_keep_build.py` | none |
| `format_catch_up_test` | `ubuntu-latest` | `python3 scripts/test_format_catch_up.py` | none |
| `mod_test` | `ubuntu-latest` | `claude plugin test plugins/armada`, after installing Claude Code at the version the mod's tests are held to | none |
| `xtask_test` | `ubuntu-latest`, job `xtask_test` | `cargo nextest run -p xtask --test-threads $WIDTH`, direct, since the plan's `armada` is not built there | rust-cache, cargo-nextest |
| `format` | `ubuntu-latest` | `pnpm format:check`, on every change | node_modules |
| `foundations` | `ubuntu-latest` | `cargo xtask verify-foundations`, on the candidate and on `main`'s tip, read as a delta | rust-cache, `main`'s reading per commit |

**No compiler cache.** rust-cache keeps the third-party crates, and every Rust job compiles Armada's own crates again (`CARGO_INCREMENTAL=0`).
A whole `test` compile is 278 seconds, 212 of them `fleet`'s test harness, which sccache cannot cache; sccache and a nextest archive shared by the shards were measured and not taken (`docs/spikes/ci-test-compile.md`).
`test` and `test_compile` build with no debug info, which took 11% off that harness; a backtrace in CI has no line numbers.
rust-cache hashes that setting into the `test` key, so `.github/actions/main-caches` looks the entry up under the same one.
Without them it found the old entry, a push skipped writing the new one, and every queue shard after #3326 restored no cache until the probe named them too (6 Nov 2026).

`$WIDTH` is the runner's core count and stands for armada.yml's `${width}`.
`run-check` also sets `ARMADA_SOLE_TENANT=1`, so `armada check` resolves `${width}` to every core on a runner and not the half a person's machine gets (`docs/concepts/manifest.md`, *How wide a Check runs*).
Measured 7 Oct on the 4-core runner, whole runs of `test`: width 2 median job 451s, tests 282s; width 4 two runs, job 375s and 368s, tests 197s and 193s, 4768 passed, no failure or retry.
Contention at width 4 beyond those two runs is not measured.
Every
job prints a `MACHINE` line and writes its Check's wall time to the job summary.
The root's Node Check runs its command directly. The grouped job
runs `armada check` so a workspace's own `armada.yml` is the command, and it uses
the binary the plan job built, uploaded as an artifact, so no grouped job builds Rust.
A grouped job writes a `RESULT` line and a summary line for each key, with the tail of a failed key's log.
Before the grouping each key had its own job, about 25 on a queue run, and each spent about 0.6 of its 1 minute on checkout and node setup.
The queue builds five runs together on an account that runs 20 jobs at once, so jobs waited a median 5.3 minutes and 21 at the 90th percentile for a runner.

## Memory on the runner

**A Rust compile that runs an `ubuntu-latest` runner out of memory hangs the merge queue.**
The runner does not slow down: it dies, and its job sits past its `timeout-minutes` with no log (`BlobNotFound`), or it is shut down with `exit code 143` and *The runner has received a shutdown signal*.
On 27 and 28 Nov 2026 five test shards hung for 16 to 57 minutes and two were shut down, and the queue jammed behind them.

**`fleet`'s test harness is the largest compile: 7.7 GB on one rustc thread, 9.8 GB on four**, beside `armada`'s lib and bin at about 3.7 GB each, on a 16 GB runner.
Four threads, which `test` and `test_compile` used from 6 Nov, went over and the runner died; one thread compiled in the same time with 1.3 to 1.8 GB left (`docs/spikes/ci-test-compile.md`, *Memory*).
So the four threads were dropped, and `.github/actions/swap` gives `test` and `test_compile` 8 GB more swap, so a compile that comes near the limit gets slower instead of hanging.
Decided by the owner, 28 Nov 2026, over a larger runner and compiling two crates at a time.

**`run-check` writes the least memory free and the most swap used into every Check's job summary**, read every 2 s from `/proc/meminfo`, and prints them as a `MEMORY` line.
A compile creeping toward the limit shows there before it hangs a job.

**Each compile of Fleet has a memory budget, and `ci` fails when one passes it, naming the unit and its peak.**
`test`, `test_compile` and `native` set `RUSTC_WORKSPACE_WRAPPER` to `.github/ci/rustc-peak.sh`, which runs each compile of Armada's own crates under `/usr/bin/time` and logs its peak.
The step after the Check, *Memory budget*, runs `.github/ci/memory_budget.py`: it prints a `PEAK` line for every unit, writes them to the job summary, and fails the job with `<unit> peaked at <peak>, over its budget of <budget>` for each unit over.
The budgets are in `.github/ci/memory-budgets.toml`, each the unit's higher peak of two runner runs plus 25%, measured on 1 Dec 2026 (`docs/spikes/ci-test-compile.md`, *The memory budget*).
They cover `fleet`'s library, the library under `cfg(test)`, each test program under `crates/fleet/tests`, `fleet-support`, each `fleet-*` crate armada-b6yr.3 made, `fleet-router`, `api`'s library and its inline tests, `armada`'s library and the native Bridge's test harness.
A unit with no budget is printed and never fails.
On Linux a budget reads peak resident memory.
On the `macos-15` runner of `native` it reads the peak footprint, which counts the pages the compressor holds, so it does not swing as resident memory does under pressure.
The native Bridge's app has no budget: CI compiles its library once, as its test harness (*The native Bridge compiles once*), and the harness holds the app's code as well.
To move a budget, set it from a runner's figure plus 25%, never a Mac's, and say why in the pull request.
The wrapper is set after `rust-setup`, so rust-cache's key never hashes it.

**`api`'s router holds the daemon as a `dyn`, so every route compiles once, in `api`, at 3.6 GB on a Mac and 3.7 GB on the runner under `cfg(test)`.**
`fleet-router` and `armada`'s library build only the vtable, at 1.6 and 2.1 GB on the runner, where they read 3.77 and 4.20 GB before.
A crate that links `api` for its types links the router too, so each `fleet-*` crate's tests read 0.5 to 0.8 GB on the runner, and their budgets were raised to match.
On the runner Linux reports resident memory, which reads lower than a Mac's footprint.

**On a developer Mac the same harness peaks at 13.3 to 19 GB cold, and no setting takes it under 8 GB**, measured on 30 Nov 2026 on a 32 GB Mac.
Fewer codegen units, incremental off, no line tables and one to four threads all left it there; after a one-line edit, with incremental on, it peaks at 6.3 GB whatever the setting.
The memory is the size of the one compile, so only splitting it shrinks it (`docs/spikes/ci-test-compile.md`, *Memory on a developer Mac*).

## Foundations

`cargo xtask verify-foundations` is the gate for what no Check covers: the document rules, and the generated files.
The merge line ran it on every turn, so CI runs it on every change, docs included.
`foundations` is a job of its own, not a Check: it is not in armada.yml and `armada covers` does not choose it.

```
HEAD (the merge GitHub tests) ──> generators ──> verify-foundations ──┐
HEAD^1 (main's tip) ─────────────> verify-foundations, cached per commit ──┴─> only what HEAD has more of is red
```

**Read as a delta, the way the merge line reads it** (`git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *How a `verify-foundations` run is read*).
The reading is `.github/ci/foundations_delta.py`, and its tests run in the job first.

| Read | Why |
|---|---|
| Only `FAIL` and `missing:` lines | A warning does not fail `main` either |
| Line numbers normalised out of the subject | A line inserted above an old failure renumbers it |
| Counted, not collected into a set | A second violation of one rule in one file reads like the first |
| A non-zero exit naming no rule is red | A branch that breaks `xtask` prints one compile error |
| A `main` whose run names no rule fails the job | There is nothing to compare against |

**The new lines are written to the job summary.** A line `main` already fails is listed there under its own heading and does not count.

**`main`'s reading is cached per commit**, keyed on that commit alone, since its tree and its `xtask` are both fixed by it.
A pull request restores it from `main`; a push to `main` saves its own run under its own commit, which is what the next pull request restores.
A run that names no rule is never cached.

**A stale generated file fails the job and says how to fix it.** The line ran `cargo xtask verify-docs --write`, `cargo xtask verify-tokens --write` and `cargo xtask verify-wire --write` and committed the result.
CI cannot commit onto a pull request, so it runs all three, reads the tree with them applied, then fails with the three commands and the files they changed.
The author runs them locally and pushes.

**Two things differ from a checkout on a developer's machine.**

| Difference | Handled by |
|---|---|
| `v1-final` is not in a shallow checkout, so every bare path that means v1 read as a path that exists nowhere | `git fetch --depth=1 origin tag v1-final` |
| The privacy rule bans the name the gate runs as, which on a runner is `runner`, an ordinary word in many files | `USER` unset for the job. The rule's paths convention still runs |

**On a merge group, and on `workflow_dispatch`, main's tip is `HEAD^1`**, the commit before the one tested. In a queue of several, that is the previous entry rather than `main`.

## Formatting

**`format` refuses a change to `apps/` or `packages/` the formatter would lay out differently.**
It runs `pnpm format:check`, which is `biome ci`, over the whole tree, so a file the change did not touch fails it too.
Like `foundations`, it is a job of its own and runs on every change: a root Check never sees the paths a workspace owns, and the formatter reads them all in about a second.

**A Job runs it before its pull request opens.**
`apps/pocket/armada.yml` and `apps/store/armada.yml` declare `format_check` with `runs_at: pre_pr`, so Fleet runs it when the agent goes to open the pull request, and refuses `gh pr create` with the log tail until it passes.
It refuses while the slot holds an uncommitted change, since the check reads the files on disk and the pull request carries only what is committed.
Where Fleet cannot be reached, the first `gh pr create` is turned away once saying so, and the second opens the pull request without the check.

**To fix a red `format`, run `pnpm format` and commit what it changes.**
A Drone is refused a bare `pnpm`, so it runs `armada run format`.
`biome.jsonc` says what is formatted and what is left alone. The Electron Bridge's reasons for the one-item-a-line layout are in `classic-final:docs/practices/bridge.md`, *The formatter*.

### Catching a branch up

**After a reformat lands, an open branch runs `scripts/format-catch-up` instead of merging `main`.**
A plain merge conflicts on every line the branch changed, because the reformat changed those lines too.

```
scripts/format-catch-up FETCH_HEAD     after fetching main; origin/main when none is given
```

For each reformat `.git-blame-ignore-revs` lists that the branch has not merged, the script:

1. merges `main` as it was just before the reformat, so any conflict left is a real one;
2. formats the branch and commits that;
3. merges the reformat, taking the branch's side of each conflict, which loses nothing because the reformat changed only layout;
4. then merges `main` and formats once more.

A conflict stops the script with the merge open.
Resolve it, commit, and run the script again; what is already merged is skipped.
`format_catch_up_test` runs it against a throwaway repository.

**A reformat lands with the merge queue empty.**
A pull request queued ahead of it would put unformatted lines into its merge group and fail it.
Its commit is regenerated on the latest `main` just before it is queued, rather than merged, since it is nothing but the formatter's output.

## Adding a Check

1. Declare it in the manifest that owns it, with a `when:` list or none.
2. A workspace Check that is a Node command needs nothing else when its name is in `MATRIX` in `.github/ci/plan.py`; add the name there otherwise, and to `NO_BROWSER` if no browser opens, which puts it in `node checks`.
   A browser Check joins the `surface tests` halves unless its name is in `COMPONENT_NAMES`.
3. A root Check needs a job in `checks.yml` gated with `if: contains(fromJSON(needs.plan.outputs.checks), '<name>')`, the name in `ROOT`, and the job in `ci`'s `needs`.
4. A workspace Check that is a Rust command needs a job like `xtask_test`, its key in `RUST` in `plan.py`, and the job in `ci`'s `needs`.
5. A Check CI should not run goes in `EXCLUDED` with its reason.

## Measured on a trial pull request

These were measured before workspace keys, with each command run directly. The
grouped jobs run the same commands through `armada check <key>` and have not been
measured.

Seconds spent in each Check's own step on a 4-core, 16 GB `ubuntu-latest` runner
and a 3-core, 7.5 GB `macos-latest` one, with every cache warm. Each job adds
setup before the step: restoring caches, installing, building `armada`.

| Check | Seconds | Note |
|---|---|---|
| `plan` | 70 to 90 for the whole job | Cold cache: 100. Mostly `cargo build -p armada`, which it now skips on most runs (*Only `plan` builds `armada`*) |
| `build`, `test` | 0 to 55 | Narrowed to what the diff touched |
| `acceptance` | 24 to 30 | Whole |
| `typecheck` | 45 to 48 | |
| `hooks_test` | 1 | |
| `preview_test` | 10 | Measured locally, not on a runner |
| `foundations`, whole job | 40 cold, 28 to 32 warm | Main's own run adds 8 when its reading is not cached. Setup and checkout are most of the rest |

**A whole `test` was not measured to completion.** It stopped at the first
failure, which was a Linux-only test failing on `main`.

## Not in CI

| Check | Why |
|---|---|
| `scripts_test` | Dropped. It tested `armada land`, which this workflow replaces, and failed on Linux: the non-macOS `clone_tree` in `cloning.rs` returns `NotCloned` |
| Any Check on a self-hosted runner | None exist, and a public repository does not use one |

`hooks_test` runs when `.claude/hooks/**` changes, since that is its `when:`. `preview_test` runs when `scripts/preview`, `scripts/restart`, its own test or `armada.yml` changes.

## Releases

**Every merge to `main` that passes `ci` is published as a GitHub Release**, by the `release` job in `.github/workflows/checks.yml`.
It runs on a push to `main` once `ci` has passed, and waits on nothing else, so a release is out about ten minutes after the merge.
Its condition starts with `always()`: without one GitHub adds `success()`, which also reads the jobs `ci` needs, and a push always skips some of them.
No push released between 31 Oct 2026, when `test_compile` was added and skipped on every push, and 5 Nov 2026.
A pull request and a merge group never release.

**It does not wait for `test_map`.** It did at first, as a separate workflow that ran once the whole `checks` run had finished, and `test_map` holds that run open for about two and a half hours: 154 minutes on 24 Oct 2026, run 40092571311.

| | |
|---|---|
| Builds | `armada` with the `shipped` profile, optimised and stripped, and the native Bridge with `cargo build --release` on its own manifest, for Apple Silicon, on a `macos-15` runner |
| Makes | `Armada.app`, the native Bridge, with `scripts/native-app`, the script a restart makes its copy with |
| Puts Fleet | Inside `Armada.app`, at `Contents/Resources/bin/armada`, with the Claude Code mod beside it in `Contents/Resources/mod`, then signs the bundle again ad hoc |
| Version | `v0.<minor>.<commits on main>`. The minor is the root `package.json`'s, bumped by hand. The hash is in the release notes and in `Contents/Resources/version` |
| Attaches | `Armada-macos-arm64.zip`, holding the app, and `scripts/install.sh`, with no version in either name, so `releases/latest/download/<name>` never changes |
| A commit already tagged | Is not released twice. The run says so and stops |

**The native Bridge has a `target` of its own**, since it is outside the root workspace, so the job names it to `rust-setup`'s `workspaces` input and rust-cache keeps both.
The job unpacks the zip again and checks the signature and `armada help` before it publishes, which is what `install.sh` unpacks.
`install.sh` replaces `Armada.app` in `/Applications` and opens it, and removes the Electron Bridge's `Armada Classic.app`, which an earlier release put there.

**One release builds at a time.** A merge that lands meanwhile waits, and a newer merge replaces the one waiting, so two quick merges make one release.

**Run it by hand** from the Actions tab: *Run workflow* on `checks`, on `main`, runs every Check and then releases `main`'s tip.

**Unsigned, on purpose for now.** `install.sh` downloads with `curl`, which sets no quarantine flag, so an ad hoc signed app opens without Gatekeeper's warning.
A signed download a person double-clicks is `armada-67`.

## Safety posture

`checks` holds `contents: read` and nothing broader. It uses `pull_request`,
never `pull_request_target`, reads no secret and runs on GitHub's hosted runners.
Its `release` job alone holds `contents: write`, to create the tag and the release, and runs only on a commit already on `main`.
Every third-party action is pinned to a full commit SHA with its version beside it.

## What `foundations` measured and what it did not

| Claim | Status |
|---|---|
| A change with no new failing line passes `foundations` and `ci` | Measured on the trial pull request |
| A 1250-line source file is red, named in the summary, and turns `ci` red | Measured |
| A stale `packages/tokens/tokens.css` fails the job and names both commands and the file | Measured |
| A failure already on `main` is not red | Measured, while `main` held privacy and path failures under the two defects above |
| A line moving or a second violation reading as new | Self-test only, not on a runner |
| A merge group's reading | Inferred, not run |

## Known limits

| Limit | Status |
|---|---|
| About 5 concurrent macOS jobs on the free plan; the queue can reach minutes | Measured |
| Runner speed on macOS varies between runs | Measured |
| Linux queue is 2 to 5 seconds | Measured |
| An aggregate job started up to 13 minutes after the last job it needed finished, on runs with macOS shards in flight; the cause was not found | Measured |
| Caches hit fully on a repeat of the same lockfile and `.nvmrc` | Measured |
| A cache written on a pull request is read by that pull request and not by another | Inferred from GitHub's cache scoping |
| A merge queue run restores caches from `main` | Inferred from GitHub's cache scoping |
