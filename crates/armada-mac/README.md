# New Armada product guide

> **New Armada visual direction.** Chartroom is retired. Nick is commissioning a new visual system. Earlier Stitch references and Chartroom-specific instructions below describe the prior prototype. For new visual work, use the replacement screen revision once approved. Product behavior, reusable components, accessibility and UX review still apply.

Read the [Armada and Fleet product plan](PRODUCT-PLAN.md) for the user journeys, prototype sequence, proposed MVP cut and Fleet obligations.

Use the [terminology guide](TERMINOLOGY.md) for product meanings, Fleet concepts, and vocabulary still under discussion.

Start with the [build roadmap and page map](WORKING-MODEL.md#build-roadmap). They describe what Nick wants to be able to do, the order to build it in, and where live Fleet work requires his approval. A page appearing on the roadmap or in a fixture does not establish that Nick has accepted its UX.

| When you want to find… | Open |
| --- | --- |
| How projects are created, how repositories and folders are managed, and which rules a project can override | [Project setup and Settings](WORKING-MODEL.md#project-setup-and-settings). This section cites the original *Rules in project Settings* artifact. |
| How the First mate plans a Voyage, what approval starts, and how changes, evidence and Sittings work | [Working model](WORKING-MODEL.md#voyages-crew-and-sittings). The [complete revision 18 discovery handoff](VOYAGE-DISCOVERY-HANDOFF.md) preserves the original rulings, including Skiffs and the Fleet boundary. |
| How a PR waits for deployment, agents use the API, CLI and MCP, and the Mac reads the evidence | [Deployment watches in the Fleet proof](PRODUCT-PLAN.md#deployment-watches-in-the-fleet-proof) |
| What Lookout flags, who decides, and how findings reach Nick | [Lookout review](WORKING-MODEL.md#lookout-review-before-a-pull-request) |
| Accessibility, editable words, themes, reusable components, Notion-like pages, navigation, keyboard shortcuts, macros, plugins and cross-Voyage search | [Mac foundations](FOUNDATIONS.md) |
| What a screen should look like and how it should behave | [Chartroom design contract](../../docs/contracts/design-system/maritime-command.md), [Stitch reference map](design/stitch-engineering-handoff.md), and the [Home handoff](design/home-handoff.html). The screen handoff identifies the approved revision. |
| How an agent builds, checks and delivers an update | [Mac agent entry point](CLAUDE.md), [required UX review](FOUNDATIONS.md#required-ux-review), and [Preview updates](PREVIEW-UPDATES.md) |

## Build and check from a leased slot

Run these commands from the root of your leased worktree. Pick the package you edited. A package check type-checks its dependencies, and the app build produces the runnable binary.

| Changed code | Fast check | Example focused verification |
| --- | --- | --- |
| Shared native controls and navigation (`armada-mac-ui`) | `armada run mac-check-ui` | `armada check crates/armada-mac:test navigation_restores_context_and_discards_forward_entries_after_a_new_route` |
| Home layout and persistence (`armada-mac-home`) | `armada run mac-check-home` | `armada check crates/armada-mac:test home_layout_reopens_edits_and_adds_new_default_blocks` |
| App shell, routes and integration (`armada-mac`) | `armada run mac-check-app` | `armada check crates/armada-mac:test right_click_opens_and_saves_an_armada_fixture_report` |
| New Fleet Voyage proof (`tools/voyage-proof`, Python) | `armada run fleet-voyage-proof` | Exercises the CLI, daemon socket, durable state and restart in a temporary store. |

Use the test names that exercise your change and pass them together in one check invocation. For the full Mac workspace run `armada check crates/armada-mac:test`. Use `armada run mac-build` to link all three Mac crates into `crates/armada-mac/target/debug/armada-mac`. Verify the resulting binary without opening a window with `crates/armada-mac/target/debug/armada-mac --list-walks`. For dependency changes also run `armada check crates/armada-mac:build-scope`. Fleet must load the manifest revision defining a named command before it can serve it.

**Cache behavior.** Each Mac command uses the same locked workspace and the same slot-local target directory as the Mac walk. Cargo reuses fresh artifacts and its dev-profile incremental data automatically. Keep that directory between edits. The release preview and test harness have their own artifacts. A first link for either can still take time. Use the leased slot’s target rather than pointing simultaneous agents at a single writable target directory.

Cargo also reuses downloaded dependencies from its user cache. For compiler-cache reuse across slots on a new machine with `sccache` installed, set `rustc-wrapper = "sccache"` in the existing `[build]` section of the user's Cargo config. Honor an existing wrapper. Inspect `sccache --show-stats` before and after a build for hit and miss deltas. These counters include other builds on the machine. See the [build warning procedure](../../docs/instructions/every-change.md#build-warnings) when an edit rebuild, memory reading, or dependency graph regresses.

## Where the originals live

Open the [original handoff archive](design/decision-archive/README.md) for the saved documents and their revision history, or the [Fleet artifact catalogue](design/decision-archive/CATALOGUE.md) to find an original by title or stable ID. The catalogue links the original **Rules in project Settings** sketch and the other source artifacts cited by the working model.

The large design exports are stored on Nick’s Mac under `~/Development/armada-design-reference/`. The saved December 7 handoff is in `stitch-handoff-2026-12-07/`; the later full export is `stitch_armada_ai_workspace_ui(5).zip`. The [engineering handoff](design/stitch-engineering-handoff.md) explains which reference applies to each surface.

## Carry decisions through a handoff

When Nick settles a product decision, update the relevant topic above and link its source or revision. Record unresolved questions separately from approved decisions. For screen work, keep the approved design revision and the evidence for the native interaction together in the screen handoff. A receiving agent should be able to follow those links without opening the originating conversation.
