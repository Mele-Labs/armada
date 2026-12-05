# A file in any copy, read and saved: `read_file`, `save_file`, `start_job_with_edit`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 5 Dec 2026. The native file viewer's wire.
**Additive**: three operations, three routes, the five types they carry and four error codes; no event kind and no change to a type already on the wire.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.

| Where | Side | Carries |
| --- | --- | --- |
| `read_file` (`GET /files/read?manifest_id=&session_id=&path=`, `agent_access = "No"`) | Bridge sends, Fleet answers 200 | Answers `FileRead` `{ path, version, file }`, `file` the `RepositoryFile` `get_repository_file` answers |
| `save_file` (`POST /files/save`, `Bridge only`) | Bridge sends, Fleet answers 200 | `SaveFile` `{ manifest_id?, session_id?, path, text, version }`; answers `FileSaved` `{ path, version, told }` |
| `start_job_with_edit` (`POST /files/start_job`, `Bridge only`) | Bridge sends, Fleet answers 200 | `StartJobWithEdit` `{ manifest_id, path }`; answers `JobWithEdit` `{ session_id }` |

**The request names the copy.**
`manifest_id` is his checkout of that repository, the working copy on disk.
`session_id` is a Job's copy, its slot, the `cwd` its ledger row holds.
With neither, `path` is a file anywhere on this Mac, absolute or led by `~`.
Naming both is refused.

**A path stays inside its copy.**
Fleet canonicalises it, links followed, and it must land on a regular file strictly inside the copy, so `../` and a link that points out are refused alike.
The answer's `path` is where the file is, absolute.

**`version` is the lowercase hex SHA-256 of the bytes read**, sent back whole on a save.
A save reads the disk, compares, and goes down through the Manifest's own guarded save, which compares the text again and renames over the file keeping its mode.
A write landing between the read and the save is refused, and nothing is written.
A save never makes a file: one gone since the read has moved too.
`FileSaved.version` is the version of what is now on disk, for the next save.

**A save in a Job's copy tells its agent**, in its thread, which file the person saved and the unified diff, cut at 200 lines with a line saying so.
`told` is `true` where the message went down, and `false` in his checkout, on this Mac, and for a Job with nobody running to tell.
A Job that has ended is refused for a save: its slot went back to the pool and may be another Job's.
It is still read.

**`start_job_with_edit` hands an edit in his checkout to a new Job.**
Fleet diffs the file against `HEAD`, starts a Job in that repository titled `Land the edit to <path>` whose first message is the diff and asks it to land the edit as a pull request, then checks the file out at `HEAD`.
The checkout is put back only once the Job has started, so a refused start leaves his edit where it was.
The diff handed on is not cut.

**Refusals**, by code:

| Code | Status | When |
| --- | --- | --- |
| `fleet.file_not_addressable` | 422 | Both copies named, no such repository or Job, a save in an ended Job, an empty path, a path its copy does not hold, or with no copy a path neither absolute nor led by `~` |
| `fleet.file_changed` | 409 | `save_file` where the disk is no longer `version`, or the file is gone |
| `fleet.file_unchanged` | 409 | `start_job_with_edit` where the file has no change against `HEAD`, which includes an untracked file |
| `fleet.repository_file_too_big` | 422 | A file or a save's text over 8 MiB |
| `fleet.repository_file_binary` | 422 | A file that is neither text nor a picture, or a save over a file that is not text |
| `fleet.repository_file_unreadable` | 500 | The disk would not answer |
| `fleet.file_unwritable` | 500 | The bytes or git would not go down. Where the Job started but the checkout was not put back, the error carries `session_id` |

**Bridge's alone.**
None of the three is in the Phone Gateway's share rulings, so a call the Gateway makes as the phone answers 404, and Pocket forwards none of them.
A call carrying `Origin` is refused 403 `api.from_a_page` over the whole listener.
`save_file` and `start_job_with_edit` are in `THE_PERSONS_OWN`, so a Job's call around the door is 403 `api.the_persons_own`.
A save's body may be as large as a message's, 64 MiB, since JSON's escapes can make 8 MiB of text heavier on the wire.
`crates/api/src/tests/callers.rs` asserts the page and the phone halves on all three routes.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the routes answers 404.

**The event stream.** Untouched: none of the three publishes an event, so the open risk below is no better and no worse.
