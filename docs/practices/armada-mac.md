# The Mac app's practices

> **New Armada visual direction.** Chartroom is retired.
> Nick is commissioning a new visual system.
> Earlier Stitch references and Chartroom-specific instructions below describe the prior prototype.
> For new visual work, use the replacement screen revision once approved.
> Product behavior, reusable components, accessibility and UX review still apply.

How a Job writes, builds and tests the new native Mac app, the `armada-mac` crate.
Follow [Rust practices](rust.md) and the gpui version pinned by this app.
When Classic hosts a New Mac App review, use the [native walk mechanics](native-bridge.md#native-walks) for the host.

## Why the app has its own rules

**The app starts with no code of its own, so it is the one chance to keep it fast to build and test.**
Classic, `crates/bridge-native`, is about 369k lines in one crate, and an edit's rebuild is slow enough that measuring it is a stop in the plan.
A crate that is fast on its first day stays fast only if each change is held to it.

## Rebuild time is a budget

### What to record for builds, checks and tests

Compare the same recipe, machine class, toolchain, profile and cache state.
Keep each attempt with its revision, input identity and exit status.
Separate queue time from execution wall time.
Record user and system CPU seconds, peak memory, available disk space, output and cache sizes, bytes written and host load.
Include cache hits and misses and the number of crates rebuilt when available.

The Mac preview receipt currently captures elapsed time, child resource usage, volume free space and host load at both ends.
After a successful build, it records the release executable’s logical size in bytes.
A failed build leaves the size unknown because a previous executable may still exist.
After timing ends, the receipt reads the compiler cache size and configured limit from sccache, with a one-second timeout.
These totals cover the shared cache across builds.
Peak child RSS can miss simultaneous memory peaks across compiler processes.
On macOS, `command_disk_write_bytes` measures writes attributed to the command process.
Compiler children and the shared cache daemon have separate counters.
In a controlled 4 MiB write, the direct writer reported 4 MiB, its waiting parent reported zero, and both reported zero filesystem output operations.
Use this field only for the command’s own I/O. Volume free-space changes include unrelated activity.
Record unavailable byte counters as unknown.
Measure artifact and cache footprints outside the timed command.

For flake tracking, retain the first failure even if a retry passes.
Link attempts by check or test identity and unchanged inputs.
Report first-attempt failure rate and fail-then-pass count with their denominators.
Classify runner loss separately.
A retry after a source change is a new observation.

When a guard warns, inspect its receipt against comparable successful runs, identify the affected crate or check, and record the cause or an issue with the evidence before moving on.


**Two numbers are kept: an edit's incremental rebuild and the cold build.**
Both are measured the same way every time.
The method is the plan's task, "Measure an edit's rebuild time before and after".

**A change that grows either says why in its pull request.**
Why: a number nobody reads grows a second at a time.

## Modular by place

**The app is split into small crates by place, in a workspace of its own, with a thin app crate that links them.**
A place is one thing a person sees or changes: the look, the words, Customise, and each place of the app.
An edit rebuilds one small crate and the app crate above it, not the app.

| Rule | Detail |
|---|---|
| Depend downward only | A crate names crates below it, never beside or above |
| No cycles | A shared type moves down into a crate both can name |
| No reaching across | A place never uses another place's internals |
| One door | A crate exports what others need, and its internals stay private |
| A thin app crate | It links the places and starts the window, and holds no logic |

## Without harming optimisation

**Splitting into crates costs no speed at run time when the release build is set for it.**
The release profile uses thin LTO and `codegen-units = 1`.
A small hot function across a crate edge is marked `#[inline]`, so the compiler can inline it into its caller's crate.

**The dev build keeps dependencies optimised and the app's own crates at `opt-level = 0`.**
`[profile.dev.package."*"]` sets the dependencies, so gpui and the text and image crates are fast while a person develops.
The app's own crates stay unoptimised, so their rebuilds are quick.

**Measure before adding any of these that are not in the manifest yet.**
Each one trades build time against run time, and the measurement says which way.

## Monomorphisation and macros

**A public API across a crate edge takes concrete types, or `dyn` where the call is not hot.**
Why: a generic function is compiled again in every crate that calls it, so its cost lands in every caller.

**A new proc-macro dependency needs a measured reason.**
A proc macro builds before anything that uses it and holds its crate's rebuilds behind it.

## Dependencies

| Rule | Detail |
|---|---|
| Each new one says why | In a comment beside it in the manifest |
| Default features off | Turn on only the features the code calls |
| No duplicate versions | `cargo tree -d` is clean |
| gpui versions match Classic | The same `gpui-pre` and `gpui-component` pins |

**The gpui pins match Classic's so that `scripts/copy-part` keeps working.**
A copied part is read against the API it was written for.
The script is described in [Native Bridge practices](native-bridge.md), *Copying a part into another crate*.

## Tests

**A test names one behaviour the owner would notice.**
A test that checks an implementation detail fails when the code improves and passes when the behaviour breaks.

| Rule | Detail |
|---|---|
| Logic is plain Rust | Tested with no window |
| gpui's test context | Only where drawing, keys or focus matter |
| No sleeps | Wait on the event, never the clock |
| No network, no real Fleet | A fixture stands in |
| Small fixtures | A few lines that show the case |
| Under a second each | Held by nextest's `slow-timeout` in the crate's Check |

**A test is run by name, or with `--changed`, through `armada check crates/armada-mac:test`, never `cargo test`.**
The crate is a workspace of its own, so the root's `armada check test` does not reach it.
Why nextest, and why a test that hangs is ended, are in [Rust practices](rust.md), *Build and test time, measured on v1*.

## The look starts at Chartroom

**An agent drawing any part of the app reads [Chartroom](../contracts/design-system/maritime-command.md) first, and the shared component spec second.**
The owner chose it on 7 Dec 2026 and dropped every earlier design ruling for this app, so the older pages under `contracts/design-system/` bind Classic, not this crate.
The screen handoff names the exact approved Stitch revision.
Ask when Chartroom and that revision leave a visible choice open.
Run the [required UX review](../../crates/armada-mac/FOUNDATIONS.md#required-ux-review) for every new or changed UI before offering or staging it.
Record decisions, screenshots, verified interactions and simulated outcomes with the screen.
The prototype helps select and describe screens for the new app.
Before implementing a component, check whether another page already uses it.
Review screen changes for duplicate implementations of primitives and larger
components. When adding a shared component, verify its interaction behavior
and use each screen fixture to verify placement and appearance.

## Routes and motion

Keep one route history per window.
An entry carries the destination and the context it needs to restore, such as the selected project, repository or item.
Back and Forward share that history with the controls in the page.
Use ⌘[ and ⌘] for the keyboard actions.
Opening a different destination after Back discards the forward entries.
Popovers, transient sheets and field edits stay local to the current route.

A route commits its destination and focus independently of any animation.
A new route replaces a transition in progress.
Use the named state change, surface enter and surface exit timing from Chartroom when a design calls for motion.
When Reduce Motion is on, reach the same final layout, focus and feedback without animating.
Keep the route responsive while an animation runs and replay the settled state for screenshot comparisons.

## Rust and the look

**[Rust practices](rust.md) binds here as everywhere.**
Types make the wrong call unspeakable, errors are typed at crate edges, and serde sits where that page puts it.

| Rule | Detail |
|---|---|
| No `unwrap` outside tests | Return the error |
| No style literal | Every colour, size and weight is a named token |
| Every label from the words file | Read through `words::get`, never typed in a view |

**The `no_literals` test enforces the style rule.**
It reads the source and fails on a colour or a size written in it.
`look` is exempt, since that is where tokens become gpui values.

## Written for agents

**Agents write most of this code, so a name leads straight to its file, with no search.**
Every token an agent spends finding its place is one it does not spend on the change.

### One id names a part everywhere

| The id | Is also |
|---|---|
| A module's id, such as `rail` | Its crate, `crates/armada-mac/places/rail`, and its feature slug in the library |
| A part's id, such as `rail.voyages` | Its word in `words.toml`, its tokens' scope and the prefix of its tests' names |

**The path follows from the id by rule, and a test fails a module whose crate breaks it.**
The id is written once, as a `const` in its place's crate, so a search for it finds the definition first.

### Use the word catalogue for UI copy

Give visible labels, placeholders, empty states, and accessible names stable ids in
`crates/armada-mac/words.toml`. Resolve them at the view boundary. Keep route ids,
operation ids, and fixture content independent of the displayed wording. For dynamic
copy, put the full phrase in the catalogue with named placeholders so a translation
can reorder its values.

Armada starts with the shipped English catalogue. To select a translation, set
`[language]` with `locale = "fr-CA"` in the support folder's `app-settings.toml`,
put the translated word ids in `locales/fr-CA.toml`, and relaunch. Omitted ids use
English. Personal `words.toml` edits take precedence, and Reset restores the word
from the selected locale. English is the only catalogue bundled today.

### The app says where each part is drawn

**Every module, part and button registers the file and line that drew it, in debug builds only.**
The registering call takes `#[track_caller]` and keeps `Location::caller()`, so no one writes a path by hand and none goes stale.
A release build keeps no locations.

**A note he leaves on a part carries the ids under the pointer and each one's file and line.**
Report on a right click, and Customise mode, read the same registry.
The post opens that file at that line, and Fleet hands it the place's feature page with its test command and entry points.

### Small files that say what they hold

| Rule | Detail |
|---|---|
| A file opens with what it holds | One or two `//!` lines, so an agent reads the top and knows whether to read on |
| Under 400 lines a file | A test fails a longer one, so no agent reads a whole file to change one function |
| One thing per file | A module's view, its state and its settings sit in files named for them |

### Names an agent can search

| Rule | Detail |
|---|---|
| No generated names | No macro that makes a name a search cannot find |
| Whole words | No abbreviations, and one name for one thing |
| The code says his words | A type is named for the word he sees, as the glossary keeps it |
| Tests named by id | `rail_` runs the rail's tests, so an agent runs only its place |

## How these reach an agent

| Reaches an agent by | What it carries |
|---|---|
| The crate's own `CLAUDE.md` | A short pointer here, loaded when an agent reads a file in the crate |
| The `gpui-engineer` agent | This page, binding for the crate |
| The root `CLAUDE.md` | A row in its routing table |

**The crate's `CLAUDE.md` routes and does not explain.**
Anything longer than a pointer belongs on this page.

## Open questions

- **[armada-mac-budget-numbers]** What the two rebuild budgets are, in seconds.
  They come from the first measurement of an edit's rebuild and of a cold build, taken the same way each time, and are not guessed.
  What decides it: that measurement on the app's first split into crates, set beside Classic's.
