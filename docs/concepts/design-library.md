# Design library

**What it is:** The components a project reuses, kept in its repository: what each one is, the files it lives in, the tokens it reads, the features it serves and the states it is drawn in.
Bridge's Design place draws it, and a Job adds to it by proposing a component the person approves.

---

**Kind:** File, `.armada/catalogue/components.toml`, on the main checkout of the project's first served repository.

A Job builds a rank block for a document.
It calls `propose_component` with the block's name, files and states, and the person sees `Approve the Rank component?` under the Job's Needs you.
He opens the component's page in the Design place, reads it drawn in each state, and approves it.
The Job is told, adds the entry to the file on its branch, and the entry reaches main with the rest of its change.

## What the file holds

One `[[component]]` table for each component, as `ipc::ComponentEntry` reads it.

| Key | Holds |
|---|---|
| `name` | The name the person would say, such as `Chip` |
| `kind` | `block`, `card` or `part` |
| `[[component.files]]` | `path`, relative to the repository root, and `holds`, one short line on what that file holds of it |
| `tokens` | The design token names it reads, without the leading `--` |
| `used_in` | The slugs of the features it serves, from the [feature catalog](feature-catalog.md) |
| `[[component.states]]` | `label`, and `specimen`, the key Bridge draws the state by |

A specimen key is `chip:<state>`, `button:<kind>` or `page:<title>`.
A key a build has no drawing for is drawn as the line `No drawing for <key> in this build`, so a newer file never breaks an older Bridge.

**The file is the library.** It is changed like any file of the repository, by a pull request, and nothing else is kept beside it but the open proposals.
Fleet reads it with the [design catalogue](session/drawing-a-sketch.md), kept until the fingerprint of its inputs moves.
A missing file is an empty library, and one that does not parse is refused with what `toml` said.

## A proposal and his answer

**A Job proposes with `propose_component`**: an entry, as the file would hold it.
Fleet keeps it by project and name, with the Job, when, and whether he asked for changes.
The same Job proposing the same name again replaces its last, clears his ask for changes, and puts the item back if he dismissed it.
Another Job proposing that name is refused, since one name waits on one Job, and so is a name main's file already holds.

The item, `component:<project>/<name>`, stands under the proposing Job's Needs you until he answers.
Its row opens the component's page in the Design place, on the Project place's Design tab, where it is answered with `answer_component`, and never as a Needs you answer.
The phone has no Design place, and its row opens the Job.

| His answer | The Job is told | The proposal |
|---|---|---|
| Approve | `Approved component: <name>`, and to add the entry to the file on its branch | Reads as library until main's file holds the name, then is dropped |
| Ask for changes | `Changes asked on component: <name>` and his words, and to propose it again | Kept as proposed with changes asked, off Needs you until the Job proposes again |

His answer reaches the Job as his message, as an answered sketch does, and is kept only once it is sent.

## The changes beside each component

Each component lists the newest five merged pull requests that touched its files.
Fleet reads them with `git log --first-parent --merges` on the main checkout, keeping only the forge's own merge commits, `Merge pull request #<n> from <owner>/<branch>`, whose body's first line is the title.
Each names the Job that made it where Fleet knows the branch's Job, else the branch, and opens in Reviews.

## What it does not do

- Fleet publishes no event when the file changes. Bridge reads the library again when the Design place comes to the front and after he answers.
- Only the project's first served repository holds its library.

`get_design_library`, `propose_component` and `answer_component` are in `crates/ipc/operations/`, and the wire is [The Design place reads its library](../practices/protocol/the-design-place-reads-its-library.md).
