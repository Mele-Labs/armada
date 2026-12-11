# His other Macs, Fleet's half: `share_sessions` and ten more

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Two of his Macs pair, and each Mac's Phone Gateway holds a signed link to the other's.
The Gateway runs inside Fleet's process and reaches Fleet only over loopback, so what it sends the other Mac and what it takes from it are Fleet routes like any other.
The pairing and the link are the Gateway's: [Phone](../../concepts/pocket.md).

**What leaves this Mac has passed the share filter** (`crates/fleet/src/share.rs`), read at the moment of sending: only a Job in a project with `shared_with_macs` on, its thread, its live changes and its bug reports, and the shared projects themselves with their tasks.
A Job in an unshared project and a Job in none are one case, and nothing of either leaves.
**What arrives is kept with the sending Mac's id**, in the store's `other_mac_sessions`, `other_mac_bug_reports` and `other_mac_projects`, so a Mac that is asleep still has its rows drawn after Fleet restarts.
No thread is kept: it is read through the link each time.

A Job held from another Mac is not one of this Mac's Jobs.
An act on it is sent to the Mac that holds it, as *Acting across Macs* below says, and is never run here.
What is said of it reaches the event stream only: Fleet's own listeners, such as the calls on the person, never hear it.
A row or project held from another Mac never goes back out through `/other_mac/*`, so what one Mac shares never reaches a third.

**A project held from another Mac is a copy, and the Mac that holds it is its authority.**
A task act on a copy is sent through the link to that Mac, which runs it with its own code and answers its shared projects, and the answer is the copy.
Where that Mac cannot be reached, the act is kept in `other_mac_project_acts`, shown on the copy at once, and sent oldest first when the link next opens, each with `at`, when he made it.
The holder keeps when each field of a task (title, notes, state, place) was last edited, and an act older than a field's time leaves that field as it is.
The protocol ID moves with the files below, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/macs.ts`, written by hand, field for field.

| Where | Side | Change |
| --- | --- | --- |
| `SessionRecord.mac` | Fleet writes, Bridge reads | `mac?: string`, the id of the paired Mac that holds the Job. **Absent means this Mac.** |
| `BugReport.mac` | Fleet writes, Bridge reads | `mac?: string`, the id of the paired Mac whose Job filed it. Absent means this Mac |
| `list_sessions` | Bridge calls | Lists the rows held from every paired Mac beside this Mac's own, in every view, under the same `manifest_id`, `q` and `state` filters, newest seen first. A `summary` row carries `mac` as the record does, absent for this Mac's own |
| `session.removed` | Fleet sends | `{ session_id }`: a row held from another Mac went, so a client holding it drops it. Sent once for each row a `hold_other_mac_sessions` replace leaves out and each row a `forget_other_mac` drops. Never sent for this Mac's own Jobs, and never sent on to another Mac |
| `Project.mac` | Fleet writes, Bridge reads | `mac?: string`, the id of the paired Mac that holds the project, where this is a copy. Absent means this Mac's own |
| `list_projects` | Bridge calls | Lists the copies of every paired Mac's shared projects after this Mac's own, each with `mac`. A task act on a copy's row goes to its Mac, as `project_act_from_mac`, and so do `edit_project`, `set_project_workflow` (from the copy's values as shown) and `delete_project` on a copy. A Job link, a repository move and a move between Macs are 409 `fleet.other_mac_project_held`, "Only Mac <id> can change this project." An edit that names a `place` is refused whole, 409 `fleet.other_mac_project_held`, "Only Mac <id> can choose where this project's file is kept, since that Mac writes it." `set_project_store` and `deploy_project_store` on a copy are 409 `fleet.other_mac_project_held`, "Only Mac <id> can set this project's store, since the join and the deploy run there with its sign-in." `get_values`, `list_project_issues`, `get_project_claims` and `get_project_store` for a copy answer here, from what the copy carries over this Mac's own layers and repositories. |
| `Project.first_mate` | Fleet writes, Bridge reads | On a copy, the first mate's contract its Mac keeps for the project, where one is saved, sent again whenever that Mac saves it. `get_first_mate` on a copy answers it, or a default contract where none is saved, with a save queued on the copy shown. `save_first_mate` on a copy is sent to its Mac as the `save_first_mate` act of `project_act_from_mac`, checked here first, and answers the contract as the copy shows it. `list_first_mate_acts` on a copy is read from its Mac each time as `share_first_mate_acts`, and `undo_first_mate_act` is sent there at once as `undo_first_mate_act_from_mac`, never queued: where that Mac cannot be reached it is 500 `fleet.other_mac_unreachable`, "<name> can't be reached, so nothing was undone." The first mate's row crosses with the project's Jobs, marked `operator`, and an answer to its items runs on its Mac as for any Job held from there |
| `projects.changed` | Fleet sends | Carries this Mac's projects and every copy, whole, whichever changed |
| `list_bug_reports` | Bridge calls | Lists the reports held from every paired Mac beside this Mac's own, newest first |
| `bug_reports.changed` | Fleet sends | Carries this Mac's reports and every other Mac's, whole, whichever Mac's changed |
| `get_session` | Bridge and the phone call | For a Job held from another Mac, read from that Mac's Fleet through the link as `share_job_session` there, each time, and kept nowhere here. With `last` and `before` the window is cut on the Mac that holds the Job, so only it crosses the link, and `older` says more stand before it. The row carries that Mac's `mac`, as its row in the list does. What the Mac refuses is passed on with its own status, code and sentence |
| `get_job_thread` | Bridge calls | For a Job held from another Mac, read from that Mac's Fleet through the link, as `share_job_thread` there. What it refuses is passed on with its own code and sentence; a link that cannot reach it is 500 `fleet.other_mac_unreachable` |
| `share_sessions` | the Gateway calls | `GET /other_mac/sessions`, answered with `SessionList`: this Mac's own Jobs in a shared project, whole |
| `share_bug_reports` | the Gateway calls | `GET /other_mac/bug_reports`, answered with `BugReports`: this Mac's own reports whose Job is in a shared project |
| `share_preview_offers` | the Gateway calls | `GET /other_mac/preview_offers`, answered with `PreviewOffers`: this Mac's own ready offers that are on origin, cut. `preview_offers.changed` crosses cut the same way |
| `share_projects` | the Gateway calls | `GET /other_mac/projects`, answered with `Projects`: this Mac's own shared projects with their tasks; never a copy, never a loose task |
| `share_events` | the Gateway calls | `GET /other_mac/events`, a WebSocket framed as `/events`: `resync` first, then each event the share filter lets through, whole or cut, at its own cursor; `missed` and `resync` pass as they are |
| `share_job_session` | the Gateway calls | `GET /other_mac/session?session_id=&last=&before=`, answered as `get_session`, with `SessionThread`. With `last` the thread is cut to the newest `last` rows, or the `last` before the row `before`, before it is sent. Any Job not shared is 404 `fleet.no_such_session`, worded as for a Job that does not exist |
| `share_first_mate_acts` | the Gateway calls | `GET /other_mac/first_mate_acts?project=&since=`, answered as `list_first_mate_acts`. A project not shared, or one this Mac does not have, is 404 `fleet.no_such_project`, worded as for a project that does not exist |
| `undo_first_mate_act_from_mac` | the other Mac's Gateway calls | `POST /other_mac/first_mate_undo`, body `FirstMateUndoFromMac { project, act, undo }`, run as `undo_first_mate_act` and answered with the `FirstMateAct`. A project not shared is 404 `fleet.no_such_project` |
| `share_job_thread` | the Gateway calls | `GET /other_mac/thread?session_id=&before=&limit=&upto=`, answered as `get_job_thread`. Any Job not shared is 404 `fleet.no_such_session`, worded as for a Job that does not exist |
| `get_job_artifacts`, `get_artifact_page`, `get_margin_threads` | Bridge calls | For a Job held from another Mac, read from that Mac's Fleet through the link as `share_job_artifacts`, `share_job_artifact_page` and `share_job_margin` there, each time, and kept nowhere here. What it refuses is passed on with its own status, code and sentence; a link that cannot reach it is 500 `fleet.other_mac_unreachable` |
| `share_job_artifacts` | the Gateway calls | `GET /other_mac/artifacts?session_id=`, answered as `get_job_artifacts`. Any Job not shared is 404 `fleet.no_such_session`, worded as for a Job that does not exist |
| `share_job_artifact_page` | the Gateway calls | `GET /other_mac/artifact_page?session_id=&artifact=&revision=&host_kit=`, answered as `ArtifactPageShared { revision, html, policy }`, since a header does not cross the link: the Mac that asked sends its own caller the page as `get_artifact_page` does, `policy` as `Content-Security-Policy`. Refused as `share_job_artifacts` is, and as `get_artifact_page` refuses what the Job does not hold |
| `share_job_margin` | the Gateway calls | `GET /other_mac/margin?session_id=&document=`, answered as `get_margin_threads`. Refused as `share_job_artifacts` is, and as `get_margin_threads` refuses what the Job does not hold |
| `share_job_page` | the Gateway calls | `GET /other_mac/page?session_id=&port=`, answered 204, before each page request another Mac sends: the Job shared, and `port` one a window it showed or a server it started that is serving stands on, on loopback. Any Job not shared is 404 `fleet.no_such_session`; a port it does not show is 404 `fleet.other_mac_page_not_shown` |
| `open_other_mac_page` | Bridge calls | `POST /sessions/other_mac_page`, body `OpenOtherMacPage { session_id, url }`, answered `OtherMacPageOpened { url }`: for a Job held from another Mac, an address on this Mac's loopback the Gateway signs through to it, path and query kept. That Mac asleep is 409 `fleet.other_mac_asleep` with `fields.since` and `fields.mac`. See *Pages across Macs* |
| `share_job_terminal` | the other Mac's Gateway calls | `POST /other_mac/terminal`, body `TerminalFromMac` tagged by `kind`: `open`, `list`, `write`, `resize` or `stop`, answered as `open_terminal`, `list_terminals`, `write_session_run`, `resize_session_run` and `stop_session_run` answer at home. Any Job not shared, and any run that is not one of that Job's open terminals, is 404 `fleet.no_such_session`, worded as for a Job that does not exist |
| `share_job_terminal_output` | the other Mac's Gateway calls | `GET /other_mac/terminal/observe?session_id=&run_id=`, a WebSocket answered as `observe_session_run`, refused as `share_job_terminal` |
| `move_job_to_mac` | Bridge calls | `POST /sessions/move_to_mac`, body `MoveJobToMac { session_id, mac? }`, answered with the Job's row, `hosted.moving_to_mac` set. See *Moving a Job between Macs* |
| `share_job_conversation` | the other Mac's Gateway calls | `GET /other_mac/conversation?session_id=&from=`, a piece of a moving Job's conversation as bytes, at most 512 KiB, answered only to the Mac it moves to. See *Moving a Job between Macs* |
| `hold_other_mac_sessions` | the Gateway calls | `PUT /other_macs/sessions`, body `OtherMacSessions { mac, sessions }`: every row that Mac shares, replacing all held from it, each stamped with `mac`. `session.changed` for each row new or changed, `session.removed` for each row left out. Answers `MacNamed` |
| `hold_other_mac_projects` | the Gateway calls | `PUT /other_macs/projects`, body `OtherMacProjects { mac, projects }`, replacing every copy held from it, then `projects.changed` where a copy changed. Edits queued for that Mac are then sent. Answers `MacNamed` |
| `project_act_from_mac` | the other Mac's Gateway calls | `POST /other_mac/project_act`, body `ProjectActFromMac { act, at? }`, `act` one of a copy's task acts tagged by `kind`. Run only in a shared project; any other is refused as a row or project that does not exist. Answers `Projects` as `share_projects`. **A merge's two parts are also `act` kinds**: `absorb { kept, gone, from_gone }` runs on the Mac that holds `kept`, which must be shared. It keeps the rows of `gone` (a `Project` snapshot of its id, name, members, values and rows) under their own ids, a held one open, joins the members, applies the values and moves its own Jobs in `gone` into `kept`; a replay adds nothing. `give_up { gone, into, absorbed }` runs on the Mac that holds `gone`, which must be shared. It sends every row not in `absorbed` to the Mac that holds `into` as an add, moves its Jobs, and deletes the project, its tasks and its file in Kit's folder or a synced folder; a bucket's file is left. A queued `give_up` hides the copy of `gone`, and a queued `absorb` hides this Mac's own `gone` and shows its rows on the copy of `kept`, until the other Mac answers. `merge_projects` sends them. `edit_project { project, edit }` runs `edit_project` on the Mac that holds `project`, which must be shared; an `edit` that names a `place` is 422 `fleet.project_place_refused`. `delete_project { project }` runs `delete_project` there. `save_first_mate { project, contract }` runs `save_first_mate` there, unless `at` is older than the contract it keeps. A queued `edit_project` shows its name, members, values and share switch on the copy at once, and a queued `delete_project` hides the copy. A queued `save_first_mate` shows its contract on the copy at once |
| `share_kit`, `hold_other_mac_kit`, `kit_settle_from_mac` | the Gateways call | This Mac's Kit offered, another Mac's taken, and a clash it settled. See [Kit over the Mac link](kit-over-the-mac-link.md) |
| `share_home_layout`, `hold_other_mac_home_layout` | the Gateways call | The Cockpit home's layout offered with its save's stamp, and another Mac's taken where its save is the later. See [Projects](projects.md), *The Cockpit home's layout* |
| `hold_other_mac_bug_reports` | the Gateway calls | `PUT /other_macs/bug_reports`, body `OtherMacBugReports { mac, reports }`, replacing all held from it, then `bug_reports.changed`. Answers `MacNamed` |
| `hold_other_mac_preview_offers` | the Gateway calls | `PUT /other_macs/preview_offers`, body `OtherMacPreviewOffers { mac, offers }`, replacing all held from it, then a check of both Macs' offers. Answers `MacNamed` |
| `hold_other_mac_event` | the Gateway calls | `POST /other_macs/event`, body `OtherMacEvent { mac, event }`. `session.changed` is kept and published; `session.row`, `session.subagent`, `job_thread.tail` and `job_thread.changed` are published only for a Job held from that Mac, else 404 `fleet.other_mac_job_not_held`; `bug_reports.changed` is kept as the `PUT`; `preview_offers.changed` is kept as the `PUT` and not published as this Mac's own; `projects.changed` replaces the copies as the `PUT` does; any other kind is 422 `fleet.other_mac_event_not_kept`. Answers `MacNamed` |
| `act_from_mac` | the other Mac's Gateway calls | `POST /other_mac/act`, body `MacAct { id, act, at }`, header `x-armada-mac`. See *Acting across Macs* |
| `update_mac` | Bridge, the other Mac's Gateway, or `scripts/restart-build` calls | `POST /macs/update`, body `UpdateMac`, answered `FleetBuildChanging` with a 202. This Mac restarts with `--adopt`, or the other Mac is asked through `/other_mac/update`, the one call a frozen link carries. A call from another Mac may only move this Mac. See [update_mac](../../../crates/ipc/operations/update_mac.toml) and [Pocket](../../concepts/pocket.md), *Builds that differ* |
| `hold_refresh_claim` | the other Mac's Gateway calls | `POST /other_mac/refresh_claim`, body `RefreshClaimSent { claim }`, `claim` a `RefreshClaim { mac, name, stage?, at }` or `null`, header `x-armada-mac`, answered 204. The Refresh that Mac pressed and has under way, told when it is accepted, on each stage and when it ends. Held in memory only, shown as `get_fleet_build`'s `refresh`, lapsing after twenty quiet minutes; while one stands a second restart press here is refused 409 `fleet.build_restarting`. See [hold_refresh_claim](../../../crates/ipc/operations/hold_refresh_claim.toml) |
| `list_queued` | Bridge calls | `GET /queued`, optional `?mac=`, answered with `QueuedList { queued }` of `Queued { id, mac, act, since, refused? }`, oldest first |
| `take_back_queued` | Bridge calls | `POST /queued/take_back`, body `TakeBack { id }`, answered with `QueuedList`; 404 `fleet.queued_not_found`, 409 `fleet.queued_in_flight` |
| `queued.changed` | Fleet sends | `QueuedList`, whole, to Bridge alone, whenever an act is kept, sent, refused or taken back |
| `forget_other_mac` | the Gateway calls | `POST /other_macs/forget`, body `MacNamed`: every row, report, project copy and queued edit held from it dropped, `session.removed` for each row, then `bug_reports.changed`. Answers `MacNamed` |
| `hold_mac_claims` | the Gateway calls | `PUT /other_macs/claims`, body `MacClaimsWaiting { claims }`: every other Mac waiting for his Confirm here, replacing all held, each a `mac_pairing` call on him ([What calls the person](a-jobs-calls.md)). Answers the same |

A blank `mac` on any of the five the Gateway hands in is 422 `fleet.other_mac_unnamed`.

**Only the Gateway hands Fleet another Mac's rows.**
The five routes it hands them in on, `hold_mac_claims` and `project_act_from_mac` are in `api::callers::THE_PERSONS_OWN`, so a call to one from inside a Job, around the door, is 403 `api.the_persons_own`: "only the person pairs his other Macs, from Bridge".
This Mac's Phone Gateway calls them from inside Fleet's own process, which no Job holds.
The call is placed by the process holding the connection, never by `x-armada-caller`, and the Gateway runs in Fleet's own process, which no Job holds.

**A row a replace or a forget drops leaves `list_sessions` at once, and `session.removed` says so.**
Electron's main process ignores a kind it does not know (`classic-final:apps/desktop/src/main/arrivals.ts`, the last lines of `applyArrival`), so Electron keeps drawing the row until its next resync.

## Acting across Macs

An act on a Job held from another Mac goes to that Mac: `send_session_message`, `send_session_notes`, `answer_session_ask`, `answer_waiting`, `answer_waiting_parts`, `approve_plan`, `send_plan_changes`, `answer_sketch`, `answer_document`, `press_page_action`, `cast_page_vote`, `mark_artifact_seen`, `archive_artifact`, `restore_artifact`, `answer_part`, `answer_ready_to_try`, `stop_session`, `close_session`, `pause_session`, `resume_session`, `snooze_session`, `dismiss_waiting`, `dismiss_check_finding` and `merge_pull_request_by_number` find that no Job of this Mac has the id, and send the act as `MacAct { id, act, at }` to the Mac that holds it.
**`merge` goes only where no Job of this Mac owns the pull request and a Job held from another Mac does**, and that Job's id rides in the act.
**`finding_dismiss` goes only where no Job of this Mac has a review round on the pull request and a Job held from another Mac carries its review card**, and that Job's id rides in the act beside the `DismissCheckFinding`; the holder refuses it, as an act on nothing, unless that Job has a review round on the pull request.
`/sessions/start` and `/sessions/dispatch` read `mac` beside their own body (`StartOn`, `DispatchOn`): absent runs here as before, a Mac this Fleet holds anything from sends the start there, and any other is 404 `fleet.other_mac_not_linked`.
The row that comes back is kept as that Mac's, and answered with its `mac`.
`act` is `{ kind, body }`, `kind` one of `message`, `notes`, `ask_answer`, `waiting_answer`, `waiting_answer_parts`, `plan_approve`, `plan_changes`, `sketch_answer`, `document_answer`, `answer_read`, `artifact_press`, `artifact_vote`, `artifact_seen`, `artifact_archive`, `artifact_restore`, `artifact_part_answer`, `ready_answer`, `margin_comment`, `margin_send_held`, `margin_act`, `stop`, `pause`, `resume`, `snooze`, `waiting_dismiss`, `finding_dismiss`, `merge`, `start` and `dispatch`, `body` the body of the route of that name, or `job_message`, `hold_note` or `note_back`, which no route of the person's takes (*Messages and alerts*, *Notes for the first mate*).
**An artifact act is the person's, never a Job's.** The six `artifact_*` acts are sent only for a call that did not come through a Job's connection, so a Job cannot press, vote on or archive an artifact of another Mac's Job as him; the sketch, page and draft routes of a Job's own door stay as they were.
**`ready_answer` goes only where the build he runs on this Mac holds the card's branch at its tip**, read as a card's `in_build` is, so he answers what he tried here; otherwise it is 409 `fleet.ready_not_in_build`, "Your build does not hold this branch yet.
Refresh preview first.", and nothing is sent or kept.
**A card tried in the Job's slot (`in_slot`) is the exception**: it has no build to hold, so its answer goes from either Mac.
This Mac reads the Job's thread from the Mac that holds it to see which card it is, since that Mac's preview decides it.
**Where it cannot read it, its build does not hold the branch, and the Job is of a repository this Mac serves that has no `scripts/preview`**, the answer goes as the act `ready_answer_unread` (same body as `ready_answer`), queued while the holder sleeps.
Where this Mac is not sure it is refused at once as above.
The holder runs it only for a card tried in its Job's slot, and refuses a preview's card with the same 409 `fleet.ready_not_in_build`.
`answer_ready_to_try` is his alone, so a Job's call never reaches it.
A Job held from another Mac is read through the link with each `ready_to_try` card's `in_build` read again against this Mac's build, in `get_job_thread` and in each `job_thread.tail` that crosses, since that Mac read it against its own.
His Edit (`save_artifact_edit`) is not an act across Macs, and is refused for a Job held from another Mac.
The tool-gate hook is not carried, since no person makes it.

**The holding Mac** runs the act through the handler its own route has, so each status and refusal is the one it gives at home, under the door `mac` (`x-armada-caller: mac`, with the sender in `x-armada-mac`; `Via::Mac`, a person's own press on another of his Macs).
It first reads the share filter: a Job not in a shared project, one it does not hold and one held from a third Mac are 404 `fleet.no_such_session`, a start into a project not shared, or into one without that repository, 404 `fleet.no_such_project`, and nothing is written, a stored answer included.
A start that names `fork`, `root` or `after` is 422 `fleet.start_from_mac_reaches`; `on_your_words` is dropped.
It runs each `(Mac, id)` once: the status and body of the first answer under 500 are kept in `other_mac_acts_run` for a week with the door and the act's kind, and a repeat is answered with them.
An act may weigh 64 MB on its Gateway's `/api/mac/act` and on Fleet's `/other_mac/act`, as much as a message here, since it carries a message's or a note's pictures; both took axum's 2 MB default until 27 Nov.
A project act may weigh as much on the Gateway's `/api/mac/project_act` and on Fleet's `/other_mac/project_act`, since a task's notes ride in it whole (armada-k2ko).
A 413 the holding Mac answers as bare text, its Gateway's or an older Fleet's, reaches Bridge as 413 `request.too_large` naming that Mac, the send's size and what helps.

**The sending Mac keeps an act it cannot send.** A call that failed, a 401 and a 5xx are not answers; the act is kept in `other_mac_project_acts`, the queue the project edits use, with `kind` `job`, its `id` and `refused`, and answered 202 with the `Queued`.
A Mac with acts waiting is never sent a newer act ahead of them.
They are sent oldest first when the Mac next speaks, by the same task as the edits, each under its own `id`.
An answer drops it, and a 4xx keeps it with the Mac's words in `refused`, no longer sent, and the acts after it go on.
`take_back_queued` drops one under the Mac's send guard, and is 409 while that Mac's queue is being sent.

**A terminal of a Job held from another Mac is that Mac's.**
`open_terminal` of such a Job, and `list_terminals` Bridge makes of one, go to it as `share_job_terminal`, and this Fleet keeps in memory which Mac and Job each run it was answered belongs to.
`write_session_run`, `resize_session_run`, `stop_session_run` and `observe_session_run` on one of those runs go there too: typing one keystroke at a time, in the order it came, and never into the queue.
A keystroke the link cannot carry is 500 `fleet.other_mac_unreachable`.
The output stream ending without `exited`, as when that Mac sleeps or the link drops, is answered `exited` with `code: null` and `stopped: false`, and the run is forgotten here, so a keystroke after it is refused as on a run that has ended.
`share_job_terminal` is in `api::callers::THE_PERSONS_OWN`, so a Job typing around the door cannot type as another Mac.

## Moving a Job between Macs

`move_job_to_mac` moves a hosted Job in a shared project to the other Mac.
Pressed on the Mac that holds it, `mac` names where it goes; pressed on the other Mac, the call is sent to the holder as the act `move`, and the Job comes to the Mac that sent it.
A Job in a project that is not shared is 404 `fleet.no_such_session`, as for no Job, and an ended, paused, on-your-words or already moving Job is 409 `fleet.session_not_movable`.
While it waits, `hosted.moving_to_mac` names the Mac it is going to.

**The Mac it leaves waits for the turn** and the agents it started, as a move into a slot does, then pauses it, so its work is committed to its branch and its slot is freed, and pushes the branch.
It sends the act `arrive`, body `ArrivingJob { record, branch, conversation }`, where `conversation` is the conversation file's length and SHA-256.
A push that fails, or an `arrive` refused or unsent, resumes the Job there and tells it why.

**A Job lands in the project it was in**, which the Mac it goes to holds as its own shared project, where the Job is coming home, or as a copy of the sending Mac's; any other is 404 `fleet.no_such_project`, as for a start.
**A Job in a project held as a copy passes the share filter**, since only a shared project is copied, so the Job stays the sending Mac's to see.

**The Mac it goes to answers `arrive` at once, 202 with the row**, then reads the conversation through `share_job_conversation`, `GET /other_mac/conversation?session_id=&from=` behind the Gateway's signed `/api/mac/conversation`, in pieces of 512 KiB, under the link's 1 MiB for a body.
That read is answered only to the Mac the Job is moving to, once its turn is over.
The bytes are checked against the length and hash and kept where the CLI looks from the repository's root, and every older copy of the same conversation on that Mac is removed.
The Job is kept under the same id, keeping `started_at`, with the pull requests it held, paused on the pushed branch; its Resume leases a fresh slot onto that branch, fetching it from `origin`, and starts the CLI with `--resume`.
Then it sends the act `move_settled`, body `MoveSettled { session_id, refused }`, through the queue above, so a dropped link delays it and loses nothing.

**Only `move_settled` ends the Job on the Mac it left**, with `end_reason` `moved_to_mac` and everything it held given back, and a `session.removed` to Bridge.
Until it arrives the Job stays paused there, so a read that outlives the link's 15 seconds of patience never leaves it running on both Macs.
A row ended `moved_to_mac` never crosses again, and in `list_sessions` and `mac_holding` the other Mac's row of the same id stands in its place, so the Job keeps its place in both lists with the other Mac's `mac`.
A `refused` resumes it where it was.

## Messages and alerts

**A Job's `SendMessage` to a Job his other Mac holds crosses as one more act**, `job_message`, body `JobMessage { from, title, to, text }`, through the door and queue above.
`message_reach` allows an address no Job of this Mac has where it is a live Job held from another Mac and the writer is in a shared project; a private writer is refused as for an address no Job has (`refused_to`, `Unreachable::Unknown`), so it learns nothing of what the other Mac holds.
The holding Mac's share filter answers for the receiver, so a message into a private Job is 404 `fleet.no_such_session` as for no Job; one into an ended Job is 409 `fleet.message_job_ended`, and one into a paused Job is 409 `fleet.message_job_paused`; the writer gets a Fleet note with its words.
The receiver's row is the `Message` a Job on the same Mac gets, with `SessionVoice::Session.mac` the sending Mac's id.
**A receiver whose agent runs is sent it as a turn**, since the CLI's own delivery reaches no process on another Mac.
**The sender's own row stays the call's `Tool` row**: its `message.to.session_id` names the receiver, whose list row carries `mac`.

**The other Mac's shared Jobs call here as this Mac's do.** `relay` reaches no tap, so the rows held from another Mac are handed to the calls keeper where they are kept: each changed row of `hold_other_mac_sessions` and each `session.changed` of `hold_other_mac_event`.
A Mac's first rows, with none held from it before, are heard quietly: what stood before the link is no news.
A row that comes back unchanged after a sleep is not heard again, and a row a replace or a forget drops leaves the calls.
`StandingCall.mac` names the Mac; `CallArrival` carries none, and Bridge reads it off the call or the row.
`get_needs_you` reads a Job held from another Mac off its held row.

## Notes for the first mate

**A bug report or a note of his made on one Mac goes to Armada's first mate on the Mac that holds its shared project**, where no first mate runs on the Mac it was made on.
That first mate is the one of a shared project whose copy on the sending Mac lists Armada's own repository.
A bug report crosses only where the Job that filed it is in a shared project, and a note only where the project it would start a Job in is shared, or it was left unsent on Armada's repository.
It crosses as the act `hold_note`, body `NoteFromMac { id, kind, project, title, words, session_id, job_title, held_at }`, answered `NoteTaken { taken }`.
The holding Mac's share filter answers for `project`, as for a start, and it takes the note only where that project holds Armada's repository, its first mate is on and running, and fifteen minutes have not passed since `held_at`.
A note it takes is held for its first mate as one made there is, with `from_mac`, and told to it once, naming his other Mac.

**The sending Mac takes the direct way at once on any answer but taken**: a report is his on its list, and a note starts its Job or is filed as an ask, as it is without a first mate.
**One it cannot send waits in the queue above**, with `kind` `note`, kept off his list, and goes when that Mac next speaks.
This Mac cannot tell a dropped link from the other Mac asleep or off, so a note waits no longer than the first mate's own fifteen-minute hold, then takes the direct way, and its act is taken out of the queue, so it never reaches that first mate after.
`act_id` is `hold_note-<id>`, so a retry is answered once.

**Its end crosses back as `note_back`**, body `NoteBack { id, settled?, lapsed_at? }`, through the same queue, while the project is still shared.
`settle_note` keeps what the first mate did and sends it, and a Job held from the sending Mac is an outcome it takes, since the first mate messages a Job there through that Mac's Fleet (*Messages and alerts*).
A note whose first mate stops, or whose hold passes, unsettled, sends `lapsed_at`, and the sending Mac takes the direct way unless it took it already.
The sending Mac keeps `settled` on the note's row, with `NoteSettled.mac` naming the Mac whose first mate settled it, and `FirstMateNote.mac` names the Mac a note went to.
A `note_back` for a note never sent to that Mac is 404 `fleet.no_such_held_note`.

## Pages across Macs

A walk or a dev server of a Job held from another Mac opens on this one through the signed link, and nowhere else.
Bridge asks `open_other_mac_page` with the address the row names, on the other Mac's loopback.
This Mac's Gateway asks the other's `/api/mac/page`, signed, which that Fleet answers as `share_job_page`, and then opens one loopback port here for that Job and page port.
Every request to that port is signed and sent to `/api/mac/page/<job>/<port>/<path>` on the other Gateway, which asks `share_job_page` again and only then sends it on to `127.0.0.1:<port>`.
**A port of its own keeps the page's origin**, so its absolute paths resolve as they do at home.
An unsigned call gets no page, and turning sharing off stops an open page at its next request.
Pages are read whole, no redirect is followed, and a dev server's live-reload socket does not cross: he reloads by hand.

