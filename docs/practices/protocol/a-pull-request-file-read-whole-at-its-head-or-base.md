# A pull request's file, read whole at its head or its base

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 4 Dec 2026. `docs/concepts/session.md`, *Acts on a pull request*.
**Additive only**: one operation, one route, two types and two error codes, and no field of an existing type changes.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.

| Where | Side | Change |
| --- | --- | --- |
| `get_pull_request_file_content` (`GET /pull_request_file_contents/:repository/:number?path=<path>&side=head\|base`, `Bridge only`) | Bridge asks, Fleet answers | A `RepositoryFile`, the type `get_repository_file` answers. `text` with `type` `text/markdown` for `.md` and `.markdown` and `text/plain` otherwise, or `picture` with base64 `bytes` and `type` by extension (png, jpg, jpeg, gif, webp, svg) |
| `PullRequestFileContentOf` | Bridge writes | The query string: `path`, a file as the page's `files` names it, and `side` |
| `PullRequestSide` | Bridge writes | `head` or `base`, the commit the file is read at |
| `fleet.pull_request_file_too_big` | Fleet refuses | A 422: the file is over 8 MiB |
| `fleet.pull_request_file_binary` | Fleet refuses | A 422: the file is not a picture, and has a NUL in its first 4096 bytes or is not UTF-8 |
| `fleet.pull_request_file_unknown` | Fleet refuses | Existing code, now also a 422 where the file is not at that side: an added file at `base`, a removed one at `head` |
| `fleet.pull_request_unreadable` | Fleet refuses | Existing code: a 500 where the forge would not answer. A repository Fleet does not serve is a 422 |

**Text or picture is decided as `get_repository_file` decides it.**
One function in Fleet reads the bytes for both, so the NUL test, the strict UTF-8 test and the extension table are the same.
`get_repository_file` answers what it did.

**The forge is read twice.**
The first read names the pull request's head and base commits, and the second reads the file's raw bytes at the one `side` names.
Neither rides `PullRequestPage`: a file's content can be larger than everything else on it.

**`base` is the commit the forge records as the pull request's base.**
It is the commit the diff is drawn against, so a file read at `base` is the file as the patch's `-` lines have it.

**Skew.**
The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, a Fleet without the route answers 404.

**The event stream.**
Untouched: a request-response read, no event kind, and nothing published.
The open risk below is neither better nor worse.
