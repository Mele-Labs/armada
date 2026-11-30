# A feature's test cases: `draft_test_cases`, `import_test_cases`, `list_test_cases`, `get_test_case`, `write_test_case` and `confirm_test_case`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. `docs/concepts/feature-catalog.md`, *Test cases*.
**Additive only**: six operations and routes, and their types; no event kind and no field on an existing type.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.
No Bridge draws them yet: the screens are armada-90r5.6's.

| Where | Side | Carries |
| --- | --- | --- |
| `draft_test_cases`, `POST /features/test_cases/draft` | A Job sends `DraftTestCases`, Fleet answers `TestCasesKept` | One of `feature` (a slug) and `sub_project` (an id), `cases` (each a `TestCaseWords`), and `project` and `session_id` as `write_feature_sections` has them. The answer: each case kept, in the order given |
| `import_test_cases`, `POST /features/test_cases/import` | A Job sends `ImportTestCases`, Fleet answers `TestCasesKept` | As the draft, with `from`, the sheet's address or the doc's name |
| `list_test_cases`, `GET /features/test_cases?project=&feature=&sub_project=&runnable=` | Bridge or a Job asks, Fleet answers `TestCases` | One suite's cases by `number`. `runnable` keeps only the cases with a version he confirmed |
| `get_test_case`, `GET /features/test_case?case=` | Bridge or a Job asks, Fleet answers `TestCaseHistory` | `case` and every version, oldest first |
| `write_test_case`, `POST /features/test_cases/write` | Bridge or a Job sends `WriteTestCase`, Fleet answers `TestCase` | `case` for a new version, or `feature` or `sub_project` (and `project` from Bridge) for a new case, and `words` |
| `confirm_test_case`, `POST /features/test_cases/confirm` | Bridge sends `ConfirmTestCase`, Fleet answers `TestCase` | `case` and `version`, the one he read |

**The types.** `TestCaseWords` is `title`, `preconditions`, `steps` and `expected`; a `TestStep` is `does`, `checked_by` (`screen`, `log`, `request` or `command`) and `check`.
A `TestCase` is `id`, `number`, `feature` or `sub_project`, `latest` and `runnable`, the newest version he confirmed, absent while none is.
A `TestCaseVersion` is `version`, `words`, `source` (`drafted`, `imported` or `written`), `from`, `job`, `written_at` and `confirmed_at`.

**Who calls what.** The draft, the import, the list, the read and the write are offered to a Job, placed by its connection.
A Job's write is `drafted` and waits for his confirm; a write no connection places is his, `written`, and confirmed as he writes it.
`confirm_test_case` is his alone, `agent_access` `Bridge only`: a 403 `api.the_persons_own` from inside a Job at the door, and Fleet answers 422 `fleet.test_case_his` to any call a connection places, the Operator's too.
The refusals are 422 `fleet.test_case_suite`, `fleet.test_case_blank` and `fleet.feature_unknown`, and 404 `fleet.test_case_unknown` and `fleet.test_case_version_unknown`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: a read after an act carries the cases.
