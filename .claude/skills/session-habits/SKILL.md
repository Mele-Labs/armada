---
name: session-habits
description: How the owner wants a job to work in this repository — walks, briefs to agents, load, scope. Load before showing him a walk, before briefing or dispatching an agent, and before offering follow-up work.
---

# Job habits

Each rule is something the owner corrected in a job. They lived in one
machine's memory until a second machine behaved differently; they are here so
every job on every machine reads the same ones. Design rules for screens
are not repeated: see `how-the-owner-decides`, `armada-voice` and
`docs/contracts/design-system.md`.

## Walks

- **A change he would see does not land until he has looked at it** (1 Oct).
  Never send screenshots (2 Oct: "Dont send me pictures. I prefer walks.").
- **Every screen he approves is a native walk of the real Bridge, built by
  Fleet from the Job's own branch** (27 Nov). Show it with `show_window` on
  `armada://walk/<name>`. His
  Ship it lands the change. His Approve means you offer the branch with
  `offer_preview` and its preview note (`about`, `look`, `steps`; `preview-app`
  has the example), and he takes notes on it with ⌥⌘A. The rule, with the look
  check, is `docs/practices/native-bridge.md`, *The design loop*.
- **A web page of another app is shown with `show_window`**, a walk with
  `steps` when it needs one. Serve one page per walk: stop the old port before
  serving a new one, and tell him to reload, since a loaded tab keeps its old
  code (8 Oct).
- **Never switch a slot's branch, or stash its tree, while a walk is served from
  it** (11 Oct). Build a branch without checking it out instead.
- **While any walk on a branch is unapproved, no agent on that branch runs
  tests.** Writing them is fine, and so are `tsc` and `cargo check` (8 and 12 Oct).
- **A phone-sized UI is the real app on fixtures at a plain url** he narrows. No
  frame, captions or scripted walk (8 Oct).
- **To try a Pocket change on the phone in his hand, offer the branch with
  `offer_preview`** (3 Dec). His Refresh preview builds `apps/pocket` from the
  preview and installs it where the Phone Gateway serves his phone from
  (`scripts/restart`, `install_pocket_app`); the steps end on reloading Pocket.
- **Armada Classic's mock walks are gone** with the Electron Bridge; a walk of
  the Bridge is native, as above.

## Asking and handing over

- **A decision is asked one way**: in the prompt or in `waiting_for`, never
  both (13 Oct).
- **A branch he should try is offered with `offer_preview` and a preview note**:
  `about`, `look` and `steps` aimed at registry acts, as `preview-app` shows,
  and offered again after the branch moves or a check fails. He presses Refresh
  preview from his own row; a Job hands him no `scripts/preview --restart`, in
  `waiting_for` or a shell block. A plain restart onto `main` is never an option
  (7 and 13 Oct).
- **His Looks good on the Ready to try card is his Approve of a `you_approved`
  gate** (17 Nov: a Job raised its own `approves` item beside the card, he
  removed it as a duplicate, and the gate held the Job until he approved a
  second time). Raise no `approves` item for what the card asks. It closes the
  first open gate, so gate only the group the preview settles.
- **Never offer a branch you have not checked** (10 Nov: two refreshes a Job
  handed him failed on half-done branches and stale scripts, and he rescued his
  build in a terminal). Fleet checks that the offers merge and compile together,
  not that a change is finished: read the branch for a half-done change first, and
  say in `about` what it holds and leaves out.
- **Documentation a change made wrong is fixed with the change.** Do not ask
  (18 Sep).
- **Never ask him to delete a merged branch.** A hosted job calls
  `finish_up`; `agent-worktrees` has why (15 Oct).
- **A question he sends mid-turn is answered before the next tool call**, and
  a check or build runs with `run_in_background` so the turn ends and he can
  reach the job (15 Oct: asked twice during a five-minute foreground check).
- **A turn never ends on a next step it names.** Do it in the same turn, or end
  on a real wait: a question, a `waiting_for` item, a live watch, an open pull
  request, or `all_done`. A Job is autonomous except where he must review or
  it is completely blocked (28 Oct: a Job pushed, wrote "next is opening the
  PR" with Auto land chosen, and sat idle until he asked).
- **Plumbing is yours to decide** (CI, manifests, layers, test layout). State
  the choice in a line. Ask about what he would see (6 Oct).

## Briefing agents

`orchestrate-milestone`, *The brief*, owns what every brief carries. These are
the owner's corrections on top of it.

- **At most two children at once.** Each pushes its branch and stops; the parent
  lands it (2 Oct).
- **Lease a slot** for a child (7 Oct).
- **Never run or brief `rustfmt` or `cargo fmt`** (8 Oct).
- **A brief that adds user-facing strings** carries the voice check: facts only,
  no narration, no dashes, read against `armada-voice` and the `humanizer` rules
  before he walks it (2 and 4 Oct).
- **A brief for a screen** says: no aggregate counts, a state is a registry
  glyph with a tooltip, never an emoji, textareas pass a `keep` key (29 Sep,
  2 and 8 Oct). A styling pass is bold in weight, not volume: `PoolSlots` is
  the bar (4 Oct). Controls repeated down a list sit in fixed columns, kept
  where a row lacks one (`docs/contracts/design-system/spacing-and-shape.md`;
  23 Oct, asked twice).
- **A brief for a screen carries the Cockpit bar** (23 Oct, 26 Oct, 9 Nov:
  three times he found an agent's page monotone). Colour that says what a
  thing is and what state it is in: state hue on frames and edges, a coloured
  glyph for each row's kind and state, chips with fill, header bands with
  weight. Depth by lightness steps, hairlines and shadow. The only no's are
  gradients on a control, glows, grain and sheen. In what an agent draws
  there is one more: a coloured stripe on one side of a box, card, callout,
  table cell or diagram node (19 Nov: "I hate these little edge borders").
  Use a tint fill, a full hairline outline in the hue, a coloured glyph or
  dot, a chip, or a header band across the whole top. Never write
  "restraint", "flat" or "monochrome" into a brief. The bar is in
  `docs/contracts/design-system/the-product.md`.
- **When an agent's report says it skipped a step a doc requires**, send it
  back before relaying the report (7 Oct).

## Load

**One machine carries every Check, agent, Fleet and Bridge** (2 and 8 Oct, twice
frozen).

- **Fleet handles load, not the Job or the orchestrator** (14 Nov). A Check
  waits in its slot while the machine is loaded and says why; agents already
  run at utility priority. No brief carries a load wait or `taskpolicy`.
- Never create load to reproduce a flaky test: no burners, no `dd` loops. One
  `--stress-count` run of that one test.
- A brief names the tests the change adds or touches. Whole suites are CI's.
- Rust: `armada check test a b c` with every name in one call, or `--changed`
  with the paths on stdin. One call per name is a build and a slot wait each
  (17 Oct, load 20). Both are light only with an `armada` built after #2200. TypeScript: `pnpm exec
  vitest run <touched files>`; `--changed` is for Rust and hangs without stdin.

## Scope

- **An idea he floats is built by an agent, not filed** (1 Oct). Gaps found
  mid-work that nobody builds now are filed.
- **An agent's leftovers are offered once, as a list, defaulting to "file it".**
  Do not chain from a "found, not touched" list into another dispatch (2 Oct:
  a markdown note became 18,000 lines of cleanup).
- **"Why is X slow" gets the one structural cause first**, with evidence, after
  searching `docs/concepts/` and `docs/OPEN.md` for a decision on it (6 Oct).
- **"The Drone could not, so a person must" is a gap to build a heal for**, not
  a workaround to hand him (7 Oct).
