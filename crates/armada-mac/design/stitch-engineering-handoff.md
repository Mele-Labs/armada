# Stitch handoff for Armada engineering

Source is the designer’s December 8, 2026 `engineering_handoff_codex_claude.md` attachment, SHA-256 `a0885bbcf91049869e4a43374d712cfc3d2a7dcc0d5a3abd2d3d022ff5825ec1`. This page is a reference map. Product rulings live in the [working model](../WORKING-MODEL.md) and the screen handoffs.

## Current design handoff

The [version 3 engineering-to-design brief](engineering-handoff-v3/START-HERE.md) inventories the implemented native surfaces, approved product decisions and open design questions against a pinned source revision.

Before finalizing the library, agree on the [runtime theme architecture and minimum proof](../../../docs/contracts/runtime-themes.md). Supply semantic art states, fallback posters and token roles for each representative composition.

Complete the spatial interaction system first. Then audit the reusable library against the capabilities below. The consolidated board's approved revisions will govern appearance. Chartroom is retired. The dated exports, historical approvals and native screenshots establish prior behavior and provide comparison evidence.

### Spatial interaction rules to specify

| Interaction | What engineering needs from the approved reference |
| --- | --- |
| Move a block or reorder navigation | Show handle discovery, pickup, eligible slots, insertion between neighbors, an invalid target, drop and cancel. Specify keyboard movement and the resulting focus, order and persisted layout. |
| Resize a rail or block | Show edge and corner hit areas, horizontal and vertical bounds, and behavior as neighboring content reflows. Include keyboard adjustment, reset and a narrow composition. |
| Inspect a part | Show the selected part, anchor, editable properties and source. Specify context-click and keyboard entry, click-away, Escape and focus restoration. The overlay owns input over its bounds. |
| Change a block | Specify accepted child kinds, editable fields, available operations and outcomes. Preserve identity across moves so links, focus and settings survive rearrangement. |

### Reusable component coverage audit

These are candidate families to check against the library. Record an existing component and evidence, a missing state or behavior, or a genuinely missing family. If existing components cover the behavior, record a composition example. Request a screen-level exploration only for an unresolved navigation or composition decision, and name that decision.

| Capability | Reusable parts or states to look for | Behavior to demonstrate |
| --- | --- | --- |
| Live results | Activity feed, progress row, event boundary, new-results affordance | Results arrive incrementally. Reading an older message preserves position. Reconnect catches up once in order and resumes live updates. |
| Inline images | Message attachment, caption, thumbnail, full-size viewer, unavailable state | Inspect an image at readable size, dismiss to the same message, reopen it on a second device after the session ends. |
| Durable resource links | Named resource reference, paragraph anchor, reviewed revision, current revision | Rename or move a resource and open the original link. From a receipt, open the reviewed revision and navigate to current. |
| Persistent evidence | Evidence card, provenance, revision, open and save actions | Follow an outcome to its exact evidence after a crew session or Voyage closes. Surface retrieval status when the host is offline. |
| Catch-up summaries | Last-read boundary, summary, links to decisions, work and evidence | Open current state first and ask what changed since leaving. Trace each material change to its source. A quiet week can have no changes. |
| Human tasks and dependencies | Task row, owner, urgency, snooze, dependency link and ready state | Show one task on Home, My tasks and its Voyage. Completing it updates the dependent step according to its start authority. |

**Plugin coverage exercise.** In the New Armada redesign Voyage, receive two revisions of a rail design through the same Stitch review request. Verify one Inbox item with both revisions, inspect either revision, and reply in the Voyage. Import from ⌘K or Add into the same Voyage page tree. Exercise a custom resource view, its Armada inspector actions and the live block, card and link presentations. Verify a receipt still opens its evidence after disabling the plugin and an unreadable block offers repair in place after an update. These are shared component states to cover in the audit. [Plugin decisions](../FOUNDATIONS.md#plugins)

### Representative compositions and acceptance

Use one workspace shell and the same registered families in all three exercises. **Organizing work:** arrange a block, add a human task and return to it with zero agents running. **Active execution:** keep the task and evidence in context as results and an inline image arrive. **Returning after a quiet week:** recover the saved arrangement, find the open task and inspect a previous decision or its evidence. A fresh migration screen for each exercise would leave reuse untested.

For a new composition, start from the user's intent and select component kinds, accepted slots and operations from the library. Populate a named fixture, render at wide and narrow sizes, then verify pointer, keyboard, accessibility and reduced-motion behavior. Compare against approved part references and the nearest representative composition. Record any uncovered requirement before introducing a component variant.

For each approved reference, record its scope, board or artifact ID, exact revision, stable link, and an accessible copy of its artwork or screenshot. Keep approval of an earlier fixture scoped to that fixture. Put screenshots inline alongside the interaction they illustrate. Pair the reference with the existing [interchange v1 contract](../../../docs/contracts/component-interchange.md) and [edited Voyage row example](fixtures/voyage-row/edited.json). Document part identity, slots, semantic tokens, focus and operations there. The audit table is a review aid, not a serialization format.

## Historical December 8 implementation procedure

1. Read [Chartroom](../../../docs/contracts/design-system/maritime-command.md), the [component interchange contract](../../../docs/contracts/component-interchange.md), and the [Mac foundations](../FOUNDATIONS.md). Pin the exact approved export and state from the screen handoff. The designer’s package names identify references. Inclusion in the package does not confer approval or set the build order.
2. Match the approved layout, hierarchy, controls, grouping, states, and interactions. Use native GPUI and shared Chartroom components. Preserve semantic tokens, surface stepping, typography, spacing, radii, and motion. Use `DESIGN.md` and `tailwind.config.js` in the export to look up design values. Map those values into the native token catalogue in `packages/tokens`. The HTML and Tailwind styles are browser references.
3. Bind labels, lists, counts, status, and actions to typed app state. Source shipped labels from the words catalogue. Use explicit fixture state and fixture operations until live capabilities are authorized. Capture meaningful empty, loading, error, and long-content cases when they apply. Simulated browser timers, sample values, and prototype-only controls do not define runtime behavior.
4. Run the [required UX review](../FOUNDATIONS.md#required-ux-review). Compare the screen’s control inventory on every affected native route and state before measuring geometry. Keep matched captures and regional diffs. Run independent visual and interaction reviews before staging.

## Locate the reference

For current first-run and kickoff work, use the two exact Stitch 4 exports named in the [Mac working model](../WORKING-MODEL.md#project-setup-and-settings).

Names in this table are from the designer’s package. Individual Stitch exports can use a different filename or a folder containing `code.html`. The screen handoff identifies the actual revision. On the owner’s Mac the earlier export sets are under `~/Development/armada-design-reference/` in `stitch-handoff-2026-12-07/`, `stitch-home-2026-12-07/`, and `stitch-onboarding-2026-12-07/`. Later revisions may be in the Job’s attachments. Use the named handoff to locate the approved revision before building from an archive.

| Area | Designer references | What to look for |
|---|---|---|
| Shared components and assets | `components/*.html`, `images/`, `html/CrewAvatars.html` | Badges, buttons, cards, tabs, Flagship Formation, the six crew portraits, Voyage art, and plan art. |
| Workspace | `Home.html`, `HomeDragging.html`, `Voyages.html`, `OfflineRecovery.html`, `Sitting.html`, `CrewPost.html`, `Inbox.html`, `UpdateApp.html` | Always-live block gutters and column splitters, valid drop gaps, channel-gated lower-rail update card, main status popover, and Menu. |
| First Voyage and plan changes | `StartVoyageFlow.html`, `StartVoyageProposal.html`, `StartVoyageRunningChange.html` | Composer with detected repo context, First mate conversation, check finding, returned revision diff, rule recheck, approval receipt, pending Fleet lease, and held versus continuing work. Use the working model for behavior. |
| First run and settings | `OnboardingFlow.html`, `ProjectSettings.html` | Repo and folder review, the Setup Sitting for Keychain credentials, Unchecked state, UAT and landing confirmation, back and forward history with `⌘[` and `⌘]`, Reduce Motion, effective settings and per-repo overrides. |
| Plugins and reviews | `Plugins.html`, `PluginConfigure.html`, `PullRequests.html`, `PullRequestDetail.html` | Plugin configuration, review list, and PR detail. |
| Plans, alignment and playback | `VoyagePlanApp.html`, `VoyagePlanGraphQL.html`, `VoyageAlignmentSplit.html`, `VoyageAlignmentQuiz.html`, `VoyagePlayback.html` | Plan examples, split alignment workbench, quiz, and playback. |
| Pocket | `PocketHome.html`, `PocketVoyages.html`, `PocketOfflineRecovery.html`, `PocketSitting.html`, `PocketCrewPost.html`, `PocketInbox.html`, `PocketPlugins.html`, `PocketPullRequests.html`, `PocketVoyageQuiz.html`, `PocketVoyagePlayback.html` | Companion layouts. Use the Pocket reference for the Pocket surface. |

## Cross-screen patterns

- **Notifications.** `html/NotificationSystem.html` pairs Alert, Error, and Warning with their Inbox triage rows. Preserve the same notification identity and source link from toast to Inbox. Use the reference’s inset primary ring treatment in place of a left-edge border. The expanded error shows a debug trace, Copy debug info, and Fix with Carpenter where supported by the reporting rules. Exercise arrival through the asynchronous app fixture event path.
- **In-place customization.** `html/RightClickInspector.html` specifies Text, Tokens, Size, Place, Visible, and Report in that order. Compare the toolbar, selected element, and attached controls as one interaction. The [working model](../WORKING-MODEL.md#right-click-inspector) records which parts are wired and how Apply and dismissal behave.
- **Boot, loading, and activity.** `html/LoadingAnimations.html` and `html/MotionInteractions.html` cover nautical boot, spinners and shimmer, tool-call activity, control transitions, graphs, and the Signal-Lamp & Harbor-Ripple crew drafting indicator. Drive activity from the corresponding state and verify Reduce Motion. Use the Chartroom corner rules for flush media.
- **Graphs.** `html/GraphDiagramPattern.html` and `html/GraphGalleryMore.html` show metric comparisons, time-series telemetry, branching diagrams, stacked areas, radial gauges, and heatmaps. Use the board that fits the data the screen actually shows.

## First-run defaults the design leaves open

The designer flags whether fresh projects enable Voyages and Sittings automatically, whether fresh installs start in Ship or Plain language, and whether an Unchecked repo can auto-land or needs human sign-off. Use the effective settings and recorded product decisions for these defaults. An example switch or policy in the fixture does not settle the question.

## Pull requests and Offline recovery reference dock

The three December 8 attachments for the native fixture pass are pinned below.
They belong to the Armada Mac job's attachments and should be used together
with the Home and lower-rail revisions cited separately in the working model.

| Stitch export | SHA-256 | Native capture stage |
|---|---|---|
| `pull_requests.html` | `e4332910af3cd32181ba7b1ca35325b836a629471b6fda44de228c1106df2976` | `audit-triage-fixture` |
| `pull_request_detail_422_window_tree_focus_ring.html` | `350e7000e8ecd743e71aa1eecb3d025f0a5063e459eac78f2c66340d3fd1c75d` | `audit-pr-422-fixture` |
| `explore_b_side_by_side_reference_dock.html` | `25e87f18f22a28acb54bc2ffb0c6f63b3f6e42945f6ae3ab3f2828045380409d` | `audit-voyage-dock`, `audit-voyage-dock-open` |

The PR triage fixture runs locally with PR #422 and the seven other records
in the supplied design. The connected kickoff continues to use its own PR
and failure state. Offline recovery has its own entry in Voyages and keeps
its blocks and decisions separate from the ongoing kickoff fixture.
Project documents use the shared block document type and validator. Their
drafts stay in the current window for this experiment.

Visual review remains open. Captures and regional diffs at 1440 × 1024 with
2× scale are in the held slot under
`.armada/navigation-fit/dec9-stitch-final/`. The triage row actions and merge
stack, the PR file walkthrough and review tools, and the Voyage gutters,
thread composer, and dock reference detail still differ from Stitch. Reuse
the pinned exports and check corresponding closed and open states before
offering these screens. The older Home reference shows the previous rail
footer and is unsuitable for approving the latest footer and interaction
states.

## Stitch export 5 and the workspace layout pass

The current reference archive is `stitch_armada_ai_workspace_ui(5).zip` in
`~/Development/armada-design-reference`, SHA-256
`35094eafcebe9a9376ad03ba370a1d5a6fffc5bafaba387a31b72f3556288218`.
Use `home`, `voyages`, `sitting_review_decisions`,
`crew_post_first_mate`, and `pull_requests` within the archive. Crew and
the Sittings queue have no standalone screen in this export. The owner
authorized extrapolating those pages from the shared visual hierarchy.
The current fixture has one connected Sitting and only three assignable
posts, so its states cannot exercise a multi-item agenda or the full roster.

Sitting review deliberately places the agenda, evidence and decision, and
First mate discussion in separate columns on wide windows. The discussion
has its own scroll region above the reply field. Small windows retain the agenda and switch between Review item and
Discussion without dropping a draft. Compare the content and controls against
the decision screen while allowing for the changed column arrangement.

Capture pairs and comparator results are local in
`.armada/navigation-fit/stitch-5/` and `.armada/navigation-fit/stitch-5-refined/`.
The first comparison and independent reviews found clipping in the Voyage
summary, Sitting discussion and PR search, plus mismatches in gallery
artwork, fixture inventory, and review tools. Recheck these with the actual
state in the app. The work is an exploratory pass and has no parity sign-off.

The follow-up adds a narrow Sitting split between Review item and Discussion.
The same draft state is used in both sizes, and the wide view retains its
separate agenda, decision, and thread panes. The Crew roster presents all
six posts, while the connected execution fixture still runs only First mate,
Carpenter, and Surveyor. PR #422 has local changeset expansion, review-tool
selection, a review decision, and a resolvable thread.

The Voyages archive points to remote artwork URLs that return a Google
sign-in page when fetched outside Stitch. Keep that source constraint in the
visual review. A native card with valid metadata and no artwork still differs
from the illustrated export.

Follow-up captures are under `.armada/navigation-fit/stitch-5-followup/`.
The narrow discussion capture uses a 620-point window and exercises the
shared rail, narrowed title, discussion tab, and local reply field.

The PR queue now keeps the connected Voyage card above the fixture triage
queue so a running Voyage uses the same Pull Requests destination. Review
filters show counts, the repository filter uses the shared dropdown, and
the connected PR detail has a named source link and a Pull Requests
breadcrumb. Crew Post uses work counts derived from the current fixture
assignment, alongside its assignments and Brief/Ways. The PR queue and
Crew Post comparison runs are under `.armada/navigation-fit/stitch-5-queue-post/`.
