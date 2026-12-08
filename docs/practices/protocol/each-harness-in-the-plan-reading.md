# Each harness in the plan reading: `PlanUsage.harnesses`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

**Additive only**: three fields on `PlanUsage`, three types, no operation and no event kind.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.
An absent `harnesses` is the agent CLI alone, which is every reading before 5 Dec 2026, so a Bridge or a kept reading from before reads as it did.
What is read, and where, is the adapter's (`crates/adapters/src/codex_usage.rs`); Fleet and the wire spell no path and no vendor.

| Where | Carries | Notes |
| --- | --- | --- |
| `PlanUsage.harnesses` | `HarnessUsage`, one per harness besides the agent CLI that is signed in | In the order Bridge draws them. `windows` stay the agent CLI's |
| `PlanUsage.agent`, `agent_icon` | The agent CLI's name and glyph id, both absent while no row is | Set from the adapter beside the first row, so Bridge names it and draws it without spelling either |
| `HarnessUsage` | `name`, `mark`, `icon?`, `jobs_on?`, `windows`, `spend?`, `read_at?` | `windows` are `PlanWindow`s, banded by Fleet as the agent CLI's are |
| `HarnessMark` | `second_agent` or `spend_proxy` | Which mark and colour Bridge draws, so Bridge names no vendor |
| `PlanSpend` | `spent_cents`, `budget_cents?` | A proxy's spend beside its `spend_limit` window |

`name` is the adapter's, as a person knows it, for the row's tooltip.
`icon` is the id of the glyph the row is drawn as, also the adapter's: a lucide name, or a mark under `packages/icons/marks/`.
Bridge draws the id it is handed and spells no vendor, which the gate refuses outside the adapters.
`jobs_on` is the harness a running Job names in `SessionRecord.harness` whose turns spend the row, so Bridge counts a row's Jobs from the rows it already holds.

## A row only while it is signed in

Fleet makes the rows from Codex's sign-in (`get_harness_setup`): `second_agent` while it is signed in to its account, `spend_proxy` while it runs through a proxy.
**Never both**: an account sign-in forgets the proxy, and a proxy sign-in replaces the account.
A sign-in that moves the rows sends `plan_usage.changed`, with a new row's `windows` empty and no `read_at` until it is read.
A read fills a row that is there and never adds one.

## When each is read

**Codex's account**: when a Codex Job's turn ends, from the `token_count` lines the turn just wrote in its thread's rollout under `~/.codex/sessions`.
Its `rate_limits` give `five_hour` (a 300-minute window) and `seven_day` (10,080 minutes), each `used_percent` and `resets_at`.
**Nothing is polled**: a Mac where no Codex Job runs keeps the last reading.
The same lines give the Job's context and window (272,000 where the rollout names none), kept on its figures as a `measured` fact's are, so the context meter reads Codex's window for a Codex Job.

**The proxy**: `GET <proxy>/key/info` with the key as a bearer token, answering `spend`, `max_budget` and `budget_reset_at`.
Asked at sign-in, once Fleet is serving, and after a Codex turn **at most once every three minutes**.
The budget is the `spend_limit` window, its percent past 100 on an exceeded budget; a key with no budget has `spend` and no window.
A refusal keeps the last spend and goes to Fleet's log, naming the status and never the key.
A turn through a proxy carries no account windows, so it reads only the Job's context.

## Kept

The rows are kept with the reading, so a restarted Fleet serves them: a kept row fills the row signed in now, with the windows already reset dropped, until a read replaces it.
A row whose harness is no longer signed in is not taken back.

**The event stream.** No new kind: a read or a sign-in that moves a row sends `plan_usage.changed`, whole, as a report does.
