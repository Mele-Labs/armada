# What is written down here

Every document under `docs/` is named below, and the gate refuses a document
that is not. That is the whole job of this file: not to describe anything, but
to make a document nobody indexed impossible to leave lying around.

A directory that carries its own `INDEX.md` is listed as a directory — its
contents are indexed there, by the same rule.

## Before you propose anything

- [`scope.md`](scope.md) — what Armada is for and what it is not, in the
  owner's words. A proposal that serves neither the seven steps nor the four
  pains is a rabbit hole, and one has already cost a night.

## Before you write here

- [`CLAUDE.md`](CLAUDE.md) — the rules for writing in this directory, and where
  the lexicon lives.

## Practices

Read the one that covers what you are about to write, before you write it.
Each ends with the questions it found and did not answer.

- [`practices/rust.md`](practices/rust.md) — crate boundaries, the
  type-system-first pattern, and why each rule exists rather than what it is.
- [`practices/protocol.md`](practices/protocol.md) — the one seam, the wire between
  Fleet and its clients: the protocol ID, DTOs, and what survives when the two disagree.
  One file per section, under [`practices/protocol/`](practices/protocol/).
- [`practices/writing-an-issue.md`](practices/writing-an-issue.md) — an issue has
  two readers who need opposite things. Where the consequence goes, where the
  detail goes, and why the answer was in third position
- [`practices/joining.md`](practices/joining.md) — who may read and change the
  beads backlog, `scripts/beads-setup` and what it prints, and how an issue is
  claimed: claim, sync, read back
- [`practices/half-built.md`](practices/half-built.md) — the defect this
  codebase produces most: a thing that exists and nothing reaches. Read before
  calling a change finished
- [`practices/acceptance-tests.md`](practices/acceptance-tests.md) — the one
  test per milestone that stands for its claim: why it is written first, what
  reconciling one costs, and what M1's proves.
- [`practices/store-migrations.md`](practices/store-migrations.md) — a migration
  has a name, not a number; additive ones are safe to go back from
- [`practices/list-files.md`](practices/list-files.md) — a list is a directory,
  one file an entry, so two branches adding entries touch two files; which
  lists are, which are not, and why
- [`practices/running-locally.md`](practices/running-locally.md) — starting,
  checking and stopping a local Fleet: what it prints, what it refuses before it
  binds a port, what `armada clean` will not delete, and Bridge on a mock Fleet
  with `pnpm mock`, with a walk to show somebody one thing in it
- [`practices/ci.md`](practices/ci.md) — the GitHub workflow that runs the
  Checks and `verify-foundations`: what runs on a pull request, in the merge
  queue and on `main`, how `armada covers` chooses, how foundations is read
  against `main`, the names a ruleset will require, what is not in CI, and what
  is owed at the cutover
- [`practices/subagents.md`](practices/subagents.md) — which subagent type a
  job dispatches, from which of three places, and on which model: the mod's
  portable fleet and Armada's own
- [`practices/code-graph.md`](practices/code-graph.md) — what to ask GitNexus
  before an edit and before a commit, how to build its index with
  `pnpm gitnexus:index`, and what it cannot see
- [`practices/native-bridge.md`](practices/native-bridge.md) — how a Job works on
  `crates/bridge-native/`: the agent to dispatch, the wire, the design loop,
  labels, web content and the load rules.
- [`practices/armada-mac.md`](practices/armada-mac.md) — the new Mac app's build,
  test and code rules: rebuild time as a budget, crates split by place without
  losing run-time speed, dependencies, and tests that are useful and fast.
- [Original Armada handoffs](../crates/armada-mac/design/decision-archive/README.md) and [artifact catalogue](../crates/armada-mac/design/decision-archive/CATALOGUE.md) — versioned sources, stable IDs and recovery limits.
- [Armada and Fleet product plan](../crates/armada-mac/PRODUCT-PLAN.md) — user journeys, prototype milestones, proposed MVP scope, and Fleet capabilities, with [recorded quiz summaries](../crates/armada-mac/design/decision-archive/QUIZ-SUMMARIES.md).
- [New Armada terminology](../crates/armada-mac/TERMINOLOGY.md) — product meanings, Fleet concepts and open naming decisions.
- [New Armada product guide](../crates/armada-mac/README.md) — start here for the roadmap, decisions, original artifacts, and design handoffs.
- [Armada Mac foundations](../crates/armada-mac/FOUNDATIONS.md) — accessibility,
  customization, themes, pages, keybindings, macros, plugins, and iteration.
- [Armada Mac working model](../crates/armada-mac/WORKING-MODEL.md) — project
  setup, Voyages, Sittings, crew, documents, build roadmap, and saved product decisions.
- [Voyage discovery handoff](../crates/armada-mac/VOYAGE-DISCOVERY-HANDOFF.md) — the archived revision 18 rulings and fixture scenarios for Voyages, Skiffs, and Fleet boundaries.
- [Armada Stitch engineering handoff](../crates/armada-mac/design/stitch-engineering-handoff.md) — reference screens, shared patterns, and how to build and verify their native equivalents.
- [Armada Preview updates](../crates/armada-mac/PREVIEW-UPDATES.md) — how agents
  verify and stage tested Mac builds, and how Voyage and Skiff offers work.
- [Engineering handoff v3](../crates/armada-mac/design/engineering-handoff-v3/START-HERE.md) — the v3 engineering brief to design, with its media at the archive tag.
- [Design's reply to v3](../crates/armada-mac/design/engineering-handoff-v3/design-reply-2026-12-09.md) — design's 9 Dec 2026 decisions on themes, plugins, spatial interactions and crew artwork, verbatim.
- The `armada-mac-v3-final` tag — the closed draft PR 4526 as it last stood: the decision archive with its media, `tools/voyage-proof`, the design fixtures and visual check, and the native code.
  Read a file with `git show armada-mac-v3-final:<path>`, or run one from `git worktree add <dir> armada-mac-v3-final`.

## Contracts

- New Armada contracts govern [Fleet execution and events](contracts/new-armada/fleet.md), [the app workspace](contracts/new-armada/app.md) and [agent work](contracts/new-armada/agents.md).

Binding rules, carried out of the design workspace. Read the one covering what
you are about to build, before you build it. **Contract** is a rule others may
not override, **spec** is a designed artifact, **reference** is lookup material.

- [`contracts/component-interchange.md`](contracts/component-interchange.md) — *contract.* Shared component data for HTML and gpui.
- [`contracts/runtime-themes.md`](contracts/runtime-themes.md) — Runtime appearance, crew and illustration packs for New Armada.
- [`contracts/system-architecture.md`](contracts/system-architecture.md) —
  *reference.* Topology, trust boundaries and the component taxonomy. The map
  with the why attached; `ARCHITECTURE.md` is the map with the where. The
  operation inventory behind its protocol surface is
  `crates/ipc/operations/`.
- [`contracts/technical-writing.md`](contracts/technical-writing.md) —
  *contract.* The shape of every document here: one mode per page, how a rule
  is phrased, when prose becomes a table. Read before writing in `docs/`.
- [`contracts/design-system.md`](contracts/design-system.md) — *contract.*
  Static UI chrome, the tokens, and the Voice and Copy contract. The parent
  nothing else may contradict. One file per section, under
  [`contracts/design-system/`](contracts/design-system/).
- [`contracts/design-system/maritime-command.md`](contracts/design-system/maritime-command.md)
  — *contract.* The new app's look, from Stitch, chosen 7 Dec 2026. Replaces
  every earlier design ruling for `crates/armada-mac` and the new Pocket design.
- [`contracts/error-contract.md`](contracts/error-contract.md) — *contract.*
  What a failure carries, how it crosses the Rust and TypeScript halves, and
  what a person sees when one reaches them.
- [`contracts/configuration.md`](contracts/configuration.md) — *contract.* How
  a setting is classified, how two layers combine, and what a Job records about
  the configuration it ran under. The settings are
  `crates/config/settings.toml`.
- [`contracts/agent-prompt.md`](contracts/agent-prompt.md) — *contract.* Every
  prompt Armada assembles and puts in front of a model. One file per section,
  under [`contracts/agent-prompt/`](contracts/agent-prompt/).
- [`contracts/agent-copy.md`](contracts/agent-copy.md) — *contract.* Text
  written at runtime by Drones and the Judge. Its sibling, going the
  other way.
- [`contracts/workflow-design-system.md`](contracts/workflow-design-system.md)
  — *spec.* How a workflow is structured and how evidence moves through one.
- [`contracts/adapters.md`](contracts/adapters.md) — *spec.* The five adapter
  boundaries, what each may expose, and where adapter configuration lives.
- [`contracts/iconography.md`](contracts/iconography.md) — *spec.* Which glyph
  means what, and what each may never be reused for. The roster is
  `packages/icons/icons/`.
- [`contracts/voice-engineering.md`](contracts/voice-engineering.md) — *spec.*
  The engineering behind the Voice contract — the enum-to-verb map, the lint,
  the rename sweeps.
- [`contracts/testkit-fixtures.md`](contracts/testkit-fixtures.md) — *spec.*
  The fixtures reproducing each known Drone failure mode, read by whoever
  builds verification.
- [`contracts/central-store.md`](contracts/central-store.md) — *contract.* The
  Worker that holds an account's red main claims and pull request owners: its
  wire, how a request is signed, what a row may hold, and what Fleet does when
  it does not answer. `apps/store` is the Worker.

## Pasted elsewhere

One surface is not this repository and does not read a file from it. The
canonical text is here so the two sets say the same thing rather than two
approximations.

- [`instructions/README.md`](instructions/README.md) — what both must agree on,
  and where it is pasted.
- [`instructions/claude-desktop.md`](instructions/claude-desktop.md) — the
  desktop app's project instructions.
- [`instructions/every-change.md`](instructions/every-change.md) — what every
  change here carries, which `armada.yml`'s `standing_rules` names and Fleet
  reads into every Judge brief byte for byte.

## Concepts

- [`concepts/`](concepts/) — what each thing in Armada is: Job, Fleet,
  Bridge, Cockpit, Kit, Machine, Manifest, Workflow, Judge, Doctor and the rest, indexed
  in its own `INDEX.md`. The state machine and the schemas they describe are
  data in `crates/core-model/domain/`. The Job concept is one file per
  section, under [`concepts/session/`](concepts/session/).

## Capabilities

- [`capabilities/`](capabilities/) — one file per capability that has prose
  worth keeping, each bound by its frontmatter to the issue that tracks it,
  indexed in its own `INDEX.md`. The roadmap itself is GitHub issues; these hold
  the reasoning an issue body buries when it closes.
  - [`capabilities/autopilot.md`](capabilities/autopilot.md) — a repository
    works its own backlog from one plain-language instruction, within caps a
    person sets, answering the decisions they check, until a cap or the switch
    stops it.
  - [`capabilities/merge-line.md`](capabilities/merge-line.md) — the retired
    merge line, and what replaces each part of it. The full design is archived.

## Designs

- [`design/fleet-watches-ci-and-deploys-for-a-job.md`](design/fleet-watches-ci-and-deploys-for-a-job.md)
  — Fleet runs a command a recipe names to watch CI or a deploy for a Job,
  wakes the agent when it changes, and the agent weighs whether a red is ours.
- [`design/flight-control-layout.md`](design/flight-control-layout.md) — why
  Flight control is hard to find things in, the takes that sorted its
  controls by kind, and the one the owner approved on 26 Oct 2026.
- [`design/no-small-call-moves-to-the-on-device-model-yet.md`](design/no-small-call-moves-to-the-on-device-model-yet.md)
  — why none of Fleet's small model calls moves to Apple's on-device model yet,
  and the two that are tried first.
- [`design/who-sees-each-piece-of-configuration.md`](design/who-sees-each-piece-of-configuration.md)
  — who sees a person's tiles, `armada.yml`, workflows and review tools for a
  repository: yours, the repository's, or a package shared by hand.

## Journeys

- [`journeys/`](journeys/) — how a person moves through Armada, one document
  per journey, indexed in its own `INDEX.md`.

## Measured

- [`spikes/003-does-headless-output-parse.md`](spikes/003-does-headless-output-parse.md)
  — whether a headless agent's output stream can be read reliably.
- [`spikes/004-can-fleet-inject-a-turn.md`](spikes/004-can-fleet-inject-a-turn.md)
  — whether a turn can be injected into a live job, and what it does to one
  mid-tool-call.
- [`spikes/005-what-does-a-job-cost.md`](spikes/005-what-does-a-job-cost.md) —
  what a real Job costs, and whether quota is readable. Partly a negative
  result, which is why it is written down.
- [`spikes/006-will-a-drone-use-the-evidence-tool.md`](spikes/006-will-a-drone-use-the-evidence-tool.md)
  — whether an agent uses a tool it was given without being told it must.
- [`spikes/007-will-a-drone-take-the-escape-hatch.md`](spikes/007-will-a-drone-take-the-escape-hatch.md)
  — whether a Drone hands a hopeless task back rather than guessing, and
  whether the word the option is offered through changes it.
- [`spikes/009-how-long-does-a-step-take.md`](spikes/009-how-long-does-a-step-take.md)
  — what a step's wall clock and tool-call count actually are, against the Jobs
  this repository has run, and why elapsed time does not separate a stuck step
  from a slow one.
- [`spikes/010-can-a-drone-be-identified.md`](spikes/010-can-a-drone-be-identified.md)
  — which MCP transports the agent CLI accepts, and whether any of them carries
  an identity Fleet does not have to trust the Drone about. A negative on unix
  sockets and a positive on the peer process.
- [`spikes/011-what-can-one-drone-reach.md`](spikes/011-what-can-one-drone-reach.md)
  — if every Drone gets its own endpoint, what an adversarial Drone can reach of
  another's: what the allowlist stops, what it does not, and why no per-Drone
  secret placement survives a Drone with the Write grant.
- [`spikes/012-peer-identity-under-concurrency.md`](spikes/012-peer-identity-under-concurrency.md)
  — whether the peer-process identity of spike 10 holds at five Drones and under
  concurrent connections, how wide the lookup's window is and which way it fails
  when it closes, and what the same answer costs without `lsof`.
- [`spikes/013-what-does-reading-the-diff-cost.md`](spikes/013-what-does-reading-the-diff-cost.md)
  — what one gate's reading of a Job's worktree costs, and whether the size of
  the diff or the load on the machine is what decides it. The measurement `#431`
  waited on.
- [`spikes/014-how-much-room-does-a-brief-leave-for-comments.md`](spikes/014-how-much-room-does-a-brief-leave-for-comments.md)
  — how much of an opening brief a merge press's chosen comments could take
  before they are most of what the Drone reads, read cold against `assemble`
  in the `briefing` module (deleted since), and the character bound on the whole set
  that follows from it. Not measured in this job; handed over.
- [`spikes/015-can-a-person-answer-a-blocked-command.md`](spikes/015-can-a-person-answer-a-blocked-command.md)
  — whether a Drone refused a command can wait on a person's answer through a
  permission tool, how long the agent CLI waits over stdio and over HTTP, and
  what a tool that fails does to the call.
- [`spikes/016-can-fleet-resume-a-headless-session.md`](spikes/016-can-fleet-resume-a-headless-session.md)
  — whether `--resume` recovers a headless job after it exits, whether it
  needs the original working directory, how an unknown id fails, and what
  `cleanupPeriodDays` governs.
- [`spikes/017-what-confines-a-scout-and-what-a-stop-leaves.md`](spikes/017-what-confines-a-scout-and-what-a-stop-leaves.md)
  — whether `--tools` and `--restricted` hold a read-only agent to one checkout,
  and what `SIGINT` and `SIGTERM` each leave of a run's cost.
- [`spikes/018-what-can-a-helm-session-do-in-each-permission-mode.md`](spikes/018-what-can-a-helm-session-do-in-each-permission-mode.md)
- [`spikes/019-is-auto-mode-reachable-for-a-helm-session.md`](spikes/019-is-auto-mode-reachable-for-a-helm-session.md)
  — what a job resolves once `--strict-mcp-config` comes off, what each
  permission mode lets it call, and what a refusal leaves in the stream.
- [`spikes/019-what-raises-the-resize-loop-notice-on-a-studio.md`](spikes/019-what-raises-the-resize-loop-notice-on-a-studio.md)
  — why a whiteboard card that resizes with its own words raises Chromium's
  `ResizeObserver` loop notice where Armada's own observers never do, what the
  card's box was measured at before and after, and what on the board was ruled
  out.
- [`spikes/021-does-the-drones-mcp-client-send-an-origin.md`](spikes/021-does-the-drones-mcp-client-send-an-origin.md)
  — the nine headers an agent CLI's HTTP MCP client sends, measured against a
  logging server, and why refusing a request that carries an `Origin` cannot
  refuse a Drone submitting evidence.
- [`spikes/022-the-wire-lock-for-the-new-job.md`](spikes/022-the-wire-lock-for-the-new-job.md)
  — the wire the new Job is built against: each draft type's DTO, bump and
  source of truth, the owner's answers to the questions it raised, and the
  backend milestone in slices. Signed off by the owner, 2 Oct 2026.
- [`spikes/023-does-a-user-installed-mod-load-in-a-drone.md`](spikes/023-does-a-user-installed-mod-load-in-a-drone.md)
  — a mod installed in the operator's config ran inside a Drone launch, with
  every plugin, skill and subagent beside it; `--setting-sources project,local`
  stops it with the login untouched, measured across four flag sets.

- [`spikes/024-how-does-a-session-move-into-a-slot-at-its-first-write.md`](spikes/024-how-does-a-session-move-into-a-slot-at-its-first-write.md)
  — the built-in worktree tool cannot run from a hosted job; ending the
  process and resuming it with the slot as its directory does, and an `http`
  hook is what holds a write until then.
- [`spikes/025-is-auto-mode-reachable-in-a-spawned-session-now.md`](spikes/025-is-auto-mode-reachable-in-a-spawned-session-now.md)
  — auto mode is still not in force for a spawned job on 2.1.292, so a hosted
  job's `auto` is Fleet's three classes behind the door.
- [`spikes/026-does-a-message-from-another-session-wake-a-live-process.md`](spikes/026-does-a-message-from-another-session-wake-a-live-process.md)
  — `SendMessage` starts a turn in a live headless process that is idle, and what
  Fleet reads to draw it.
- [`spikes/027-how-does-fleet-deliver-text-to-a-live-terminal-session.md`](spikes/027-how-does-fleet-deliver-text-to-a-live-terminal-session.md)
  — the mod in a terminal job submits held text as the person's own prompt;
  Fleet holds it until the mod polls.
- [`spikes/028-can-a-session-be-forked-from-a-dead-one.md`](spikes/028-can-a-session-be-forked-from-a-dead-one.md)
  — `--resume <old> --fork-session --session-id <new>` copies a conversation under
  an id Fleet chooses, from any directory.
- [`spikes/029-why-a-sessions-auto-asked-and-how-a-question-is-answered.md`](spikes/029-why-a-sessions-auto-asked-and-how-a-question-is-answered.md)
  — what a Job's `auto` asked that it should not have, the permission tool
  answering `AskUserQuestion` with an `answers` map, and the write gate placing a
  slot the agent leased.
- [`spikes/030-can-a-session-be-forked-at-one-of-its-messages.md`](spikes/030-can-a-session-be-forked-at-one-of-its-messages.md)
  — `--resume-session-at <line uuid>` cuts a fork at a message, with `--fork-session`,
  in stream-json mode; an unknown uuid exits 1.
- [`spikes/031-can-bridge-answer-a-terminal-permission-prompt.md`](spikes/031-can-bridge-answer-a-terminal-permission-prompt.md)
  — a mod allows a terminal's tool call from outside while its dialog is open, by a
  second `next(e)` that `tool.check` allows; no second dialog.
- [`spikes/032-what-moves-when-a-slot-changes.md`](spikes/032-what-moves-when-a-slot-changes.md)
  — what drives the slot list instead of a timer: file events on each slot's git
  directory and on free slots' work trees, never a held slot's, since one build is
  8,600 events; `git status` is not made cheaper in process.
- [`spikes/033-what-does-the-css-cockpit-map-cost.md`](spikes/033-what-does-the-css-cockpit-map-cost.md)
  — the baseline the Pixi rebuild of the Cockpit map was measured against, and the canvas map beside
  it: CPU, frames and layers idle, busy and panning, from `classic-final:apps/desktop/scripts/trace-map.mjs`.
- [`spikes/034-can-fleet-keep-a-cookie-in-the-keychain.md`](spikes/034-can-fleet-keep-a-cookie-in-the-keychain.md)
  — a cookie written through `/usr/bin/security` over stdin is read back by two rebuilt, ad-hoc
  signed binaries with no prompt; the Security framework in Fleet's own process was not run.
- [`spikes/035-which-mcp-settings-keep-a-hosted-jobs-first-turn-quick.md`](spikes/035-which-mcp-settings-keep-a-hosted-jobs-first-turn-quick.md)
  — a startup wait of 0 with a 120-second `MCP_TIMEOUT` starts a hosted Job's first turn in a second
  and still connects a 45-second server; the door is waited for because it serves the permission tool.
- [`spikes/036-is-one-line-enough-to-watch-a-deploy.md`](spikes/036-is-one-line-enough-to-watch-a-deploy.md)
  — three real QA deploy runs replayed through a watch's wake rules: with parts, 7 wakes in 52 readings, 4 of them set aside;
  without parts, every run reads failed while its deploys run; the line has no field for finished, skipped or replaced.
- [`spikes/037-does-dolt-fit-the-central-store.md`](spikes/037-does-dolt-fit-the-central-store.md)
  — two Dolt clones claiming one red both commit and the loser learns at its push, so no for the store;
  a dropped run fact needs a tombstone instead; the tracker mod `beads` read Armada's 955 issues from a beads database and passed its try.
- [`spikes/038-how-far-behind-is-another-machine-on-beads.md`](spikes/038-how-far-behind-is-another-machine-on-beads.md)
  — two beads databases over a GitHub remote: a write is not pushed by itself, a sync takes 12 to 33 seconds,
  and two machines claiming one issue are both told yes until a sync settles it, the later write winning.
- [`spikes/039-would-a-fresh-session-per-step-save-tokens.md`](spikes/039-would-a-fresh-session-per-step-save-tokens.md)
  — a fresh session at each workflow step, simulated over 14 days of Jobs: 2.0% to 4.4% of all spend at a 400k window,
  −1.1% to 1.2% on top of 250k, since both reset a thread to about 70k; more than half the boundaries end a step the owner wrote in.
- [`spikes/040-can-a-running-job-load-a-server-it-added.md`](spikes/040-can-a-running-job-load-a-server-it-added.md)
  — `mcp_set_servers` loads a server into a running headless CLI with no restart; the set owns every name it is given,
  so Fleet sends only the servers it added; the CLI does not notice its own config change, so Fleet reads it.
- [`spikes/item-clarity.md`](spikes/item-clarity.md)
  — whether the owner can act on an item an agent puts on his Needs you list, by rules and by an
  `item_clear` head: 569 labelled items, rules alone against the head and both, dev folds and a held half,
  the threshold, and why the rules refuse and the head only ranks; in force since 22 Oct 2026.
- [`spikes/needs-you-dedup.md`](spikes/needs-you-dedup.md)
  — whether two items on a Job's Needs you list are one ask, by the cosine of the base model's
  vectors: 300 labelled pairs, a threshold of 0.845 that merged no two different asks on the
  development half and folded 6 of 44 repeats on the held-out half; in force since 22 Oct 2026.
- [`spikes/reply-approves-reader.md`](spikes/reply-approves-reader.md)
  — whether the person's typed reply to a walk, plan or sketch approves it and tells the Job to go on,
  read by a new `approves` head on the committed adapter: 179 replies from his transcripts, only 5 of
  them approvals, so the head is trained and measured and not in force.
- [`spikes/reply-approves-nli.md`](spikes/reply-approves-nli.md)
  — whether a free local zero-shot NLI model (three of them, three wordings) can read that approval in
  place of the Claude call: no, the two real approvals rank first and second only at thresholds chosen
  on the same replies, and the short ones ("Yes", "C", "Looks good") are not found.
- [`spikes/reply-asks-classifier.md`](spikes/reply-asks-classifier.md)
  — whether a reply asks the person for something, read from its close: the rules on 457 labelled
  replies, the local language model chosen and fine-tuned beside them, and all three readers on two sets
  of 300 fresh replies, where none reached 0.90 precision.
- [`spikes/reply-sentence-readers.md`](spikes/reply-sentence-readers.md)
  — which sentences of a reply's close ask the person and which the agent keeps for itself, read one
  sentence at a time by two heads on the committed adapter: 3,097 labelled sentences from 660 replies,
  dev folds and a held half per head, the heading rule, and the act and option rules; in force since 22 Oct 2026.
- [`spikes/tell-refusal-reader.md`](spikes/tell-refusal-reader.md)
  — whether a Job's reply turns down a Fleet tell (stranded slot, context, subagent burn), read by
  the fine-tuned model's `refused` head: 213 labelled replies, out of fold, and why it caught none of
  the five that mattered, so the reader is built and not in force.
- [`spikes/walk-item-classifier.md`](spikes/walk-item-classifier.md)
  — whether an agent's waiting item asks the person to walk, read by rules from its act, id and
  text: 18 of 18 held-out walks caught and no wrong calls on 121 labelled items; and whether the local
  model reads one that repeats an open walk or the pending plan, which it does for plans only.

- [`spikes/thought-routing-by-model.md`](spikes/thought-routing-by-model.md)
  — whether the local model can route a thought to a live Session before Claude is asked: 3 of 19
  real reads routed at once with no disagreement, the thresholds and what set them, and the times.
- [`spikes/workflow-pick-by-model.md`](spikes/workflow-pick-by-model.md)
  — whether the local model can pick a new Session's workflow, model and effort before Claude is asked:
  0 of 38 picked without a disagreement, model and effort agreeing on 23 of 38, so no call is skipped
  and the reader is not in force.
- [`spikes/operator-replay.md`](spikes/operator-replay.md)
  — whether the Operator's one fresh call can rule last week's arrivals: 120 replayed on Haiku and Sonnet,
  no ruling Fleet's rules let through acted against the owner, it raised most questions and started nearly every Job,
  about 5 s and 15,000 tokens a call, and the starting switch positions.
- [`spikes/test-map-seed.md`](spikes/test-map-seed.md)
  — what a fresh test map costs to seed and how far it narrows a change: a 1 h 54 min job on the CI
  runner, 4261 laps, a median commit reaching 448 of them, and what was not timed.
- [`spikes/ci-test-compile.md`](spikes/ci-test-compile.md)
  — where a CI test shard's compile goes: 278 s, 212 of it `fleet`'s test harness, so neither sccache
  nor a nextest archive shortens a landing; `test_compile` never restored `main`'s cache, and restoring
  it saved no time; the push, plan and queue times either side of #3308 and #3310.
- [`spikes/core-cap.md`](spikes/core-cap.md)
  — what holds runnable work to one six-core cluster under load: a machine-wide cap of about 7 to 11
  of 18 cores at loads of 15 to 30, all 18 on a quiet Mac, Fleet's coalition getting 2.4 to 4.6 times
  less of it, and the cluster-power test not run.
- [`spikes/shared-builds-duplicate-compiles.md`](spikes/shared-builds-duplicate-compiles.md)
  — how often two Jobs compile the same crate at the same state, over a 9-hour night: 1% of compile CPU
  across slots, 38% rebuilt inside a slot, most of it a check-only `cargo check` before `armada check`'s
  full build; a median of 7.6 of 18 cores busy at a load of 27.
- [`spikes/shared-builds-combined-runs.md`](spikes/shared-builds-combined-runs.md)
  — one build and test of several Jobs' branches merged, against each alone: 2.2 times less CPU for 8
  merged pull requests and 6.8 times less for 6 live branches; a queue attempt red 26% of the time, and
  a bisect that took 7 runs.
- [`spikes/shared-builds-warm-base.md`](spikes/shared-builds-warm-base.md)
  — whether a slot can reuse a warm build of `main` at another worktree path: yes once `ipc`'s and
  `store`'s build scripts watch relative paths; a one-crate edit then costs 22% less CPU than the slot's
  own stale target, inside the spread; sccache hits no workspace crate.
- [`spikes/native-bridge-chrome.md`](spikes/native-bridge-chrome.md)
  — whether Chrome (CEF 156) can draw inside a gpui window: yes, windowless into gpui's `surface`, so no
  glued window; the price is a 4:2:0 conversion that muddies small coloured text, no VoiceOver until
  Chrome's accessibility tree is mapped, hand-built input, 329 MB of bundle, and CDP answering on a port.
- [`spikes/native-bridge-feel.md`](spikes/native-bridge-feel.md)
  — how the native Jobs screen feels and what it costs: a switch or keystroke in 0.2 to 0.5 ms in release
  and under 5 ms in debug on the CPU side, 39 MB headless and 73 MB as a real window, against about 1.0 GB
  for the Electron Bridge's main window; no thread to open yet, and vsync, present and the OS input path
  not reachable without a window on screen.
- [`spikes/scene-draw-time.md`](spikes/scene-draw-time.md)
  — how long a saved prototype scene takes to draw natively: a median of 17 ms from markup to a drawn frame
  in a debug build on a busy machine, 3 ms of it reading the markup and fixtures; release and the display's
  own wait not measured.
- [`spikes/native-jobs-inventory/list-needs-palette.md`](spikes/native-jobs-inventory/list-needs-palette.md)
  — what the Electron Bridge's Jobs list, Needs you, review sheet, palette, banner, sound and Dock badge drew,
  as the spec the native Jobs screens match.
- [`spikes/native-jobs-inventory/job-view.md`](spikes/native-jobs-inventory/job-view.md)
  — what the Electron Bridge's open Job drew, its head, tab bar, thread rows, cards and composer,
  as the spec the native Job view matches.
- [`spikes/native-jobs-inventory/field-layer.md`](spikes/native-jobs-inventory/field-layer.md)
  — what the Job view's Field layer draws today, its plan bar, replay slider and lens card,
  kept for its port after switch day.
- [`spikes/native-jobs-inventory/thread-fold-diff.md`](spikes/native-jobs-inventory/thread-fold-diff.md)
  — where Fleet's thread fold differed from the Electron Bridge's, row by row, and what was kept as the Electron Bridge did it.
- [`spikes/native-titlebar-inventory/title-bar-rings-build.md`](spikes/native-titlebar-inventory/title-bar-rings-build.md)
  — what the Electron Bridge's title bar, usage rings, context ring, build switcher and Fleet-down states drew,
  as the spec the native title bar matches.
- [`spikes/native-titlebar-inventory/dispatch-merge-clash.md`](spikes/native-titlebar-inventory/dispatch-merge-clash.md)
  — what the Electron Bridge's dispatch sheet, annotation layer, merge queue strip and write-clash marks drew,
  as the spec the native ones match.
- [`spikes/native-titlebar-inventory/handoff.md`](spikes/native-titlebar-inventory/handoff.md)
  — what the native title bar, dispatch and strip work leaves Jobs screens: its files, the shared ones and what a merge keeps, open bugs, walk steps.

Raw transcripts sit beside each record. A negative result is a result and stays.

## Carried out of v1

- [`v1-learnings/`](v1-learnings/) — what the deleted first attempt taught,
  indexed in its own `INDEX.md`. Reference, not scope.

## Generated

- [`OPEN.md`](OPEN.md) — every open question, collected from the document that
  blocks on it. Written by `cargo xtask verify-docs --write`. Editing it by hand
  fails the gate.

## Not documents — procedures an agent loads

Under `.claude/skills/`, not here, because they are read before doing a kind of
work rather than looked up. Listed so somebody browsing what is written down
can find them.

| Before | Skill |
|---|---|
| Writing any comment, module doc or header | `comments` |
| Adding a command, script or task | `runnable-things` |
| Working a milestone step end to end | `milestone-step` |
| Adding or editing a document | `armada-documents` |
| Filing, citing or answering an open question | `armada-open-questions` |
| Writing a commit message | `commit-message` |
| Writing anything a person reads on a surface | `armada-voice` |
| Starting, checking or cleaning up a local Fleet | `armada-local` |
| Starting a Fleet of your own, to read or record a Job without the owner's | `dev-fleet` |
| Reporting something Armada got wrong | `armada-bug` |
| Filing what the owner finds while he walks the app | `app-walkthrough` |
| Working through the notes the owner left on Bridge with the annotation layer | `annotations` |
| Working one issue end to end — worktree, plan, implement, test, commit, merge | `work-issue` |
| Cutting an agent worktree, and giving it back when its branch merges | `agent-worktrees` |
| Running a whole milestone by dispatching agents at its issues | `orchestrate-milestone` |
| Closing a job — what the work just made untrue, and what to update | `reflect` |
| Putting a decision to a person, and writing the options | `asking-a-person` |
| Merging in-flight branches into a preview, and moving the owner's Fleet and Bridge onto it or a merged fix | `preview-app` |
| Moving the owner onto latest main and the newest mod, when he types /update-armada | `update-armada` |
| Merging this job's pull request once `ci` is green, when the owner types /land | `land` |
| Showing a walk, briefing an agent, or offering follow-up work | `session-habits` |
| Walking the owner through what this job left waiting on him, one question at a time | `review-open-items` |
| Asking the code graph how something works | `gitnexus-exploring` |
| Asking the code graph what a change breaks | `gitnexus-impact-analysis` |
| Tracing a bug through the code graph | `gitnexus-debugging` |
| Renaming, extracting or moving code through the code graph | `gitnexus-refactoring` |
| Looking up a GitNexus tool, resource or schema | `gitnexus-guide` |
| Building, checking or cleaning the GitNexus index | `gitnexus-cli` |
