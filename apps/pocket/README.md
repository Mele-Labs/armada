# Pocket

The phone app: a Home Screen web app named Armada. A plain responsive page, so
narrow the browser window to see it as a phone. One app talks to every Mac it
is paired with, each directly: the Phone Gateway that Fleet serves on that Mac
(`crates/pocket`).

`pnpm -C apps/pocket fixture` serves it on a fixture Gateway with two Macs,
`studio` on Vite's port (5173) and `laptop` on the next one, so the app opens
on a list at `http://localhost:5173/`. The Job `Review what a Job waits on` holds one of each thing a Job waits on; the first answer to its
sketch `Slot layout` is refused as redrawn, and the thread then shows the new drawing. `POCKET_FIXTURE_UNPAIRED=laptop` makes
`laptop` answer 401, as a Mac that forgot the phone does. The fixture is
`src/fixture/`.

`pnpm -C apps/pocket dev` serves it with no Gateway behind it, and the app
goes to `/pair`. Routes: `/` To review, `/jobs` every Mac's Jobs (Drafts, Needs you, Done, Waiting, Running, under
the plan's 5-hour and weekly limits), `/pair` (`?code=…` from a pairing link,
`?origin=…` to pair a Mac again), `/dispatch`, a Job at
`/jobs/<Mac origin, encoded>/<id>`, and what it showed under it at
`/file?path=…`, `/sketch?id=…` and `/document?page=…`. An artifact the Job built of parts opens at
`/artifact?id=…`, every part answered there, and a build offered to try at `/try?id=…`. A draft Job, one held on its start card,
opens at `/drafts/<Mac origin, encoded>/<id>`: its brief to edit, how the work
lands where its workflow asks, Send and Discard. A Job that has begun opens as
a Job from there, and a held one opens as a draft from `/jobs/…`.

**To review** (`src/ToReview.tsx`) is the screen the app opens on: everything every Job on every paired Mac waits
on, read from each Mac's `list_to_review` and merged into one list, headed by each sub project's goal, then each
feature, then the Jobs in neither. A switch under the bar goes to the Jobs list and back. Each item is drawn by one
component, `src/ReviewItem.tsx`, in the form it asks in (an artifact's parts, a plan, a draft, a Ready to try card,
options, a thing to do, a command or a press) and answered in place through the operation it names; a new form is one
case of its `Form`. Each item opens with its Job's bar, the Job's title and what it is doing, which opens the Job. Every
Job ready to try shares one Ready to try card ahead of the groups, since one preview build holds them all: a row each with its title, what it holds and where it stands against the preview (In preview, Not in preview, Checking, Off the list, read from `/api/fleet/build/offers`), opened to its card to answer. Refresh preview sits on the card while something checked and ready is not in the build. A Job's Home goes back to the list it was opened from, To review or Jobs. A Job that says it is done stands last, under Done, with End job to close it. The fixture's Job `Pocket To review` holds a thing to do, a command and an item asking for approval.

A Job's thread ends in what waits on the owner: a question, one of Fleet's own
choices (how the work lands, every slot held, tasks done, a rule's act, a
watch's failure, where taught words open), a Run card for a command to run on
the Mac, a Draft card to approve or send back (a proposed workflow change is
one), a document or a sketch to approve or send back on its own card, a card to
open a Job started and held on its start card, and a Fleet call to dismiss. A
walk, and a question asked in one, are a line saying to open it on the Mac. A
document opens at its own route as its newest revision, read by the page reader
Bridge uses (`src/kit/screens/document-page.ts`), with a wide table
scrolling inside its own box. A document written as blocks, a path ending
`.json`, is read as the Job wrote it from `/api/sessions/artifacts/page/source`
and drawn by the phone itself (`src/BlockDocument.tsx`,
`src/kit/components/compositions/BlockPage/`), as the native Bridge draws it
in a narrow pane: grids and stacks in one column, Send pick on takes, Copy on
code, and his notes under their block sent with Ask for changes. A block the
phone does not draw says in a line that it opens on the Mac. The fixture's Job
`Write up the Check bay's first week` holds three, drawn from the native
Bridge's own fixtures. The header's ⋯ menu holds Stop,
Pause or Resume, Fork, model, effort and End job. In its message box and in
Dispatch, Enter breaks the line and only the button sends. In a Job's message box `@` offers the Mac's other live Jobs, then the Job's project's features with each feature's area beside it (read from `/api/features?project=`), and a picked one is sent as a tag in the message's `mentions` (`src/taggable.ts`).

`src/kit/` holds the components and screen modules the app draws, copied from Bridge's packages and trimmed to what Pocket calls, with their stylesheets.
`src/wire/` is generated from `crates/ipc`: edit nothing there (`docs/practices/protocol/pockets-wire-types-are-generated.md`).

`src/viewport.ts` sizes the app to the visual viewport, so a screen's bottom bar
and the message box sit above the keyboard, which iOS leaves the layout under.

Back after five minutes or more on a Job, a draft, or a file or sketch it
showed, the app opens on the list (`homeWhenBack` in `src/router.tsx`). A quick
switch stays where it was, and so do Dispatch and Pair.

Every call is signed with that Mac's key in `src/client.ts`. Each key is made
when its Mac is paired, non-extractable, and kept in IndexedDB
(`src/machines.ts`). `public/sw.js` is the service worker; a tapped push opens
the Job it is about, and a clear push closes that Job's notification.

Checks: `apps/pocket:typecheck` and `apps/pocket:pocket_test`.
