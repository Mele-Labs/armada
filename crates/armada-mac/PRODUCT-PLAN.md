# Armada and Fleet: prototype and MVP

> **New Armada visual direction.** Chartroom is retired. Nick is commissioning a new visual system. Earlier Stitch references and Chartroom-specific instructions below describe the prior prototype. For new visual work, use the replacement screen revision once approved. Product behavior, reusable components, accessibility and UX review still apply.

Armada is a project workspace where I can take an idea from a repository to work I have reviewed. I should be able to leave while the crew works, come back to Home, see what changed and make the next decision with the evidence in front of me. Fleet is responsible for carrying out the work I approved and remembering what happened.

This document synthesizes Nick’s decisions. The prototype sequence and MVP cut below are recommendations for review. They describe intended behavior, not claims about the current build. The [original answers by topic](design/decision-archive/QUIZ-SUMMARIES.md) and [revision 18 discovery record](VOYAGE-DISCOVERY-HANDOFF.md) preserve the evidence. Later specific rulings govern where early proposals differ. In particular, the First mate proposes the full plan, and Armada and Classic have independent Fleet daemons.

The [terminology guide](TERMINOLOGY.md) separates established meanings from naming decisions still to settle with Nick.

## Decisions that shape the product

| Nick’s decision | What a person should experience |
| --- | --- |
| A project has its own window, repositories, rules, crew, pages and history. Home orients the user across the workspace. | Home answers what moved, what needs me, and where work is held. Clicking a named item opens that item. The rail, page tree, project switcher, ⌘K and back/forward are consistent ways to navigate. [Project window decisions](design/decision-archive/way-of-working/project-window-direction.json) |
| Project defaults guide a Voyage; exceptions are visible. Before drafting, the owner and First mate agree on scope, checks and what each step must cover. | The owner can see the effective rule, its source, and any Voyage override. Approval of an exact revision starts eligible work once. A prompt remains the brief; the Voyage has its own readable title. [Project setup](WORKING-MODEL.md#project-setup-and-settings) · [Voyage decisions](VOYAGE-DISCOVERY-HANDOFF.md) |
| The crew works within the approved plan. Claude, Codex and other harnesses share one bounded execution contract. | A turn ending can lead straight to the next authorized step. For a genuine stop, show the affected outcome, latest evidence, and First mate’s proposed action. Separate retry allowance, missing input, capacity wait and completed work. [Delivery rulings](VOYAGE-DISCOVERY-HANDOFF.md) |
| A decision belongs to its work. Voyage, Inbox and Sitting can all open it. | A notification opens the exact proposal or finding. Discuss it with the First mate, act once, and see the receipt from every entry point. Preserve prior revisions, evidence and sign-offs. [Voyages and Sittings](WORKING-MODEL.md#voyages-crew-and-sittings) |
| Project knowledge survives the session and the handoff. | Ideas and notes live on editable block pages. A person or an authorized agent can search the same project for a closed Voyage’s document, open its stable link and see its source and revisions. A linked Skiff shares findings only on request. [Search](FOUNDATIONS.md#project-search-for-people-and-agents) · [Skiffs](WORKING-MODEL.md#skiffs) |
| The new app uses Chartroom, reusable native components and approved Stitch revisions. Pages are always live. | Users can rearrange and resize blocks, reorder navigation and inspect an element in place. Named layouts share arrangement only. Words, themes, keyboard bindings and macros have their own settings. Keyboard access, accessible labels and Reduce Motion belong in the first workflow. [Foundations](FOUNDATIONS.md) · [Design handoff](design/stitch-engineering-handoff.md) |

## User journeys the prototype should let Nick try

Use **Offline recovery** as one continuous example. Keep the project, repo scope, Voyage, plan revision and evidence recognizable across screens. The scenario below is proposed fixture content. Its decision rules come from the records above.

| Journey and intent | Path through Armada | What proves the journey works |
| --- | --- | --- |
| **1. First launch: give the crew a place to work.** | Boot → create project → add an existing repo, clone, or create fresh → edit folder scope → Quartermaster discovery → Setup Sitting → project Home. Review missing credentials, unchecked repos, UAT environment and landing rules. | I know what the crew may touch and which checks it can run. I can revisit scope in Settings. Removing an idle repo confirms and offers Undo; removing a busy one names the linked work and offers to stop it. |
| **2. Plan my first Voyage.** | From Home, describe Offline recovery. The First mate asks about scope, proposes the checklist, drafts within the project limit and presents the full plan. Open a finding, request a change, compare revisions, approve. | I can explain what will happen before committing. A changed required rule triggers rechecking. Approval shows the revision and one kickoff receipt; a delayed launch shows why. Reopening the app cannot start a second crew. |
| **3. Return to work in progress.** | Home → select the named Voyage → open the active assignment, crew Post or failed check → inspect evidence → return to the same point. | I can distinguish work progressing, waiting for capacity, held for a decision, or ready for UAT. Back restores my place. Continuing eligible work does not require me to nudge a harness. |
| **4. Respond when a contract changes.** | Lookout sees an API or database change → Voyage shows review underway → Inbox opens the specific finding → see what changed, why it matters and the First mate’s recommendation → discuss → proceed or change course. | Repeated matches add evidence to one finding. A named reviewer recommends; I decide. A draft PR may exist, with the finding in Armada. After a change of course, affected work waits for a revised plan while independent work continues. Returning a proposal keeps that hold. [Lookout rulings](WORKING-MODEL.md#lookout-review-before-a-pull-request) |
| **5. Review what was delivered.** | Open the next Sitting directly from Home or Inbox. Select an agenda item, inspect the delivered change, Bosun review and Surveyor UAT evidence, then discuss that item beside the evidence. Sign off, hold, or return it. | In a three-outcome fixture, Restore can land independently, Reconnect fails UAT, and Sync stays held because it depends on Reconnect. Each decision records its revision and evidence. A subsequent Sitting picks up the unresolved outcomes. |
| **6. Investigate without changing the plan.** | Open a Skiff from a failed check, or start one independently. The linked session opens at the originating question with its evidence. Ask it to share a finding, end it, then search for the finding from another Voyage. | I choose what leaves the Skiff. The receiving Voyage can open the evidence and trace its origin after closure. New deliverables go through the First mate’s plan revision. |
| **7. Capture an idea and find it later.** | Save an idea or note to the project → open its block page from the tree or board → link a file, feature, or acceptance case → start related work → later use ⌘K or ask an agent to retrieve the page. | Ideas remain distinct from agent-filed faults. Stage changes identify who moved them and can be undone. Sign-off traces back to versioned acceptance cases and the feature the idea became. [Original decisions](design/decision-archive/QUIZ-SUMMARIES.md) |
| **8. Make the workspace mine and keep it running.** | Rearrange Home with visible drop gaps, resize a block, change a label, switch themes and restore a named layout. From an element, preview a report with notes and optional project context. From the rail, inspect a tested update, apply it, or revert. | Layout changes survive reopening; keyboard users can reach the same controls. Reports go to the Armada project and have a receipt in App cleanup. Updates appear for the selected channel and apply on my click; a required Fleet update is disclosed. [Foundations](FOUNDATIONS.md) · [Reports](WORKING-MODEL.md#reporting-armada-issues) · [Updates](PREVIEW-UPDATES.md) |

## Make decisions with the First mate

Nick wants quizzes to support two conversations: agreeing on a plan before kickoff and discussing a new question while the Voyage is running. The interaction should help the user think through a choice and preserve what they meant. An answer that changes approved scope feeds the existing plan-revision process. Approving the resulting revision remains a separate action.

**Lessons from the MVP quiz.** The deployment question omitted the obvious first step: reconnect the crew. Nick had to ask what situation the question described. The setup question grouped together credentials needed to test and access needed to write code. Nick’s written answer supplied a more useful rule than any offered option. These are two distinct design cases: clarify a question whose premise is unclear, and capture an answer that changes the premise.

**Prototype proposal.** During planning, the First mate presents a short question beside the relevant project rule or evidence, explains why it matters now, and gives a recommendation and the cost of each choice. The user can pick, answer in their own words, or discuss that question in place. If the First mate rephrases it, preserve the discussion and the other answers in the round. On wrap-up, show the resulting plan change in plain language and keep unresolved questions visible. Save a source link from each recorded decision back to its question.

During execution, open a question from the affected Voyage item. For example, a previously unknown credential requirement prevents staging UAT while coding can continue. Show what is waiting, what can proceed, and the evidence that prompted the question. After discussing it, the user should be able to tell whether they clarified a fact, made a decision within the plan, or received a proposed revision requiring approval.

**Try it in the prototype.** Answer one question, challenge the premise of a second, return to it, and give a conditional answer. Reopen the Voyage later and find the exact wording, the First mate’s interpretation and the item it affected. Repeat during a running Voyage and verify that discussing a change leaves the approved revision intact.

When a planning question is unclear, rewrite the question and choices in place. Show a free-text answer in the owner’s words for confirmation. If the confirmed answer adds work, present the proposed revision in that same conversation. The owner can inspect and approve it before the crew starts the added work.

## Find the work after the Voyage ends

A Voyage is a subproject. Armada files each new document on the Voyage that produced it. The owner can move it or show it in another Voyage. Both placements open one editable file with a single changelog. Search spans the project, including closed Voyages.

**Prototype exercise.** From a new Voyage, ask the First mate for the document about project settings. When two documents match, show both links with their Voyage names and matching passages. Edit a shared document through one Voyage and open it through the other. Verify the update and the same changelog appear there. Then open an old Sitting receipt: it opens the reviewed revision and links to the current one. In the uncommon local case where access changed, the receipt offers Request access.

## MVP risk decisions

From Nick’s answers to the *Armada and Fleet MVP gaps and risks* quiz:

- **Project setup.** The Quartermaster records which operation needs each prerequisite and makes that information available to future crew. Missing staging credentials for testing allow project setup and code changes to proceed; the affected test waits when it needs them. If a particular project genuinely needs credentials to change code, hold that work. An inaccessible repository or inability to open a PR warrants more urgent visibility. Show which repository and operation are affected.
- **Interrupted deployment.** Reconnect the crew and check the project pipeline for the request. Follow an existing run. If the result remains unknown and retrying could deploy twice, bring the uncertainty to the owner before another attempt.
- **Lost PR connection.** Create an Inbox alert as soon as Fleet detects the failure, even if the next required Voyage step can still run. The alert should identify the affected integration.

- **First-run Home.** After Setup Sitting, an empty Home offers a clear choice between starting the first Voyage and exploring the project.
- **Recovered PR connection.** If Fleet reconnects before the owner opens Inbox, the original alert remains there marked recovered.
- **Stale approval.** If a plan was returned for changes on Pocket, pressing Approve on the old Mac screen shows the return receipt and current plan state. The stale action cannot start work.

## MVP delivery sequence

The first proof is a Voyage run through the new Fleet interface with the Mac app closed. The CLI is a test client for Fleet today and a scripting interface for agents in the future. Any authorized agent or UI can use the same public operations, reads and events directly. An end-to-end CLI test exercises the same Fleet behavior that a UI relies on. Fleet owns project and Voyage state, authorization, policy, crew continuation and receipts. The client owns presentation, navigation and unsent input. Replacing the client midway through a Voyage must preserve the work.

1. **Trace the interface.** Map each step below to an existing capability or a missing one. Identify which code can be shared with Classic and which contracts belong to the independent Armada daemon. Run the trace through a CLI against an isolated project before treating it as supported.
2. **Run one real Voyage.** Create a project, attach a scoped repository, submit a brief, read and approve an exact plan revision, follow a crew assignment, inspect check results and evidence, review a Sitting and land the approved PR under project rules. Verify the merge in the repository and retrieve the receipt after the Voyage closes.
3. **Prove recovery.** Disconnect the event consumer during work, resume from its last cursor and reconcile against a fresh read. Restart Fleet after approval and replay the request. Verify one assignment and one receipt. Exercise a stale approval, a failed check and a new Lookout risk before landing.
4. **Try the same Voyage through a rough UI.** Open the running Voyage in Mac, close the window during work, make a decision from the CLI and reopen Mac. The same state, decision, evidence and history must appear through either interface. The full [page map](WORKING-MODEL.md#mac-page-map) remains the eventual product scope. Final visual treatment follows the design rework.

The first implementation slice should cover submitting a brief, reading a proposed plan, approving its revision and observing one assignment start. A command returns a durable result or a reason it could not run. A read tells a newly opened client what is true now. An event tells a connected client what changed and identifies the affected record. Keep command retries and event replay independently safe. The open choice of event transport can be evaluated with the disconnect test.

## New Fleet crate boundaries and build speed

Build production Fleet as modular Rust crates with a thin daemon binary that wires them together. Keep the public protocol usable by the CLI, agents and Mac app without linking the daemon, storage engine, harness adapters or Classic. Group implementation by capabilities that change together. For example, editing a Post subscription rule should rebuild its owning crate and downstream consumers while leaving unrelated harness adapters cached. Keep shared Rust building blocks below both daemons and check the downstream cost before adding dependencies to them.

Use the [rebuild measurement practice](../../docs/practices/armada-mac.md#rebuild-time-is-a-budget) when establishing or changing a Fleet crate boundary. Record cold build time and the incremental time for a representative edit, including which crates actually recompiled. Measure a Fleet-only edit separately from a public protocol edit, which can legitimately rebuild clients. The Python proof exercises behavior; its module layout and timings do not establish production Rust boundaries or build performance.

## Running work across app and Fleet restarts

The Mac app may quit while a Voyage or Skiff runs. Keep hosted agents and shared terminal process groups under a supervisor with a lifetime independent of both the app and the Fleet daemon. On startup Fleet reconciles the persisted session identity with its live supervisor, reattaches, and recovers missed output and any exit result. Resume dispatch only after reconciling ownership. For remote checks and deployments, follow the existing provider run ID. An uncertain external result needs reconciliation before retry.

Use the existing [hosted agent keeper](../fleet/src/session_host/keeper.rs) and [terminal keeper](../fleet/src/terminal_keeping/keeper.rs) as the starting point for shared Rust implementation. Give new Fleet its own supervisor identities, socket paths, spools and ownership locks. Surface lost supervisors, expired retention and output gaps in Voyage diagnostics.

Acceptance requires a real running agent and a terminal command in an isolated project. Close and reopen the app. Kill only the test Fleet daemon during output, then restart it. Verify the same agent session and terminal process continue, buffered output is available, the command executes once and its final exit status reaches a fresh client. Repeat with the command finishing during the outage, and with a missing supervisor. Record whether evidence is recovered or the outcome is unknown. A persisted assignment or checkpoint alone is insufficient evidence of process continuity.

## What Fleet must provide

| User promise | Armada Fleet responsibility | Failure case to prove |
| --- | --- | --- |
| My project is isolated and its rules are knowable. | Own project, repository scope, effective rules, access checks and stable links. Keep credentials in Keychain. | Revoke access or change a required rule between draft and approval; surface what changed. |
| Approval has a durable meaning. | Store versioned plans, dependencies, proposals, decisions and idempotent kickoff receipts. Derive Inbox and Sitting entries from the same decision ID. | Replay approval or receive an old revision after restart; preserve one start and the correct receipt. |
| The crew continues until there is a reason to stop. | Run a bounded assignment loop with harness adapters, checkpoints, evidence and stop reasons. Apply project retry limits and authorized crew substitutions. | End a turn with eligible work, interrupt an attempt, then resume on another harness without repeating delivered work. |
| Risk reaches me before release. | Evaluate Lookout rules at planning, changed-file matches, checkpoints, before PR creation and at PR checks. Link findings to work, evidence, affected outcomes and the owner decision. | A cumulative contract change missed by file patterns still surfaces. A confirmed finding keeps the draft from becoming ready until the owner proceeds. |
| I can leave and come back. | Persist events, decision state, artifacts and receipts; let the Mac reconcile missed events after reconnect. Provide project-scoped search to people and agents. | Receive the same event twice or miss it offline; return to one decision with its current state and original evidence. |
| Armada can operate independently of Classic. | Separate Fleet daemons, APIs, CLIs, agents, slots and histories. Share Rust harness/tool/worktree code and a machine-capacity service. Each daemon owns its launches. | While capacity is unavailable, active work continues and expensive background starts queue. A direct start offers Wait or Start when locally safe. On recovery eligible starts resume once. Cleanup explains what it freed or kept. |

## Deployment watches in the Fleet proof

A Voyage can hold a dependent PR until the prerequisite PR’s merged commit reaches a named environment. Fleet keeps the dependency graph, watch identity, observations and event cursor in its private store. The proof daemon owns scheduled GitHub reads while Armada is closed. An external provider can also deliver observations through the same socket. This vertical slice runs under [tools/voyage-proof](../../tools/voyage-proof/) on the development branch.

The [operation catalog](../../tools/voyage-proof/watches.py) defines the watch verbs, required fields, result shape and lifecycle events. The CLI generates flags from it. The stdio MCP adapter publishes the same operations with underscores in their names. Both send commands to the same daemon. To inspect the current discovery contract, run `python3 tools/voyage-proof/fleet.py "$store" watch-contract` against a running proof store.

| Operation | Effect |
| --- | --- |
| `watch-start` | Create or retrieve a watch keyed by Voyage, PR, commit and environment. External providers can submit observations. |
| `watch-start-github` | Start Fleet polling for that target. Use an owner/repository-qualified PR number. Fleet remembers the next read across restart. |
| `watch-observe` | Record a provider’s stable observation ID and result. A successful match records the evidence and reevaluates landing dependencies. Duplicate delivery is safe. |
| `watch-get` | Read the current state and evidence ID for a watch in its Voyage. |
| `watch-stop` | End collection and retain the watch in history. An in-flight delivery to the stopped watch cannot clear the dependency. |

**Reproduce the proof.** From the repository root, run `python3 tools/voyage-proof/proof.py`. It creates a disposable store and exercises a ten-PR graph, checks the selected commit and environment, restarts the daemon, and checks duplicate delivery and stop behavior. Its deployment observations are simulated.

**Inspect a running proof from the Mac.** Start the development app with `ARMADA_VOYAGE_PROOF_DIR` set to the daemon’s private directory. In **Debug → Sessions**, press **Choose a Voyage** to list the open project’s Voyages, then select a title to load its assignment and watches. **More Voyages** loads the next page. **Refresh Voyage details** refreshes the selected Voyage. For a pinned fixture, `ARMADA_VOYAGE_PROOF_ID` can supply an initial selection. The read-only panel shows the approved revision and task, current worker and checkpoint evidence when present, and each watch’s PR, commit, environment, state and evidence ID. For scheduled watches, the panel shows the next read time supplied by Fleet. It also shows the last recorded provider error when present. The proof uses its own socket and store.

**Evidence still needed for delivery.** The native GPUI button has been exercised against a running proof daemon with seeded evidence. The GitHub adapter has made a live read against a repository with no deployments. Successful live provider evidence, a matched visual review, and an end-to-end visual check of the project-scoped picker remain open.

**Visual comparison at revision `674a55206d`.** At 1440 × 1024 the December 7 Stitch Debug screen shows the session rows Offline recovery, Navigator, Replay evidence, and App cleanup. The proof-connected native screen initially shows a single card with a Voyage chooser. Its active tab is amber and its header includes Back and Forward controls. The full-screen comparator counted 72,336 pixels with a channel difference above 16 out of 1,474,560. Most of the viewport is empty background. The session list structure remains different, and the historical reference does not show the new picker or its selected state. Use the replacement design revision for visual sign-off.

**Debug interaction review.** In the December 7 Debug prototype, opening Offline recovery, Navigator, or Replay evidence keeps Debug in place and opens a session dialog. It starts on Thread and offers Tool calls, Wire events, Terminal, Checks, Log, and Report this session. App cleanup switches to the report queue. The native fixture opens the diagnostic dialog on those three rows. Its native click-through check selects Checks, dismisses the dialog, opens a report from Navigator and reaches the cleanup queue. The evidence is simulated. After dismissal or report cancellation, Enter reopens the originating row in the native keyboard check. Use the native audit screen `debug-session` and open Offline recovery in the Stitch Debug reference to capture the same Thread state. At 1440 × 1024 the reference dialog is 608 px wide. Matching the width and backdrop reduced mean maximum-channel error from 12.014 to 3.625 across the window. Dialog content and narrow-width layout still need review.

**App cleanup fixture.** Use `audit-app-cleanup-queue` for the populated native capture and serve `design/fixtures/debug/reports.json` at `/prototype-feedback` for the Stitch reference. Both views then show the same three reports in Waiting, Resolved, and Reopened states. The compact queue brought the full-window mean maximum-channel difference from 13.223 to 4.351 at 1440 × 1024. The in-memory reopen check verifies that choosing a reason preserves the original resolution. Native interaction checks open the status menu, select Waiting, combine it with a note search, and reopen a resolved report from the reason dropdown while retaining its resolution. At 620 × 1024, `audit-app-cleanup-queue-narrow` and the same WebKit fixture revealed note previews overlapping status badges. The corrected capture wraps all three notes in their text column. Control dimensions and row spacing still differ from the reference.



## Automatic Lookout review when a PR opens

Every crew PR, including a draft, triggers a review against its head commit and the approved plan steps it claims to deliver. This complements the earlier risk-triggered reviews. Read the original problem, accepted decisions, applicable project contracts, diff, and linked evidence together. For a multi-PR Voyage, distinguish work promised by this PR from work assigned to later steps.

Lookout checks whether the change solves the stated problem, honors approved decisions, preserves contracts outside its scope, follows established code patterns, introduces bugs, or adds complexity without a requirement. Cite the relevant decision, code location, or check result for findings. Report missing evidence as unverified. A passing suite alone cannot establish that a change solves the reported problem.

Proposed additional checks include reproducing the original failure through the real entry point, handling old data and existing callers, safe retries and partial failures, and verifying dependencies on other PRs. Select deeper checks according to the changed behavior and project rules. Expose the same review record in the API, Voyage, PR and Sitting. Use the existing Lookout decision and landing rules for confirmed risk.

## Investigate a Voyage and report an Armada fault

A terminal client or a linked diagnostic Skiff starts with the same Voyage snapshot and event cursor. The launch adapter should record process start, exit, assignment, harness session ID and checkpoint. Keep logs in bounded chunks indexed by stream and cursor. Record the repository, base and working revision for file changes. Capture uncommitted evidence at the checkpoint if later reads must reproduce it. Expose scoped records and paged file lists through the diagnostic API. Load log ranges and diffs on demand. A Skiff links to the affected item and evidence and shares findings back on request.

A First mate or Fleet detector in Chariot can send an Armada product report. Publish a product issue signal without a destination. The receiving project owns its Post subscription. Include product diagnostics by default and share Chariot context only when explicitly attached. Persist the outgoing report and delivery ID before attempting transport. Retry until the receiving project acknowledges durable receipt. When Fleet itself is unavailable, a local app spool must survive restart. App cleanup should show the receipt and subsequent disposition.

A project can start or stop a Post that subscribes to named signals. Armada Cleanup can subscribe to incoming product reports and a red main build, then queue work for its Carpenter. Other projects can subscribe to production deployments or ticket assignments filtered to the configured user. Adapters own source authentication, filters and resume cursors. Store source delivery IDs before dispatch, recognize repeat deliveries, and preserve source links. Dispatch within project policy and keep automatically assigned investigations distinct from permission to change or land code.

## Crew tools inside the project workspace

Nick wants four capabilities available in the new app. The interactions and proofs below are proposed for the first working version. Each uses Fleet session identities so opening a different client can recover the same work.

| Capability | What the person can do | Acceptance exercise |
| --- | --- | --- |
| Project crew loadouts | Open a crew Post to inspect and edit its project loadout. Show the configured harness, model, instructions and skills alongside the effective configuration used by a specific assignment. Record which loadout revision launched each session. Crew retain access to the available project tools. | Edit a Post, start a new assignment and compare its effective loadout with the prior session’s launch record. |
| Shared terminals and Run requests | Open the live terminal a crew member shared, with its working directory, output and current input owner visible. For a crew request, show the exact command, directory and target terminal beside Run. A press executes that request once and returns its exit status and output link to the thread. | Follow the same process from two clients. Replay a Run request after reconnecting and verify the command ran once. Closing the view preserves the running session. |
| Shared browser | Open a crew-shared browser tab inside Armada. Both participants see the same navigation and page state. Show who controls input and provide a handoff so the person can interact and return control to the crew. | Have the crew open a local preview, take control in Armada, change a field, then hand back the same tab with the entered value intact. |
| Context statistics and management | Inspect a session’s context usage, capacity and source when the harness supplies them. Mark estimates and unavailable metrics. See what Fleet supplied at launch and what it can supply at the next handoff. Pin a project document or remove it from the next brief, with a preview of that brief. Expose compaction or reset only where the harness supports it. | Inspect a live session, adjust its next brief, then hand it off. Verify the receiving worker gets the selected material and the prior launch record remains available. |

## Voyage controls and working across Macs

Expose pause, snooze, close and rename through Fleet to every client. Proposed semantics: pause stops new assignments and brings running work to a resumable checkpoint; report pending external actions explicitly. Snooze defers routine attention until a chosen time while authorized work continues. Close retains evidence and receipts in search; surface outstanding assignments, decisions and PRs before closing. Rename changes the display title while stable links and historical references keep resolving. Confirm snooze behavior for urgent decisions and the disposition of unfinished work on close during prototype review.

Keep Classic’s paired-Mac experience for project sharing. The owner chooses which projects a paired Mac can see. Opening a shared project and acting through the link keeps its authority on the host. Show the host and last sync when offline. The [Classic protocol](../../docs/practices/protocol/his-other-macs-fleets-half.md) describes the signed link, share filter and forwarding of remote actions.

Moving a Voyage or Skiff is a separate requirement. Proposed transfer protocol: persist a transfer ID, stop new source dispatch, checkpoint the work and list every active process or external action. Stage the checkpoint, approved revision, receipts, artifact versions and committed and uncommitted workspace changes on the destination. Verify content and repository mappings, credentials and harness availability locally. Keep secrets in each Mac’s own credential store. Surface running terminals, browsers and checks that still live on the source, with reconnect or restart choices. Resume only after a durable ownership handoff that fences the old executor. A lost acknowledgment retries the same transfer. During an ambiguous handoff, show the pending state and reconcile ownership before either side resumes. Retain the staged evidence until the destination confirms recovery.

Acceptance: pair two Macs, share one project and operate it remotely. Then move both a running Voyage and a standalone Skiff. Break the link before staging completes, after staging, and after ownership changes but before acknowledgment. Restart each Fleet and retry. Verify one active owner, no lost workspace edits, stable links and receipts, no repeated external actions, and a visible recovery path. Exercise a linked Skiff independently and verify its originating Voyage link still resolves.

## Design work that still needs judgment

Start with three connected design briefs: the first-run handoff into Home, the plan approval and running-revision comparison, and the Sitting with agenda, item evidence and First mate discussion visible together. For each, specify the user’s intent, entry state, primary action, resulting state and route back. Then design pending kickoff, held outcomes, exhausted retries and Skiff sharing in that same context.

Exact treatments for blocked drafts, dropped work, capacity decisions and partial release still need design. Plugin sharing and the local block expression model remain open. Carry those forward as open decisions. A passing screenshot comparison, a working control, or an archived mock is insufficient to call a journey accepted; record what Nick actually tried alongside the approved screen revision and any simulated outcome.
