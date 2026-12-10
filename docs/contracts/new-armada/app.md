# New Armada app

A Voyage is a subproject. A project can hold several Voyages that share documents and repositories. Design for an active crew, a person organizing work and someone returning after a quiet week. Armada’s own redesign is the representative Voyage. The UI consumes Fleet operations and events. Durable work survives replacing the UI. [Product plan](../../../crates/armada-mac/PRODUCT-PLAN.md)

## Workspace

From first launch, add an existing repository, clone one or create one. Edit folder scope after adding it. Identify what each setup gap blocks. Missing test credentials need not prevent coding. Confirm idle repository removal and offer Undo. For a repository in use, offer to stop the linked work before removal. Home offers starting work or exploring. Navigate to a Voyage or Sitting and traverse history with Command-[ and Command-]. [Working model](../../../crates/armada-mac/WORKING-MODEL.md)

Keep one document identity across pages and Voyages. Auto-file new artifacts in their originating Voyage and allow moving them. Preserve paragraph links across moves and renames, show each file’s changelog, and open receipts at the reviewed revision with a link to current. A conflicting paragraph save preserves the first save and returns both texts. Render live results, inline images, durable resource links and saved evidence in threads. Search returns likely documents with their source Voyage and matching passages. [Document journey](../../../crates/armada-mac/PRODUCT-PLAN.md#find-the-work-after-the-voyage-ends)

## Components and extensions

Reuse registered components across pages. Resolve words through language files, appearance through semantic tokens and artwork through semantic slots. Share accessible names, keyboard operations and focus behavior across renderers. Use the existing [interchange](../component-interchange.md) and [runtime themes](../runtime-themes.md). Midnight supplies the flagship built-in appearance.

Give blocks reserved handles, continuous resize feedback within legal bounds, and identical keyboard and pointer placement destinations. Commit one undo entry per drag and none on cancellation. Preserve reading order at narrow widths. Return focus to the originating control when an inspector closes. [Design reply](../../../crates/armada-mac/design/engineering-handoff-v3/design-reply-2026-12-09.md)

Enable plugins per project and let the person place contributed destinations. Support movable live blocks, cards and links. Plugin-created pages live beside personal Voyage pages. Surface import in the command palette and Voyage Add menu. Group incoming revisions in one Inbox item and offer a reply in the Voyage. Preserve historical evidence when a plugin disappears. [Engineering handoff](../../../crates/armada-mac/design/engineering-handoff-v3/START-HERE.md)

**Acceptance.** Exercise the same redesign Voyage in all three workspace situations. Verify pointer and keyboard behavior, focus, accessible names, reduced motion, layout persistence and screenshot fidelity against a pinned design. Stage tested builds for an explicit Update with Revert. [Foundations](../../../crates/armada-mac/FOUNDATIONS.md) · [Updates](../../../crates/armada-mac/PREVIEW-UPDATES.md)
