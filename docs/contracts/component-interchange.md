# Component interchange

The [runtime theme architecture](runtime-themes.md) defines how renderers resolve portable appearance and semantic media references while retaining component identity.

The interchange document is UTF-8 JSON. Version 1 exchanges spec-backed components between HTML and gpui. A renderer resolves semantic tokens and binds registered operations locally.

| Field | Version 1 meaning |
| --- | --- |
| `spec_version` | Integer protocol version. Reject unsupported versions before interpreting any component. |
| `kind`, `instance_id` | Registered component kind and stable document-unique instance ID. Moving a component preserves its ID. |
| `parts` | Map from stable, kind-scoped part ID to part data. HTML emits the ID as `data-part`. gpui uses it as the local part identity. An instance ID and part ID together identify a rendered part. |
| `slots` | Map from slot name to accepted kinds and ordered child instance IDs. Each child has one parent slot. Reject unknown references, duplicate ownership and incompatible kinds. |
| `tokens`, `variant`, `density` | Semantic token bindings by property, plus names declared by the component kind. Pocket can override declared bindings by renderer variant. |
| `motion` | Named motion and an explicit Reduce Motion behavior. The renderer follows the host preference. |
| `fields` | Typed values validated against the component kind before rendering. |
| `operation`, `keys` | Registered operation ID and declared keyboard bindings on actionable parts. Renderers resolve IDs through their local allowlists. |
| `focus`, `role`, `label` | Ordered focusable part IDs, semantic roles and accessible names. Focus order follows the spec through a slot move. |
| `fixtures` | Named inputs and controlled outcomes such as loading, empty, error and recovery. Fixture operations run against fixture data. |
| `extensions` | Namespaced renderer metadata. Preserve opaque payloads on export, and surface unsupported fields when importing. |

The component kind defines its parts, slot rules, field types and allowed variants.
Only registered tokens, operations and kinds may drive rendering.
Reject a document that violates these rules before binding any operations.
Renderer-specific behavior belongs under its namespace in extensions.

On export, write current values from the rendered component model.
Compare parsed JSON values across the round trip.
Object order and whitespace are immaterial.
Part identity, child order, fields, token bindings, operations, focus, roles, labels and extension data remain significant.

## Media, plugin views and shared states

These rules extend version 1 without changing its fields, so a version 1 document stays valid and `spec_version` stays 1.
Design's [v3 reply](../../crates/armada-mac/design/engineering-handoff-v3/design-reply-2026-12-09.md) decided the plugin rules on 9 Dec 2026 and asked for this contract to be extended rather than replaced.

**Media is a typed semantic reference.**
A kind can declare a field, or an asset-bearing part, whose type is a semantic media reference, such as a crew role and state or an illustration slot.
The value names the semantic slot, never a file path, URL or theme pack.
Each renderer resolves the reference through its theme registry, with the fallback order the [runtime theme architecture](runtime-themes.md) sets.
Export writes the reference back unchanged after a theme switch.
The kind owns the alternative text; the theme supplies only the media.

**A plugin is preferably a registered kind the host renders.**
A plugin that needs a specialized view declares a bounded custom-view part on a registered kind.
The content inside that part's region owns its gestures.
The host owns block selection, placement, resizing, the drag-handle gutter outside the custom content, inspection, focus entry and exit, and accessibility integration.

**A disabled or failed plugin keeps its block.**
Block identity, placement, size, configuration, resource references and saved evidence survive when a plugin is disabled or fails.
The host draws the kind's shared unavailable state in the same place, and export writes the instance unchanged.

**Use shared states where applicable.**
Unavailable, offline, repair, loading and error are fixture outcomes a kind can expose, drawn by shared components in the native library rather than by each kind.
A kind's `fixtures` can name them without declaring them again.

The [Voyage row fixture](../../crates/armada-mac/design/fixtures/voyage-row/) changes the label, background token, action and action slot in HTML.
The gpui proof draws the resulting row, checks its action, and passes its export back to the HTML adapter for comparison.
