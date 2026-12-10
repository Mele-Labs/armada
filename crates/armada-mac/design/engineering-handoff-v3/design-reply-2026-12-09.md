# Design's reply to engineering-to-design v3 (revision bef0a31), 9 Dec 2026

Relayed by Nick, verbatim.

I've reviewed engineering-to-design v3 at revision bef0a31. The design and engineering directions are substantially aligned.

I agree with retaining one component interchange contract, separating presentation from application state, using host-owned extension boundaries and validating existing component families rather than commissioning exhaustive product workflows.

Design recommends the following decisions:

THEMES

- Personal application-wide theme selection as the initial default.
- Independent appearance, crew and illustration packs.
- Isolated theme previews, with an optional full-window preview.
- Theme switching preserves focus, selection, drafts, scroll anchors, layout identities and running work.
- Historical screenshot and receipt evidence retains its original appearance.
- Missing character states fall back to the selected pack's neutral pose, then the built-in role asset, then a generic host avatar.
- Optional illustrations may be omitted gracefully.
- Typography, geometry and motion are themeable within supported accessibility and layout constraints.
- Themes cannot alter operations, permissions, agent responsibilities or project state.

PLUGINS

- Host-rendered registered components should be preferred for ordinary content.
- Specialized custom views are supported within a bounded host-owned surface.
- The host owns block selection, placement, resizing, drag handles, inspection, focus entry and exit, and accessibility integration.
- Plugin content owns gestures inside its designated content region.
- Plugin disablement or failure preserves block identity, placement, size, configuration, resource references and saved evidence.
- Shared unavailable, offline, repair, loading and error states should be part of the native component library.

SPATIAL INTERACTIONS

- Reserved drag-handle gutters outside custom content.
- Continuous resize feedback within legal layout constraints.
- Size presets are shortcuts rather than universal sizing restrictions.
- Pointer and keyboard placement use the same legal destinations.
- One undo entry per committed drag; none for cancellation.
- At narrow widths, preserve document reading order and use focused reference or inspector surfaces when necessary.
- Restore focus to the originating control or block when dismissing those surfaces.

CHARACTER ARTWORK

The canonical role inventory changes our original six-character concept.

We will retain the First mate fox, Navigator owl, Lookout rabbit and Quartermaster otter. The existing beaver concept will be adapted to Carpenter. Bosun and Surveyor need finalized artwork assignments.

We accept the proposed semantic display states as the basis for artwork production, subject to engineering mapping actual runtime events to those states.

We will initially deliver neutral, thinking and working stills, with consistent framing, transparent edges, crop-safe bounds and posters. We will defer final animation encoding until the native playback and resource-budget proof.

DESIGN VALIDATION

The consolidated Stitch spatial study is complete at the visual-specimen level. Native interaction validation remains necessary.

The remaining design work will focus on rich content and resource presentation, extensible component states, theme independence and representative workspace compositions.

We agree to use Armada's own redesign Voyage as the primary acceptance fixture rather than extend the migration scenario.

Please proceed with the minimum runtime theme and plugin-host architectural proofs, extending the existing component interchange contract.

We would also like the native Design Lab to become the primary component acceptance environment. It should eventually support side-by-side reference comparison, state selection, theme switching, width constraints and Reduce Motion.

The current native screenshots demonstrate useful functionality but remain visually closer to the previous restrained direction than the approved expressive Midnight references. We should explicitly validate visual fidelity, not just functionality and token usage.

We will provide the consolidated Stitch references and production artwork as separate versioned design inputs.
