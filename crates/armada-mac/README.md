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

## Where the originals live

Open the [original handoff archive](design/decision-archive/README.md) for the saved documents and their revision history, or the [Fleet artifact catalogue](design/decision-archive/CATALOGUE.md) to find an original by title or stable ID. The catalogue links the original **Rules in project Settings** sketch and the other source artifacts cited by the working model.

The large design exports are stored on Nick’s Mac under `~/Development/armada-design-reference/`. The saved December 7 handoff is in `stitch-handoff-2026-12-07/`; the later full export is `stitch_armada_ai_workspace_ui(5).zip`. The [engineering handoff](design/stitch-engineering-handoff.md) explains which reference applies to each surface.

## Carry decisions through a handoff

When Nick settles a product decision, update the relevant topic above and link its source or revision. Record unresolved questions separately from approved decisions. For screen work, keep the approved design revision and the evidence for the native interaction together in the screen handoff. A receiving agent should be able to follow those links without opening the originating conversation.
