# How projects work in Armada Mac

Read this with the [Armada Mac foundations](FOUNDATIONS.md) and the [current design handoff](design/stitch-engineering-handoff.md#current-design-handoff).
This is the product handoff from *Armada Way of Working* for agents building the new app.
The original artifacts hold the detailed decisions and examples.
Approved revisions of the replacement visual system govern appearance. Chartroom references document the retired prototype.
Older mocks and implementation proposals are reference material for the behavior they describe.

## Build roadmap

The [product plan](PRODUCT-PLAN.md) translates these decisions into connected user journeys and proposed prototype and MVP milestones.

Approved plan v8 is the source for the page scope. The latest owner direction puts native fixture use and Voyage planning decisions ahead of Fleet implementation.

1. Finish onboarding and Home first, then prove the full path from first launch to reviewing a Sitting. Keep the Mac foundation and first-run path working together. Boot, project and repository setup, Setup Sitting, Home, typed navigation and history, shared Chartroom components, customization and keyboard access, and tested preview updates.
2. Build the connected native pages on fixtures. Use the page map below for scope and the [final Voyage discovery handoff](VOYAGE-DISCOVERY-HANDOFF.md) for planning, approval and kickoff, crew execution, plan changes, partial release, and linked and standalone Skiffs. After the first successful Voyage, make a running plan revision interactive next. Show the proposal diff, held work, and work that continues. Review the real fixture interactions and the matching design states.
3. After the owner has tried the connected fixtures and explicitly approved Fleet implementation, define and connect project setup, Voyage and Sitting operations, review, project search and artifacts, settings, plugins, events and reporting. Apply the two-daemon and capacity boundaries below.
4. Verify the connected workflows with fixtures and live data when available, including accessibility, matched screenshots, and update rehearsal.

The [Mac foundations](FOUNDATIONS.md) set implementation and review rules. The [Stitch engineering handoff](design/stitch-engineering-handoff.md) identifies the screen and pattern references.

## Mac page map

Use the latest accepted export for each screen, beginning with the references below.
The Home handoff records the exact Home and drag revisions.
Files in the earlier Stitch handoff are visual references for their named destinations.
Exploration screens are references for patterns used by a destination.

| Area | Reference files | Fixture states to exercise |
| --- | --- | --- |
| Boot, Setup, and Project Settings | Onboarding handoff exports for loading, first run, and effective settings | Boot, Reduce Motion, repo review, discovery, missing credentials, Unchecked, and a repository override |
| Home | Later Home and drag-gap exports, pinned in the [Home handoff](design/home-handoff.html) | Resting layout, insertion gaps, saved edits, and a route into a Voyage or Sitting |
| Voyages and Pull requests | `voyages.html`, `voyage_detail_offline_recovery.html`, `voyage_plan_designing_armada.html`, `voyage_thread_sketches_variations_quiz.html`, `pull_requests.html` | New and running Voyage, plan changes, thread evidence, and a failing check |
| Sittings, Inbox, and Crew | `sitting_review_decisions.html`, `inbox.html`, `crew.html`, `crew_post_first_mate.html` | Empty and ready Sittings, receipt and return, triage, active and paused assignments |
| Projects, Pages, Files, and Artifacts | `project-tree.html`, `page.html`, `files.html`, `artifacts.html` | A nested document, empty search, preview, and an artifact linked from closed work |
| Skiffs, Design, and Plugins | `skiffs.html`, `design.html`, `plugins_plugin_manager.html`, `plugins_configure_github_pull_requests.html` | A Skiff linked to its Voyage, component variants, and a plugin tool and its result block |
| Pacing, Debug, and reporting | `pacing.html`, `notification_system_aligned_with_inbox.html`, `debug.html`, `right_click_element_inspector.html` | Notifications with source routes, session and report views, capture preview and project context attachment |

## Project setup and Settings

The project starts with its own repositories, crew, and rules.
Use Add repository to open a grid for choosing an existing repository, cloning one, or creating one. Start fresh skips the example repositories and opens the form for the first new repository. After adding, edit which folders are in scope. Removing an idle repository requires confirmation and offers Undo with the previous scope and repository settings restored. If a Voyage or Skiff is using a repository, name the affected work in the confirmation and offer to stop it and remove the repository. Dismissing the confirmation leaves the work and repository as they were.

Exercise both removal paths in the fixture, including Undo for an idle repository and cancellation and confirmation for a repository with linked work. Use Classic as a reference for repository interactions and the approved design revision and shared components for the new app. The fixture simulates stopping linked work and leaves live operations for the approved Fleet phase. The same native repository controls appear in first-run setup and Project Settings. Add existing accepts a folder path or the macOS folder picker. Clone and New repository add fixture records. Idle Undo restores the whole record, including folder scope. The in-use confirmation lists the affected Voyage or linked Skiff and keeps their stopped history visible.
The Quartermaster discovers how each repo runs and checks, builds its Manifest, and finds features, design components, landing rules, and project signals.
The project page fills in as discovery runs and brings evidence and missing inputs to a Setup Sitting.
Keep credentials in macOS Keychain and mark a repository with no checks as Unchecked.
Have the user confirm the UAT environment, deploy route, and where approved work lands.
Bring stale setup to a later Sitting with Fix and Ignore, and let the user ask the Quartermaster to read the repo again.

Keep the rules discoverable in Project Settings, with their effective values and per-repo overrides where they apply.
The design includes terminology, Sitting timing and quiet hours, plan changes, UAT and landing, trust and exceptions, and scheduled crew work.
Timings drawn in mocks are starting values for fixtures.
Use the settings and decision records to determine actual defaults.

Sources: [How Jobs work](armada://artifact/47a02ca79c085d9ba2618976ee9ad596), [Setup](armada://artifact/3aec5b63d6eb0fdacc79fd376fe479c9), [Rules in project Settings](armada://artifact/f0174e01ccb7065d42b27ed72614ab66).

The active references are `onboarding_first_run_interactive_prototype/code.html` and `start_voyage_interactive_7_state_flow/code.html` from the December 8 `stitch_armada_ai_workspace_ui_4_.zip` attachment (SHA-256 `ee07522aa32ec3562c0eca8a65bb8040f7803a7bdccf0c81a4eea695e011780c`). Capture the reference and native states at 1440 × 1024 CSS pixels. Set `ARMADA_ONBOARDING_PNG` to an output path when running the Mac executable to capture its Create Project view. Use `ARMADA_ONBOARDING_STAGE` values `setup`, `discovery`, `sitting`, `first-voyage`, and `kickoff-entry`, `kickoff-scope`, `kickoff-checks`, `kickoff-environment`, `kickoff-checking`, `kickoff-approval`, and `kickoff-running` for the named fixture states. Normalize the Retina output to the same dimensions before running [the pixel comparator](design/fixtures/home/compare.py). Use separate regions for the header, setup rail, and main stage. The December 8 review compares the four onboarding steps and seven kickoff states, including the running Voyage. The native fixture uses actual project and repository names, a stable local plan ID, and sample credential and staging operations. The update card appears only for a ready candidate on the selected channel.

For boot corner checks, use the same capture path with `ARMADA_BOOT_FRAME` set to `0`, `36`, and `71`. Inspect all four corners against the surrounding surface at native resolution.

The boot light follows the skiff and sweeps softly to its right. Review against `pattern_loading_animations/code.html` in the December 8 Stitch export. The visual pass compared the light at frames 0, 36, and 71 and found no hard edge or pixels above a channel delta of 16 in the light-falloff region. The interaction pass covers normal boot into setup and the Reduce Motion bypass. The Stitch hull rotation, foam dots, and text layout still differ.

The first-run fixture uses the workspace rail and a horizontal four-step stepper. Setup Sitting opens First Voyage, which leads into the First mate’s planning conversation before approval. Home remains reachable from the shared rail. Repository checks and saving credentials are simulated. The masked credential field clears when saved.

The setup fixture follows the December 8 `onboarding_first_run_interactive_prototype/code.html` export. Add existing, Clone, and New open fixture inputs. Edit and Remove operate on the project repository list. Folder scope can be edited one folder at a time, and discovery and the Voyage composer read the resulting list. Git and disk operations are simulated.

For repository review, keep the shared card grid, each card’s title and source, separate path and scope lines, and the divided Edit scope and Remove footer from the export. The owner-approved source grid and scope-after-add decisions govern the Add panel. The chosen source's fields sit inside that panel. The Edit scope panel keeps the named repository and path above a grouped Whole repository control, folder filter, and folder rows. Removal confirmation, Undo, and stop-linked-work confirmation follow the repository decisions above.

For discovery, keep the Quartermaster avatar and heading with Read again and Simulate CI change on the same heading row. The scan card contains the animated radar and spyglass, current activity, progress track, and four probes. The result cards stay below it and reveal in scan order. After completion or Skip, show the credential banner when applicable, then any stale CI banner, then the results. Result cards contain their status pill and three lines for checks, signals or blocker, and landing. The fixture uses the delivered Quartermaster avatar for both frames because the Stitch image requires Google sign-in. Compare `repo-add`, `repo-add-existing`, `repo-scope`, `discovery`, `discovery-mid`, `discovery-results`, and `discovery-stale` via `ARMADA_ONBOARDING_STAGE` as well as the resting setup frame. The native scan check drives the four phases with a test clock and exercises Read again, Skip, Ignore, and Fix in Sitting. For motion comparisons, capture `discovery` with `ARMADA_DISCOVERY_MOTION_MS` set to 0, 600, and 800 and sample the corresponding Stitch animations. These times cover the initial pose, highest spyglass position, and highest avatar position.

The workspace rail uses the December 8 `update_app_1_.html` export (SHA-256 `f5df8aa31957f0f83a4bce524342a0221cb2f08f27f67f9a7e89eecd77fa9970`) for its lower rail. A ready candidate for the active channel shows Update now and Details above the status and Menu. The Menu keeps Update reachable when no candidate is available. Onboarding keeps its progress steps and uses the same footer component as the workspace. The footer sequence is divider, channel-gated update card, main health and revision, then Menu. Product decision notes and a standalone Update App button are absent from the rail. The visual review used 1440 × 1024 native and Stitch captures and an aligned checklist crop. The interaction review covered the channel-gated update entry, repository add, edit, remove, and scope, and a report from a named control. Native checks exercised report modal Tab containment and Escape dismissal. The rail theme and sign-in entries are display-only in this fixture, and main status uses fixture data. The rail Menu closes on an outside click, Escape, its toggle, or navigation. The status detail opens on hover or from keyboard focus with Return or Space. The expanded Menu owns pointer input over the status row and suppresses its detail until the Menu closes. The native replay checks the overlap on both entry points and verifies direct status hover resumes after dismissal. Settings and Update use Chartroom’s animated row feedback. The status card is anchored above the status row with a gap, and its label, change title, and checks use separate type roles. The Repositories and workspace footers were compared to the export at 1440 × 1024 with a matched 232 px rail, update ready, Menu expanded, and main status detail visible. The no-update onboarding capture and native replay verified that the card disappears and Update stays in Menu. Theme and Sign in remain display-only in the fixture.

Setup and workspace share one splitter. Following the owner’s December 8 update, the rail edge has one hairline and the only resize affordance is a short centered grip. Hover, keyboard focus, and dragging highlight the grip without painting the whole edge. It tracks the pointer across both panes, supports Left and Right when focused, and restores its starting width on Escape. Setup carries the chosen width into the first workspace. Workspace layout persistence saves the rail width after release. The native replay checks continuous pointer movement, release, keyboard resizing, and cancellation on both sides of the transition.

## Reporting Armada issues

Right-click an actionable element or use Report issue in the Home block inspector. The report preview shows the target, Armada project destination, and optional notes on the left and the captured screen on the right. Include the screenshot by default with a switch to exclude it before saving. Project and active Voyage details have a separate opt-in switch. The fixture saves an in-memory receipt in Debug → App cleanup.

Live submission needs a Fleet change. The agent-scoped `report_bug` command takes a hosted session and log paths. The Mac needs a user-scoped report operation with the following sequence:

1. Resolve the Armada project as destination under the signed-in user's access. Capture an app build, stable screen and part IDs, and resolve source coordinates against that build. Collect bounded Armada wire and log windows and show their scope in the preview.
2. Validate the explicit project-context selections. Store allowed attachments and the report with an idempotency key. Return a stable receipt only after persistence succeeds. Retry should return the same receipt.
3. Deliver receipts and status to App cleanup and keep the single Carpenter report queue. Use a project-scoped read and an event cursor to reconcile queued or completed receipts. Verify permitted access, excluded project data, and duplicate submission before connecting the native Send action.

## Voyages, crew, and Sittings

A Voyage can stay open for weeks as a place to organize a subproject. Its task list can hold conversations, data analysis, decisions, and code changes together. A task can belong to the owner, wait on someone outside Armada, or be assigned to crew. Listing an item preserves it for later. Fleet starts crew work only when an assignment is authorized and its conditions are met.

A quiet Voyage is an ordinary state. When nothing is running, keep the tasks, owners, dependencies, and latest evidence visible. Elapsed time alone must never trigger a crew start, an Inbox demand, or a First mate prompt to close the Voyage. A crew assignment can finish, or its PR can land, while the surrounding Voyage stays open. The owner can return and pick up a task at their own pace.

**Tasks for the owner.** The First mate can create a task for the owner and reviews crew suggestions before adding them. The same task appears in its Voyage, in My tasks on project Home, and on the dedicated My tasks page. When a plan step depends on the answer, the task links directly to that step. The owner, First mate, and crew can adjust urgency among Whenever, Soon, and Urgent. Raising urgency to Urgent creates an Inbox alert. A snoozed task stays visible in the Voyage and produces an Inbox reminder on the chosen day.

The owner can mark the task done. The First mate can also close it with a link to the answer. In the migration example, confirming the cutover date makes the already-approved scheduling step ready. The owner presses Start when ready to schedule. Who controls the start can vary by task and project. How that authority is configured remains open. If the owner dismisses a task that another step depends on, show the dependent step and ask what should happen to it.

For crew-led delivery, the First mate keeps Voyages in order and the Navigator breaks work into items with dependencies.
Crew work, handovers, and checks should be visible on the Voyage.
The workflow design has the Bosun review built items and the Surveyor prepare and run UAT cases.
Adding or dropping an item or changing what the person will see is a plan change that asks for a decision.
Use the project’s own deployment pipeline for UAT and retain the results on the Voyage, in the Sitting, and on each test case.
The owner signs off on UAT before landing under the project’s rules.

Before drafting, the owner and First mate agree what each step covers. The First mate proposes the plan checklist from the Voyage brief, using project defaults and recording Voyage-specific choices. Draft, check, and revise up to the project limit, with a Voyage override set before drafting. Checks are assistive. When one fails, show the draft and latest evidence. The First mate proposes a workaround where project rules allow it, or asks the owner how to proceed and records the decision. Keep a path to bring a plan forward for approval. A finding can become a dependency on the affected work, such as confirming the environment before UAT. This state needs design. Exercise the permitted workaround and the case where the First mate needs input to proceed.

The First mate proposes the full plan. Approval binds to that plan revision and starts eligible work once, in dependency order. Until crew work begins, show the approved revision and what is holding launch. Reopening the Voyage or repeating approval returns the same receipt. If a required project rule changes after proposal, recheck the revision against the current rules before kickoff. If the recheck raises a finding, show what changed and carry the workaround or owner decision into the proposal under the current rules. Group related plan changes into one proposal. Affected work waits during review and independent work continues. Each ready proposal creates an Inbox alert linked to the Voyage diff. The same revision appears on the Voyage and in the next Sitting if it remains open. Returning the proposal keeps affected work held while the First mate revises it. When the approved revision drops an unfinished item, stop the assignment and retain its last checkpoint and evidence links in a collapsed Dropped section on the Voyage and in the revision that removed the item. This state needs design. Exercise dropping an export helper while independent restore work continues, and verify that a result arriving late from the stopped assignment cannot advance the current plan.

For each plan change, the First mate decides which earlier evidence still applies based on the change and its dependencies. Show what carried forward, why it still applies, and where fresh checks are needed. Keep earlier sign-off receipts linked to their revisions and evidence. The Voyage diff shows what changes, what was already signed off or landed, and what needs a new decision.

Exercise a change to Restore local draft after its earlier revision landed, while Reconnect remains held. Carry forward an unaffected check and request fresh UAT for the changed restore behavior. Show the landed result and earlier sign-off in the diff. The Sitting shows the new evidence under its revision and links to the earlier receipt.

The First mate handles crew substitutions allowed by project rules. The owner decides changes to a project rule or a named commitment in the approved plan. Keep the assignment history visible.

Claude, Codex, and other harnesses use the same bounded execution loop through harness-specific adapters. When work changes harnesses, give the receiving harness the approved objective and plan revision, latest checkpoint, stop limits, and links to the work and evidence. Keep each attempt visible on the same assignment. The First mate can authorize retries within the project allowance. The owner decides on additional retries once that allowance runs out. A crew decision shows the blocked outcome, latest evidence, and proposed next action together. When an assignment reaches its limit and needs an owner decision, show the same decision in Inbox, on the Voyage, and in the next Sitting while it remains open. Resolving it from any surface updates the other two.

The fixture should show the checklist and effective limit, a draft that exhausts the limit, the kickoff receipt, and a grouped proposal available from all three surfaces. Show the affected work on hold beside the independent work that continues. Exercise returning the proposal and switching harnesses with a failed check still visible in the handoff record. When a harness ends its turn with authorized work still runnable, resume once from the saved checkpoint within the same execution limit. Exercise a replayed turn-end event, an owner decision stop, and a limit stop. Restart while an approved Voyage is pending crew, replay approval from another device, then verify one kickoff when a slot opens. Run the same failed check under two project allowances to show a First mate retry and an owner decision. The kickoff fixture starts with the brief and repo context, then opens the First mate thread alongside scope, checks, and UAT decisions. Approval starts the simulated crew exactly once and carries the approved revision, repo scope, draft limit, and UAT choice into the running Voyage receipt. Request changes withdraws the approval action until the First mate proposes the next fixture revision. A held staging check waits while independent fixture work runs. Confirming staging resumes that check while preserving the approved plan’s original hold decision. New details appear at the bottom of the planning thread, and the running Voyage keeps the active crew bar alongside its plan steps and First mate receipt.

The Mac preview connects first run through the final Sitting. Follow Setup Sitting into First Voyage, talk with the First mate, approve the plan, run the fixture pull request check, and open the decision from Sittings or Inbox. The final decision and scoped First mate discussion use `sitting_review_decisions.html` from the December 7 design handoff, with one agenda item for this fixture. Press 1 or 2 to choose and Command-Return to record the current decision. The fixture records the approved revision and the chosen outcome for this session.

To review a running change, choose **Propose a UAT plan change** on a Voyage before the fixture pull request check passes. Open the proposal from Voyage, Inbox, or Sittings. Returning it keeps Surveyor held while Carpenter continues. The revised proposal keeps the prior approval accessible and requires a fresh UAT run. Approval resumes the affected work. The revised outcome reaches the same final Sitting after the fixture check passes. This state uses Chartroom components and the approved working model. No matching Stitch export for the running change was available. Capture it with `kickoff-change`, `kickoff-change-inbox`, and `kickoff-change-sittings`; capture the final Sitting with `kickoff-final-review`.

Source: [Voyage plans, work delivery and Skiffs, revision 18](VOYAGE-DISCOVERY-HANDOFF.md).

A Sitting collects one project’s items in Voyage order.
The saved design starts with three built items, or one built item waiting an hour, subject to quiet hours.
The final Sitting links each approved outcome to the delivered work, Bosun review, and applicable Surveyor UAT.
Sign-off releases independently approved work when its dependencies and project landing rules allow it. Open outcomes and work that depends on them stay held. Show the reason beside each held outcome. The hold treatment needs a design.
Exercise partial release with one independent outcome approved, one failing UAT, and a third held by that failure. After new evidence resolves the failure, show the remaining decisions and the receipt tied to the plan revision and evidence.
An item should carry the evidence, question, and outcome the user needs to act from Mac or Pocket.
The first Voyage Mac fixture simulates parts of this loop and is a reference for testing the transitions.

Sources: [Crew](armada://artifact/651ff4a5b6ec3880131be6cd7fd75aa3), [Voyages](armada://artifact/385eefa8972d7978b9c40b1107188a7f), [Sittings](armada://artifact/40e45d2f46202a8d86b4c5d9adb11b76).

In the connected Mac fixture, Crew and Voyage use the same Post rows and assignment state. A Post links to its source Voyage. When the simulated crew finishes, Pull requests shows the failing check and a link to its log, also searchable in Artifacts. Retry appends a passing attempt to the log. The fixture opens the Sitting and sends an Inbox alert after that required check passes. The reviewed Sitting remains accessible as a receipt. Mark it read or unread, open the source Sitting, and use history to return to the same Inbox state. These values are held in the fixture session.

## Lookout review before a pull request

Source is the five-round *Lookout early risk review* quiz. The default Lookout rules flag changes to **APIs, databases, other contracts, and user experience** for thorough review. Projects can override individual risk categories, file patterns, and review expectations. They inherit the remaining defaults. Project Settings shows the effective rules and which values are inherited.

- **Planning.** Check the proposed scope and affected boundaries against the effective rules. Flag expected changes and record the review in the Voyage plan.
- **During work.** Start review as soon as a changed file matches a risk rule. Show the matched rule and changed paths on the Voyage while Lookout reviews.
- **At work checkpoints and before opening a PR.** Review the cumulative diff, including risks that file patterns missed. Repeated matches for the same risk add evidence to one finding.
- **When a PR opens.** Run the configured review checks as another chance to catch issues.

When review completes, the Voyage leads with what changed, why it matters, and the First mate’s recommendation. The rule, files, and evidence stay available from the finding. The named project reviewer can recommend a decision. The owner discusses it with the First mate and decides whether to proceed or change course.

When the finding needs a decision, link to it from an Inbox alert and include the same decision in the next Sitting while it remains open. Resolve it across the Voyage, Inbox, and Sitting together. A draft PR may open with an unresolved finding linked in Armada. Keep the finding and discussion in Armada. A draft with a confirmed finding can be marked ready after the owner decides to proceed. If the risky change is edited, keep the existing approval unless Lookout finds a new risk. If the owner changes course, hold affected work, let independent work continue, and have the First mate propose a plan revision.

The Mac fixture should show an expected API change at planning, a migration matched during work, and a contract change caught by a checkpoint review without a file-pattern match. Show the reviewing state, a completed finding with evidence, a repeated match adding evidence, and the shared decision across all three surfaces. Exercise opening a draft with an open finding, marking it ready after approval, retaining approval through a later edit without a new risk, and holding affected work on a change of course. Fleet implementation stays paused.

## Right-click inspector

The December 8 `right_click_element_inspector.html` export (SHA-256 `0e6f35186a28f676f7317a3cf1a1ef782388f8431d13fac30ed1ffd18020a137`) defines the toolbar. Home blocks show Text, Tokens, Size, Place, Visible, and Report, with the label, theme, size and slot controls grouped below. The gold selection carries the block ID and size. Changes preview in the fixture, Apply saves them, and an outside click or Escape dismisses the inspector and restores the previous layout and text. The Full action uses the full-width Home row. Split into columns moves the block into or between the existing columns.

Other reportable controls, such as Add existing in onboarding, use the same toolbar and selection outline with Report as their available action. The native test opens both variants, exercises dismissal, and verifies Home placement, text preview, Apply, and report targeting. Visual review compared the actual Home and Repositories states at 1440 × 1024 and checked an aligned inspector crop against the export. Report submission stays on fixtures.

## Fleet architecture ruling

Source: [Voyage plans, work delivery and Skiffs, revision 18](VOYAGE-DISCOVERY-HANDOFF.md).

Armada and Armada Classic run independent Fleet daemons. Each has its own workflow state, agents, slot pool, API contract, and command binary. Both link shared Rust code for harnesses, tools, and worktrees.

A shared service coordinates CPU, memory, and disk usage on the machine. Each Fleet daemon controls its own agent launches and slots. Workflow histories stay separate and can link to each other when needed.

When the capacity service is unavailable, active work continues and expensive background starts queue. For a direct start, offer the owner a choice to wait or start if a local safety check passes. Favor direct requests and ask the owner which goes first when two of their requests compete. Show holds on affected assignments, inside the affected Voyage or Skiff, and in machine status. Resume eligible queued work automatically when capacity returns.

In Armada, pressing Cleanup immediately runs the safe pass. Show what it freed, why it kept each remaining item, and actions that can make the item safe to reclaim. Use the permissions and evidence required by each underlying action. In Classic, Vitals Cleanup prunes unused objects and can drop eligible build output under policy. Automatic maintenance releases free slots separately.

The first boundary fixture restarts Armada Fleet during an approved Voyage kickoff, then replays the approval. Verify that Armada creates exactly one assignment and the Classic Job continues in its existing slot throughout.

In the capacity fixture, first show a Classic Job using the available machine capacity and an Armada start waiting for it. Then stop the capacity service during an approved assignment. Queue a background start and exercise all three direct Skiff states: safety check fails, safety check passes and the Skiff starts, or the owner chooses to wait. Restore capacity and verify eligible work resumes automatically and a direct start is recorded once. Simulate disk pressure, reclaim eligible build output, report bytes freed, and explain why active and unpushed checkouts were kept. Offer permitted actions to make them safe.

The rollout must also demonstrate Armada can launch and recover a Voyage assignment with Classic stopped. The two-daemon and capacity surfaces need design. Fleet implementation remains paused.

## Skiffs

A Skiff is an agent session. The First mate operates at Voyage level. A Skiff can stand alone or link to a Voyage and the item or question that prompted it. A linked Skiff starts with the originating item and its linked evidence. It shows one link to the Voyage with the source item named. The link treatment needs a design. The owner can explicitly share a finding or artifact from the Skiff conversation or a result action. That evidence remains accessible after the session ends. Work outside the approved Voyage scope goes through a separate First mate plan proposal.

In the connected fixture, open a standalone Skiff from the rail or open a linked investigation from the failed pull request check. Send a message, share the simulated finding, then end the session. The Voyage shows the shared finding with links to the session and check log. This fixture holds one active Voyage and one session of each kind in the window.

Source: [Voyage plans, work delivery and Skiffs, revision 18](VOYAGE-DISCOVERY-HANDOFF.md).

## Documents, design, and plugins

The Mac Files fixture is a local browser for sample project documents. Filter by filename or page title, select a preview, and open the source page from that preview. The file and the project tree resolve the same page ID. Returning from the page restores the selected preview and the search text in the same window.

A document has a title, kind, and ordered blocks with stable IDs.
Preserve a note’s target across revisions and let the crew change a single block in place.
The saved design covers prose with inline formatting, code, data, images and diagrams, layout containers, asks, and app cards backed by references.
Keep the shared component catalogue able to show variants, themes, states, and where components are used.
Use the new Mac app’s shared native components and the interchange spec for shared component data.

The earlier plugin design uses an MCP server and a manifest.
The server supplies tools and resolves declarative blocks.
The app renders those blocks and sends registered actions and state back to the plugin for updates.
The expression model for local block state and the way plugins are shared across Macs were left open.
Use this artifact to inform the plugin interface before choosing a runtime or committing to a manifest format.

Sources: [A better way of working in Armada](armada://artifact/3acfef378e28f230c77ba1ab514a1dad), [Sample living document](armada://artifact/f99b3059cdb5d963b90a6cd8d0cce165).

## Finding prior work

A Voyage can ask what happened to a document or decision made elsewhere in the project.
The new Fleet search tools should find the original artifact by topic, return its stable link, and let the agent read enough revision history to explain where the work landed.
The search contract is in [Armada Mac foundations](FOUNDATIONS.md#project-search-for-people-and-agents).
Verify it with a page from closed work, such as the Setup handoff linked above.

## Customization and key decisions

Customizations apply across the app by default and a project may override them.
The saved answers cover named layouts, per-value reset, layout version history, typography by role, module density overrides, and Pocket sharing words, colors, and type while keeping its own layout.
Apply the later live-page decision when exposing these controls on Home and Voyage.
Make app settings searchable by place and provide an in-place route to the relevant control.

Keep the same default key for the same operation everywhere.
When an app shortcut conflicts with a place shortcut, the current place wins.
Text fields accept plain typing and only handle shortcuts explicitly applicable to them.
Show bindings in tooltips, in a key sheet per place, and through badges while holding ⌘.
Allow rebinding from the element and show conflicts with an offer to swap.
Record macros, let the user edit the resulting operation list, and run it against the current selection.
Use the new app’s own bindings.

Sources: [What else is customisable](armada://artifact/bb82d825e543d6586205fe71f1b89758), [Keys and macros in the new app](armada://artifact/9b052f5cdb1e3ec5b0dedaaae1309e95).
