Every change to this repository carries the following, whatever the request
names. Doing them is part of the change and not scope expansion; leaving one
out is what makes a change unfinished.

- **Prose the change makes wrong is fixed in the same change.** A concept
  page, contract, practice doc, skill, comment or `armada.yml` note that would
  describe the old behaviour, or that points at something the change removes
  or renames, is updated or removed with it. `cargo xtask verify-foundations`
  refuses a document naming a repository path that does not exist, and a
  document under `docs/` that `docs/INDEX.md` does not list.
- **A new document under `docs/` is listed in `docs/INDEX.md`.**
- **The change carries the tests that prove it**, run through
  `armada check test` and the other Checks `armada.yml` declares for what it
  touches. A milestone's claim is proved by its acceptance test.
- **A generated file is regenerated and committed with its source.**
  `cargo xtask verify-vocabulary --write` after a registry under
  `crates/core-model/domain/` changes, and
  `cargo xtask verify-docs --write` for `docs/OPEN.md`.
- **The build adds no warning**
  `main` does not have.
- **What the change builds is reached.** A thing that exists and nothing
  calls, serves or draws is half-built, so wiring it to the place that uses it
  is part of the change. `docs/practices/half-built.md`.
- **No other repository is named, and none of its internals.** An issue, a
  pull request, a commit message, a comment and code refer only to this
  repository: no other repository's name, paths, symbols, issue or pull request
  numbers, or design. A human who says to name one in so many words is the
  only exception, and it covers that one mention.


## Build warnings

The agent handling an Armada or Fleet build owns the investigation when a performance or resource guard warns, including when the build passes.

1. Save the warning, build record or log, revision, affected recipe, and observed value with its unit. For a scope violation, capture the dependency path printed by the guard.
2. Compare the same recipe against a known-good revision on comparable hardware, with the same toolchain, profile and cache conditions.
   Separate queue time from compile time.
   Note competing builds, memory pressure, or low free space when observed.
   When the samples differ or the cause is unknown, record that uncertainty.
3. Fix an in-scope regression and repeat the measurement.
   For a pre-existing or out-of-scope fault, follow the repository’s bug-filing process and link the issue and evidence.
   State any remaining impact in the handoff.
   A later green run alone does not explain the warning.
4. Record the before and after readings, cause if known, and disposition in the Voyage or PR.
   Keep an unresolved warning visible.
   A proposed budget increase, guard suppression, or dependency exception needs an explicit owner decision with the measured tradeoff.

### Build, check and test measurements

For each attempt, retain the recipe and test selector, revision, runner class,
toolchain, profile, cache state, attempt ID and exit status. Link retries to the
original attempt. Use the following measures when assessing a regression.

| Measure | What to compare |
|---|---|
| Wall time | Queue wait and execution duration separately. Compare warm edits with warm edits and clean builds with clean builds. |
| CPU | User and system CPU seconds, logical CPU count and concurrent builds. |
| Memory | Peak resident bytes and the scope of the reading (largest process or concurrent process tree). |
| Disk size | Final artifact bytes, target directory growth and cache size. Free volume space provides machine context. |
| Disk writes | Bytes written and the process scope measured. Output operation counts have a different unit. |
| System load | Load averages at start and finish, free space and memory pressure when available. |
| Flake | Keep first-attempt failures visible after retry. Count fail-then-pass cases for the same test, revision and inputs; report the denominator of first attempts. Track runner cancellations and infrastructure failures separately. |

Retain cache hits and misses, rebuilt crate count and slowest build units when
available. They help explain whether a slow edit invalidated dependencies or
missed the cache. Mark unavailable counters as unknown. Shared-machine changes
in disk space or cache counters need an attribution caveat. Use repeated
comparable samples and report sample counts when presenting trends.
