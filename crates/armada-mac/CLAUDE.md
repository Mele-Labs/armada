# crates/armada-mac/

> **New Armada visual direction.** Chartroom is retired. Nick is commissioning a new visual system. Earlier Stitch references and Chartroom-specific instructions below describe the prior prototype. For new visual work, use the replacement screen revision once approved. Product behavior, reusable components, accessibility and UX review still apply.

Start with the [new Armada product guide](README.md) for the roadmap, owner decisions, design sources and handoffs.

Armada, the Mac app. Read `docs/practices/armada-mac.md` before writing here: it
holds the reasons behind each rule below. `docs/practices/rust.md` binds here too.

Read [Armada Mac foundations](FOUNDATIONS.md) before building a screen, interaction, or extension.

Before drawing anything, read Chartroom in `docs/contracts/design-system/maritime-command.md` first and the shared component spec second. Use the exact approved Stitch revision named in the screen handoff. See the [Stitch engineering handoff](design/stitch-engineering-handoff.md) for the reference map and how to translate a design into native UI. Ask when both leave a visible choice open.
Run the [required UX review](FOUNDATIONS.md#required-ux-review) on every new or changed UI before completing it or offering a build.
Use one shared Chartroom implementation for any component used by multiple pages. When adding a second caller, move a page-local component into the shared library and update both callers.
Follow Classic walk mechanics only when using Classic as the review host.
Use the [preview update runbook](PREVIEW-UPDATES.md) when offering a tested Armada Preview build.

- Report and explain any increase in warm rebuild or test duration. Investigate build-time and resource warnings using the shared [build warning instructions](../../docs/instructions/every-change.md#build-warnings). The [Mac build measurements](FOUNDATIONS.md#crate-boundaries-and-build-speed) name the dependency check and preview log.
- Split by place into small crates with a thin app crate on top. Follow the [crate boundaries and build measurements](FOUNDATIONS.md#crate-boundaries-and-build-speed) when deciding where work belongs.
- Release builds use thin LTO and `codegen-units = 1`.
- Concrete or `dyn` types across a crate edge, never generics a caller has to monomorphise.
- Each new dependency says why in `Cargo.toml`, on the line above it.
- A test runs under a second, with no sleep and no network; the test Check fails one that runs longer.
- Logic is tested without a window: a window test is for what only a window can show.
- No `unwrap` or `expect` outside tests.
- No style literal: every colour, size and font comes from a token (`no_literals` holds it).

Read the [per-crate build and cache guide](README.md#build-and-check-from-a-leased-slot) for the build, focused checks, and the new Fleet proof.

Tests run only as `armada check crates/armada-mac:test <name> [<name>…]`, every name in one call.
