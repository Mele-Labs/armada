# Stitch handoff for Armada engineering

Source is the designer’s December 8, 2026 `engineering_handoff_codex_claude.md` attachment, SHA-256 `a0885bbcf91049869e4a43374d712cfc3d2a7dcc0d5a3abd2d3d022ff5825ec1`. This page is a reference map. Product rulings live in the [working model](../WORKING-MODEL.md) and the screen handoffs.

## Build from an approved design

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
