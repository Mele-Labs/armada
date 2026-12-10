# Voyage plans, work delivery and Skiffs

Bridge revision 18, archived from the discovery Job `s-474870c4`. This is the complete handoff text in its original order. Later rounds settle earlier questions within the document. Use the [Mac working model](WORKING-MODEL.md) for the consolidated rulings and build roadmap.

Discovery for the Mac page Job. This record holds Nick’s rulings and fixture scenarios for planning, work delivery and Skiffs. Fleet implementation is paused.

The connected fixture on armada/mac-navigation-foundations runs from project setup through Home, New Voyage, simulated crew steps and a Sitting with Approve or Hold. The first Voyage test in crates/armada-mac/src/onboarding.rs exercises that route. Start Voyage currently begins the timer-driven crew sequence directly. The Sitting records a sample verdict. Use the existing route as the starting point for the scenarios below.

## Nick’s rulings

- **Plan preparation.** Start with Nick’s request. Nick and the First mate agree what the plan should cover at each step, using project defaults and choosing Voyage-specific rules before the plan is drafted. Once they identify the work, the First mate proposes the full plan. The precise draft loop limit and check policy are open.
- **Kickoff.** Approval applies to the specific plan revision and starts work once. Eligible work follows the approved dependencies.
- **Revision review.** Unaffected work continues. Affected work waits while the proposed revision is under review.

- **Plan checks.** The First mate proposes the Voyage’s checklist from the brief, using project defaults and Nick’s choices before drafting.
- **Draft loop.** The project sets the limit, with a Voyage override. At the limit, bring Nick the latest draft, findings, and a proposed way forward. See round 11 for the assistive-check ruling.
- **Plan changes.** Gather related changes into one proposal. Affected work waits while independent work continues. See round 3 for how proposals reach Inbox, Voyage and Sitting.

- **Plan change review.** Every ready proposal creates an Inbox alert linked to the Voyage diff. The same proposal is available on the Voyage and in the next Sitting if it is still open. Returning it keeps affected work held while the First mate revises it.
- **Harness handoff.** The receiving harness gets a handoff record with links to the work and evidence. Nick noted that Codex may need a bounded Ralph-style loop paired with a persistent goal to keep working toward a plan. Whether all harnesses follow one execution contract is open.
- **Crew assignment.** Nick selected project rules, First mate assignment and owner approval. The boundary for approving a departure from the project default is open.

- **Crew substitutions.** The First mate handles substitutions allowed by project rules. Nick decides changes to a rule or to a named commitment in the approved plan.
- **Execution across harnesses.** Use one bounded execution loop with harness-specific adapters. The assignment supplies the persistent approved objective, latest checkpoint, stop limits and evidence across Claude, Codex and other harnesses.
- **Final Sitting evidence.** Show evidence for each approved outcome, linking the delivered work, Bosun review and applicable Surveyor UAT.
- **Partial release.** Sign-off releases independently approved work when dependencies and landing rules permit it. Open outcomes and work that depends on them stay held.

- **Skiff purpose.** A Skiff is an agent session like a terminal Job. It can link to a Voyage and has no plan gates of its own. The First mate operates at the Voyage level.
- **Link back.** Nick picked the Voyage and the item or question that launched the Skiff, subject to how the UX works. The simplest visible treatment is open.
- **Return only on request.** A Skiff adds to a Voyage only when Nick asks. If a shared finding calls for a change to the plan, the First mate brings the proposal through Voyage review.
- **Permissions.** Nick skipped the question about carrying Voyage approvals. The discussion clarified that the link gives the Skiff context and the session uses its usual permissions.

- **Skiff source link.** Show one Voyage link with the originating item named beside it. Opening the link takes Nick to the source when available. **Needs design.**
- **Skiff sharing.** Support both asking in the conversation and using an action on the result. Both paths add the selected material to the linked Voyage only on Nick’s instruction.
- **Held outcomes.** Show why an outcome remains held beside that outcome in the Sitting. Link to the relevant dependency or evidence. **Needs design.**

- **Skiff starting context.** A Skiff opened from an item starts with the source item and its linked evidence.
- **Execution stop.** When the crew reaches its limit and needs Nick’s decision, surface the blocked assignment in Inbox, on the Voyage, and in the next Sitting if still open. Use one decision across the three surfaces.
- **Approval under current policy.** If a required project rule changes after proposal, recheck that revision against the current rules before approval starts any work.

- **Pending launch.** Once approval is recorded, show the approved revision and the reason launch is pending until crew work begins. Reopening the Voyage or repeating the approval shows the same receipt.
- **Retry authority.** The First mate can authorize more attempts within the project allowance. Once the allowance is spent, Nick decides whether to try again.
- **Crew decision.** Show the blocked outcome, the latest evidence, and the proposed next action together.

- **Evidence across revisions.** The First mate decides case by case what still applies, taking the scope of the change and affected dependencies into account. Show which evidence the First mate carried forward and where a fresh check is needed.
- **Prior sign-off.** Keep the earlier receipt. Show in the Voyage diff what changed, what was already signed off or landed, and what now needs a new decision.

- **A failed check.** The First mate shows the draft and blocker and can propose an allowed change to the checklist. See the round 11 clarification about continuing the planning conversation. **Needs design.**
- **Dropped work.** When an approved revision drops an unfinished item, stop the item and keep its checkpoint and evidence linked. **Needs design.**

- **Assistive checks.** A failed check gives the First mate a finding to discuss with Nick. Show the draft and evidence, propose a workaround or ask how to proceed, and record the decision in the plan. Preserve a path for Nick and the First mate to bring a plan forward for approval. A check finding on the draft can become a dependency on the relevant work, such as confirming an environment before running UAT.
- **Dropped evidence.** The checkpoint and evidence are reachable from a collapsed Dropped section on the Voyage and from the revision that removed the item.

## Working-model decisions already in force

The Navigator breaks work into items with dependencies. The First mate keeps Voyages in order, the Bosun reviews built items, and the Surveyor prepares and runs UAT. Adding or dropping an item or changing what the person will see asks for a plan decision. A Sitting orders items within one project by Voyage, holds the evidence and verdict, and releases answered items when their dependencies allow it. UAT uses the project’s pipeline, and owner sign-off precedes landing under project rules.

## Draft fixture scenarios

| Scenario | Setup and observable outcome to exercise |
| --- | --- |
| Draft and check | A first draft for Offline Recovery omits a dependency. Show the finding, the draft revision that addresses it, and the revision available for review. Exercise the stopping rule with a finding that remains open. |
| Approval and kickoff | Open the same plan on Mac and Pocket. Submit the start-causing action twice, then reopen the Voyage after simulated restart. The fixture shows one set of initial assignments and one kickoff receipt. Try a submission tied to a superseded revision and show the current revision for review. |
| Plan change | An approved plan has two independent items. A revision alters the visible behavior of one item. Show the diff and the work status while the revision waits, then exercise approval and return for changes. |
| Harness handoff | Claude stops during a crew assignment with a check still failing. Codex opens the same assignment from a project record containing the plan revision, work location, latest evidence and remaining work. The old attempt and its evidence stay visible. |
| Final Sitting | One deliverable has passed the Bosun check, while another carries a failing UAT result. Show the source links and which decisions are available. Exercise a return, updated evidence, and a signed-off record under the project’s landing rule. |
| Skiff return | An offline-recovery investigation has a link back to the Voyage and the scope that authorized it. Show its finding and evidence on return, then exercise what happens when it proposes work outside that scope. |

## Handoff status

Discovery and the Fleet quiz are complete. The Mac page Job owns incorporating the settled decisions into the working model. The UI designs listed here are design inputs. Fleet implementation remains paused.

## UI designs to prepare

| Design | Fixture state to show |
| --- | --- |
| Voyage request and planning conversation | Nick gives the First mate the brief. The First mate brings in project defaults, and they agree what each step needs before the full plan is drafted. |
| Full plan proposal and kickoff receipt | Show the reviewable revision and its check findings. Approval starts it once. Opening the same proposal on another device shows the receipt for the approved revision. |
| Plan changes on a running Voyage | Show the current revision, the proposed diff, why the First mate raised it, and the affected items on hold alongside independent work that continues. The review entry point and return behavior are still open. |

### Planning and plan-change design states

- **Checklist before drafting.** Show the First mate’s proposed set of checks against the brief, the effective revision limit, and a Voyage override. Exercise a resolvable missing dependency and a missing UAT environment that exhausts the limit.
- **One proposal across surfaces.** Group two related recovery changes in one Voyage diff. Show their affected items held while an unrelated item proceeds. Exercise opening the same revision from the Voyage, Inbox and Sitting and seeing the recorded decision across those places. The Inbox trigger and return behavior are open.

### Plan change and handoff design states

- **Returned plan change.** Inbox gets a ready proposal even when it holds no work. Open its Voyage diff from Inbox, return it from the Sitting, and see the verdict on the Voyage. In a second case with affected items, show that those items stay held during revision while independent work continues. A new revision, when ready, creates its own alert.
- **Assignment continuity.** Show who owns the work item and its attempt history. On Claude-to-Codex handoff, keep the original assignment and plan revision visible beside the brief, work location, failed check, evidence links and next step. Exercise a resumed attempt and a late result from the former attempt.

### Crew, execution and delivery design states

- **Assignment and replacement.** Approve the plan revision. An available crew member takes an eligible item. Simulate a substitution allowed by project rules and a second substitution that changes a named commitment. Show the assignment history and the decision required in the second case.
- **Bounded cross-harness execution.** Claude checks a change and reaches its stop limit with a failing result. Codex resumes from the same item, approved revision, objective and checkpoint, with links to the failed check. Show the distinct attempts on the same assignment. Exercise a second handoff to another harness adapter and a replayed result from the first attempt. Use deterministic fixture outcomes.
- **Final Sitting with partial release.** Offline Recovery has three outcomes. Restore the local draft passes applicable UAT and is independent. Reconnect fails UAT. Sync the restored draft depends on Reconnect. Sign off on Restore and show only it eligible for landing under project rules. Show Sync held by Reconnect. After new evidence, decide the remaining outcomes and show a final receipt tied to the applicable plan revision and evidence.

### Continue after a harness turn ends

Nick observed the Mac page Job completing a chunk of work and then sitting idle until he prompted it. The approved objective and next runnable action must survive the harness turn. Use a fixture with two steps in the same approved assignment. Have Codex finish the first step and end its turn. The next step should start automatically from the saved checkpoint within the existing execution limit. Replaying the end-of-turn event should still start the next step once. Then exercise a step that requires Nick’s decision and a run that exhausts its limit. Show why each stopped and what remains. Apply the same expected behavior to Claude and other harness adapters.

### Skiff designs and fixture states

- **Standalone and linked agent sessions.** Open a standalone Skiff. Open another from a Voyage question about why a draft failed to restore. Its context records the Voyage and the question. Continue in the session with ordinary permissions and no Voyage plan gates.
- **Explicit sharing.** The agent finds a useful log and writes a short explanation. Verify that the Voyage has no new entry. Ask the Skiff to add the explanation and log link to the Voyage. Verify that the Voyage can open the evidence and trace it to the session. End the Skiff and verify the shared evidence remains accessible. If the finding calls for a new deliverable, exercise a separate plan proposal from the First mate.

### Design handoff for linked Skiffs and a partial Sitting

- **Skiff source link.** In a linked session, show one link and the originating question’s name. Verify the route opens at that question. Exercise a source that has been moved or archived, with the Voyage still reachable.
- **Two explicit share paths.** Share a conclusion by asking in the Skiff conversation, then share a separate evidence link through the action on its result. Both show the target Voyage and return a link to the entry. Exercise a Skiff that closes without sharing.
- **Held outcome in the Sitting.** Show Sync held beside the outcome after Restore has been signed off. Follow the reason to the failing Reconnect evidence and return to the same Sitting. **Needs design.**

### Policy recheck, shared stops and Skiff context

- **Policy changed during review.** Propose revision 2 and change a required project rule. On approval, recheck the revision against current rules before kickoff. Show any new finding, its impact, and how the First mate and Nick can continue toward approval. Exercise a late duplicate approval and verify one kickoff.
- **One blocked assignment.** Reach the retry limit with a decision needed. Open the same decision from Inbox, Voyage and Sitting. Resolve it in one and verify the other surfaces show the outcome.
- **Context on launch.** Open a Skiff from a Voyage item with a log and a check result. The Skiff starts with that item and its evidence links. The Voyage gains an entry only when Nick asks.

### Pending launch and retry decisions

- **Approval survives interruption.** Approve revision 2 when fixture crew slots are unavailable. Show revision 2 approved and the pending reason. Simulate a restart, repeat approval from Pocket, then free a crew slot. Show the same receipt and one set of assignments.
- **Project retry allowance.** Run the same continuously failing check under two fixture project policies. In one, the First mate has one batch left and authorizes it. In the other the allowance is spent and the run creates a decision. Show the blocked outcome, latest check result and the First mate’s proposed next action. Once Nick decides, show the updated status on Voyage, Inbox and Sitting.

### Evidence after a revision

Sign off and land Restore local draft. While Reconnect is still held, propose a change affecting Restore’s behavior. In the Voyage diff show the first sign-off with its evidence, the landed result, and the new decision required. Have the First mate carry forward an unaffected check with a brief rationale and request fresh UAT for the changed behavior. The Sitting shows the new evidence with the applicable revision and links to the earlier receipt.

### Designs needed for blocked planning and dropped work

- **Checklist exception.** A draft exhausts its check loop because the UAT environment is unconfirmed. Project policy permits a proposed change to move environment confirmation into the plan as a prerequisite. Show the failing check, the evidence, and the exact proposed change. Exercise a project that forbids the exception, where the First mate shows what input would clear the blocker.
- **Dropped item.** A plan revision drops an unfinished export helper while a separate restore item proceeds. The approved change stops the helper. Show its last checkpoint and linked evidence, retain its plan history, and verify delayed results from its stopped assignment cannot advance the current plan.

## Fleet boundary rulings

Armada and Armada Classic each have a Fleet daemon, API contract, and command binary. Each daemon owns its workflow state, launches its own agents and leases its own slots. Both link shared Rust code for harnesses, tools and worktrees. Armada can keep using the library if Classic is retired.

Fleet for Armada owns the Voyage workflow, including Sittings and Skiff links. Fleet for Classic owns the Classic Job workflow. Shared code handles execution and reports facts. Each workflow decides how facts affect its own work.

**First boundary fixture.** Run a Classic Job and approve a Voyage against the same repository on different branches. Each uses its own daemon and slot pool. Restart Fleet for Armada after approval during kickoff, then replay approval. The Voyage has one approved revision receipt and starts exactly one fixture assignment. The Classic Job continues in the same slot. Both clients see their own workflow vocabulary.

### Coexistence rulings

- A shared machine-capacity service coordinates CPU, memory and disk. Fleet for Armada and Fleet for Classic each retain ownership of launches, slots and workflow state.
- Workflow histories stay separate. Link to a Classic Job when needed.
- The rollout must verify that Armada runs while Classic is stopped. The capacity service can operate with just Armada connected.

**Fixture extension.** Run both daemons on the same machine with distinct slot pools. Hold an Armada start when Classic is using the available capacity, then allow it once capacity returns. Stop Classic and verify Armada can still launch and recover a Voyage assignment. Use the capacity service to simulate pressure in the fixture.

### Capacity decisions and Classic cleanup reference

- Existing work continues if the capacity service is down. New expensive starts queue by default. Nick wants a decision when starting new work during the outage.
- Prefer work Nick started directly. Nick also wants a say when starts compete. The point at which to ask is open.
- Reclaim only what Fleet knows is safe. Carry forward what Classic knows about disk cleanup. Show the queue reason on the waiting assignment and in machine status.
- Classic’s Vitals Cleanup runs a manual pass across known roots. It prunes unused build objects, then can reclaim whole build output folders under the existing policy, stopping at the configured floor plus a margin. Automatic maintenance also has paths for shedding free slots and trimming eligible oversized build output. See crates/fleet/src/sweeping.rs, particularly clean_root and look. Treat reclaimable build output and reclaimable slot directories as distinct classes in the new design.

**Fixture extension.** Simulate low disk with an active slot, an unused slot, and reclaimable build output. Show intended cleanup and what was freed. Offer the same wait reason from the assignment and machine status, then resume eligible queued work after space returns.

### Visible capacity decisions and cleanup

- During an outage, ask Nick about expensive work he starts directly. Queue background starts and let active work continue.
- When two directly requested starts compete, ask Nick which goes first. Show the capacity hold where the work lives, on the affected Voyage assignment or Skiff. Machine status can show the cause and the wider queue.
- Cleanup runs a safe pass immediately and reports what it freed. Surface anything that cannot safely be reclaimed so Nick can see what remains and why.

**Fixture extension.** Lose contact with the capacity service while an assignment runs. Nick tries to start a Skiff, and a background build joins the queue. Show the Skiff decision and the Voyage hold in place, and let active work continue. In a low-disk case, reclaim an eligible cache, report the freed space, and show why an active checkout and a checkout with unpushed work are held.

### Recovery and cleanup rulings

Armada and Armada Classic run independent Fleet daemons with separate API contracts, command binaries, workflow state, agents and slots. They share Rust code for harnesses, tools and worktrees, and a service for machine capacity. Histories stay separate with links when needed. Prove kickoff recovery starts one assignment while Classic continues, then prove Armada works with Classic stopped. During a capacity outage, active work continues and background starts queue. For a direct start, Nick can wait or start if a local safety check passes. Prefer direct requests and ask Nick which goes first when two of his starts compete. Explain holds in the Voyage or Skiff and in machine status. Resume eligible queued work automatically. Cleanup immediately reclaims what is safe, reports what it freed, and offers ways to resolve what it kept.

**Recovery fixture.** Stop the capacity service while an approved assignment is running. Queue a background start. For a direct Skiff start, exercise local safety failure and success, and waiting by choice. Bring the service back. Verify eligible queued work resumes automatically and the direct start is recorded once. Under disk pressure, run Cleanup across eligible build output and show bytes reclaimed. Keep checkouts with active or unpushed work and surface actions that can make them safe, subject to the same permissions and evidence as the underlying operation.
