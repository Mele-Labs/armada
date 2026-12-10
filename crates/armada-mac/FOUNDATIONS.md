# Armada Mac foundations

> **New Armada visual direction.** Chartroom is retired. Nick is commissioning a new visual system. Earlier Stitch references and Chartroom-specific instructions below describe the prior prototype. For new visual work, use the replacement screen revision once approved. Product behavior, reusable components, accessibility and UX review still apply.

Armada is a workspace people can arrange and extend for the way they work.
These requirements apply to new Mac screens, shared components, and plugin contributions.
[Chartroom](../../docs/contracts/design-system/maritime-command.md) governs design.
Read the [working model](WORKING-MODEL.md) for product decisions from the Armada Way of Working handoff.
The [Mac app practices](../../docs/practices/armada-mac.md) govern implementation and verification.

## Accessibility

Use native controls or give custom controls equivalent roles, accessible names, values, and state.
Make every action available by keyboard, including actions revealed on hover or right-click.
Give drag, reorder, and resize controls keyboard equivalents with visible focus and a way to cancel.
Keep focus predictable through navigation, dialogs, and layout changes.
Check focus order, contrast, text scaling, and Reduce Motion as the screen is built.
Use macOS VoiceOver, the built-in screen reader, to check how new screens announce controls and state.
Pair state colors with words, icons, or another visible cue.

## Customization and language

Give each user-facing element a stable identity and let people customize it in place.
Right-click opens the Chartroom inspector for the element under the pointer, with a keyboard path to the same actions.
Expose the element's text, tokens, size, placement, visibility, and report action where they apply.
Keep normal interactions, layout handles, and inspection available on the page without entering a separate edit mode.
Apply customizations across the app by default and let projects override them.
Make customization understandable through visible controls, with undo and reset to the shipped default.

Put shipped interface strings in translation resources with stable keys, starting with the app's [words catalogue](words.toml).
Let users override wording through the app, and use the same resolved wording for visible labels and their accessible names where appropriate.
Keep language defaults and user overrides separate from the stable identities that bind operations, keybindings, and saved layouts.

## Themes and shared components

Resolve color, type, spacing, shape, and motion through semantic tokens.
Midnight and the illustrated animal crew are the flagship built-in composition. Keep existing catalogue choices available. Resolve replaceable artwork, typography and motion through the [runtime theme architecture](../../docs/contracts/runtime-themes.md).
Let a person change the theme and override supported tokens through the app.
Use one shared implementation for any component used on two pages, from small controls to whole panels.
Put supported differences in variants or slots so fixes to interaction, typography, or accessibility reach every caller.
Use the same part IDs in the design handoff, the native component, accessibility checks, and reports.

## Pages, blocks, and navigation

Compose pages from ordered blocks and nested, typed slots, with defaults supplied by the page.
Give each block an identity that survives moving, resizing, and reordering.
Use a block kind's schema to define editable fields, accepted child kinds, and supported layout bounds.
Validate saved field values and slot contents before using them.
Give people a block picker, including a slash command, and visible handles that let them arrange pages like Notion.
Show legal destinations while dragging and show exactly where the item will land.
Use the same layout operations for keyboard moves and pointer moves.
Support reordering navigation entries, cards, and other ordered collections wherever the slot accepts the move.
Home is the first page that must demonstrate moving, resizing, and customizing its parts in place.
Keep user layout changes across restarts and provide a reset for an individual change or the whole layout.
Sharing a named layout exports its arrangement only.
Wording and theme overrides stay with the person sharing it.
Keep back and forward history per window so layout edits and navigation can coexist without losing a draft.

## Keybindings and macros

Register every action as an operation with a stable ID.
Buttons, menus, keybindings, macros, and plugins call that same operation.
Let people discover, rebind, and reset shortcuts by place, with conflicts shown when editing.
Keep the Mac Back and Forward defaults on ⌘[ and ⌘].
Record macros as named sequences of registered operations, let people edit the list, and run it against their selection.
Apply the same operation rules and permissions when a macro runs.

## Plugins

Support plugins that add features and tools through a versioned contribution interface.
Prove the first plugin with a crew tool and its associated block together.
The crew runs the tool and the app renders the result through the shared block contract.
Define how plugins register commands and tools, block kinds, page or navigation entries, and the slots they can contribute to.
Route contributions through the same operation registry, component contracts, permissions, and accessibility rules as built-in features.
Keep plugin IDs stable and qualified so contributions from different plugins can coexist.
When a plugin is unavailable, preserve its saved block data and let the user see what is missing.

Enable a plugin per project. During setup the owner chooses the position of its place in the project rail. Authors can provide a fully custom view. A plugin resource can appear on a Voyage page as a movable live block, a summary card, or a named link. Context-click inside the custom view opens Armada’s inspector with the plugin’s actions for that resource. Crew discover enabled project tools through search when needed.

Plugins may create Inbox items directly. For the Stitch design handoff, successive revisions of one review request update one Inbox item with revision history. The owner can inspect the exact revision and reply in the originating Voyage. A plugin-created handoff page lives alongside the owner's pages in the Voyage tree. Register the import operation once and make it discoverable through both ⌘K and the Voyage Add menu.

A Sitting receipt retains the evidence saved at approval so the owner can inspect it with the plugin disabled. If an updated plugin cannot read a saved block, keep the block in its original layout position, preserve its settings, and offer repair.

## Project search for people and agents

Keep project pages and artifacts discoverable across Voyages and after their originating work ends.
Give agents a project-scoped search operation that defaults to the project they are working in.
Use the same search index for agents and the app's search so both can find the same material.
Read results and their history through stable project links, independent of who wrote them or where they now sit in the page tree.

Index page titles and block text, artifact and file-set names, decisions and notes, and the project work that links to them.
Include repository and Voyage references when they help explain how a result relates to the project.
Keep the index current through edits, renames, moves, archive and restore.
Scope results to what the caller can read in the project.
Keep archived material discoverable when explicitly requested and respect deletions and access changes.

Return small ranked result pages with matching excerpts, artifact type, source, last update, and a stable link.
Let an agent narrow by type, Voyage, or date, include archived results, and fetch a matching page, block, revision history, or file-set member on demand.
A search should work from a remembered phrase or topic, with no need to know an artifact ID or the name of the agent who wrote it.

The acceptance case is a person on a Voyage asking what happened to a document about a topic.
An agent can find a relevant page written on an earlier, closed Voyage, read the current version and relevant history, and answer with its status and a link.
Prove this after the page is renamed and moved, and verify that an unrelated project cannot see the result.

## Crate boundaries and build speed

Keep the Mac app in its own workspace with small crates organized by place and a thin app crate that launches and composes them.
Keep dependencies directed downward and give each place a narrow public interface.
Put common components and shared types below the places that use them.
Move a place out of the app crate as it grows so editing one place does not require recompiling the others' implementations.
Follow the [modular build practices](../../docs/practices/armada-mac.md#modular-by-place) when deciding where new code belongs.

Home's renderer, layout rules, and saved arrangement live in the `armada-mac-home` crate.
The `armada-mac-ui` crate hosts Chartroom primitives, token lookup, and the route actions shared across places.
The app shell gives Home translated words, accessibility labels, fonts, and layout diagnostics through its host interface.
A local Home view edit rebuilt Home and the app crate, and left the shared UI crate cached.

The build spike at roughly 370,000 lines measured 6.1 seconds after a one-file edit in one crate and 2.0 seconds split into crates.
Those values describe the spike setup.
The Mac workspace’s `scripts/check-build-scope` inspects the locked normal and build dependency graph. The `build-scope` pre-PR check rejects a dependency path to `bridge-native` or the `fleet` daemon and prints the command to trace it. Its package count describes graph size. Use elapsed time and memory measurements for build cost.

When the combined preview restart builds Armada Mac in release mode, its compiler command writes a record to `~/Library/Logs/Armada/mac-preview-builds.jsonl`. Each line identifies the revision, architecture, duration, exit status, peak child RSS, and free space on the volume before and after the command. Peak child RSS measures the largest child process. Free-space readings include other work on the same volume. Skipped builds produce no sample.

Track the current app's cold build and warm one-file rebuild separately when changing crate boundaries.

[Edit rebuild time at Classic’s size](armada://artifact/ebe6f8c18efa66a1d11420e281c74883) and [Voyage sample measurements](armada://artifact/05fbabfce97757e78db19d4093fc4a1e).

## Required UX review

Every new or changed Mac UI must pass screenshot comparison and independent UX review before it is called complete, offered for preview, or staged as ready.

1. Read the [Chartroom design contract](../../docs/contracts/design-system/maritime-command.md), the shared component spec, and the screen handoff. Pin the exact owner-approved design revision and applicable decisions. Record which states are affected and which behavior uses fixture data.
2. List the designed sections and controls in visual order, with their labels, grouping, roles, and conditions for appearing. Match that inventory against the exact native route and state the owner will see. For shared UI, repeat the check at every affected entry point, including onboarding and the workspace. Missing, extra, substituted, or misgrouped elements block delivery unless the owner approved the difference.
3. Capture the running native fixture and its approved design at matching viewport dimensions, scale, state, and content. Use the [shared screenshot comparator](design/fixtures/home/compare.py) or the applicable component comparator, and keep the reference, native capture, diff, and per-region results. Check layout, typography, spacing, tokens, icons, and clipping. Cover the states the change affects, including hover, focus, menus, and resizing where relevant. Exercise pointer and keyboard paths in the native app.
4. Dispatch independent `mac-ux-reviewer` passes for visual fidelity and interaction. Give each reviewer the design contract, the exact design and rulings when available, the native fixture or replay instructions, screenshots, and comparator output. The visual reviewer verifies the inventory in the actual frames before using the regional diff. A capture from a different route cannot pass the review. The interaction reviewer exercises the changed controls and checks focus, accessibility, and motion. A passing build or an aggregate pixel score cannot substitute for either pass.
5. Fix unexplained discrepancies and rerun the affected comparisons and reviewer passes on the corrected build. Record the revision, coverage, findings, and any owner-approved deviations in the screen handoff. Ask the owner when a visible choice remains open.

Fixture and live data may change content within the approved layout. They do not authorize changing the component inventory, order, grouping, hierarchy, or motion. If a structural change is needed, show the owner a same-state screenshot comparison of the approved design and proposed native implementation. Record explicit approval before staging or delivering the change.

If there is no approved screen design, record that fact. Review against Chartroom and use existing approved native components or states as the comparator reference where they apply. If there is no comparable reference, capture the new states for review and record that visual parity could not be measured. Independent UX review still applies. If a required comparison or reviewer pass cannot run, record the blocker and leave the UI review open.


### Local visual check pilot

Use [the onboarding visual check](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/fixtures/visual-check/check.py) for the repository cards and Quartermaster scan when reviewing changes to those surfaces. It reads the pinned Stitch archive, captures WebKit and the native fixture at 1440 × 1024, and writes a list of findings, part measurements, and cropped images. It runs without a model and keeps the captures local. The Stitch export may fetch its own CSS and fonts. The pilot uses the existing Pillow comparator for pixel differences and reads the effective GPUI text style while rendering. A font family report identifies the requested face, since glyph fallback may still occur. Part coverage is limited to the instrumented components.

From the repo root, with the app binary already built, use Python with Pillow and Node with Playwright and WebKit installed. Set `ARMADA_PLAYWRIGHT` to the module path and `ARMADA_WEBKIT` to the launcher path if they aren't installed in the default locations.

```bash
python3 crates/armada-mac/design/fixtures/visual-check/check.py \
  "$STITCH_ZIP" crates/armada-mac/target/debug/armada-mac \
  .armada/visual-pilot
```

Use a new output directory each time. The normal comparison exits 1 when it finds a difference. `--prove` runs the same comparison and four headless fault captures, and exits 1 if any expected defect goes undetected. Read the cross-renderer findings separately from the fault results in `report.json`. The pilot has no automatic preview hook. Full visual and interaction review still follows the required UX review above.


For a release-wide survey, [the screen audit runner](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/fixtures/visual-check/audit.py) captures a JSON suite of named states using the same pixel comparator. Supply a built Mac binary and a new output directory. A suite entry has `state`, and optionally `stage`, `boot_frame`, or `motion_ms` for the native fixture. Pair it with a `reference` PNG, its `sha256`, and `source`, or give a `note` for a capture without a comparable reference. Paths in the suite are relative to the suite file. Keep the approved references pinned with the review. A regional pixel score indicates where to look, and a capture without a comparable reference is coverage of the native state only.


### Design handoff and cheap checks

Use the [component interchange contract](../../docs/contracts/component-interchange.md) as the handoff. Export stable part IDs, registered operations, tokens, focus order, and typed slots alongside the approved Stitch reference and its named fixture state. Keep these IDs fixed when sketches change. An agent maps the spec to Chartroom components and changes only the relevant page composition. Coordinate from the same spec on a redesign so a new layout does not silently drop an action or a focus target.

[The interchange preflight](https://github.com/Mele-Labs/armada/blob/armada-mac-v3-final/crates/armada-mac/design/fixtures/interchange/check.py) runs locally with the Python standard library. It checks version, registered tokens, allowed operation IDs, accessible names, keyboard entries, slot ownership, and the inventory of a static annotated HTML export. Pass the host operation IDs using `--operation` and the approved annotated export using `--html`. The existing Voyage row adapter still owns the round trip. A checker that validates a handoff cannot certify the GPUI implementation. Pair it with native keyboard and focus checks, semantic labels, the scoped screenshot comparison, and the required independent review.

From the repo root, the Voyage row is a small working example.

```bash
python3 crates/armada-mac/design/fixtures/interchange/check.py \
  crates/armada-mac/design/fixtures/voyage-row/edited.json \
  --html crates/armada-mac/design/fixtures/voyage-row/edited.html --operation voyage.review
```

Keep native assertions on focus, action dispatch, navigation, invalid inputs and layout or theme persistence. Put changing labels and sample values in fixture data. Inspect only the flagged screenshot regions. [Playwright ARIA snapshots](https://playwright.dev/docs/aria-snapshots) can check the HTML side. A browser accessibility scan can supplement that pass. Use the native accessibility tree and VoiceOver for GPUI. If designers move their component library to Figma, [Code Connect](https://help.figma.com/hc/en-us/articles/23920389749655-Code-Connect) can map component names and properties to shared implementations.

### Classic catalogue palette preview

App settings previews Nord and Nord Light from the existing catalogue. Translate Classic color roles into the Chartroom surface ladder, on-surface text, outlines, accent, and status roles. Leave Chartroom sizing, typography, motion, and component structure in place. Derive related containers from a mapped surface and accent, and check readable text on the normal surfaces and primary action. Keep the Chartroom option available as the default. This pilot changes the active Preview window and its controls. It does not import a Classic layout or migrate Classic's saved preferences.

The first workspace foundations use the same validated layout model as Home for section order, visibility, and surface overrides. The Preview installation saves those edits per page. Open the page controls from the page, right-click a section, or use Command-Shift-P; Escape returns focus. Command-comma opens app settings. The Shortcuts page documents the existing bindings. Rebinding and macro editing remain a separate operation-registry change.

## Interactive feedback

Use Chartroom hover feedback for actionable rows and buttons. Ease the surface emphasis in and out using the design's state-change duration. Keep the hit area, layout, and keyboard focus treatment stable throughout. Disabled controls stay quiet. Reduce Motion keeps the hover state visible and applies it immediately.

An interactive overlay must own pointer input within its painted bounds. Occlude the background hitboxes as well as drawing above them, and clear any covered hover state when opening the overlay. Mutually exclusive overlays, such as the rail Menu and main status detail, must never open together from hover or keyboard input. Replay pointer movement over an overlay item that overlaps an underlying control, then dismiss the overlay and verify the underlying control responds again. Transient menus close on an outside click, Escape, or their own toggle. Replay the outside click and toggle separately so the same click cannot close and reopen the menu.

## Notifications

A producer sends a typed event to the Mac app's asynchronous state boundary. Update the destination state and show a transient toast from the same event. A toast offers a route back to the source and can expire or be dismissed without clearing the Inbox item.

The first producer is a fixture check that completes asynchronously and makes a Sitting ready. The Fleet adapter is future work. Evaluate the existing `/events` socket and `get_events_since` cursor before adding a transport. Preserve scoped source IDs and use the cursor to resume delivery and avoid replaying toasts after reconnect.

## Fast iteration

Keep a runnable Mac-only fixture for each workflow with controlled sample data and outcomes.
Compare native captures to the exact approved design revision at the same dimensions.
Exercise the real pointer and keyboard paths on that fixture, including an edit or move for a configurable screen.
Record what was verified and which behavior uses sample data.
Keep the rebuild and preview loop independent of Classic.
Install the development app as Armada Preview in Finder and the Dock, alongside Classic.
Build preview candidates in the background.
Offer an update in Armada Preview when an agent has tested the candidate and marked it ready.
Show the availability banner in the lower-left rail only when the selected channel has a staged candidate. Keep the Update App page accessible from the rail.
Keep the current build running until the user presses Restart to update.
When an update also needs Fleet, use the same Update button and show that Fleet will update alongside it.
Only offer the pair when their versions work together.
Keep a Revert button that restores the last working compatible build.
If a candidate fails to build or start, keep the last working preview available.
Make supported text, token, and layout changes visible while the app runs.
Measure the rebuild and refresh cycle when changing the way screens are assembled.

Agents use the [preview update runbook](PREVIEW-UPDATES.md) to build, verify, and stage candidates.
