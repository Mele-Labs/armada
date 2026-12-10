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

The [Voyage row fixture](../../crates/armada-mac/design/fixtures/voyage-row/) changes the label, background token, action and action slot in HTML.
The gpui proof draws the resulting row, checks its action, and passes its export back to the HTML adapter for comparison.
