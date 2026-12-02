# Does a Job below a parent hold it, and is the parent told what it asks?

**Decided 2026-11-30**, in Job c9f541eb, "Parent Job Control, Job Map". He asked
that a Job that started Jobs control the whole tree below it: start, stop and set
them, answer their questions and approve their gates, and keep a queue that
Fleet starts in order under a cap. He said parents are held until all the Jobs
they started end. Two earlier rulings stood in the way, and he was asked about
each.

| Asked | He chose | The cost he took |
|---|---|---|
| Does a Job on its start card, or waiting on another Job, keep its parent from finishing? | Yes, every Job below the parent that has not ended holds its `all_done` and `finish_up` | A parent stays open, holding its slot, while its Jobs sit on start cards or in the queue |
| Is the parent's agent woken when a Job below it asks something? | Yes, its agent only, once per item, to answer or approve it or leave it to him | A parent's thread takes a turn for each ask |

**One Job is excused**: a Job that waits on the parent's own end, since that is
met only after the parent finishes.

**What stays from 19 Oct.** A child's need still shows on the child's own row and
nowhere else. Nothing reaches him through the parent, and the parent is told not
to write to him about it.

It replaces `2026-11-03-a-job-that-has-not-begun-holds-nothing.md`, and the
19 Oct 2026 rule that a child's need is not told to its parent.

## What would make this wrong

A parent kept open for hours by Jobs nobody starts, holding a slot the machine
needs. The parent can withdraw or end them with `command_started_sessions`.

Code: `crates/fleet/src/lifecycles/ending.rs`, `crates/fleet/src/after_following.rs`.
Rules: `docs/concepts/session/the-rail.md`, *A live instance holds its Job open*;
`docs/concepts/session/linked-jobs.md`.
