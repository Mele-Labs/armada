# A Job's kept follow-ups, and settling one

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 21 Oct 2026. `docs/concepts/session/waiting-on-the-person.md`, *Follow-ups kept for Later*.
**Additive.** No protocol number moves; the protocol ID changes with the wire it hashes.
Types live in `crates/ipc/src/sessions.rs` and `classic-final:packages/protocol/src/sessions.ts`.

| Where | Side | Change |
| --- | --- | --- |
| `SessionRecord.later` | Fleet writes, Bridge draws | `SessionLater[]`, oldest first, the open ones: `id` (`later-<n>`), `sentence`, `said_at`. Left out while empty and on an ended Job |
| `defer_later` (`POST /sessions/defer_later`, on the agent's door) | The agent calls | `DeferLater`: `sentence`, `session_id?`. Answers `LaterDeferred`: `id`, `sentence`, `open[]`. The item is kept as one read off a reply is; the same sentence, trimmed, is the item it was. 422 `fleet.later_not_deferrable` for an empty sentence; 409 `fleet.later_not_open` for one settled already |
| `settle_later` (`POST /sessions/settle_later`, on the agent's door) | The agent and Bridge call | `SettleLater`: `id`, `how` (`done`, `filed`, `dropped`, `handed`), `issue?`, `reason?`, `session_id?`. Answers `LaterSettled`: `id`, `sentence`, `open[]`. 422 `fleet.later_not_settleable` for a `filed` with no issue Fleet reads, an agent's `dropped` with no reason, or a `handed`; 409 `fleet.later_not_open` |
| `SettleLater.misread` | Bridge calls | Thumbs down, Not deferred: with `how` `dropped` the sentence is kept for good in `later_misreads`, and a near one is not kept again. Left out while false. Only the person's call may set it; an agent's is 422 `fleet.later_not_settleable` |
| `confirm_later` (`POST /sessions/later/confirm`) | Bridge calls | `ConfirmLater`: `id`, `session_id?`. Answers the `SessionRecord`. Thumbs up: the sentence is kept in `later_confirmed`, the row stays open and is still a row of a done claim. 409 `fleet.later_not_open` |
| `SessionLater.confirmed` | Fleet writes, Bridge draws | `true` once confirmed; left out while false |
| `all_done` | The agent calls | Taken; each open follow-up is a `later` row of the claim ([A done claim put to him](a-done-claim-put-to-him.md)). Refused 409 `fleet.later_open` until 1 Dec 2026 |

**Optional members are left out, never sent as `null`.** A Bridge that predates this ignores `later`; a Fleet that predates sends none.
**The agent's call and Bridge's Drop are one operation.** A call placed by a hosted Job's connection must give a reason to drop; Bridge's call places none and gives none.
A terminal Job calls with `session_id` and is read as the person's, so its drop is not held to a reason.
Migration `20261021T1500Z-session_later`: one table, read by nothing else. Migrations `20261026T1600Z-later_misreads` and `-later_confirmed`: one table each, read by `tools/lm-train` and the fold.
