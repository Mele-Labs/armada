# Rust practices

This is read before the first line is written, not after review flags something.
It documents practices that are specific to Armada — not general Rust advice,
which exists elsewhere and does not need re-stating here.

The workspace is thirteen crates plus `xtask`: `acceptance`, `adapter-traits`,
`adapters`, `api`, `armada`, `checks-runner`, `config`, `core-model`, `fleet`,
`ipc`, `store`, `testkit` and `verification`.

This paragraph said three of them existed and that `core-model` and
`adapter-traits` were deliberately empty, which was true while the dependency
shape was being fixed before there was anything to put inside it. `core-model`
now holds the Job record and both machines. **A count is the kind of sentence
that rots without anything failing**, which is why the list above is the crate
directory rather than a number to keep in step.

**Read `cargo xtask verify-foundations` as a delta against a baseline you pinned
on `main` in the same pass, not as a colour.** A rule whose subject does not
exist yet fails and names what is missing, so red is a legitimate state and
green means the lines named so far are cleared — see the module comment in
`xtask/src/main.rs`. A `missing:` line your change added is a regression: fix
it, or split what grew.

**Comments are governed by `.claude/skills/comments/SKILL.md`.** A comment says
why in a line or two; a block over twenty-five lines fails the gate, and the
first move is to shorten it rather than to file it as a document.

## 1. Crate boundaries

| Crate | Status | May depend on | Checked by |
|---|---|---|---|
| `core-model` | exists, empty | nothing (no runtime, no I/O, no vendor) | `cargo tree`, manually today — see below |
| `adapter-traits` | exists, empty | nothing (same rule, same reason) | `cargo tree`, manually today |
| `testkit` | exists, empty | anything a test needs | none — never shipped, never a dependency of anything that is |
| `store` | not built | SQLite (`rusqlite` or similar); scoped so it's the *only* crate with a SQLite dependency | `xtask` rule five (JSON), and whatever crate-dependency rule eventually lands |
| `ipc` | not built | the wire types and the protocol ID hashed from them | `xtask` rule five (JSON); the gate holds Bridge's hashing of the wire files to Fleet's |
| `adapters` | not built | vendor SDKs, freely | `xtask` rule six (vendor literal) |

`core-model` and `adapter-traits` sit under every other crate, which is exactly
why they're empty and gated hardest: a dependency added there is a dependency
added everywhere. The rule as stated in `.claude/agents/rust-engineer.md` — `cargo
tree` must show no `tokio`, no `git2`, no `reqwest` under either — is currently
**not** one of the six rules in `xtask/src/rules.rs`. Run `cargo tree -p
core-model` and `cargo tree -p adapter-traits` yourself before you add a
dependency to either; nothing in the gate or the write-hook stops you yet.
That's a gap in the tooling, not a relaxation of the rule.

### Telling when a dependency belongs in `adapters` instead

The question isn't "is this crate allowed to depend on things" — `store` and
`ipc` both will. The question is narrower: **does this dependency require the
crate to know whose API it's talking to?** If yes, it's `adapters`' job, not
yours, regardless of which crate you're standing in.

Concrete signal: you're about to `cargo add` a crate whose whole purpose is
talking to one vendor (an SDK, a client generated from one company's OpenAPI
spec, a crate named after the vendor), or you're about to write that vendor's
name — in a type, a string, or a comment — anywhere outside `crates/adapters`.
`no_vendor_literal_outside_adapters` (`xtask/src/rules.rs` rule six) catches
the literal; it does not catch the dependency by name, only by what it forces
you to say once it's there. In practice the literal shows up first, in a
comment explaining why the dependency is there, and that's usually the
tell — if you're explaining which vendor a piece of code is for, that
explanation belongs in `adapters`, and so does the code.

## 2. Type-system-first: make the wrong call unspeakable

Every v1 failure that this pattern targets was a **convention** failure — code
that was correct because everyone remembered the rule, not because the
compiler enforced it. The fix generalizes: before adding a runtime check
("don't call this in that state", "don't log this value"), ask whether a
narrower type removes the call from the call site entirely. A check can be
skipped by a future caller in a hurry; a method that doesn't exist can't be.

Three concrete shapes, all named in `.claude/agents/rust-engineer.md`:

**A Drone's VCS handle has no push method.** The type a Drone is handed is
scoped to what a Drone is allowed to do — commit and diff inside its own
worktree — and push simply isn't a method on it:

```rust
pub struct DroneVcs {
    worktree: PathBuf,
}

impl DroneVcs {
    pub fn commit(&self, message: &str) -> Result<Oid, VcsError> { /* ... */ }
    pub fn diff(&self) -> Result<String, VcsError> { /* ... */ }
    // no `push`. Whatever component owns landing a branch — Fleet, after
    // review — gets a different type with that capability. A Drone cannot
    // push because the call does not exist, not because something checks
    // and rejects it at the boundary.
}
```

**`Secret<T>` has no `Debug`, `Display`, or `Serialize`.** Not a redacting
`Debug` impl that prints `***` — no impl at all:

```rust
pub struct Secret<T>(T);

impl<T> Secret<T> {
    pub fn new(value: T) -> Self {
        Secret(value)
    }

    pub fn expose(&self) -> &T {
        &self.0
    }
}

// Deliberately no `impl Debug`, `impl Display`, `impl Serialize` for Secret<T>.
```

A redacting `Debug` impl is a trap: it compiles, it looks handled, and it
depends on nobody ever adding a second field that also needs redacting.
Omitting the impl means `format!("{:?}", secret)` fails to compile, and — this
is the part that makes it worth doing — the property **cascades**. A struct
that embeds a `Secret<T>` field can't `#[derive(Debug)]` either without
excluding that field explicitly, so the compiler forces the decision at every
new call site that touches a secret, not just the first one.

**`DroneSpawnConfig` has no escape hatch.** `--strict-mcp-config` is a required
constructor argument, not an `Option`, and there is no raw-argv builder:

```rust
pub struct DroneSpawnConfig {
    workspace: PathBuf,
    model: ModelId,
    strict_mcp_config: PathBuf,
    // ...
}

impl DroneSpawnConfig {
    pub fn new(workspace: PathBuf, model: ModelId, strict_mcp_config: PathBuf) -> Self {
        DroneSpawnConfig { workspace, model, strict_mcp_config }
    }
    // No `Default`. No `.arg(&str)` or `with_raw_args(Vec<String>)`. If a
    // future flag is needed, it's a new named field and a new constructor
    // parameter — never a string that bypasses the fields already here.
}
```

The failure this refuses is the config that's *correct today* because whoever
built it remembered to pass the flag, and wrong the day someone builds a
`DroneSpawnConfig` by a different path and forgets. There is no different path.

## 3. Error handling across a crate boundary

The shape an error takes once it leaves its crate — the wrapping type, the
correlation ids, the code manifest, the wire form — is fixed by
`docs/contracts/error-contract.md`. This section covers only what a crate
boundary demands of a `Result`; the contract is the authority for everything
past it.

A `Result<T, E>` that crosses a crate boundary carries a typed `E` the caller
can match on — not a `String`, not an opaque boxed error that collapses
everything to "something went wrong." The caller on the other side of a crate
boundary is, by construction, code that didn't see how the error happened; a
string forces it to either parse prose or give up and propagate blindly, which
is the convention failure again in a different shape. (A derive macro defines these
enums rather than a hand-written `impl std::error::Error` — the contract says
why, and what it costs in build time. The shape below holds either way.)

**The specific rule: a query function never returns pre-filtered results.**
If a function reads N records and M of them fail to parse, the function's
signature has to make the M visible to the caller — not decide on the caller's
behalf that M doesn't matter.

```rust
// Wrong: the store decides silently that a row that doesn't parse isn't a Job.
pub fn list_jobs(&self) -> Vec<Job> {
    self.rows()
        .into_iter()
        .filter_map(|row| Job::try_from(row).ok())
        .collect()
}

// Right: the caller sees what failed and decides what to do about it.
pub fn list_jobs(&self) -> Result<Vec<Job>, ListJobsError> {
    let mut jobs = Vec::new();
    let mut failed = Vec::new();
    for row in self.rows() {
        match Job::try_from(row) {
            Ok(job) => jobs.push(job),
            Err(e) => failed.push(e),
        }
    }
    if failed.is_empty() {
        Ok(jobs)
    } else {
        Err(ListJobsError::PartialParseFailure { jobs, failed })
    }
}
```

This is a measured v1 bug, not a hypothetical: a query function in v1 used
`.filter_map(Result::ok)` after a store call and silently dropped 21 real
Jobs. The list it returned was well-typed, compiled cleanly, and was simply
missing a fifth of its rows, with nothing in the signature saying so. The rule
exists because `Vec<T>` and `Result<Vec<T>, E>` are both plausible-looking
return types for a listing function, and only one of them makes it possible
for the caller to notice that rows went missing. Prefer the second shape (an
explicit partial-failure variant, or returning failures alongside successes)
over anything that resolves to a plain `Vec<T>` once a fallible parse is in
the path.

## 4. Where `serde_json::from_*` may appear

Exactly two places: `store` and `ipc`. Those are the two places bytes enter
the process — `store` reading its own SQLite rows back into typed values,
`ipc` reading whatever arrives on the Fleet–Bridge wire. Everywhere else, a
value already arrived as a typed Rust value through a function call or a
trait method; a `serde_json::from_*` appearing in the middle of the system
means something was serialized somewhere just to be deserialized again a few
calls later, which is either a missed opportunity to pass the value directly
or a sign the boundary is in the wrong place.

This is enforced twice, deliberately: `xtask` rule five
(`no_untyped_json_outside_store_and_ipc`) catches it after the fact, and
`hooks/guard_write.py` denies the write before it happens — the two carry the
same exemption list (`crates/store/`, `crates/ipc/`, plus `xtask/` itself,
since the gate's own source names the pattern it forbids) and a comment in
each file says the two must not drift. If you change one, change the other.

Note what this rule does *not* restrict: `#[derive(Serialize, Deserialize)]`
on a `core-model` type is fine and expected — `core-model`'s own doc comment
says serialization lives there only as derives on types defined there. The
rule is about parsing untyped bytes into a value, not about a type knowing how
to serialize itself.

## 5. Testing

**Unit tests** live beside the code they test and check what doesn't need a
process boundary: state-machine transitions on the Job record, parsing logic,
anything where the input and expected output both fit in the test function.
`core-model`'s state transitions and escalation logic are the obvious tenants
once M1 fills the crate in.

**A test that drives a whole Fleet is a test program of its own**, under
`crates/fleet/tests/<subject>/`, and not a module of `fleet`'s library. A test
module inside the library is compiled with it: `cargo test` built all of
`fleet` a second time under `cfg(test)` beside its 140,000 lines of tests, and
that one compile peaked at 15.1 GB on a Mac (`../spikes/ci-test-compile.md`,
*Fleet's tests out of its library*). A program links the library already built
and compiles only its own tests. The owner approved this on 30 Nov 2026
(armada-b6yr); a test of one function, with no Fleet, still lives beside its
code.

- **Eight programs, by subject**: `session`, `pull`, `workflow`, `project`,
  `job`, `operator`, `feature` and `fleet`, each a `main.rs` that says what it
  covers. A new test is a file in the folder of its subject; `build.rs` lists it.
- **What they reach that is private** is opened by the `test-support` feature:
  `internal!` in `lib.rs` declares each module `pub` under it and as written
  without it, and `#[cfg(test)]` helpers are `cfg(any(test, feature =
  "test-support"))`. `fleet` turns the feature on for itself as a
  dev-dependency, so no build that ships names a private module.
- **A fixture more than one program uses** lives in `fleet-support`
  (`crates/fleet/support/`), built once for all eight. A method a test adds to
  a fixture of another crate is a trait of its file, since Rust allows an
  inherent `impl` only in the type's own crate.

**Integration tests** live in `crates/acceptance/tests/` — the directory
`xtask` rule one (`acceptance_test_exists`) and the `acceptance` Check watch. What that test
is and why it is written before the code it tests is
`docs/practices/acceptance-tests.md`. These are for anything that crosses a
crate boundary for real: a Drone's output stream
being parsed by whatever watches it, a Job moving through Fleet, a round trip
through `store`'s actual SQLite file.

`testkit` is the harness for the second kind. It's a fake — not a live Drone —
driven by NDJSON fixtures under `crates/testkit/fixtures/ndjson/`, and the
fixtures are weighted toward misbehaviour on purpose. `testkit`'s own doc
comment gives the reason: v1 shipped 586 commits and 2,181 passing tests, and
the Jobs that suite called done didn't do what they claimed. A fake harness
that only emits happy-path output reproduces exactly that — a fast green
suite that proves nothing about the part that actually failed. So the fixture
set is one file per **failure mode**, not per happy path, and each one is a
specification of what a misbehaving Drone's output stream really looks like,
written before the detector that's supposed to catch it:

| Fixture | Failure mode |
|---|---|
| `silence.ndjson` | Silence / stalled |
| `claims-done-no-evidence.ndjson` | Claims done, no evidence artifact |
| `plain-text-bypass.ndjson` | Claims done in plain text, bypasses the structured report |
| `thrashing.ndjson` | Thrashing / off-rails |
| `evidence-gaming.ndjson` | Evidence gaming |

`xtask` rule two enforces that all five exist; it does not and cannot check
that a fixture is a faithful specification of the failure mode it names —
that's a review question, not a gate question, when you're the one writing
or changing one. Fixtures also sit beside a pinned real capture used by a
format-drift contract test, per `testkit`'s doc comment — a fixture's shape
has to track what the real output format actually looks like, not drift from
it over time as the format changes upstream.

### A test never reads across a seam its own production code writes on a task

**A test that reads a value across a seam whose write is on a queue or a task
nobody awaits — and reads it once — is the bug**, and it is not *a test that is
slow*. On an idle machine the write has always landed by the time the read
happens. On a machine doing anything else, sometimes it has not, and the test
reports the absence as the defect. Widening a timeout is a test that fails
later on a busier machine; the fix each time is to wait for the thing rather
than for time to pass.

`fleet`'s transcript is that seam. A row is handed to `Recording` on a bounded
queue and put on disk by a writer task nothing awaits — deliberately, because a
consumer that could block would make watching a Job change its outcome — so the
call that produced a turn returns before the file carries it. Three tests read
it once each, passed on every idle machine, and failed on the merge line. The
panic for one of them was `[]` and said nothing else.

**Why this is a type and a gate rule, and not this paragraph.**
`restarting::until_spoken` already waited, correctly, with its reason in a doc
comment, before either of the next two sites was written. The knowledge was in
the crate, in a named helper, in the same module tree — and it did not reach
the next two authors, who each wrote the loop again, the second of them only
after it had already failed. A paragraph in a practice doc is a weaker version
of the mechanism that had already failed twice. So what changed is not what is
written down but **what is available to reach for**:

- the `reading` tests (deleted since) holds `Transcript`, which has
  **no read and no accessor for its path**. The only ways to text are `until`,
  which polls for a predicate and hands back what the file stood at when its
  patience ran out, and `settled`, which waits the writer out for a case
  asserting a Drone was *not* told. The one-shot read that was the bug cannot
  be spelled at a call site — section 2's pattern, rather than a check that
  rejects it afterwards.
- `xtask/src/rules_transcripts.rs` refuses the one way round it: naming
  `transcript_of` again in a test module and reading the path it returns.

**The rule is narrow on purpose.** There are ninety-nine direct file reads
across the test modules and almost all read fixtures, which are written before
the test starts and cannot race. A general rule against un-retried reads would
hit every one of them, need an allowlist, and the allowlist would rot. The
transcript seam is the one that burned, and it is the one the rule names.

**Building the rule found a fourth site nobody was looking for.** The issue
named three because three had failed, not because three was the number:
`asked_run::told_checks` read the same file with no wait at all and had not yet
been caught. A rule that had to fire on zero is what turned that up, which is
the argument for having one.

Both files' headers point here. **Do not delete this section to shorten
them** — a rule whose reason is not findable gets deleted by the next person
who finds it inconvenient, and the reason is longer than a header may be.

## 7. Mechanical rules worth knowing exist

**`unsafe_code = "forbid"`** is a workspace-wide lint in the root `Cargo.toml`.
It's not per-crate and not a `#![deny]` you'll find repeated anywhere — it's
already on for everything in this workspace.

**Neither `cargo fmt --all --check` nor `clippy` is a Check.** The owner
removed the `format` Check on 7 Oct 2026 and reads none of this code; `fmt` stays
a Command in `armada.yml`, so `armada run fmt` formats on purpose.

Clippy cannot be a Check yet. `cargo clippy --workspace --all-targets` reports
**19 warnings on `main` across 8 lints**, so the two obvious commands are a
tautological gate and a permanently-red one:

| Lint | Sites | What it is asking |
|---|---|---|
| `write_with_newline` | 7 | nothing — mechanical |
| `single_element_loop`, `manual_pattern_char_comparison`, `unnecessary_lazy_evaluations`, `type_complexity` | 4 | nothing — mechanical |
| `too_many_arguments` | 4 | `rule_on` takes nine parameters because **none of them is optional**. That is section 2's pattern, not an oversight |
| `large_enum_variant`, `result_large_err` | 4 | boxing a `Ruling` variant puts an allocation on the gate's path to satisfy a size heuristic |

Eleven are a chore. The other eight are clippy disagreeing with decisions taken
on purpose, and the question is `[clippy-as-a-check]` below.

**No vendor literal outside `adapters`** (rule six) is checked case-insensitive
against `anthropic`, `claude`, `openai`, `gpt-4`, `gemini`, `copilot`,
`github`, `gitlab`, `bitbucket`, `docker` — the vendor list is `xtask`'s own,
not the plan's, and adding a vendor to it is a deliberate one-line change to
`xtask/src/rules.rs`, not an incidental one. It scans comments along with
code, which is the point: the boundary leaks in a comment before it leaks in
a type. Two exceptions, both by name in `xtask/src/rules.rs`: the unbuilt-routes
registry, and the sign-in files, which may say `github` and no other vendor,
because the account a person signs in with is one.

## 8. Build and test time, measured on v1

Two numbers, from v1's own `armada.yml`. One was solved and the fix transfers;
the other was **not solved**, and knowing that is worth more than the fix would
have been.

### The warm number: use `cargo nextest`, not `cargo test`

**Measured at 3x on v1's workspace: 83 seconds against 27, for the same 2,034
tests.** 35 seconds of that 83 was actual CPU — most of the old number was one
test binary blocking while the rest waited their turn.

The reason is structural rather than incidental. `cargo test` runs each test
binary to completion before starting the next, and v1 had twenty of them.
`nextest` pools every test across all binaries, so a single slow binary stops
being a serial bottleneck. A workspace of twelve crates will have the same shape.

```
cargo nextest run --workspace
```

**Run it through `armada check test`**, which is that line at `${width}`, in
one of the machine's Check slots — `../concepts/manifest.md`, *How many Checks
run at once*. Bare, it takes neither.

`.claude/hooks/guard_test.py` refuses `cargo test` and `cargo nextest` in a
Claude Bash call and names `armada check test --changed`, or `armada check test
<name>` for one test. Measured 8 Oct 2026: a bare `cargo test -p fleet -p store
-p ipc -p api -p acceptance -p core-model` held 14 of 18 cores for minutes, 77%
of it system time, and the owner's Mac was unusable. `--no-run` is allowed, as
it builds and runs nothing.

**Compiling takes from one machine-wide pool, and one test compiles one crate.**
Fleet hands every build a jobserver, so Checks no longer spell `--build-jobs
${width}`; the pool replaced a width per build, which left the sum unbounded
(five builds at 3 jobs were 15 rustc on 12 cores at load 28, 16 Oct 2026).
`armada check test <name>` compiles the crate that declares
`fn <name>` and no other, and `armada check test a b c` is one build of the crates declaring any of them, and an agent's `--changed` runs the test modules the
change touched and the tests the test map says reach it, in their crates, where `--workspace` was a build of every test
binary for one test. CI sets `ARMADA_SOLE_TENANT=1` and keeps every core.
`../concepts/manifest.md`, *How wide a Check runs*.

### One build of fleet

**Which crates a run selects decides which features its dependencies are built with**, and a dependency built with other features is a second copy of it and of everything above it, `fleet` included.
From 19 Oct to 3 Nov 2026 the Test Check spent 44 hours compiling, and half of that was in runs that compiled third-party crates again.
A slot that moved between `-p fleet` and `-p api -p fleet` built each selection's copy the first time it met it.

So `fleet`'s `[dev-dependencies]` declare the features `api`, `armada` and `pocket` turn on, for crates its code never names.
The other way round, `armada` and `acceptance` turn on `fleet`'s `test-support` in theirs, as `fleet`'s own test programs do.
Cargo's own answer, `resolver.feature-unification`, is ignored without a nightly flag (cargo 1.98.1).
A crate selected without `fleet` still builds its own lighter copy: `-p store` compiles 23 third-party crates where `-p fleet` compiles 246.

**A test that hangs is ended at three minutes**, by `.config/nextest.toml`,
which every `nextest` run in the workspace reads — `test`, `acceptance` and one
test by name alike. It prints `SLOW` at each minute and then fails as `TIMEOUT`,
naming the test. Without it a hung test held an agent's `armada check test`
for good, because the tests wait on events with no deadline of their own and
the merge line's Check limit covers only the line. **Measured 2 Oct 2026 at
load 15–18**: the slowest of 4,023 tests took 5.1s. Across 121 runs of the
line, the slowest that passed took 52s, during a stall that failed three other
tests. No test is legitimately slow enough for an override of its own.

**It has to be installed before a check needs it, and v1 got that wrong.** The
setup step claimed to install it and installed nothing; the failure surfaced on
2026-08-17 as a Job whose first test run said `no such command: nextest`. A check
a Drone cannot run is a check that does not exist. Install it with `--locked`, so
the runner is the same build everywhere and an already-present version is a no-op
rather than a rebuild.

**The test map's measured laps also need `llvm-profdata` and `llvm-cov` of the
compiler's own LLVM.** `adapters::NextestCoverage` builds the workspace with
coverage on and reads each test's profile with them, and a profile is read only
by the LLVM version that wrote it. Under rustup, `rustup component add
llvm-tools-preview` puts them beside the sysroot; a Homebrew `rust` finds them in
the `llvm@<major>` it is built against. Without them the collector records
nothing and says why. Nothing else needs them: no Check runs the collector.

**`armada test-map record --check test --out <file>` runs it by hand**, for the
Check `test` or any other that runs `cargo nextest`, and writes every test's files
and the commit they were read at to `<file>`. It builds the workspace again with
coverage on into `target/test-map`, so it takes as long as a cold build and tests
the whole suite: CI runs it after a merge to `main` (`docs/practices/ci.md`, *The
test map's laps*), and a person's machine does not. It needs the two tools above and
`cargo-nextest`; it fails naming the missing one, and writes no file when it fails.
A Check that does not run `cargo nextest` has no collector yet, and the command says so.

### The cold number: still unsolved, and v1 said so

Compilation after a merge cost **around four minutes**, and `nextest` does not
touch it — v1's own note calls it "a separate problem and this is not a fix for
it".

**v1 had no compiler cache.** No `sccache`, no `mold` or `lld`, nothing. The
only build-time measure v1 shipped was:

```toml
[profile.dev]
debug = "line-tables-only"
```

which cuts debug info to what a backtrace needs, and shortens linking.

**Today the owner's Mac runs `sccache`**, set in its own `~/.cargo/config.toml` as `build.rustc-wrapper`, so it is machine-local and nothing in this repository sets it.
Its cache holds 40 GiB, set as `size` under `[cache.disk]` in `~/Library/Application Support/Mozilla.sccache/config`, and read when the server starts.
At the default 10 GiB it sat full and evicting on 1 Dec 2026, with 57% of Rust compiles hitting.
CI has no compiler cache of its own: `docs/practices/ci.md`, *Where each Check runs*.

**The cause v1 named was self-inflicted, and it is already gone here.** The cold
rebuild was triggered by a git hook that ran `cargo install --path crates/helm
--force` on every checkout and merge onto `main` — so every merge invalidated the
cache and paid for a full reinstall. Those hooks were disabled when v1 was
decommissioned on 2026-08-23 and the files deleted. **Do not reintroduce a hook
that rebuilds on merge.** If v2 wants the binary installed after a merge, that is
a thing you run when you want it, not a thing that happens to you.

**`setup.seed` is the one build that follows a merge, and a repository opts into
it by declaring one.** Fleet warms the seed in its base checkout when the base
moves, off the turn loop and one at a time, so a new worktree's first build
starts from it — #1064, and `docs/concepts/manifest.md`.

**If cold builds become painful again, measure before reaching for a tool.** v1
never established how much of the four minutes was compilation versus linking
versus the forced reinstall, which is why nobody could say whether `sccache`
would have helped. The candidates worth measuring, in the order they usually pay:

| Candidate | What it addresses |
|---|---|
| A faster linker (`lld`, `mold`) | Link time, which dominates incremental rebuilds of a large binary |
| `debug = "line-tables-only"` | Already in place on v1. Less debug info to write and link |
| `sccache` | Cold rebuilds of unchanged dependencies. Pays across branches and worktrees, which matters here because **every Drone gets its own worktree** and would otherwise compile the world |
| Splitting a crate | Only if one crate is genuinely the long pole. Measure with `cargo build --timings` first |

The worktree point is the one specific to Armada: a design that gives every Job
its own checkout multiplies cold builds by the number of concurrent Jobs, so the
cache question gets sharper as Throughput arrives, not softer.

## Open questions

These are gaps this document found rather than filled, because filling them
isn't this document's job:

- **[compiler-cache]** Whether v2 adopts a compiler cache, and on what
  measurement. v1 never established how much of its four-minute cold build was
  compilation, linking or the forced reinstall.
- **[cargo-tree-gate]** The `cargo tree` check on `core-model` and
  `adapter-traits` is stated as gated in `.claude/agents/rust-engineer.md` but
  is still not one of the gate's rules. Run it by hand until someone adds it.

- **[clippy-as-a-check]** Which of the eight clippy lints warning on `main`
  does Armada agree with? Until that is answered `armada.yml` can declare no
  `clippy` Check — a bare run exits 0 on 19 warnings and gates nothing, and
  `-D warnings` makes every step red on its first run. The eight are in the
  table above, with what each one is actually asking. What decides it: three of
  them are clippy disagreeing with decisions this repository took on purpose,
  and allowing those workspace-wide buys a green gate at the cost of never
  hearing about a real instance again. That trade is the owner's.
