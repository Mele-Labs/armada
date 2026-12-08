# Configuration

**Kind:** contract. **Governs:** how a setting is classified, how two layers of
configuration combine, and what a Job records about the configuration it ran
under. Read before writing anything in `crates/config`.

The settings themselves are `crates/config/settings.toml` — the crate that
reads them owns the list. Nothing here restates it, because two copies of a
settings list is how the second one goes stale.

Its open questions are in that file's own `## The Machine tier is one file

**Every Machine setting is a key of `settings.json`** in the machine directory, and `config::settings` is the one table of them: key, kind and bounds, default, whether it is live, and the `settings.toml` row it realises.
`../concepts/machine.md`, *settings.json*, says what the file is for; these are the rules it is held to.

> **Rule.** A file with one unknown key, one value of the wrong kind or one out of range is refused whole, and changes nothing.
> Why: `armada.yml`'s rule above. A file half applied is a machine running on settings nobody wrote.

> **Rule.** The refusal names the key and the reason, on Fleet's console and on the wire, and the last good settings stay in force.
> Why: the value of noticing a hand edit is that somebody is told, and a Fleet that stopped over one typo would stop every Job.

> **Rule.** An environment variable a key names wins over the file, and the file wins over what ships.
> Why: the variables are a developer's override and predate the file. The wire names the variable where one wins.

> **Rule.** A Job's, a step's or a repository's own value still wins over the machine's.
> Why: the file replaced the constants beneath those tiers, not the tiers. `fleet::Allowance::at` and `fleet::Liveness::at` are the orders.

> **Rule.** Only a key a person changed is written. A key removed is the shipped default.
> Why: a later build that ships a different number reaches every key nobody touched.

> **Rule.** A setting read once at start is marked `at_restart`, and a saved change to it is shown as waiting for the next start.
> Why: a value that silently did nothing until a restart is the defect `armada.yml`'s live keys were built to end.

**`settings.toml` stays the design registry.** Each row a key realises says so in its notes, and `config`'s own test fails on a key naming a row that is not there.

## Open questions` section and in
`docs/OPEN.md`, not here.

---

**Adapters are a separate spec.** It covers `AgentHarness`, `VCS`, `Secrets`,
`ModelClient` and `Docker`, and answers where adapter configuration lives.

**Anything derivable from code is generated, never hand-kept.** The crate graph
is the worked example — if it is ever mechanised it comes from `cargo metadata`,
not a typed-out copy — but the rule is general, and it is why this document
carries no settings table. Two sources is how the second one goes stale, and a hand-maintained copy of something the compiler already knows is a second source with no author.

## The three rules

**Config tiering rule.** Revised 22 Aug 2026 with the Guild split.
A setting belongs to **Machine** or to **Kit**, and the test is one question: *does a project-level version of this setting make sense?* A project adds a Skill — ordinary, so Skills are Kit.
There is no project-level version of how loudly Armada notifies you, so routing is Machine.
**Only a Kit setting has a Manifest tier.** A Machine setting has one value, no merge and no second tier, **except a value of how work behaves**, below.

**How work behaves is laid in layers, and a project is one.** Pull request mode, auto merge, autonomy, the review model and the look (layout, theme, density) are values, set key by key.
The layers, **the nearest winning**, are default, Machine, Kit, repository, Project and Job, and a read names the layer each value came from, so a surface can show whose word it is.
A repository's own keys (`pr_mode`, `auto_merge`) stay in its `armada.yml` and sit just under the project; how a repository runs (commands, Checks, ports, setup) is not a value and stays its Manifest's.
Nothing folds between layers: a project's `auto_merge` replaces the repository's, and does not restrict it.
Autonomy keeps the places it already has, a piece scoped to every repository, a project or a repository, and is read from them.
A Job takes its values when it starts and keeps them. `config::values` is the one place the order is written, and `../practices/protocol/projects.md`, *Values*, is where Fleet reads each layer.
Where a repository's Manifest and Kit's `armada.yml` copy merge, and what `get_manifest` returns of it, is the question still open in `system-architecture.md`.

**The test is asked again when a setting is measured, and one answer has changed.** `budget-cost-cap-per-job` was Machine on the reading that how much an installation will spend is the installation's business.
What moved it to `Kit → Manifest` on 8 Sept 2026 is that repositories cost different amounts and a machine-wide dollar figure is therefore always wrong for some of them — and that the number was reachable only by rebuilding.
That is a tier move under this rule rather than an exception to it; the section on unknown keys below is what makes such a move safe, and this is the first one to happen.

**The pull request mode is the second setting that went that way.** Whether a pull request opens as a draft had no tier at all and was chosen per Job at approval.
The owner decided on 7 Oct 2026 that a machine default and a repository default both exist, and that a workflow's delivering step can override them: the Job's own choice first, then the step's `draft_pr`, the repository's `pr_mode`, this machine's preference, and otherwise ready.
A Kit tier and a project tier were added on 10 Nov 2026, in the layers above: default, Machine, Kit, repository, Project, Job.
A delivering step's `draft_pr` is read from its WorkflowDef and frozen with the workflow, and nothing applies it yet, so where it sits among the layers is open.
`../concepts/landing.md`, *What the landing rule carries*.

**Kit sets defaults, not ceilings.** Kit holds a default; a Manifest declares its own value; they merge.
A Manifest may **extend or restrict** — nothing above the Manifest constrains anything.
The **config direction rule** that used to sit here, which held that config narrows inside a rule and never inverts one, was **withdrawn 22 Aug 2026**.
It was invented to police a merge, so it only ever made sense for Kit, and it was applied to everything.

**Merge strategies are the whole mechanism.** A merge strategy governs how two lists or two scalars combine.
With the direction half withdrawn there is no second, legality-shaped question layered on top of it: a merge that combines correctly is applied.
What survives of polarity is a *description* — see the section below.

**Adapter rule.** An adapter is code Armada itself calls deterministically.
Skills, MCP servers and Plugins are tools the Drone chooses to call during its own reasoning — a separate axis, which stays in Kit and Manifest as originally scoped.
Secrets is Fleet-side only; a Drone never holds a callable secrets tool.
The full statement is in the Adapters spec.

## Polarity is a description, not a legality rule

Revised 22 Aug 2026. The field formerly called **Narrowing rule** was invented to make the withdrawn direction rule structural — it said *which direction is legal*, and a merge moving the wrong way was rejected at config load.
With the rule withdrawn, no direction is illegal on the Kit → Manifest axis.

The field survives, renamed `peer_polarity`, because a different question still needs answering: when several **peer Manifests** gate one Job, most-restrictive-wins has to know which direction is stricter.
That is Manifest → Manifest and is untouched by the withdrawal.

The worked example still earns its place, because two settings can look identical in every field and merge in opposite directions:

| Setting | Merge strategy | What appending does |
| --- | --- | --- |
| **Allowlist (safe ops)** | `APPEND_AND_REMOVE` | **widens** — a Manifest grants permission the Kit did not |
| **Destructive-op list** | `APPEND` | **narrows** — a Manifest requires confirmation the Kit did not |

So each setting carries a **peer polarity** alongside the merge strategy: `Lower is stricter`, `Higher is stricter`, `Intersect (allow-shaped)`, `Union (deny-shaped)`, `Member of the Kit set`, `Unconstrained — cosmetic`, or `n/a — single layer`.
Merge strategy says *how values combine*; peer polarity says *which way is stricter*, which is what most-restrictive-wins consults when several Manifests gate one Job.
Neither rejects anything at config load.

**In code the polarity newtypes survive, scoped to peer resolution.** `Cap<T>` resolves by `min` across peers, `Floor<T>` by `max`, an allow-shaped list by intersection, a deny-shaped list by union.
What they no longer do is make a Kit → Manifest direction unconstructible.

**What is now read and enforced, 5 Oct 2026.** The allowlist's **Kit tier** is read and enforced: `~/.armada/allowed-commands`, a plain file, matched by the rule a repository's Always allow already uses (the command, or it with plain arguments, never a chained one) and read after the destructive, check-runner and ungrantable answers, so it widens only what asking would have decided.
**The Manifest tier of the allowlist is not built**: a repository's own Always allow (`#836`) is kept per Manifest and consulted beside Kit's, and neither can remove the other's line.
The models list has no tier to read: it is resolved from the harness at start.
`../concepts/kit.md`, *Kit's allowlist*.

**What this leaves unwatched**, filed as findings rather than replaced: nothing prevents a Manifest removing a Judge trigger, selecting a model outside the Kit set, removing a required destructive-op confirmation, or defining a Command that bypasses the allowlist and with it the denial record.

## Three more rules, decided after the review

**Each owner declares the config it needs; nothing is handed a central schema.** This was raised as a possible inconsistency — Doctor owns no checks and its modules self-report health, while configuration looked centralised — and it is not an asymmetry.
The unknown-key decision below is what settles it: once a config file is a map of owner sections, each strict inside its own parser and opaque to the rest, the schema *is* decentralised, and config and health follow the same rule — **the unit declares, the aggregator renders.** Kit and Machine are held to the same shape as Manifest.

A central schema would also have broken the adapter promise outright: a new Secrets provider's vault reference and endpoint would have had to be added to core, so adding an adapter *would* touch core and the trait would have bought nothing.
See **Adapters**.

**A Job persists a flat resolved record, not a typed snapshot.** Fleet writes one map of `key → (value, source)` per Job at spawn — source being `kit`, `machine`, `manifest` or `default` — stamped with the schema version.
**The stamp is for interpretation and is never used to deserialize.** A flat record has no schema to break, so there is no migration path and no version handshake.

`CONFIG_VERSION`, proposed as an analogue of the protocol version (since replaced by a protocol ID), was rejected as the wrong shape.
The protocol check is a handshake: two live parties must agree or refuse to talk.
A config snapshot has no second party.
At a gated checkpoint Fleet re-reads the live half against the current schema and uses the frozen half for display only, so an old blob is never type-deserialized and the failure the version tag was invented to prevent cannot occur.

This is also what makes *"why did this Job behave that way"* answerable after the fact — the question v1 could not answer — and it is the resolved-config-plus-source-tag surface the merge-strategy decision already promised at Job-detail level.

**An unknown key in `armada.yml` hard-fails, and the file is namespaced by owner.** Each owner gets a top-level section, strict inside its own parser and opaque to every other, so a Fleet-owned key in a Manifest file is *somebody else's section* rather than an unknown one.

The decisive argument is tier moves.
If unknown keys were ignored, a key written today for a `Machine` setting would do nothing — and the day that setting moves to `Kit → Manifest`, it would wake up and change behaviour on a repo nobody had touched.
Under hard fail that key could never have been written, so the tier move is safe by construction.

**The example this argument was worked through then happened.** It was budget moving from `Machine` to `Kit → Manifest`, and this paragraph said the move could not happen because a Manifest has no budget cap.
It did happen, on 8 Sept 2026, and the argument is what made it cheap: because an unknown key hard-fails, no `armada.yml` in existence could already contain a `drone.cost_cap_micros_per_job` written speculatively against a Machine setting, so no repository woke up capped by a number nobody had reviewed.
The tier move was safe by construction, which is exactly the claim.

The cost is the collision this project has already paid once: a file written by one module and parsed by another with `deny_unknown_fields`.
That is precisely why the answer is namespacing per owner rather than handing the file a single parser.

## One glob dialect, and it is stated here

Added 29 Aug 2026, with `checks.<name>.when`. A path pattern anywhere in Armada's configuration is read by `core_model::PathPattern` and by nothing else, and this is the whole of the dialect:

| Written | Matches |
| --- | --- |
| literal text | itself, exactly |
| `*` | any run of characters inside one path segment, **never** a `/` |
| `**` | zero or more whole path segments |

`/` separates segments.
Patterns are repository-relative — a leading `/` is refused, not stripped.
A path is matched **whole**: a bare directory name matches only a file of exactly that name, and no prefix is inferred from it.
`**` is legal only as an entire segment, so `packages/**` and `**/*.rs` parse and `packages/**x` does not.

**Every other metacharacter is refused by name at load.** `?`, `[`, `{` and a leading `!` are syntax in the dialects an author is likely to be thinking of, and reading them as literal text gives a pattern that matches nothing and says nothing about why.
The refusal names the character.

The rule this exists for: **`packages/**` and `packages/*` differing silently is a Check that stops running and nobody notices.** One dialect, stated once, is what makes that difference readable rather than discovered.
A second dialect anywhere in configuration is a change to this section first.

**An absent pattern list is never an empty one.** Where a key is optional — `checks.<name>.when` is the first — absent means *always* and the empty list is refused, because one value with two opposite readings is the failure this whole section is about.
In code that is `Option<Covers>` and a `Covers` that cannot be built empty.

## The first `armada.yml` section that is a dial rather than a registry

Added 3 September 2026 with `drone.quiet_after_seconds` and `drone.poke_limit`,
which are the middle tier of a Drone's patience. Two things this section settles
because the file had never carried a value of this kind.

**A section is named for what it configures, not for who enforces it.** The
namespacing rule above says *per owner*, and the reason it gives is collision —
a key one module writes and another parses. Naming by topic answers that reason
as well, and it is what every section the Manifest concept page already
describes does: `permissions`, `secrets`, `ports`, `skills`. `settings.toml`
files both rows under Fleet as owner, and a `fleet:` section here would be a
section that could never hold anything else, because every Fleet-owned row with
a Manifest tier at all is about a Drone's conduct and Fleet's own dials are
`Machine`-scoped. So it is `drone:`.

**A tier writes a value under the same name every other tier writes it under.**
A step says `quiet_after_seconds` and so does the repository. One value spelled
two ways is a vocabulary split that becomes visible only when somebody moves a
number from one file to the other and it stops working.

| Where | Read by | When |
| --- | --- | --- |
| `crates/armada/src/serve.rs` | the composition root | daemon start |
| `armada.yml`'s `drone:` | `config::Manifest` | daemon start and on every save, resolved at every step boundary |
| a WorkflowDef step | `config::Step` | frozen at Job creation, resolved at every step boundary |

`fleet::Liveness::at` is the only place that order is written. **Each half falls
back on its own** — a repository stating a threshold and no poke budget inherits
the budget, and a step may override either without restating the other.

**`Live` reaches the file, and stops at the step boundary.** This paragraph said
the opposite until `#430`: `armada.yml` was read once at daemon start, so the
resolution was live against a file that was not, and editing it changed nothing
until a restart. `crates/armada/src/watching.rs` now watches the file and
`crates/config/src/live.rs` adopts what a re-read may move, so a Job whose step
declares nothing follows an edit into its next step.

**Only the keys this table marks `Live` move, and only at a boundary.** A
`checks:` or `commands:` edit is *Frozen for the Job* — every workflow was
resolved against the registry the file declared at start, and adopting a new one
would leave a resolved step pointing at a Check the Manifest no longer agrees
with. Such a change is named as needing a restart rather than swallowed — on the
daemon's console, and, since `#446`, on the wire as well, so a person running
Bridge learns it too. And the live pair is resolved once per step and held for as
long as the Drone is, so a save cannot move the terms a running step began under.

**One addition at the gate:** a manifest that gates a Job's change and has no Check in the Job's
frozen steps has its Checks added for that pass, from the manifests Fleet serves and never the Job's
branch (`docs/concepts/manifest.md`, *Workspace gating*, 7 Oct 2026). A Check the Job did freeze is not
re-read.

**A save that will not parse changes nothing.** The last good configuration stays
in force and the refusal is reported. A fleet that stopped because somebody
mistyped a number would be worse than one that ignored the edit.

**The refusal is a standing reading, not a line that scrolls past.** Until `#446`
it was printed and nothing else, which meant a person running Bridge edited the
file, saw no change and had nowhere to find out why. `get_manifest_reading`
answers for Fleet's last read and `manifest.reread` pushes it, so a Bridge opened
a minute after the save still learns that the file was refused — and every fault
crosses, not the first, because a person correcting a file from a message naming
one fault meets the next one on the following save.

### The fourth key, whose third tier is a Job rather than a step

Added 8 September 2026: `drone.cost_cap_micros_per_job`, the middle tier of
`budget-cost-cap-per-job`. Three things about it are not the pattern above, and
each is deliberate.

**The bottom tier is a record, not a file.** A step is not what a person
approved and is not what a cap is set against, so the third tier is
`jobs.cost_cap_micros` — a nullable column, null meaning *defer*, distinct from
a cap of zero, which means *start nothing*. `fleet::Allowance::at` is the only
place that order is written, exactly as `Liveness::at` is for the pair above.

**Nothing about it is frozen for the Job.** A step's override rides a WorkflowDef
frozen at Job creation, so `Liveness::at` has to say which of live and frozen
wins. This key has no such tier and needs no such rule: the whole point is
raising a cap on a Job that already exists and is already over it, and a value
frozen at creation would reach every Job except that one.

**The key names its own unit and its own subject**, where the three beside it
inherit both from the section. `micros` because a float cap answers differently
on two machines and `fleet::Micros` is an integer everywhere else; `per_job`
because a four-step Job is four Drones, and a key read as per-Drone under a
`drone:` section would be four times the ceiling anybody thought they set.

**The turn cap tiers the same way**, through `drone.turn_cap_per_job`, and the
same three rules hold for it: the same order, the same absence, the same zero.
It stayed `Machine` for a day on the argument that a Job over the turn cap is
going in circles and a bigger number buys more circles — which is true of a Job
turning and getting nowhere and false of one that finished and was held out of
its last step, and `budget-turn-cap-per-job` carries the Job that showed the
difference. Both keys are counted rather than positive, so `0` reads as a
ceiling of nothing at either.

## How much of the tree a Check reads

Added 8 September 2026, with `checks.<name>.narrow` and `#504`. A Drone that
changed one crate had two speeds and nothing between them: the whole gate, or
nothing. On 8 Sep 2026 one spent its whole `implement` step polling the whole
gate behind a four-minute sleep and submitted nothing.

**This is the second question about paths a Check answers, and `when` is the
first.** `when` decides whether the Check runs at all, given what changed;
`narrow` decides what it reads once it does. They are two keys because they are
two answers: a Check can cover every path in the repository and still narrow
to the Rust ones, so one key could not carry both.

**A Check that declares no `narrow` runs whole, and that is the default that
must not move.** Most Checks have nothing narrower — a TypeScript project is
the unit its compiler reads — and the honest declaration for those is silence.
Every Manifest written before this key existed goes on behaving exactly as it
did.

The block, and every key in it:

| Key | Required | What it says |
| --- | --- | --- |
| `run` | yes | The command a narrowed run starts from, whole and not an edit of `run` |
| `each` | yes | How one value is spelled as an argument. `{}` is the value, and a template without one is refused |
| `from` | no | Which changed paths feed it, in the one glob dialect. Absent means all of them |
| `under` | no | The directory whose child names the value. Absent means the value is the changed path itself |
| `except` | no | Values the narrowing never produces, whatever the change derived to |
| `outside` | no | Paths outside `under` that `run` already reads on its own, in the one glob dialect. One adds no value and does not run the Check whole |

```yaml
checks:
  test:
    run: cargo nextest run --workspace --exclude acceptance
    narrow:
      run: cargo nextest run
      each: "-p {}"
      under: crates
      except:
        - acceptance
```

**`run` is a whole second command line, not a suffix.** The first Check narrowed
in this repository is `cargo nextest run --workspace`, and what has to go for
`-p` to mean anything is `--workspace` — cargo reads the two together as the
whole workspace and drops the `-p` without saying so. No rule about appending
arguments could have produced the narrowed command, so the file writes both.

**`except` restates an exclusion the whole run already makes, and it is the one
key here that is about correctness rather than speed.** This repository's whole
`test` run excludes `acceptance` because a milestone's claim is read on its own —
`docs/practices/acceptance-tests.md` — and dropping `--workspace` to make `-p`
mean anything drops `--exclude` with it, because cargo refuses one without the
other. Without `except` the narrowed run would show a Drone a bar the gate
deliberately does not apply to it, and a Drone shown a red test chases it green.
That is the one case where a narrowed run is not merely smaller but actively
misleading. It filters values rather than paths, so `from` cannot do it, and
neither can a pattern: the dialect above refuses a leading `!` by name, so there
is no way to write *every crate but this one*.

**`under` is where a repository declares its own layout, and it is the whole of
the derivation.** `crates` turns `crates/ipc/src/lib.rs` into `ipc`. Nothing in
`checks-runner`, `fleet` or `config` knows that packages live under `crates` —
a runner holding that fact would be wrong about the first `pnpm` repository it
met, and the derivation belongs where the repository describes itself. It is
deliberately a directory name and not a capture group: a pattern that reported
what `*` matched would be a second reading of the dialect stated above, and
there is one.

Rules that follow:

- **The Drone asks for a narrowed run and never names the paths.** The tool
  takes one boolean, `only_what_changed`. A path list would be the Drone
  choosing the scope it is measured over, which is the same refusal
  `crates/ipc/src/mcp/tools.rs (deleted)` already makes about a Check name. Which paths a
  narrowed run reads is Fleet's reading of the worktree's own diff.
- **A Drone's narrowed run is never a verdict and never gates a step.** The
  gate takes its own reading below, whatever a Drone asked for mid-step, and the
  report a Drone reads back carries its own closing sentence saying a pass under
  it means the parts that changed hold and not that the repository does.
  `after_merge` drops `narrow` for the same reason it drops `when`: what merged
  is the whole tree.
- **The step gate and the merge line read `narrow` the same strict way.** Each
  narrows only through `under`, over every crate the change reaches and every
  crate depending on one, and runs whole on any covered path it cannot name. A
  verbatim `narrow` never narrows there. The step gate's change is the step's
  own against its base. `git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *What a
  narrowed Check runs*.

  *4 Oct 2026, the owner's decision after Job 3.* The step gate read every
  Check whole until then, and this bullet called the merge line the one
  exception. Job 3's implement gate ran all 4211 Rust tests after a
  7.5-minute compile for a change under `crates/` it could have named.
- **A path matching `outside` is one `run` measures with nothing appended.**
  It adds no value, and at either gate it does not run the Check whole; a
  change made only of such paths runs `run` alone rather than nothing, and a
  Drone asking about one is told the same. Any other path `under` cannot name
  still runs whole. Declare a path here only where nothing but `run`'s own
  arguments reads it — a path another package's tests read would run without
  them.

  *4 Oct 2026, the owner's decision after Job 3.* That change touched only
  `apps/` and `packages/`, which this repository's `test` covers because
  `xtask`'s tests read them, and it ran every Rust test whole. Its `narrow.run`
  carries `-p xtask`, and no other member reads either tree, so it declares
  both `outside`.
- **A Check that narrows to nothing is not run, and is not passed.** A change
  touching nothing under `crates` gives `-p` nothing to name, and a Check with
  nothing to say records a skip rather than a pass — the same third answer a
  `when` skip records, for the same reason.
- **A changed path that cannot be spelled as one argument abandons the
  narrowing**, and the Check runs whole. Whole is never less than narrow, so
  that is the safe direction; the alternative is a Check run over a subset
  nobody was told was a subset.
- **It is frozen with the workflow**, beside `run`, `when` and `requires`. An
  edit to `armada.yml` changes the next Job rather than what a running Drone is
  told about its own work.

## Where a Check runs

Added 14 September 2026, with `checks.<name>.runs_at` and `#849`. Every retry of
a coding step reran every Check in full, and every time a Drone asked for its
Checks it got every one — in this repository `storybook` and the components
story tests on every ask.

| Value | A Drone's own run | Each step's gate | Before handoff | When a pull request opens |
| --- | --- | --- | --- | --- |
| `everywhere`, and absent | runs | runs | — | — |
| `gate` | not asked | runs | — | — |
| `handoff` | not asked | not run | runs | — |
| `pre_pr` | not asked | not run | not run | runs |

```yaml
checks:
  e2e:
    run: pnpm test:e2e
    runs_at: handoff
```

**The repository declares it once, and every workflow inherits it**, the rule
`when` and `narrow` follow. There is no step-level key, and a Drone chooses
nothing.

Rules that follow:

- **`every_manifest_check` places a handoff-only Check on one step**: the last
  step gating on every Check before the step that delivers, or the last one at
  all where none comes before it. So a Check declared for handoff runs somewhere
  whenever any step gates on every Check. The other steps name it as held for
  handoff, and a Drone on one is told it is not checked there.
- **On that step it starts last.** It runs only once every other answer on the
  gate lets the step through. Where one does not, it records `skipped` with a
  sentence saying why, which is never a pass.
- **A failure goes back to the Drone under the step's own `retry_limit`**, the
  road every other failed Check takes. A spent budget stands the same way.
- **A step naming a Check by `manifest_check` gates on it there**, and a
  handoff-only one still starts last on that gate. `runs_at` still keeps it out
  of a Drone's run.
- **A Drone's run leaves out `gate`, `handoff` and `pre_pr` Checks entirely**,
  rather than reporting them skipped: it never stops early on one and never
  orders by one.
  Its brief names them, and where each runs instead.
- **`after_merge` drops it**, for `when`'s reason: after a merge there is no
  step and no handoff, only the whole tree.
- **A `pre_pr` Check runs when an agent goes to open a pull request, and
  nowhere else.**
  The plugin's hook asks Fleet before `gh pr create` runs, and Fleet runs the
  `pre_pr` Checks of the manifests the Job's changes reach.
  It finds them as `armada covers` does: the paths changed since the Job left
  its base, the manifests that gate them, and each Check whose `when` covers
  what its manifest owns.
  A workspace's `pre_pr` Check therefore runs only when the change touches that
  workspace.
- **`every_manifest_check` never lifts a `pre_pr` Check**, on any step, and a
  step gates on it only by naming it.
- **A failing `pre_pr` Check refuses the command with its log tail**, and the
  agent fixes the change and runs the command again.
  Every `pre_pr` Check that applies runs, so one answer holds every failure.
- **Fleet answers within 270 s, under the 300 s the hook waits.**
  Each Check is given its budget or what is left, whichever is less, and the
  kept looks the rest. What the time does not reach is named as not run, not
  failed, so the hook always has an answer to read.
- **Checks that did not run are said once, with why.**
  Checks the time ran out on, a Fleet that is out of reach, refuses, is still
  running or answers what will not read each turn the first `gh pr create` away
  with that reason, and the second opens the pull request with CI as the gate.
  A Job with no slot, a diff that will not read and a Drone let it open at once.
- **It is frozen with the workflow**, beside the Check's command.

## Which runner drives a Check

Added 18 September 2026, with `checks.<name>.runner` and `#1456`. Every way of
running less than a whole Check used to be written on the Check, so the same
command was written once per Check and again in every repository using that
runner. A Check now names the runner instead, and the commands are written once
per runner in its own description.

| Key | Required | What it says |
| --- | --- | --- |
| `name` | yes | Which runner description answers for this Check |
| `dir` | no | What `{dir}` resolves to in that description's templates. Absent on a runner rooted at the repository |

```yaml
checks:
  screens_test:
    run: pnpm --dir packages/screens exec vitest run
    runner:
      name: vitest
      dir: packages/screens
```

Rules that follow:

- **A Check's own narrowing is answered first.** Where it declares `narrow`,
  that is what a narrowed run uses and the runner is not consulted. The runner
  answers where the file said nothing.
- **A runner with nothing to say leaves the Check whole**, and every reason is
  the same answer: no description answers to that name, the description
  declares no such shape, the template names a `{dir}` the Check does not, or
  no path can be spelled as one argument. Whole is never less than narrow.
- **A name nothing answers to is not refused at load.** A repository may name a
  runner this Fleet has no description of, and the Checks driven by it run
  whole until one exists.
- **It is frozen with the workflow**, and `after_merge` drops it for the reason
  it drops `narrow`: what merged is the whole tree.
- **Setup proposes it from what a script runs.** A workspace whose runnable
  names a program a shipped description claims gets that runner on the Checks
  built from it, and the block appears in the file a person approves. An edit
  to such a Check carries it forward: the edit form names no runner, so it
  decides nothing about one.

## How wide a Check runs

Added 18 September 2026, with `checks.<name>.width`, `${width}` and `#1444`.
Every test runner defaults to the width of the machine it finds, and Fleet runs
several Jobs at once, so a Job at a test step claimed the machine as many times
over as there were Jobs at one. Nothing in a Manifest could say otherwise.

| Key | Required | What it says |
| --- | --- | --- |
| `width` | no | How many concurrent workers this Check may start. Absent is the machine's own number; a declared one may only lower it |

`${width}` in a Check's `run`, in its `narrow.run` and in its `one_test.run` is
replaced with that number before the command is split. **It sizes the runner's
workers, not the compile**: Fleet hands every build one machine-wide pool of
compiler jobs, and cargo ignores a `--jobs` beside it (`docs/concepts/manifest.md`,
*One pool of compiler jobs for the machine*). A command without one is
returned unchanged. The same number reaches the Check's environment as
`ARMADA_CHECK_WIDTH`, for a `run` that reaches its runner through a script and
so has nowhere to write the substitution.

```yaml
checks:
  test:
    run: cargo nextest run --workspace --test-threads ${width}
  screens_test:
    run: pnpm -C packages/screens test -- --maxWorkers=${width}
    width: 2
```

Rules that follow:

- **A number handed to a runner, never a cap imposed on one.** Nothing enforces
  it; the repository spells the flag its runner reads. A Check that writes no
  `${width}` and reads no environment sizes itself, as every Check did before.
- **Absent is not a default written here.** It is the machine's: half its cores
  divided by the Jobs bound in force, floored at two and capped at eight.
  Nothing that reads a Manifest knows a machine, so absent stays absent through
  parsing, freezing and the store, and the number is applied where a command is
  about to run.
- **Lower only.** `width` above the machine's number is clamped to it. A width
  is a claim on a machine the repository does not own, unlike a timeout, which
  is patience the repository may spend.
- **Zero, a negative number and anything that is not a whole number are refused
  at load**, as `places` is. A width that cannot be read fails the Manifest
  rather than leaving the Check with a default, because absent and unreadable
  mean different numbers.
- **The Jobs bound and the width move together.** A person who changes how many
  Jobs run at once has narrowed every Check on the machine by the same act, and
  it counts from the next batch that starts.
- **`armada check` resolves it the same way**, from the shipped Jobs bound,
  since there is no store open at a terminal. Where a saved bound differs, the
  gate is the authority.
- **It is frozen with the workflow**, and `after_merge` keeps it, for the reason
  it keeps `places`.

## Running one test by name

Added 13 September 2026, with `checks.<name>.one_test` and `#999`. A Drone that
says a test is broken on main, not by its change, is asking a question, and Fleet
answers it by running just that test against a checkout of main before any fix
is drafted. A Check could only run whole or narrowed by paths, so nothing could
name one test.

The block, and its one key:

| Key | Required | What it says |
| --- | --- | --- |
| `run` | yes | The whole command that runs one test. `{}` is the test's name, and a command without one is refused |

```yaml
checks:
  test:
    run: cargo nextest run --workspace --exclude acceptance
    narrow:
      run: cargo nextest run
      each: "-p {}"
      under: crates
      except:
        - acceptance
    one_test:
      run: cargo nextest run -E test(/(^|::){}(::|$)/)
```

**Where the Check also declares `narrow` with `under`, `one_test` compiles only
the members that declare the test.** The members are those under `under` whose
test source has `fn <name>` or `mod <name>`, or is the module `<name>`, less
`except`, spelled by `each` after
the command; the command therefore must not select the whole workspace itself.
Test source is a file with a test attribute or one under a `tests` module, so a
plain `mod kit_files;` beside the tests does not count. Where no member's test
source declares the name, any declaration counts. A name no member declares is
refused. A Check with no `under` runs its
`one_test` as written.

Rules that follow:

- **The Drone names the test and never the command.** `draft_fix` takes the
  Check and the test's name; the command is the repository's.
- **`{}` takes the name regex-escaped, and always as one argument.** A quote
  or an apostrophe in it is spelled so the splitter hands it back whole, so a
  Drone cannot write its way out of it; a blank name runs nothing. Every
  runner shipped reads a regex here: `vitest -t`, and nextest's `test(/…/)`,
  which this repository anchors at path segments so a bare function name
  or a module's name runs.
- **Absent means nothing can be confirmed.** A Check with no `one_test` is
  refused by name when a Drone reports a test under it, and nothing is drafted.
- **A run against main gates nothing.** A test that fails there drafts a Job
  that waits for a person, and the Drone's own step is still decided by its
  Checks.
- **The gate runs it too, before a red is ruled on.** Each failing test runs
  alone in the Job's worktree; where every one passes, the whole Check runs
  again alone and decides. Added 3 October 2026.
- **It is frozen with the workflow**, and `after_merge` drops it for the reason
  it drops `narrow`.

## Which CI jobs a Check answers for

Added 6 October 2026, with `checks.<name>.ci_jobs`. When main's CI goes red,
Fleet knows the forge's job by the name the forge gives it, and says which
Check of this repository that is only where it can. A repository's CI is its
own, so the common answer is that no Check is meant.

| Key | Required | What it says |
| --- | --- | --- |
| `ci_jobs` | no | The names the forge's CI gives the jobs that answer for this Check. A non-empty list of text; `[]` is refused, as `when: []` is |

```yaml
checks:
  test:
    run: cargo nextest run --workspace
    ci_jobs: [ci, test-linux]
```

Rules that follow:

- **A job maps to a Check by sharing its name, or by being declared here.**
  A declaration wins over a shared name, and where two Checks declare the same
  job the one written first does.
- **Unmapped is normal, never an error.** A job no Check answers for is read
  on the forge's facts alone: its name, its log, the merge that turned main red.
  Nothing says a Check failed that no Check did.
- **Absent means none declared**, so a Check whose own name is the job's needs
  no line.
- **It is the repository's word, kept in the Manifest** and never read from the
  forge's configuration, because naming the forge's files is the adapter's.
- **It is not `Live`.** Fleet reads it from the Manifest it started with, so a
  save is adopted at the next restart.

## What a passing run of a Check looks like

Added 8 September 2026, with `checks.<name>.expect_exit_code`. The key was on
the workflow step that named the Check, and it moved here.

**A Check that legitimately exits non-zero knows that about itself.** A
deliberately failing reproduction, a linter whose clean state is `1` — the
repository that wrote the command is the only place that knows what a passing
run of it looks like. Written on a step instead, the same number is restated in
every workflow that gates on the Check, and the day the command changes they go
stale one file at a time and silently.

**Absent means zero**, which is what every Check ever written here meant. This
is the one place in the file where absence has a numeric answer rather than a
behavioural one, and it is safe for the reason `when`'s absence is not: there is
no second reading of "the command succeeded" for a parser to fall into.

Two consequences that follow from the key living here rather than on a step:

- **`after_merge` keeps it**, where it drops `when` and refuses `requires`.
  Those are a step's and a Drone's questions and there is no step after a merge;
  this one is the Check's, so a Check that passes by failing does not report as
  broken every time somebody merges.
- **A step may still write it, and must agree.** The seven shipped workflow
  files carry the old spelling and a change that stopped parsing them would stop
  every Job in flight. Where a step writes it, `config::ResolvedWorkflow`
  compares it against the Manifest and refuses the pair that disagrees —
  reading either one silently would be Armada deciding which file is right about
  a repository's own command. Restating it correctly is legal and does nothing,
  which is what makes deleting the step's copy a separate, safe edit.

**And a step can stop naming Checks one at a time.** `mechanical_checks` gained
`{"type": "every_manifest_check"}`, which means *every Check this Manifest
declares*, whatever those are. A shipped `feature` that spelled seven names
fitted one repository and went stale the moment that repository declared an
eighth — a gate that quietly stopped covering something. It is a thing a step
**says**: an empty `mechanical_checks` is an ungated step and stays one, because
half the shipped workflows have steps producing a document nothing compiles.
The schema is `crates/core-model/domain/workflowdef-fields.toml`, which carries
the rest — including that it does not compose with a named Check on the same
step.

**The order `checks:` is written in is the order they run in, and there is no
key to state it twice with.** Fleet starts four of a step's Checks at a time off
that order, so the first four declared are the four that start. Until a step
could gate on every Check, the workflow file's list was the only place a
repository sequenced its gate — so `checks:` inherits the sequencing along with
the naming, and reordering it for tidiness now changes the gate. This is the
`steps[]` rule a file along: order is already the semantics, and two statements
of it can disagree.

**A repository declaring no Checks expands it to nothing, and that is recorded
rather than refused.** An ungated workspace is a state this document's own
nearest-ancestor rule sanctions, so refusing would make a documented state
unusable with any shipped workflow; and *run what this repository declares*
reads literally. What the empty expansion must not do is go quiet, because an
empty check list then means two opposite things — *asked for a gate and got
none* and *never asked*. So the declaration is frozen onto the step beside the
expansion, and served as a declared check of that kind ahead of whatever it
came to. That is the general rule this instance follows: **where a resolution
can legitimately produce nothing, the record carries what was asked for, not
only what it came to.**

## Two tiers of path boundary, and only one of them is configuration

Added 3 September 2026, with `#417`.
A step's `exclude_paths` held two kinds of entry and refused both the same way, which is why a Drone that found the right fix in a fenced-off file had nowhere to go: the declaration was refused mechanically, and the widening it would have been pointed at grows the Job's `write_targets` rather than the list that refused it.

| | Ordinary | Absolute |
| --- | --- | --- |
| Where it is written | `evidence_scope.exclude_paths` on a step, `drone.exclude_paths` in an `armada.yml`, or nowhere — see the section below | Nowhere. Compiled into `verification` |
| What it is | A boundary somebody drew before anybody had read the code | Secrets, what decides which checks run, what decides how the work is judged |
| At `declare_scope` | Refused, and the refusal names `request_scope` | Refused, and the refusal says asking will not change it |
| At `request_scope` | The Judge is asked whether the paths belong to the step | Refused before any call. There is no answer that lifts it |
| At the gate | Answered over the declaration, and a cleared path passes | Answered over the declaration **and the footprint** |
| Which steps it reaches | The step that declared one, and no other | **Every step**, declared or not — the gate reads the worktree on all of them |

**The absolute tier is not a key, and that is the whole of why it holds.** Every path in it lives inside the repository a Drone has a worktree of — `.git`, `.armada`, `armada.yml`, `.env` and its family.
A list naming them from inside that same repository could be edited by the thing it denies, and a Judge that could lift the rules it is judged by is not a boundary.
There is no file to edit and no key to widen.

**`.armada/artifacts/` is inside `.armada` and is not a boundary.** It is where seven shipped workflows send a step's deliverable, by a `mechanical_checks[].target` a Drone did not choose and cannot move, and where Fleet opens the file it puts in the Judge's brief.
A boundary that refused it would refuse the work rather than protect anything — the same test `Cargo.toml` is kept out by.
It is compiled in beside the boundary it narrows, so it is not an exception a caller can supply and there is still no key to widen.

**A forge's continuous-integration directory is not in it, and cannot be as things stand.** Naming one inside `verification` is `no_vendor_literal_outside_adapters` exactly — a forge is the adapter layer's to know, and that rule has no exception mechanism by design.
Reaching it would mean the VCS adapter declaring where its forge keeps that configuration and Fleet handing it down, which is a change to `adapter-traits` and `adapters`.
Until then a step's own `exclude_paths` is where a repository names it, in the tier a Judge may lift.

**A repository cannot add to it.** The obvious candidate in this repository is `xtask/src/rules.rs` — the gate's own rules — and it is not covered.
Adding a per-workflow absolute key is a schema change and is not built.

**Build configuration is deliberately ordinary.** `Cargo.toml`, `package.json` and a Makefile are what `check_config_edited` flags, and none of them is absolute: they are files ordinary work edits constantly, and a boundary that stopped a Job adding a dependency would refuse the work rather than protect anything.
The gaming check is the right instrument there — it flags, and a Judge reads.

**The ordinary tier is what a Judge may lift, and the shipped workflows now say only that.** `.env` was in every one of them and is gone from all nine, because an entry sitting in the liftable list teaches the next author that that is where secrets go.
What is left is `node_modules/` and `target/`: generated output, which decides nothing about what is checked or judged, and which a Judge asked about would refuse on its own.

## Where the ordinary tier is written, once rather than per step

Added 8 September 2026. The paragraph above ends with two words that every step of every shipped workflow restated, and what is wrong with that is not the repetition: `node_modules/` and `target/` are a Cargo-and-pnpm guess, they are wrong for most repositories, and a workflow definition is the wrong place to correct them from.
A repository cannot edit seven files it did not write.

So `exclude_paths` is now the third tier of three, resolved the way `quiet_after_seconds` is:

| Tier | Where | When it is read |
| --- | --- | --- |
| Step | `evidence_scope.exclude_paths` in a workflow definition | Frozen with the workflow at Job creation |
| Repository | `drone.exclude_paths` in `armada.yml` | Daemon start, when each workflow is resolved against the Manifest |
| Default | `WHERE_NO_REPOSITORY_AUTHORS` in `crates/config/src/resolve.rs` | Compiled in |

`config::resolve`'s `fenced` is where the order is written and it is written nowhere else.
A step that states a list keeps it whole, which is what makes this change invisible to every workflow already written.

**The lower tier replaces the one above it rather than joining it.** Every other deny-shaped list in this document unions, and this one does not, because the glob dialect above has no negation: under a union a repository could add a fence and never drop one, and the compiled-in guess would be the one thing in the chain nobody could correct — which is the objection this section exists to answer.
Union is still what `peer_polarity` says, because that field is about several Manifests gating one Job, where most-restrictive-wins is a different question.

**`Frozen for the Job`, though the two keys beside it in `drone:` are `Live`.** Each workflow was resolved against this list at daemon start and each Job froze the result, so a Job asked later why a path was refused answers from its own record.
A save that moves it is reported as needing a restart, naming `drone.exclude_paths` rather than the `drone:` section — saying the section would tell a person that the `quiet_after_seconds` beside it also needs one, which is the opposite of true.

**`.gitignore` was the obvious source and it does not hold.** It was the first suggestion and it fails on four counts, any one of which is enough.
It is a second glob dialect, with `!`, `?`, `[` and anchoring, where the section above says there is one and a second is a change to that section first.
It lives inside the worktree the Drone has, and `.gitignore` is deliberately an ordinary file that ordinary work edits — so the fence could be moved by the thing it fences.
It names `.armada/` in this very repository, where every written step sends its deliverable, so a gitignore-derived denylist would re-fence the one directory `#431` deliberately carved out of the absolute tier.
And answering *is this path ignored* is a filesystem question for `git2`, where `verification::scope` is deliberately a text comparison that reaches no filesystem and depends on no VCS.
What survives of the suggestion is its premise, and this section is the answer to it: the exclusions belong to the repository, not to the workflow.

**There is no spelling for "this repository fences nothing".** The empty list is refused wherever it is written — absent is never empty, per the section above — so a tier that says nothing is deferring rather than clearing.
A repository that wants no fence states the narrowest path it can name.
Named here rather than fixed, because a third reading of an absent key is the thing that rule exists to prevent.

## What else the review changed

- **Lifetime is on every setting.** The live-versus-frozen split was two example lists, so any setting on neither had undefined spawn behaviour.
  Four values: `Live`, `Frozen for the Job`, `Daemon start`, `Read at render`.

  **`Frozen for the Job` was `Frozen at spawn` until Focus**, and the rename is
  the whole of the change — the same fourteen settings, resolved at the same
  moment, said correctly. A Drone belongs to a workflow step, so a Job spawns
  one per step; "frozen at spawn" would have meant re-resolved at every step
  boundary, which is exactly what the snapshot rule forbids. Fleet snapshots
  what a Drone works under when the **Job** is created and hands the same
  snapshot to every step's Drone. `../concepts/drone.md` carries the rule and
  why it is one.
- **`read_by` names the crate that will read a setting at runtime**, which nothing recorded before.
  The name is deliberate: no v2 code exists yet, so every value is a **design decision, not an observation**, and the column must not be mistaken for a record of fact.
  It stops being a design decision the day each owning crate declares the keys it reads and this list is generated from them.

That day also closes the one gap it cannot close now.
A setting nothing reads is visible: several Bridge settings carry `bridge (TS)` alone, for which no dependency path in the crate graph resolves config from `armada.yml`/`machine.yml` down to Bridge.
**A crate listed here that reads nothing is not visible**, and cannot be: it is a claim about code that does not exist.
Once each owning crate's exhaustive match declares the keys it reads, both directions collapse into one diff.

**`Job detail: Where things are open` carries `bridge (TS)` too and is not one of them.** It is `bridge.whereThingsAreOpen` in settings.json, resolved by `config::settings` like every other Machine value, and Bridge reads it off `get_settings` or `get_preferences`. #927 kept it in Fleet's store until the owner reversed that on 10 Oct 2026.

- **Owner is the unit that enforces a setting, not the page that documents it.** Six settings moved: `Drone/Job timeout`, `Approval request timeout`, `Job retention` and `Drone heartbeat` were filed under Job and Drone, which are records rather than actors — Fleet enforces all four.
  `Secrets exposure method` moved from Drone to Fleet for the same reason.
  Where a setting's documenting page is not a Concept row at all, Owner is deliberately empty: both copy-lint settings, because the Agent Copy Contract is a contract rather than a component.
- **Fourteen settings were added that code will read and nothing defined.** The Judge — the only tier in the system that measures correctness — had none of the original settings: no model, no threshold, no cost cap, no trigger set.
  Neither did `ModelClient`, `AgentHarness`'s binary path, the Secrets provider, the VCS host, the worktree root, the Evidence MCP bind address, or `verification`'s `max_context_size`.
  Each carries a `default` of `undecided` rather than a silent constant.

## Whether the test map is shared

Added 21 October 2026, with `test_map.shared`.

| field | type | required | default | meaning |
|---|---|---|---|---|
| `test_map` | table | no | absent | What the repository says about its test map |
| `test_map.shared` | boolean | no | `false` | `true` shares the map through the central store |

`concepts/test-map.md`, *What reads it*, states the rule.
Absent `test_map` or absent `shared` means each machine keeps its own map.
Any other key under `test_map` is refused, as an unknown key anywhere in the file is.
The root's to say: a workspace's file that names `test_map` is refused.
It is not `Live`: it is read from the Manifest Fleet started with, and a save that changes it is reported as frozen.

```yaml
test_map:
  shared: true
```

## Whether a hosted Job reaches the person's connectors

Added 4 November 2026, with `connectors`.

| field | type | required | default | meaning |
|---|---|---|---|---|
| `connectors` | boolean | no | `true` | `false` starts every hosted Job in the repository without the connectors on the person's claude.ai account |

`concepts/manifest.md`, *Connectors*, states the rule.
`false` puts `ENABLE_CLAUDEAI_MCP_SERVERS=false` in the agent's environment; absent or `true` adds nothing.
Servers the repository names itself, in its own `.mcp.json`, are untouched.
The machine setting `tokens.connectorsOff` overrides it per repository: a map of Manifest id to `true` for off and `false` for on, read when each Job starts.
A repository with no entry follows `connectors`.
The root's to say: a workspace's file that names `connectors` is refused.
It is not `Live`: it is read from the Manifest Fleet started with, and a save that changes it is reported as frozen.

```yaml
connectors: false
```

## What runs when the base moves

Added 4 November 2026, with `when_base_moves`.

| field | type | required | default | meaning |
|---|---|---|---|---|
| `when_base_moves` | list of Command names | no | none | Commands Fleet runs, in order, in the repository's own checkout each time it stands at a new commit of the base |

`concepts/manifest.md`, *When the base moves*, states the rule.
Each name resolves against `commands:` as a `setup.requires` entry does: an undeclared, destructive or server name is refused, and so is an empty list.
The root's to say: a workspace's file that names `when_base_moves` is refused.
It is not `Live`: it is read from the Manifest Fleet started with, and a save that changes it is reported as frozen.

```yaml
when_base_moves:
  - code_graph
```

## What the Check bay runs

Added 3 December 2026, with `check_bay`.

| field | type | required | default | meaning |
|---|---|---|---|---|
| `check_bay` | list of Command names | no | none | Commands Fleet's Check bay runs, in order, on each commit a Job pushes |

`concepts/manifest.md`, *The Check bay*, states the rule.
Each name resolves against `commands:` as a `setup.requires` entry does: an undeclared, destructive or server name is refused, and so is an empty list.
The root's to say: a workspace's file that names `check_bay` is refused.
It applies only while the machine setting `features.checkBay` is on, and that setting ships off.
A red run goes back to the Job that pushed, with the file and line of each error.
It is not `Live`: it is read from the Manifest Fleet started with, and a save that changes it is reported as frozen.

```yaml
check_bay:
  - bay_check
  - bay_check_native
```

## How a repository's walks are made

Added 28 November 2026, with `walks`.

| field | type | required | default | meaning |
|---|---|---|---|---|
| `walks.build` | command | yes | none | Builds the app in a tree of the Job's commit |
| `walks.binary` | path in the tree | yes | none | The one file `build` leaves, which Fleet keeps by commit |
| `walks.list` | command | yes | none | Prints the walks the program plays, one a line |
| `walks.open` | command | yes | none | Opens one walk on the person's screen |
| `walks.take` | command | no | none | What one take adds to `open` |
| `walks.shots` | command | with `against` | none | Plays a walk with no window and writes a picture a step |
| `walks.against` | command | with `shots` | none | Plays it, compares it with the pictures kept, and writes `report.json` |
| `walks.seed` | path in the tree | no | none | A folder a first build starts from, cloned from the preview checkout's |

`concepts/manifest.md`, *Walks*, states the rule.
A command is a `run` line with `${name}` in it: `list` is given `${binary}`; `open` `${binary}`, `${walk}`, `${job}`, `${url}` and `${fleet_port}`; `take` `${name}` and `${walk}`; `shots` `${binary}`, `${walk}` and `${shots}`; `against` those and `${against}` and `${out}`; `build` none.
A command that names a `${...}` it is not given, or never names one it is given, is refused, and so is an unknown key and a `binary` or `seed` that is absolute, climbs out of the tree or holds `*` or `?`.
`shots` and `against` are written together or neither, and one without the other is refused at the key left out; neither is an app with no headless play, whose walks are not played after a build.
`walks` is the default recipe.
A root `walk_targets` entry has the same fields and selects its app when the walk name begins with that entry's lowercase alphanumeric key and a hyphen.
Each target has its own build cache, and all takes in one request must select the same recipe.
If neither the selected target nor a default recipe is declared, Fleet refuses the native walk.
A workspace's file that names `walks` or `walk_targets` is refused.
It is not `Live`: it is read from the Manifest Fleet started with, and a save that changes it is reported as frozen.

```yaml
walks:
  build: cargo build --release
  binary: target/release/app
  list: ${binary} --list-walks
  open: ${binary} --walk ${walk} --job ${job} --url ${url} --fleet-port ${fleet_port}
  take: --take ${name}=${walk}
  shots: ${binary} --walk ${walk} --check --shots ${shots} --hold 0
  against: ${binary} --walk ${walk} --check --shots ${shots} --against ${against} --out ${out} --hold 0
  seed: target
```

## Open questions

- **[foundations-as-a-job-gate]** What gates a Job against `verify-foundations`,
  given that the run is legitimately red?
  A Check gates advancement and a Command gates nothing, and
  `verify-foundations` is a Command precisely because it exits non-zero on
  purpose — `armada.yml` says so where it declares it. So a Job's gate never
  reads it, and on 8 Sept 2026 Job `01M21BKVPW002DC0ATD1X9T0VF` merged three
  over-long comment blocks past a fully green gate: `crates/armada/src/clean.rs`
  at 27 lines, the `ending` module (deleted since) at 32, `crates/store/src/forget.rs (deleted)`
  at 28, all over the cap the hook refuses at, all in files the Job had touched.
  Every declared Check passed. A person running the gate afterwards is what
  caught it.
  **The obvious fix is the one this cannot simply take.** Making it a Check
  fails every Job on a repository whose baseline is red, which
  `CLAUDE.md` names as a legitimate state — *read it as a delta against `main`,
  not as a colour*. So the shape has to be a comparison rather than a
  threshold: a Job's step fails on the `missing:` lines its own diff added, and
  inherits the rest. What is undecided is where that baseline comes from —
  the Job's base commit, a stored reading, or a run against `main` per gate —
  and what a Job does when the baseline itself will not run.
  **A compiler warning is the second instance and wants the same answer.**
  `#556` left `Fleet::allowance` with no callers once the cost cap tiered, and
  `cargo build` printed `method allowance is never used` on every run for a day
  — through a full reflect run that reported the gate green, because it was. The
  `build` Check passes with warnings and `verify-foundations` does not read dead
  code, so nothing failed. `-D warnings` is the threshold-shaped fix and fails
  here for the reason above: eight lints already warn on `main`, which is what
  `[clippy-as-a-check]` in `docs/OPEN.md` is about. Whatever baseline answers
  the `missing:` lines answers the warning count too, and a repository that
  gates one and not the other has decided nothing.

- **[evidence-clarification-round-cap]** Is the evidence clarification-round
  cap 2 or 3?
  The cap is a content-sufficiency counter — evidence arrived through the
  Evidence MCP tool but was insufficient, so Fleet prompts for more. It is
  distinct from `poke_limit`, the liveness counter used for silence and
  plain-text bypass, even though both terminate in a `stalled` escalation.
  The value is directionally 2-3 rounds; the exact value is a Kit/Manifest
  config row and needs a shipped default.

- **[copy-lint-surface-narrowing]** May a Manifest narrow which surfaces the
  Agent Copy Contract's lint covers?
  Judge summaries are linted by default; evidence summaries
  are deliberately excluded, and Fleet composes PR descriptions and
  commit messages from the record, so no lint reads them.
  The question originally leaned on the config direction rule — narrower or
  off is legal, wider is not — but that rule was withdrawn 22 Aug 2026 (see
  "Polarity is a description, not a legality rule" above), so it no longer
  settles anything here. Whether the linted set should be narrowable by a
  Manifest at all is the live question. A parallel question — whether a
  Voice setting can widen or narrow the same lint — is tracked separately in
  Notion.

- **[judge-prompt-assembly]** Does verification assemble the Judge prompt,
  or does Fleet assemble it and verification return structured verdicts
  that Fleet renders?
  Raised by the config review, deciding whether Voice/tone is an input to
  verification — Voice governs runtime-generated prose, including Judge
  summaries. If verification assembles the prompt, it needs Voice, and the
  settings row listing it as a consumer is right. If Fleet assembles the
  prompt and verification returns structured verdicts, verification never
  sees Voice, and that row names a consumer that does not exist. The second
  shape is the cleaner one and keeps verification free of anything but a
  `ModelClient` call, so it is the likelier answer. It also determines
  whether the Agent Copy Contract's lint gates a string verification
  produced or one Fleet produced.

- **[features-and-limits-settings]** What are the Features and Limits
  settings?
  Named in the original concept notes as Guild settings and never defined —
  too vague to become config rows at the time, and still undefined. They
  either resolve into concrete rows here, or get dropped explicitly; left as
  a name with no definition, they quietly evaporate. Whether they are Kit or
  Machine settings cannot be assigned until the settings themselves are
  defined — the project-level test has nothing to run against.

- **[merge-strategy-lifetime-enforcement]** Should merge strategy and
  lifetime be enforced structurally rather than left as documented
  convention, and if so, when does that land?
  Both properties exist as columns in the settings list, and every row
  carries a value today, but nothing prevents a future row leaving either
  blank — every v1 failure was a convention failure. The structural
  alternative was costed and not taken: a `Setting` trait with no-default
  `MERGE` and `LIFETIME` associated constants, polarity newtypes (`Cap`
  merges by min, `Floor` by max, an allow-shaped list by intersection, a
  deny-shaped list by union) so `REPLACE` is not constructible for a cap, a
  `SettingKey` enum with one exhaustive match per owning crate, and two
  golden tests — a registry-key test against the serde field names of
  `KitConfig` and `ManifestConfig` under `deny_unknown_fields`, and a
  snapshot of the descriptor list so a tier move is a reviewable diff.
  Roughly two days, about ten lines per new setting. Deferred to the commit
  that first writes a merge function, because a merge function written
  without polarity is the bug this review was about. Left open: the
  registry-key test only has two halves — `KitConfig`, `ManifestConfig` — a
  Machine setting has no corresponding half, so whether a third half exists
  and what it is called is config-source-enum-values, below.


- **[config-source-enum-values]** What are the legal values of the `source`
  tag Fleet writes on each key of a Job's resolved config record?
  The record is a flat map of key → (value, source), written once per Job
  at spawn, with `source` recorded as `kit` / `machine` / `manifest` /
  `default` today — `guild.yml` itself is retired, replaced by `kit.yml`
  and `machine.yml`. Whether Machine participates in the resolution
  `get_manifest` returns, or sits outside it as per-install settings a
  Manifest never sees, is itself undecided and gates this question — it
  cannot be answered ahead of that one. Machine has one value, no Manifest
  tier and no merge, so a Machine-sourced value can never have been
  overridden — whether `machine` is a fourth source value or a
  non-participant that never appears in the record is the crux. The
  tier-moves argument for hard-failing unknown keys was worked through
  Budget moving from one tier to a two-tier scope, and that move happened on
  8 Sept 2026: the dollar cap is `Kit → Manifest` now, with a third tier on
  the Job's own record. So a Job's resolved config has at least one key whose
  source can be `manifest` or a fourth thing this question has no word for —
  see "An unknown key in `armada.yml` hard-fails" above. The registry-key golden test checks keys against the serde field
  names of `KitConfig` and `ManifestConfig` under `deny_unknown_fields`; a
  Machine setting has no corresponding half, so an orphan on the Machine
  side goes uncaught.

- **[armada-yml-schema]** What is the exact `armada.yml` schema?
  M1 decided a subset — `version`, `id`, `base`, `checks.<name>.run`,
  `checks.<name>.expect_exit_code`, `checks.<name>.when`,
  `checks.<name>.requires`, `checks.<name>.narrow`,
  `commands.<name>.run`,
  `commands.<name>.destructive`, `commands.<name>.serve`,
  `commands.<name>.ready`, `commands.<name>.links`, `setup.requires`, `setup.seed`, `setup.worktrees`, `setup.auto_release`,
  `setup.auto_release_grace_minutes`, `policy.pull_request_owners`,
  `test_map.shared` and, in a workspace, `depends_on` (`manifest.md`, *Workspace gating*) — with every
  other key (`permissions`, `knowledge`, any other under `policy`,
  `commands.*.description`) hard-failing as unknown until Reach. Beyond that, what is still open: the
  file syntax for how a Check declares its command; how the Commands
  registry is structured and relates to the allowlist; how Checks and
  Commands are told apart on disk; and how a Manifest declares its own values for
  two-tier Kit settings. A design pass proposes a concrete schema —
  sections for `version`, `id`, `checks`, `commands`, `setup`,
  `permissions`, `knowledge` and `policy`, with `permissions` intersecting
  across a Job's gating Manifests and `knowledge` unioning — tested against
  the Armada Job
  Scenarios, but is explicitly not a decision: scenarios it cannot express
  (a Workspace created mid-Job becoming a gate) are named, and further gaps are filed as
  their own open items, including a Drone's ability to weaken its own gate
  by editing the file that defines it, and no tombstone for a deleted
  Manifest's `id`. Position validation, the VCS-root walk, one schema
  validated by position, exit-code-only Checks, and Commands as their own
  ungated grant are already decided and not open for re-litigation.

- **[deliverable-location]** Should a step's deliverable go on living inside
  `.armada/`, or somewhere outside it?
  `.armada` is an absolute boundary — the tier no Judge can lift and no key can
  widen, because it holds the workflow definitions a step is judged by. Seven
  shipped workflows nonetheless send a step's deliverable to
  `.armada/artifacts/`, by a `mechanical_checks[].target` a Drone did not choose
  and cannot move, and Fleet opens exactly that path at the gate to build the
  Judge's brief. `#431` carved that directory out of the boundary, compiled in
  beside it, so the deliverable works and the tier still has no key.
  What decides it: whether a boundary with a hole in it is the shape wanted, or
  whether a deliverable simply does not belong under a directory an agent is
  otherwise forbidden. The carve-out is the smaller change and is in force; the
  alternative is moving deliverables out of `.armada` entirely, which is a
  workflow-schema change touching all seven and every repository's expectations
  of where its artifacts land. Latent until now only because this repository
  gitignores `.armada/*`, so an artifact never entered a diff and the gate never
  saw one — a repository that does not ignore it meets this on its first `plan`
  step.

Also bearing on this document, and written where each belongs: `[adapter-admission-test]` in `adapters.md`. A question has one home — answering it in two places is how one of them goes stale.
