# Chartroom: the new app's design contract

> **New Armada visual direction.** Chartroom is retired.
> Nick is commissioning a new visual system.
> Earlier Stitch references and Chartroom-specific instructions below describe the prior prototype.
> For new visual work, use the replacement screen revision once approved.
> Product behavior, reusable components, accessibility and UX review still apply.

**Kind:** contract. **Governs:** every screen of the new Armada app
(`crates/armada-mac`) and the new Pocket design. **Supersedes:** every earlier
design ruling for these apps.

The Stitch exports use the original design name, Maritime Command.

## The owner's rulings, 7 Dec 2026

| Ruling | What it settles |
|---|---|
| This contract is the new direction | Every earlier design ruling for the new app is dropped, including sentence case everywhere (9 Nov) and no one-sided stripes (19 Nov). Where this page and an older page under `design-system/` disagree, this page wins for the new app. Classic keeps the older pages. |
| App icon is Flagship Formation | It replaces Dawn Fleet (#4427) in the Dock and the window's switcher. The painting still has to be redrawn as an icon set that reads at 16 px. |
| Pages are always live | Home and Voyage pages edit in place with block gutters on hover. There is no Customise mode. |
| Debug and App cleanup | One Carpenter session works the report queue in order. Feature requests become ideas or Voyage items for a Sitting. Still open: where Debug is found on Mac and Pocket, where he reviews reports he sent, and the report bundle. See `crates/armada-mac/design/armada-ui-handoff.html`. |

Behaviour rulings that are not about the look still stand: every value is a
setting, keys by place, the block playground, and every act is an operation.

## Where an agent starts

1. This page.
2. The [component interchange contract](../component-interchange.md).
3. `crates/armada-mac/design/armada-ui-handoff.html` and
   `armada-ui-decisions.html`, then the approved Stitch export. The [engineering handoff](../../../crates/armada-mac/design/stitch-engineering-handoff.md) maps designer filenames to screens and patterns.

Tokens go into `packages/tokens`, not a Tailwind config. Chartroom is
the default dark theme in the catalogue; the other themes stay.

For every new or changed Mac UI, follow the [required UX review](../../../crates/armada-mac/FOUNDATIONS.md#required-ux-review) with matched captures, the screenshot comparator, and independent UX reviewers.

## Rounded media surfaces on Mac

GPUI's `rounded(radius)` shapes an element's own paint.
Its `overflow_hidden()` clips descendants to a rectangle.
Images, video, and animated layers that reach the edge of a rounded surface must use corner treatment for the visible content as well as for the parent.

Use `rounded_media_frame` from `armada_mac_ui::chartroom` for flush media panels over a solid, opaque backdrop.
It paints the four corner cutouts and the outline after the media, using the same radius token.
For a translucent or changing backdrop, use media with rounded alpha at the final frame size, or keep the media inset clear of the corners.
A fill inside a rounded progress track must round its own visible ends.

Check all four corners in a rendered screenshot.
For animation, check the opening, middle, and final frames with artwork visible.
The outside of each corner should match the backdrop and the outline should remain continuous.

## Overview

Armada is a Mac and Pocket workspace for running software projects with an AI crew.
The visual language balances **technical precision** with **tactile warmth and character**: deep maritime slate surfaces with visible stepped depth, strong geometric-grotesque typography, a single high-contrast amber beacon accent for primary actions, and generous breathing room for illustrated crew portraits, Voyage paintings, and working glyphs.

The interface avoids heavy chrome and stacked borders.
Hierarchy comes from tonal surface stepping, crisp 1px low-contrast hairlines (`outline-variant`), and unmistakable state pills.
Artifacts inside threads sit borderless on the canvas, revealing their actions only on hover.

## Brand & Logo

The primary Armada mark is **Flagship Formation**: vessels sailing in formation on a carved deep slate tile (`crates/armada-mac/design/flagship-formation.jpeg`).

- **App Icon & Sidebar Switcher (`28px`+)**: Use the **Flagship Formation** tile (`crates/armada-mac/design/flagship-formation.jpeg`) with `10px` (`md`) rounded corners in the Mac Dock and the top-left workspace switcher.

![Armada — Flagship Formation App Icon](../../../crates/armada-mac/design/flagship-formation.jpeg)

## Colors

The palette pairs cool, deep maritime slate neutrals with a single high-contrast **Beacon Amber** primary accent (`#E5A93C` / `#FFC665`) reserved for primary actions (`Open sitting`, `New Voyage`, `Review decision`).
Semantic status colors (`Landed`, `Building`, `Needs decision`, `Ready`, `Failed`, `Held`) are distinct at a glance and paired with surface tints and icons/dots so color is never the sole signal.

```yaml
colors:
  primary: "#E5A93C"
  on-primary: "#281900"
  primary-container: "#3B2D14"
  on-primary-container: "#FFD992"
  secondary: "#79B8FE"
  on-secondary: "#001D36"
  secondary-container: "#182B3E"
  on-secondary-container: "#B9DBFF"
  tertiary: "#A89BFF"
  on-tertiary: "#160E47"
  error: "#FF7B72"
  on-error: "#410002"
  error-container: "#3A1718"
  on-error-container: "#FFB4AB"
  success: "#4ADE80"
  on-success: "#042912"
  success-container: "#122B20"
  on-success-container: "#86EFAC"
  warning: "#F59E0B"
  on-warning: "#281900"
  warning-container: "#332611"
  on-warning-container: "#FCD34D"
  background: "#0D1117"
  on-background: "#E8EEF5"
  surface: "#11161D"
  surface-dim: "#0B0F14"
  surface-bright: "#262F3B"
  surface-container-lowest: "#0D1117"
  surface-container-low: "#151B23"
  surface-container: "#1B222C"
  surface-container-high: "#222B37"
  surface-container-highest: "#2B3544"
  on-surface: "#E8EEF5"
  on-surface-variant: "#94A3B8"
  outline: "#64748B"
  outline-variant: "#26303D"
  shadow: "#000000"
  scrim: "#000000"
```

## Typography

Armada pairs **Mona Sans** for strong, confident page titles and card headings with **Commissioner** for crisp, readable UI copy and descriptions, and **Fragment Mono** for keyboard shortcuts (`⌘K`), dates, tabular metrics, and system metadata.

```yaml
typography:
  display-lg:
    fontFamily: "Mona Sans"
    fontSize: 36px
    fontWeight: 700
    lineHeight: 42px
    letterSpacing: -0.75px
  display-lg-mobile:
    fontFamily: "Mona Sans"
    fontSize: 28px
    fontWeight: 700
    lineHeight: 34px
    letterSpacing: -0.5px
  headline-lg:
    fontFamily: "Mona Sans"
    fontSize: 28px
    fontWeight: 700
    lineHeight: 34px
    letterSpacing: -0.5px
  headline-md:
    fontFamily: "Mona Sans"
    fontSize: 20px
    fontWeight: 600
    lineHeight: 26px
    letterSpacing: -0.25px
  title-md:
    fontFamily: "Mona Sans"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 22px
    letterSpacing: -0.1px
  title-sm:
    fontFamily: "Mona Sans"
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0px
  body-md:
    fontFamily: "Commissioner"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 21px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Commissioner"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 19px
    letterSpacing: 0px
  label-lg:
    fontFamily: "Commissioner"
    fontSize: 13px
    fontWeight: 600
    lineHeight: 18px
    letterSpacing: 0px
  label-sm:
    fontFamily: "Commissioner"
    fontSize: 11px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 0.4px
  mono-sm:
    fontFamily: "Fragment Mono"
    fontSize: 11px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0.2px
```

## Layout & Spacing

The Mac desktop shell uses a **persistent 232px left navigation rail** (`surface-dim`) paired with a **fluid main content workspace** (`surface`) with consistent `32px` horizontal padding, `28px` vertical header rhythm, and a `max-w-7xl` content cap so wide monitors stay scannable.
Every sibling page shares the same top header anatomy: optional eyebrow/breadcrumb above a strong `headline-lg` title, a single-line subtitle on the left, and a consistent right-aligned action/control slot.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 12px
  gutter-lg: 16px
  gutter-xl: 24px
  section: 32px
  page-margin: 32px
```

## Elevation & Depth

Depth is achieved through **tonal surface stepping** (`surface-dim` sidebar -> `surface` main canvas -> `surface-container-low` recessed wells -> `surface-container` cards -> `surface-container-high` interactive hover/selected states) paired with subtle `1px` `outline-variant` hairlines and soft top inner highlights.
No heavy drop shadows on cards; floating toasts and popovers use a crisp `1px` border and subtle ambient shadow.

## Shapes

Tactile, approachable macOS-native geometry: `14px`–`16px` (`lg`) for primary workspace cards and Voyage frames, `10px` (`md`) for buttons, sidebar active items, and inner thumbnails, and `9999px` (`full`) for status pills and crew portraits.

```yaml
rounded:
  sm: 6px
  DEFAULT: 8px
  md: 10px
  lg: 14px
  xl: 18px
  full: 9999px
```

## Motion & Micro-interaction

Interactions feel crisp, mechanical, and responsive—like flipping a brass toggle or sliding a chart drawer.
Hover states and thread artifact action reveals land in `120ms`, while tab switches and panel transitions settle in `200ms`.

```yaml
motion:
  state-change:
    duration: 120ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 200ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 150ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

Armada speaks like a sharp, dependable first mate: concise, nautical without being campy, and action-oriented.

- **Tone**: Calm, direct, grounded in real engineering states (`Landed`, `Building`, `Needs decision`, `Held`, `Failed check`).
- **Capitalisation**: Sentence case for titles, subtitles, and buttons (`Open sitting`, `New Voyage`, `Review decision`); uppercase `label-sm` only for micro-eyebrows (`PLACES`, `PAGES`, `SUNDAY, 6 DECEMBER`).
- **Terminology**: Always use `Voyage` (project track), `Sitting` (focused review session), `Posts` (crew roles), and `Skiffs` (lightweight branches/sandboxes).
- **Thread artifacts**: Borderless inline blocks (diffs, traces, screenshots, notes) whose utility actions (`Open`, `Copy`, `Pin`) appear smoothly on hover.

## Graphs & Diagrams

Armada graphs and system diagrams treat data and architecture like precision maritime instruments: quiet slate containers, `Fragment Mono` tabular readouts, and semantic color reserved strictly for meaning rather than decoration.

- **Containers & Gridlines**: Host charts and diagrams inside `surface-container` (`1px` `outline-variant` border, `lg` radius) with inner plot wells in `surface-container-low`.
  Use `outline-variant` (`1px` solid or `4px 4px` dashed) for axes, tracks, and diagram connectors—never heavy drop shadows or bright white gridlines.
- **Semantic Color Coding**: Never use rainbow or arbitrary categorical palettes. Map strokes, bars, and node accents to semantic roles:
  - `success` (`#4ADE80`): recommended strategy, passing check, or healthy throughput.
  - `secondary` (`#79B8FE`): neutral telemetry, baseline traces, and in-flight data flow.
  - `primary` (`#E5A93C`): user-selected node, active branch, or focus callout.
  - `error` (`#FF7B72`): latency regression, conflict spike, or failing step.
- **Typography**: Use `title-sm` (`Mona Sans`) for chart/diagram titles, `body-sm` (`Commissioner`) for subtitles, and `mono-sm` (`Fragment Mono`, `tabular-nums`) for all axis ticks, metric values, and connector labels.
- **Node-and-Edge Diagrams**: Render flow nodes as compact `surface-container-high` cards (`sm` or `md` radius) with a leading status dot or icon, connected by `1.5px` `outline` SVG paths and crisp `mono-sm` edge labels (`lease`, `replay`, `merge`).

## Notification System

Notifications share a 1:1 visual grammar between floating top/bottom-right toasts and Inbox triage rows (`border-l-2` semantic accent, crew avatar or status icon, `title-sm`, and `mono-sm` timestamp).

- **Alert (Decision / Info)**: Beacon Amber (`primary`) border/pill with direct **Open in Inbox** and **Snooze** actions. Auto-docks into Inbox after 6 seconds if dismissed.
- **Error (Failed Check)**: `error` (`#FF7B72`) framing, inline `surface-container-low` debug trace well, one-click **Copy debug info**, and a **Fix with Carpenter** action.
  Stays pinned until fixed or explicitly cleared.
- **Warning (Pacing / Threshold)**: `warning` (`#F59E0B`) framing with **Adjust pacing** and **Acknowledge** controls; auto-docks into Inbox on dismissal.

## In-Place Customization & Block Layout

Home and Voyage detail pages are always live-editable in place without an Edit/Done mode toggle.

- **Notion-style Block Gutters**: Hovering any block reveals a quiet left gutter (`+` inserter and `⋮⋮` drag handle) plus a subtle vertical column-resize hairline (`outline-variant` -> `primary` on hover) between split columns.
  Typing `/` on an empty line opens the inline block picker.
- **Right-Click Element Inspector**: Right-clicking any UI element highlights it with a `2px` `primary` bounding box and opens a compact floating quick-action bar (`Text`, `Tokens`, `Size`, `Place`, `Visible`, `Report`) with an attached popover for live edits to copy, Armada color/type tokens, sizing, placement, visibility, and issue reporting.

## Components

When two pages use the same component, both use one shared Chartroom
implementation. This applies to primitives and to larger components the pages
have in common. Buttons, inputs, checkboxes, callouts, lists, cards, badges, and
tabs are examples.

Look for an existing component before drawing one. If the first instance
already lives in a page, move it into the shared library when adding the second
caller, and update both callers in the same change. Keep supported differences
in named variants or slots owned by the shared component. Pages supply layout,
content, and feature operations.

A shared component owns its visual tokens, interaction states, keyboard and pointer
behavior, focus, accessibility, and motion. It may wrap a gpui control. The
Chartroom component owns the theme and behavior contract for that wrapper.
Expose stable part IDs for inspection and operations where applicable. Reuse
the renderer-independent component spec for those IDs, semantic tokens,
variants, operations, and slots wherever the same component is rendered.

Stitch drew four sticker sheets. They are not in the repository yet; the
shared component spec replaces them once the Studio Job lands it.

- **Badge** → `@components/badge.html` — `badge-numeric`, `badge-dot`
- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Tabs** → `@components/tabs.html` — `tabs-horizontal`, `tabs-with-icon`

## Shortcut hints

While Command is held, controls with an active shortcut reveal the shared `kbd`
indicator using the actual installed binding. Release Command to hide the hint.
Reserve its space so labels and hit targets stay put. Keep the binding available
to assistive technology, and hide the hint if the action cannot run in this
context. The Shortcuts settings page can list bindings at rest.
