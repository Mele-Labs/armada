# New Armada · Engineering to design · v3

**Decision requested.** Agree on the minimum contract a component author can rely on across Midnight, another crew pack, and a project plugin. Exercise the spatial study and the resource, action and conversation families you have already designed. Commission a new screen only when a specific composition or navigation decision remains unresolved.

**Baseline.** This brief describes [repository revision bef0a31](https://github.com/Mele-Labs/armada/tree/bef0a31b3c21825c39c091cb12e72ee576595722), compared with the previous design ZIP at aa9db6d1dc. The 12 pictures are fresh headless renders of named fixture states from the installed macOS Armada Preview, at a 1440 × 1024 logical viewport. They demonstrate the native implementation. Design reports that Midnight foundations, crew direction, expressive conversation, resource/action card variants, board consolidation and the spatial study are complete. The consolidated board revision and its new production art were not supplied with this request. Attach those approved references to the affected families when available. The bundled animal portraits are existing fixture art.

## 1 · Executive change summary

| Standing | What changed or remains true | Consequence for design |
|---|---|---|
| Implemented | The diff since the previous ZIP is documentation only. Native code still has selectable catalogue palettes, a component gallery, a local tool/result fixture, layout controls, local documents and review fixtures. | Use the captures to inspect interactions. A fixture button or theme picker does not establish an installable runtime. |
| Approved direction | Midnight is the flagship built-in composition. Appearance, crew and illustration packs must eventually install and mix independently. Roles and project data survive a switch. | Deliver semantic assignments, meaningful state cues and still alternatives alongside art. Existing Chartroom references explain the prior build. |
| Approved direction | Plugins enable per project. Their setup places a destination in the rail. They can supply custom views, movable live blocks, summary cards, named links, tools, native inspector actions, Inbox items and ordinary Voyage pages. | Test the same resource in those presentations. Preserve it across update, disablement and later review. |
| Approved product framing | Designing New Armada itself is the large Voyage. Engineering, the design lead and Stitch contribute to one long-lived record. | Use organizing, active execution and returning after a quiet week as acceptance exercises for one workspace. Keep the existing migration example as another fixture. |
| Terminology | No broad product rename. Midnight names a built-in theme. Crew pack and illustration pack name replaceable presentation assets. Post, crew session, assignment and provider have distinct lifetimes. | A fox represents a role; switching the fox does not rename a Post. See section 7. |
| Proposed | Atomic snapshots, a versioned package manifest, host-owned extension boundaries and a minimal two-window proof. | Agree on the design-facing inputs and failure states before engineering locks fields or playback formats. |
| Undecided | Theme scope precedence, custom-surface technology, third-party role registration and animation budget/format details. | Design the visible boundaries. Engineering owes compatibility, isolation and performance proofs. |

## 2 · Midnight and runtime themes

![Appearance supply and state ownership](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/architecture.svg)

The current native picker projects catalogue colors into the shared widgets, shell and Home. Crew PNGs and fonts are still loaded by compiled paths. The approved destination is runtime replacement without rebuilding. The proposed resolver prepares and validates a new generation, updates all participating windows together, repaints color changes, reflows type and metrics, and replaces active media handles. It preserves focused part, selection, draft, scroll anchor, layout IDs and running work. A preview of an uninstalled theme needs an isolated surface. Existing screenshots and receipt evidence retain their original bytes. [Resolver today](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/src/onboarding/preview_theme.rs) · [Runtime theme contract](https://github.com/Mele-Labs/armada/blob/bef0a31/docs/contracts/runtime-themes.md)

| Design may vary | Invariants every composition must preserve |
|---|---|
| Semantic colors, text roles and fonts, weights, line height, surface fill/border/elevation, approved shape and spacing ranges | Legibility, text scaling, operable hit areas, accessible names and reading order. Components must tolerate reflow. |
| Crew artwork per role/state, atmospheric illustrations, declared icon and motion treatments | Role and action meaning, state expressed in words or an additional cue, focus, keyboard behavior, timing of the underlying operation. |
| User wording, supported token overrides and layout arrangement each have their own settings | A theme cannot change an operation, permission, project rule, saved evidence or agent state. Sharing a named layout carries arrangement. |

**What to deliver for Midnight.** Specify paired foreground/background roles, surface and focus states, type roles with fallback metrics, a named shape/spacing scale, status and action icon semantics, and a motion sheet with static outcomes. Provide separate crew and illustration mappings with stable keys, intrinsic size/aspect, crop or inset bounds, background assumptions, poster and attribution. Test one role using different art, one font with different metrics, and a light or high-contrast surface before declaring the system complete. Do not bake text, status color, or a required control into an image.

**Package and scope.** Proposed v1 uses declarative manifests plus local media. Distinguish format version, pack release version and supported semantic registry. An appearance preset pins one independently selectable pack per family. Resolve user selection, preset selection and built-in fallback per family. Missing role state can use a neutral pose plus a visible status; optional decoration may disappear. Detect cycles and incompatible required features. Existing foundations favor app-wide customization defaults and project overrides. Whether pack choices follow app, person, window or project, how overrides cascade and how they move across Macs remain open. Recommend a personal app default plus an explicit preview scope first. Never persist a personal theme selection as Voyage state.

**Lifecycle and import.** Stage local imports, validate schema, required slots, media type, dimensions, frame/byte/font limits and contrast, then atomically activate. Persist selected IDs/versions and retain the last working combination. Export permitted media, attribution and dependency versions. Exclude executable code, remote loaders, credentials and project data. Validate paths and decoded media in engineering. Validate composited text, icons and non-text indicators across focus, selected, disabled and error treatments in design. Use stills for Reduce Motion. Decode off-thread; key cache entries by media digest, size and scale; cancel stale loads; pause invisible animations and release replaced resources. Existing GPUI font registration needs memory and name-collision tests. The proof should exercise an animation and poster. No production animated-image or vector format, frame rate, font unloading guarantee or numerical memory ceiling has been ratified.

**Later.** Theme Studio can discover a configured language model and available image-generation tool, draft a pack in staging, preview it on representative compositions, explain validation failures, refine assets and install on explicit action. Human and generated packages pass through the same importer. Studio, its provider availability, a marketplace and broad format support are future work.

![Current native catalogue palette fixture](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-theme-nord.webp)

*Actual Nord projection. This exercises a palette; it does not demonstrate independent font or art loading.*

## 3 · Plugin contribution boundary

| Contribution | Standing and design consequence |
|---|---|
| Commands and actions | Approved. Use qualified operation IDs. One contextual import appears in ⌘K and the Voyage Add menu. Keep its name, enabled state and effect consistent in both. |
| Destinations, workspace pages and panels | Destination and ordinary page approved. Position the place during project setup. Plugin handoff pages live in the Voyage tree. A generic dockable-panel API remains open. |
| Document blocks, resource types and collections | Movable live block, summary card and durable named link approved. Use one resource identity in all three. A general collection/query schema is undecided. |
| Editors, viewers and visualizations | Fully custom views approved for specialized content such as timelines. A custom editor can be considered within this boundary; storage, collaborative editing and renderer transport are not settled. |
| Conversation and results | A crew tool plus associated result block is the first proof. Reuse resources, messages, evidence and operations. Arbitrary replacement of the conversation shell or a general message plug-in protocol is undecided. |
| Tools, capabilities, roles | Project tools discoverable on demand are approved. Tool discovery relevance is distinct from permission. Adding a tool does not create an agent identity or a trusted Post. Third-party roles are undecided. |
| Themes and assets | Theme packs have a separate declarative importer. Whether plugin distribution may bundle a pack is open. A plugin should name fallbacks for its own semantic slots. |
| Configuration | Project enablement, initial rail placement and configuration are in scope. Host-rendered settings fields are proposed. A general custom settings host, distribution and management UX remain open. |
| Inbox and evidence | Plugin may create Inbox items directly. Group revisions of the same review request, inspect either and reply in its Voyage. A receipt retains readable evidence if the plugin disappears. |

**Rendering model.** The native Plugins fixture toggles local state and renders a result. Existing Classic plugin document resolvers return checked blocks; that is useful precedent. Neither proves a New Armada plugin loader. Prefer host rendering of registered kinds for ordinary pages/cards and a bounded custom surface for a timeline or specialized viewer. Approval of a fully custom view does not select native dynamic libraries, a WebView, WASM or any other runtime. Engineering must choose and prove an isolation mechanism. The shell owns the container, stable IDs, sizing, inspector, focus entry/exit, escape route, accessibility integration, theme generation and reduced-motion input. The plugin supplies content and named actions. Avoid a second plugin-only inspector or custom drag protocol.

**Trust and failure states.** Display source plugin and project at enablement and for sensitive actions. Host dispatch applies project authority, even to commands originating inside custom content. Sandbox model, grants, revocation and signing are open engineering decisions. Design loading, live, empty, error/retry, disabled, offline snapshot and update-needs-repair as shared states. Disabling must stop live work owned by the view while keeping placement, configuration, evidence and links. An unreadable block stays in place with a repair action. An action that requires the plugin is distinguishable from reading a saved receipt. Defer a store, ratings, advanced dependency management and custom-role authoring.

![Native project plugin tool and result fixture](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-plugins.webp)

*Existing local fixture. Test the planned extension model by bringing a Stitch revision into this redesign Voyage. Verify one Inbox item for successive revisions, an inspector action in a custom view and a readable historical receipt after disablement.*

## 4 · One interchange contract

The canonical [component interchange v1](https://github.com/Mele-Labs/armada/blob/bef0a31/docs/contracts/component-interchange.md) describes a registered kind’s typed fields, stable instance ID, named parts, slot ownership and accepted child kinds, semantic tokens, variant, density, state fixtures, motion and Reduce Motion, registered operations, keys, focus order, roles and labels. IDs survive moving and renaming. Use qualified IDs for plugin kinds. Renderer-specific data belongs in namespaced extensions; preserve unknown optional extension data on round trip. Required cross-renderer semantics belong in the common contract.

**Actual mapping.** In the edited Voyage row fixture, HTML exposes the action as a named part. The export gives instance `voyage.fixture` a trailing slot containing `voyage.fixture.action`; the action part binds Enter to `voyage.review` with accessible label “Review Voyage.” Background resolves through `bg-hover`. GPUI renders the registered button, accepts activation, and exports the rendered model. The proof compares parsed exports. Component data carries an operation ID; event delivery and durable execution remain host concerns. Streaming result events update model state independently of visuals. A theme switch must leave the exported operation, slot order, identities and accessible meaning unchanged. [Native row](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/src/voyage_row_fixture.rs) · [Round-trip test](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/src/interchange_fixture.rs)

The ZIP includes the actual HTML before/after, edited JSON, exchange script, checker, source model and test under their repository paths. The component contract and executable validator are the current specification. No separate normative JSON Schema for a production plugin loader or theme bundle is claimed. Register a kind once, declare slots and operation bindings, supply representative fixtures, then compare HTML and native inventory, focus and geometry. For v3, add mixed-pack, reduced-motion, plugin-unavailable, narrow and restored-layout fixtures. Extend the registry when a semantic field is missing. Avoid inventing per-screen interchange formats or promising arbitrary HTML-to-Rust conversion.

## 5 · Spatial and document architecture

| Surface | Actual model | Implication for the study |
|---|---|---|
| Home and rail | Ordered accepted blocks, discrete insertion gaps, persisted per-block edits, native rail splitter. Pointer movement updates width and height continuously; Home clamps height to 120–720 logical pixels in this implementation. Inspector also offers size presets. | **Combination sizing.** Show continuous feedback during a resize and legal insertion gaps during a move. Presets are shortcuts. The observed Home limits are local implementation values. |
| Document | New Mac local page fixture uses the shared typed block document, stable block IDs and a draft editor. The source model admits prose, headings, lists, markdown, tables, code, callouts, charts, references, nested stack and grid. Grid spans are discrete, up to 12 columns; narrow panes have a one-column reading order. | Distinguish moving a block between slots from resizing a grid span. Do not imply freeform nesting of every kind. The local editor does not establish a complete live collaborative renderer or durable project store. |
| Split and dock | The Voyage fixture supports gap-based block reordering and a side-by-side reference dock. Other surfaces use their own bounded splitters or responsive columns. | Keep document position stable when a reference opens. Specify width limits, narrow fallback and keyboard equivalents. No universal snapping lattice or free-floating canvas has been selected. |
| Inspection and history | Contextual inspection, resetting layouts, route history and scoped customization undo exist. Layout saves and local page drafts have separate lifetimes. Universal document or plugin undo/redo across reloads is unproven. | Design cancel, reset, undo and redo as distinct operations. Recommend one undo entry per committed drag, no entry for cancel, and an explicit disabled redo state. Scope and persistence of undo history are open. |
| Live or plugin blocks | Proposed host wrapper handles selection, bounds, accepted slots, persistence and inspector. Resource IDs and revision links survive moving the block. | Let plugin content capture gestures inside its content; reserve discoverable handles for moving/resizing the host block. Specify invalid targets, focus after drop and an unavailable/repair state at the saved size. |

[Home layout](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/home/src/lib.rs) · [Native edit gestures](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/home/src/renderer/editing.rs) · [Document model](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/ipc/src/blocks.rs) · [Local document editor](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/src/onboarding/project_documents.rs)

![Project Home](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-home.webp)

*Organizing work. Use this shell to validate handle discovery, gap placement, pointer/keyboard parity and persisted arrangement with zero crew running.*

![Native contextual inspector](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/inspector.webp)

*The host owns pointer hit-testing and dismiss/restore focus. GPUI rounding shapes a layer’s own paint; edge-to-edge media needs its own corner treatment.*

![Voyage workspace with reference dock](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-voyage-dock-open.webp)

*The native dock exposes the intent of side-by-side inspection. Test the same composition with a live resource and with an unavailable resource.*

## 6 · Rich content and live results

Design a small set of readers that preserve source, revision, state and actions. A single resource can be an inline reference, a compact card or a full view. Its identity stays stable across all three. A stream can finish and become evidence. A receipt should still open the revision the owner saw.

| Family | Representative inputs | Design states and acceptance |
|---|---|---|
| Activity and output | Check started, lines from a terminal, failed check, final result, reconnect cursor | Progressive updates, timestamps, follow/pause, missed events and final evidence. Reading an older message retains position. A replayed event appears once. |
| Attachment and gallery | An inline native screenshot, multiple candidate illustrations, a diagram with caption | Caption/alternative, thumbnail, inspect at full resolution, navigation between items, download, unavailable media and return focus. Keep the selected image identifiable when the gallery order changes. |
| Structured content | A table of repositories, nested document, diagram or chart, code fragment, diff hunk | Readable long cells and lines, copy, accessible representation, line/block anchors, narrow layout. Preserve a user’s place when opening a linked document or a diff remark. |
| Resource and evidence | Named artifact link, embedded page, PR, deployment timeline, versioned approval receipt | Distinguish source from placement and current from reviewed revision. Show saved evidence when a host or plugin is offline. A document rename preserves its paragraph link. |
| Action and result | Run a scoped check, request review, plugin-produced file collection, proposed change | Identify actor and operation; show pending, success, failure and retry against the same item. Accessible labels and buttons use the same registered action as ⌘K. |
| Catch-up | Quiet week, or a plan revision and new evidence while away | Show current state first; summarize material changes with links. “No changes” is a valid result. Avoid an alert just because time passed. |

**Included evidence.** The shared block fixture contains actual grid, prose and reference payloads; its original Classic reader is identified for provenance. The Home and report JSON are native fixtures. The Voyage row JSON is a real round-trip payload. For ordered event replay, consult the Python CLI proof. New Armada’s full conversation attachment gallery, collaborative document embeds and plugin event ingestion remain acceptance targets. [Proof daemon](https://github.com/Mele-Labs/armada/blob/bef0a31/tools/voyage-proof/fleet.py) · [Typed block payload](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/bridge-native/fixtures/blocks-block-documents.json)

![Planning conversation entry](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/kickoff-entry.webp)

*The planning entry is a native conversation-related surface. The expressive conversation study is design input; a complete native streaming conversation is still open.*

![Current block document](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-offline-recovery.webp)

*Document route and fixture content. Use an actual link/anchor, a nested block and a long table to test the richer family.*

![PR review and evidence](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-pr-422-fixture.webp)

*The queue-to-detail route, reviewer state and approvals work on fixtures. The two-column review layout was verified on this branch. The full changeset walkthrough, inline diff remarks and review tools still need work. This screen illustrates why a file button alone does not convey review evidence.*

## 7 · Agent identity and character art

| Concept | What persists or changes |
|---|---|
| Identity | Stable identity for the actor or session named in events/receipts. Display name and portrait can change. Product wording for individual agents across handovers is still open. |
| Role / Post | Responsibility within the project. First mate stays at Voyage level. A role can have many assignments. |
| Provider / harness / model | Provider supplies a model or tool; harness runs an agent session. An assignment can move between harnesses with a checkpoint. Display these as execution metadata. |
| Assignment | A unit of approved work with owner, plan revision, dependencies, evidence and limits. A Skiff is its own session and can link to a Voyage. |
| Runtime activity | “Waiting for input” and “blocked on dependency” describe different next actions. “Completed” belongs to the assignment; it never means close the Voyage. |
| Visual presentation | Combine role and display state into a semantic request. Swapping fox for robot changes presentation only. Status words, meaning and accessibility stay with the host. |

**Inventory at this revision.** The Mac roster enumerates **First mate** (scope, plan, discussion), **Navigator** (map planned work and design decisions), **Bosun** (workspace/crew readiness and review of built items), **Carpenter** (implementation), **Lookout** (early risk and contract review), and **Surveyor** (verification, UAT and evidence). **Quartermaster** leads setup and discovery and is presented there separately from the six-item roster. A Skiff, a Voyage, Claude and Codex are not additional animal roles. Current project-facing labels are available in the words catalogue. A plugin tool or an alternate model does not implicitly register a new role. Custom and plugin-provided role registration is undecided. [Roster and setup](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/src/onboarding.rs) · [Role meanings](https://github.com/Mele-Labs/armada/blob/bef0a31/crates/armada-mac/TERMINOLOGY.md)

**Artist-facing delivery matrix, proposed for sign-off.** Stable meaning is required now; only working and thinking are explicit semantic examples in the architectural requirement. The other keys below are proposed names. Engineering owns the mapping from actual runtime events to these display states.

| Semantic state | Cue and fallback |
|---|---|
| idle | Neutral still; an open quiet Voyage is ordinary. |
| thinking | Deliberating or planning. A small optional loop plus still; do not imply code execution. |
| working | Carrying out the current assignment. Keep a text status available. |
| waiting-for-input | Deliberate pause for a named answer; pair art with the question or task. |
| blocked | Explain the dependency or failure and the available action. Never rely on color alone. |
| completed | Optional short one-shot and stable poster attached to the finished outcome. |
| unavailable | Identify unavailable session/provider/asset in text; host supplies a neutral fallback. |

Deliver neutral and working/thinking stills first. Provide consistent framing, transparent edges, crop-safe area, intrinsic size, and still poster for every loop. Specify whether an animation loops, plays once or stays static. Keep key details legible at small avatar size. Start with vetted raster assets; production motion format and limits require GPUI tests. Reuse media by digest and size; animate visible active instances only. Missing states fall back to a neutral pose in the chosen pack, then a built-in role asset. For a future namespaced role with no known built-in art, propose a generic host avatar plus its accessible role name. Avoid commissioning every role × state × size combination before validating fallback and real decode costs.

![Native First mate Post](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-first-mate.webp)

## 8 · Other native reference surfaces

![Native Sitting](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-review-ready.webp)

*Sitting review and evidence. Validate the agenda, selected outcome and First mate discussion together without losing context.*

![Native Inbox](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-inbox.webp)

*Current Inbox fixture. Grouped plugin revisions, linked source evidence and catch-up summaries are acceptance cases.*

![Native Design page](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/engineering-handoff-v3/media/audit-design.webp)

*Implemented gallery covers semantic swatches and a small control specimen. It is a starting point for the component audit. It does not yet document every component state, custom surface or mixed pack.*

The archive includes all twelve pictures inline. Their filenames preserve the audit stage suffixes, with the native renderer selected by `ARMADA_ONBOARDING_STAGE`. Source revision and binary digest are given in the package manifest. These captures cannot prove VoiceOver output, pointer hit-testing, drag smoothness or live backend behavior. Use the inspector and review fixtures for native interaction testing before claiming parity.

## 9 · Design priorities and open decisions

| Priority | Owner and deliverable | Review criterion |
|---|---|---|
| 1 · Architectural alignment | Design + engineering: approve semantic role/state registry, pack fallback, ownership of theme scope, host/custom-view boundary and accessibility obligations. Attach exact consolidated-board revisions and artwork IDs. | The same row can render Midnight or a differently shaped character, and an embedded plugin view participates in the inspector without changing its meaning. |
| 2 · Missing interaction states | Design: annotate the completed spatial study with legal/illegal targets, gap preview, nested hit-testing, width/height constraints, cancel/commit, keyboard movement, focus return, narrow reflow and unavailable blocks. | Pointer and keyboard produce the same ordered placement. Repairing a plugin keeps its position. |
| 3 · Missing family coverage | Design + engineering: inventory existing resource/action/conversation variants against live updates, image inspection, revision history, read-only evidence, catch-up, tool failure and repair. Mark each as existing, missing state or missing family. | Two edits to a design produce one Inbox item. Both revisions remain inspectable; a reply goes back to the same Voyage. |
| 4 · Artwork | Art lead: deliver a small Midnight pack slice, authoring bounds and posters. Identify what can share a neutral fallback. | A still communicates the same actionable state with Reduce Motion on. |
| 5 · Representative compositions | Use the same redesign Voyage to organize work, follow active crew and resume after a quiet week. Include wide/narrow, quiet/active, disabled plugin and mixed-pack states. | One workspace answers what changed, what was approved and what the owner owes without three bespoke workflows. |

**Questions for design alignment.** When a custom visualization handles a gesture, where does the host drag handle begin? At narrow widths, does a side reference collapse below the document or open as a focused surface, and where does focus return? What does a repaired block preserve visibly? Which role states need expressive motion and which should be still? Does a theme preview apply to one sample or one entire window, and how is that scope communicated? Record decisions against the specific family and board revision.

**Engineering can decide independently** how to index events, fence operations, validate archives, cache textures, cancel decoders and choose a secure plugin transport. Bring a decision back only when it changes a visible affordance, latency envelope or supported capability. Defer marketplace, signing UX, AI Studio conversation screens, provider-specific crews, exhaustive animated artwork and universal plugin editing. No second interchange format, plugin-only workspace shell or dedicated migration design is warranted by these requirements.

## 10 · Package guide

Read this brief in order or jump to the family being designed. The downloadable ZIP includes an offline HTML version, native screenshots, an ownership diagram, current architecture documents, typed source definitions, real JSON and HTML fixtures, earlier crew art, file hashes and source links. Open **START-HERE.html** after extracting it. The repository retains this brief and its pictures at their own revision. The portable manifest pins copied engineering sources to the implementation revision above. Large historical exports are omitted. The previous ZIP and the design board retain their own provenance.
