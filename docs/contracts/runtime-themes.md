# Runtime themes for New Armada

**Owner requirement.** Install, mix, preview, switch and export declarative visual packs without rebuilding Armada.
Midnight and the illustrated animal crew are the flagship built-in composition.
Other packs can change how a role or state looks.
Fleet retains authority over what that role can do.
The [9 December design reply](../../crates/armada-mac/design/engineering-handoff-v3/design-reply-2026-12-09.md) records the following design decisions. Implementation and proof remain pending.

Personal application-wide selection is the initial scope. Mix appearance, crew and illustration packs independently. Preview in isolation with optional full-window preview. Switching preserves focus, selection, drafts, scroll anchors, block identities and running work. Preserve captured evidence in its original appearance. Typography, geometry and motion remain subject to accessibility and layout bounds. Operations, permissions, roles and project state remain host-owned.

For Midnight, First mate is a fox, Navigator an owl, Lookout a rabbit, Quartermaster an otter and Carpenter a beaver. Bosun and Surveyor await artwork assignments. Design supplies neutral, thinking and working stills with transparent edges, crop-safe framing and posters. Runtime event mapping and animation encoding await the native playback and resource-budget proof.
Runtime support and the acceptance checks below are pending.

## What exists

The native preview projects catalogue colors into GPUI widgets, assigns a token snapshot to the shell, forwards it to Home and calls `cx.notify()`.
See [preview_theme.rs](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/src/onboarding/preview_theme.rs).
The [UI token reader](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/ui/src/tokens.rs) also resolves dimensions, weights and durations.
The [onboarding renderer](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/src/onboarding.rs) still embeds six PNGs and registers built-in fonts.
Some views name font families and asset paths directly.
A palette change demonstrates repainting.
It does not demonstrate runtime pack loading or complete invalidation.
Preserve existing user palette choices as appearance selections.

## One resolver below the shared component library

Publish an immutable resolved theme snapshot with a generation number.
Build and validate a candidate before publishing it on the GPUI thread.
Read a single generation per frame.
Have window roots observe the theme global; refresh all open windows and update library widget styles from the same snapshot.
Preview in an isolated surface before committing selection; global widget styles need explicit isolation or a separate preview process.
Notify or invalidate caches according to what changed: colors repaint, typography and metrics remeasure and lay out text, art refreshes resource handles, motion updates active transitions.
Avoid per-frame disk reads.
Preserve entity, focus and block identities.
Retain scroll anchors across text reflow.

Persist the selected pack IDs and versions as appearance preferences.
No Voyage, document, agent, permission, plugin operation or Fleet schema should depend on them.
Reopening a workspace resolves its semantic references using the current selection.
Previously captured screenshots and evidence keep their original bytes.

## What a component asks for

| Family | Examples and rule |
| --- | --- |
| Appearance | Semantic foreground/background pairs, focus rings, borders, shape, elevation, surfaces, text roles with family/weight/size/line height, and named motion. A surface treatment may use approved declarative paint primitives. Controls keep accessible hit targets and labels. |
| Crew | Role plus presentation state, such as `first-mate.working` or `first-mate.thinking`. The pack supplies an image or bounded animation and a still poster, with an intrinsic aspect ratio and fit rule. A robot and a fox share the same role ID, accessible name and allowed operations. |
| Illustration | Purpose-based slots such as `workspace.empty` or `boot.background`, with bounds, crop policy, decorative meaning and optional variants. The component owns meaningful alternative text. |
| Icons and motion | Reserve semantic action glyphs and transition roles now. Keep accessible action names and reduced-motion outcomes in the component. Admit extra icon or animation formats only after both renderers support and validate them. |

Use [component interchange v1](component-interchange.md) for component instances.
A kind can declare a typed semantic media reference in its fields and an asset-bearing part; its token and motion bindings refer to registered roles.
Existing interchange slots still describe parent/child component composition.
They do not contain theme files.
Both renderers resolve the same logical references locally.
Exporting the component after a theme switch must preserve the same JSON values, part IDs, slot order, operation IDs, keys, roles, labels and focus.
A package manifest describes installable resources; it is not a second component language.
Reject unsupported interpretations instead of silently stashing essential semantics in renderer extensions.

## Portable packages and selection

Proposed v1: a local bundle with one JSON manifest and package-relative media.
Specify package format major/minor, stable pack ID, pack release version, kind (appearance, crew or illustration), supported semantic-registry versions, required features, token bindings or asset mappings, media type, dimensions, poster and digest.
Include author, media attribution and redistribution terms for export.
A theme preset pins an independently selectable version of each pack.
Export the manifest and permitted dependencies by value so a fresh offline install can resolve it; identify anything that cannot be redistributed.
The package contains no executable code, scripts, arbitrary CSS, GPUI objects, provider keys or remote loaders.

Resolve per family: explicit user selection overrides preset selection, then use the corresponding built-in pack.
Within crew art, prefer the requested state, the selected pack’s neutral pose, then the built-in role asset, then the generic host avatar.
Always retain the actual state in text or a status indicator.
For optional decoration, omission can be the specified fallback.
Fonts fall back to a registered built-in or system family.
Reject invalid required bindings, cycles, unsupported required features and incompatible major versions with an actionable report; preserve the working selection.
Namespaced plugin slots use the same registry and must declare a usable fallback.

Stage imports under an app-owned directory.
Enforce path confinement, reject symlinks, duplicate paths and traversal, limit archive and expanded bytes, pixel dimensions, frame count, animation duration and font count before activation.
Verify digests and decoded types; digests establish integrity, not authorship.
Start with allowlisted raster formats and vetted font handling; any vector support needs a constrained parser without scripts or external references.
Validate in staging, then publish a versioned installation and atomically replace the selected preset.
A failed import or interrupted switch leaves the previous selection usable.
Export only declared assets.
Never include workspace or provider data.

## Runtime and accessibility budgets

Cache decoded images by content digest, output scale and size; key derived paint/layout resources by their relevant theme generation.
Decode off the UI thread, discard stale completions and bound decoded bytes with eviction.
Hold one current frame or a bounded buffer per animated asset.
Schedule animation only while visible and active; release playback and GPU handles when hidden, replaced or closed.
Avoid decoding a sequence per component instance.
On Reduce Motion, immediately show the poster or approved static equivalent while retaining state feedback.
Test repeated swaps with visible and hidden windows, recording peak and steady-state memory, frame time and remaining timers.

The current GPUI text system exposes font registration.
Do not assume it unloads a font on demand.
Deduplicate registrations by digest, test family-name collisions and bound session registrations; fall back with a diagnostic when a font cannot safely activate.
Prove a changed face and line height actually reflow an already-open view.

Validate composed foreground/background pairs including overlays, focus and selected states.
Check ordinary text at 4.5:1, large text at 3:1 and required non-text indicators at 3:1 against adjacent colors where applicable.
Check actual composites over illustrations and gradients; use a guaranteed backing surface for essential content.
Exercise enlarged text, keyboard navigation, color-independent state cues, assistive labels and Reduce Motion across mixed packs. [Text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) · [Non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)

## Minimum proof before finalizing shared components

1. Design and engineering agree on the semantic registry, required/optional slots, token types, fallback matrix, state ownership, package compatibility and accessibility/media budgets.
   Inventory hardcoded fonts, image paths, decoration and motion in the first migrated components.
   Asset paths belong at the resolver boundary.
2. Build one vertical slice: a crew row with status and a working/thinking asset, a surface with typography, and an empty-state illustration.
   Bundle Midnight using the same resolver as an imported test pack.
   Mix a second crew pack with Midnight appearance, then swap appearance and illustration independently.
   Prove a real bounded animation and still fallback.
   Switch in two open windows without a rebuild.
3. Keep an unsent draft, keyboard focus, a rearranged block, a live assignment and an evidence link open during the switch.
   Verify all survive, including pending callbacks.
   Export/reimport offline, exercise missing media, incompatible versions and rejected imports, and compare screenshots and interchange exports.
   Record CPU, memory and frame timings on the target Mac before setting numerical performance budgets.
   Require both design and engineering review of this proof.

**Defer:** full migration of every historic illustration, public pack distribution, marketplace/signing policy, remote sync, broad vector and motion formats, an advanced pack mixer, and conversational Studio.
The minimal resolver, import validation, mix/fallback contract and live-switch proof come first.

## Eventual AI-assisted Theme Studio

Give a Studio session the versioned registry, current preset, author brief and available provider capabilities.
Use the configured language model to propose a manifest and discover an available image-generation tool when artwork is requested.
Keep generation credentials and prompts outside the exported pack.
When image generation is unavailable, keep the manifest editable and accept supplied art.
Generate into staging, show visual previews and validation findings on representative compositions, refine selected assets, then install only on the user's explicit action through the same importer.
Record provenance, provider usage and redistribution rights.
A human-authored and a generated package go through identical validation.
This is a future integration design; the current preview does not establish that a generation provider is configured.
