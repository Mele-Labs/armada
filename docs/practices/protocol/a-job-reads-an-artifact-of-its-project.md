# A Job reads an artifact of its project

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Fleet assigns a stable artifact ID within a project.
Its link carries `project` and `artifact`.
The origin Job and its old artifact ID remain an alias.
Jobs can read and change artifacts in their own project, including artifacts imported from ended Jobs.

| Operation | Request | Response |
| --- | --- | --- |
| `get_artifact` | `GET /sessions/artifact?project=&artifact=` or the legacy `?job=&artifact=` | `ArtifactRead` with origin, title, revision, parts and page text. Additional forms carry their payload in `data`. An archived artifact still reads by link. |
| `search_project_artifacts` | `GET /projects/artifacts/search?project=&words=&kind=&tags=&inbox=` | Newest-first results with stable links, origin and tags. Words and comma-separated tags are matched together. `inbox=true` excludes pages in the tree. |
| `get_project_artifact_tree` | `GET /projects/artifacts/tree?project=` | The page placements with parent and zero-based sibling position. |
| `place_project_artifact`, `move_project_artifact`, `remove_project_artifact_placement` | `POST /projects/artifacts/tree/place`, `/move` or `/remove` | The updated tree. Removing a placement sends the page and its descendants to the Inbox. |
| `organise_project_artifact` | `POST /projects/artifacts/organise` | A project-scoped update to tags, tree or content. `patch_document` applies block-ID patch operations to the latest kept page. |
| `get_project_artifacts` | `GET /sessions/project_artifacts?project=` | The existing Classic list with legacy Job and artifact IDs. |

An agent's connection places its Job, or `session_id` names it where the connection places none.
`fleet.artifact_other_project` refuses cross-project access for a Job.
Classic and the Mac app can call the same Fleet search and tree queries.

Project artifacts and their revisions live in Fleet's SQLite store.
The archive age and nightly backup folder are machine settings.
A backup contains the project artifact tables and their revisions, tags and tree placements.

## File sets

`share_project_file_set` copies existing files out of the Job's folder into a single project artifact, then returns its link.
The same Job can retry with the same title and bytes to get the same link.
`get_artifact` reads the entire set, or the single named file when the query includes `member`.
Each member has its own media type and the original bytes encoded as base64.

## File URLs in pages and takes

Use `/projects/artifacts/content/<project>/<artifact>/<member>` to fetch the current bytes of a file-set member.
Omit the last segment for a single-file artifact and percent-encode each segment.
For example, a page on Fleet can write `<img src="/projects/artifacts/content/crew/0123456789abcdef0123456789abcdef/bosun.png">`.
Sealed pages and takes resolve raster links within their own project at read time, so the original source can stay sealed.
Share a replacement set with `replace` equal to its artifact ID to publish a new revision at the same URL.
The raw URL uses the artifact ID as a capability on the local Fleet listener.

A page on another localhost port prepends Fleet's origin, for example `http://127.0.0.1:<Fleet-port>`.
A plain image source or CSS image URL needs no extra token.
Fleet returns 403 to requests carrying `Origin`, including a CORS-mode image request.
