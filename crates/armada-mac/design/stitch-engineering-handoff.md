# Armada — Engineering Handoff (Codex & Claude)

This package contains the complete **Armada — Maritime Command** design system, reusable component kit, interactive pattern blocks, and desktop + Pocket mobile HTML prototypes.

## 1. Source of Truth Files

- **`DESIGN.md`**: Full visual language, color/typography/spacing/motion tokens, voice rules, and pattern specs (Graphs & Diagrams, Notification System, In-Place Customization).
- **`tailwind.config.js`**: Exact Tailwind theme configuration generated from `DESIGN.md`. Always use its named semantic tokens (`bg-surface`, `bg-surface-container`, `text-on-surface`, `bg-primary`, etc.) rather than raw hex codes or default Tailwind palette colors.
- **`components/*.html`**: Canonical HTML sticker sheets for `badge`, `button`, `card`, and `tabs`.
- **`images/`**: Flagship Formation logo (`armada_logo_flagship.jpg`), crew portraits (`crew_*.jpg`), Voyage artwork (`voyage_*.jpg`), and architectural plan visuals (`plan_*.jpg`).

## 2. Desktop & Pocket Mobile Screens

- **Core Workspace**: `Home.html` (+ `HomeCustomizable.html` showing always-live Notion-style block gutters and column splitters), `Voyages.html`, `OfflineRecovery.html`, `Sitting.html`, `CrewPost.html`, `Inbox.html` (with live toast overlay).
- **Plugins & Pull Requests**: `Plugins.html`, `PluginConfigure.html`, `PullRequests.html` (stacked voyage merge order, My PRs, Team PRs).
- **Voyage Plans, Alignment & Playback**: `VoyagePlanApp.html`, `VoyagePlanGraphQL.html`, `VoyageAlignmentSplit.html` (chosen split workbench layout), `VoyageAlignmentQuiz.html`, `VoyagePlayback.html`.
- **Pocket Mobile Companions**: `PocketHome.html`, `PocketVoyages.html`, `PocketOfflineRecovery.html`, `PocketSitting.html`, `PocketCrewPost.html`, `PocketInbox.html`, `PocketPlugins.html`, `PocketPullRequests.html`, `PocketVoyageQuiz.html`, `PocketVoyagePlayback.html`.

## 3. Interaction & Pattern Blocks (`html/`)

- **`html/GraphDiagramPattern.html`**: Metric comparison bars with target threshold, time-series telemetry with dashed gridlines, and branching node-and-edge SVG architecture diagrams.
- **`html/NotificationSystem.html`**: Alert, Error (with inline debug trace, **Copy debug info**, and **Fix with Carpenter**), and Warning notifications mapped 1:1 to Inbox triage rows.
- **`html/RightClickInspector.html`**: Universal right-click element inspector toolbar (`Text`, `Tokens`, `Size`, `Place`, `Visible`, `Report`).

## 4. Suggested Prompt for Codex / Claude

> "Read `DESIGN.md`, `tailwind.config.js`, and `docs/HANDOFF.md` first. Implement the Armada Mac + Pocket UI in our app using the exact Maritime Command dark-mode tokens, `232px` persistent left rail, `Mona Sans` / `Commissioner` / `Fragment Mono` type scale, and the HTML reference screens in `screens/` and `html/`."
