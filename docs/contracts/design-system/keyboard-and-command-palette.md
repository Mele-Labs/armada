# Keyboard and command palette

**Part of:** [Design System — UI & Voice](../design-system.md).

Foundational rather than additive. Both change the component inventory
and the focus model, which is why they are specified before the first
screen instead of retrofitted onto it.

**Principle: every action reachable by mouse is reachable by keyboard,
and nothing is keyboard-only.** The palette is a superset of the UI,
never a substitute for it. A capability that exists only behind a
shortcut is undiscoverable, and a capability that exists only behind a
click is unusable at speed.

## One artifact, three columns

Every action carries a **verb**, an **icon**, and a **shortcut**. The
source is `crates/core-model/domain/actions.toml` and the test is the
gate rule over it, which fails where an entry is missing any of the
three. This is the same discipline already applied to the enum→verb map
and the icon map, extended one column. A new action cannot ship with no
shortcut, and a shortcut cannot exist without a label to display next to
it.

**The glyph is named, never redrawn.** An entry's icon is a key in
`packages/icons/icons/`, which stays the authority on what a
silhouette may mean; the gate refuses one that is unregistered or
banned.

**A blank glyph column says why it is blank, and the gate counts the
blanks.** Copy debug info carries none by decision, for the reason the
error treatment gives below. Several acts carry none because no
registered glyph means them and assigning one is a decision for
[Iconography](../iconography.md). An entry that leaves the column empty and
says nothing fails — which is the closure working, since the alternative
is the back-fill by hand that this section existed to prevent.

## Two tiers

**Global — modifier-based, work anywhere.**

```
⌘K       command palette
⌘J       a Job's side chat, in the native Bridge only, with a Job open on the Cockpit
⌥⌘J      the newest toast, in the native Bridge only: A its pick, L Later, Esc shuts it
⌥⌘N      the history of toasts, in the native Bridge only
⇧⌘K      Kit, the Claude Code setup kind by kind, in the native Bridge only
⌘T       new Side Job: started with no sheet and opened on its thread, in the native Bridge only
⌥⌘C      capture a note onto the open Studio
⌘[ ⌘]    back / forward
⌘R       reload the Job browser's page, in the native Bridge only, where a Job browser is in front
⌘Enter   send the message in the field that has focus
⇧⌘Enter  Queue for later: save a Session's request as an idea, not started
⇧⌘↵      Send held: the comments held in a page's margin, in a Job's thread, in the native Bridge only
⌘N       dispatch, from every surface and from a field
⌥1–⌥9    choose a repository to dispatch to; in the native Bridge, a project and its repository
⌃⌘1–⌃⌘9  switch to a project: the one at that place in the project switcher, in the native Bridge only
⌃⌘P      open the project switcher with the keys in Find, in the native Bridge only
⌥A       dispatch after another Job: a Job with an @ typed in the request
⌥M       message the Job: put the caret in the open Job's message box
⌥↵       yes to a card waiting in the Job's thread: Approve, Allow once, Answer  (confirms)
⌥E       change the thread's target card: Edit, Suggest, Other
⌥R       send back the thread's target card with a note
⌥X       no to a card waiting in the Job's thread: Deny, Skip, Dismiss  (confirms)
⇧⌘Y      open Needs you: the review sheet where the open Job has a plan, sketch, draft or document waiting, else fold its card
⌥⌘Y      fold Needs you: shut or open the open Job's card, to read the thread
⌘F       find in thread: a bar over the open Job's thread, in the native Bridge only
⌘G       next match of the thread's find bar, in the native Bridge only
⇧⌘G      previous match of the thread's find bar, in the native Bridge only
⌥K       change the kind of a message of his in the open Job's thread: Bug, Change request, Idea, Fix, Revision, Answer, Question or Talk, in the native Bridge only
⌘/       ask the agent for a tool: Armada's tools listed over the open Job's message box, the one picked put at the caret as a chip, in the native Bridge only
⌥T       open the asks of the open Job's thread, listed beside its contents rail: Up and Down move, Enter scrolls the thread to the ask, Esc puts the list away, in the native Bridge only
⌥↑ ⌥↓    go to your question: the previous or the next in the open Job's thread, in the native Bridge only
⌥⌘U      Judge the words selected in the open Job's thread, in the native Bridge only
⌥⌘G      Judge the card in focus in the open Job's thread: a sketch, document, draft, Ready to try or reply, in the native Bridge only
⌥⌘L      Judge the Job of the focused row of the Jobs list, in the native Bridge only
⌥⌘E      Design: the project's components, each drawn live, on the Project place's Design tab, in the native Bridge only
⇧⌘J      Judge…: what the open Job holds, to pick one to judge, in the native Bridge only
⌘1–⌘9    go to a tab: Cockpit (in the native Bridge it holds the Jobs list and the home, and it has no Jobs tab), Jobs, Studios, Logbook, Reviews, Issues, Features (native only), Projects or System, as the bar draws them, from a Job's message box too
⌘0       open the first mate: the project's own, where a Job opens, from anywhere, a text box included, in the native Bridge only
⌘,       open Settings
⌘O       open a file: the file finder ⌘P opens
⌘P       find a file: fuzzy over the project's repositories, or a whole path led by / or ~, from anywhere, a text box included, in the native Bridge only
⌘D       split the focused pane of the open Job, the new pane to its right
⌘⌥D      split the focused pane of the open Job, the new pane below it
⌥⌘Enter  zoom the focused pane over the Cockpit, or put it back
⌘L       open the Layout menu in the open Job's header   (anywhere)
⌘Z ⇧⌘Z   undo or redo a change to the open Job's panes, outside a text box
⌃Tab ⌃⇧Tab  next or previous tab of the focused pane
⌘⌥←↑→↓   move the focus to the pane beside the focused one
⌃⌘]      move the tab the keys are on to the next pane
⌃⌘= ⌃⌘-  grow or shrink the focused pane by one step
Esc      close an overlay, or return to the list from a detail route   (anywhere)
⇧⌘R      refresh, re-reading everything Fleet holds
⇧⌘D      debug Bridge: shoot the window and start a Session on it  (pnpm dev only)
```

**`⌘Enter` and `⇧⌘Enter` are the Global bindings that need a focused field**, and
they are in this tier because they are modified rather than because they fire
from nowhere. Plain `Enter` in the drone message box is a new line — a redirect to a
drone is prose — so the key that sends there has to carry a modifier, and a
single-key binding would be suppressed inside a field anyway by the rule below.
`⌘Enter` is drawn on that Send button only while `⌘` is held, per `kbd` below.
`⇧⌘Enter` is its twin in the Dispatch panel's request: it saves a Session's
idea for later where `⌘Enter` starts one.
`⌥M` is the Job view's own family of `⌥` keys, with `⌥W`, `⌥1`–`⌥3`, `⌥F`, `⌥N` and `⌥L`.
It puts the caret in the open Job's message box from anywhere in the view, a field included, and does nothing with no Job open.
The family also holds four keys that answer a card in the Job's thread: `⌥↵` yes, `⌥E` change, `⌥R` send back with a note and `⌥X` no.
*Keys on a Job's thread cards*, below, says what each means.

**A Job's message box**: `Enter` sends and `⇧Enter` breaks
the line, and `⌘Enter` sends there too. In that box a `#` that starts a word
opens the repository's open issues and pull requests, and a number typed after
it that is not among them is looked up before it is refused. What the box offers
is read from Fleet, so a number that resolves to nothing stays text, in the box
and in the thread alike. `docs/concepts/session/what-a-message-names.md`.

**`⌘[ ⌘]` are the one Global pair a focused field keeps.** In a field they are
outdent and indent, which is what a person typing meant, so the press passes
through to it. Everywhere else they step through the places visited: the
surface, the open Job and its tab, the open Session, and the open Studio and
its node.

**Contextual — single-key, on the focused row or the open job.** This is
what makes triage fast: move down the queue and act without reaching for
a modifier.

```
j / k / ↓ / ↑  move focus          (list only)
Enter          open the focused job. Acts on nothing   (list only)
o              open. The same act, named so the palette can display it   (list only)
c              copy debug info   (list and detail)
M              move to another Mac. The focused Job goes to his other Mac, or comes here from it   (list only)
N              add a note           (open studio only)
V              add a link           (open studio only)
S              add a sketch         (open studio only)
Z              add a zone           (open studio only)
R              run                  (open studio only)
m              show the map   (dashboard only)
?              show the keys   (dashboard only)
w              bring a waiting call back   (dashboard only)
l b c q f a d  go to a panel: list, bays, calls, queue, flight controls, Autopilot, Dispatch   (deck only)
0–9            press a flight control   (deck only)
t              show the timeline   (deck only)
/              search the list   (deck only)
⌥↑ ⌥↓          move the row up or down   (deck only)
g              go to a page, then c, j, s or y   (deck only)
l r f          go to a part of Reviews: the list, the reader, the tools pane   (review only)
L              open the lists   (review only)
/              search the pull requests   (review only)
N              Natural Search   (review only)
Q              open the tools menu       (review only)
A              ask about the pull request   (review only)
D              show the description   (review only)
W              show where changes run   (review only)
J              judge the pull request a Job holds   (review only)
l r            go to a part of Issues: the list, the reader   (issues only)
L              open the queries   (issues only)
/              search the issues   (issues only)
D              describe a query   (issues only)
s              start a Job on the issue   (issues only)
l r            go to a part of Projects: the left column, the cards   (projects only)
/              search the tasks   (projects only)
1 2 3          show all tasks, the ones Fleet asks about, the ones a Job holds   (projects only)
h              show or hide done tasks   (projects only)
N              new project   (projects only)
a              add a task   (projects only)
A              add a subtask   (projects only)
Backspace      delete or unlink   (projects only)
⌥↑ ⌥↓          move the row up or down   (projects only)
Space / x      select the card   (projects only)
Enter          edit the title   (projects only)
o              open the Job   (projects only)
u              unlink the Job   (projects only)
U              unlink the pull request   (projects only)
e              rename the project   (projects only)
d              tick or untick the task   (projects only)
s              dispatch the rows: the selected ones, or the focused one   (projects only)
D              mark done   (projects only)
K              keep open   (projects only)
1–9            pick an answer   (call only)
l              later   (call only)
d              dismiss for good   (call only)
e              expand the request   (call only)
b              make the best decision   (call only)
g              just get it done   (call only)
t              reply in words   (call only)
v              Open walk   (call only)
e              Edit the entry   (logbook only)
l              Lock or unlock the entry   (logbook only)
f              Forget the entry   (logbook only)   (confirms)
r              Judge   (plan only)
j / k / ↓ / ↑  move between findings   (plan only)
Enter          Send to Job   (plan only)
d / Backspace  Dismiss   (plan only)
r              Retry the failed hand off   (thread only)
d              Dispatch job to fix the failed hand off   (thread only)
a              approve   (review sheet only)
c              ask for changes   (review sheet only)
d              dismiss   (review sheet only)
j / k / ↓ / ↑  move between items   (review sheet only)
1–9            go to step   (review sheet only)
⌘E             good   (review sheet only)
⇧⌘E            needs work   (review sheet only)
⌥⌘O            open Job   (review sheet only)
⌘B             bold   (block text only)
⌘I             italic   (block text only)
⌘E             code   (block text only)
Enter          New shell, in a terminal whose shell ended   (terminal only)
j / k / ↓ / ↑  move between pieces   (kit only)
Tab / ⇧Tab     move between panes   (kit only)
Space          turn on or off   (kit only)
Backspace / Delete  remove   (kit only)
e              edit   (kit only)
Enter          open in editor   (kit only)
/              filter   (kit only)
a              add from a link   (kit only)
PageDown / PageUp / ⌥↓ / ⌥↑ / Home / End  scroll the file   (kit only)
j / k / ↓ / ↑  move between kinds of waste   (usage only)
Enter / Space  open the row: the Jobs a kind hit, a setting's values, or a Job's Tokens tab   (usage only)
a              apply the setting   (usage only)
→ / ←          move along a Job's tokens   (tokens only)
⌥⌘P            pop out the Job's prototype: the scene in a window of its own with the note capture over it   (prototype only)
⌘E             next environment   (api client only)
[ / ]          headers, body or environment   (api client only)
⌘S             save the request   (api client only)
⌘S             save the file to the copy shown   (file viewer only)
⇧⌘M           show rendered Markdown, or the coloured text again   (file viewer only)
⇧⌘B           switch copy: your checkout or a live Job's   (file viewer only)
⇧⌘N           start a Job with the edit made in your checkout, and put the checkout back   (file viewer only)
e              edit the board   (project board only)
e              edit the home   (Cockpit home only)
← / → / ↑ / ↓  move a home block one cell, while the home is edited   (Cockpit home only)
⇧← / ⇧→ / ⇧↑ / ⇧↓  resize a home block one cell, while the home is edited   (Cockpit home only)
v              change a home block's view   (Cockpit home only)
← / → / ↑ / ↓  move a block one cell, while the board is edited   (project board only)
⇧← / ⇧→ / ⇧↑ / ⇧↓  resize a block one cell, while the board is edited   (project board only)
d / w / f      pick the day, the week or the fortnight   (usage only)
j / k / ↓ / ↑  move between features   (features only)
Enter          open the feature   (features only)
/              filter   (features only)
Tab / ⇧Tab     move between the parts of the page   (features only)
← / →          move between chips   (features only)
s              open the story of the ask   (features only)
1–9            show a project   (features only)
c              catch up the librarian   (features only)
v              change the layout of Who's on what   (features only)
f              open the feature of this note   (features only)
⌘F             find in the list   (features only)
Space          fold the group   (features only)
← / → / ↑ / ↓  move between components   (design only)
Enter          open the component's page   (design only)
⌘F             find a component   (design only)
⌥↑ / ⌥↓        move the row up or down   (design only)
Esc            back to the components   (design only)
```

**The Cockpit's keys and a call in front have scopes of their own**, `dashboard`
and `call`, because their keys act on neither a list nor a Job. A call in front
takes the digits, `l`, `d`, `e`, `b` and `g` while it is up and gives them
back when it goes; `l` and `Esc` both put it at the back of the stack, and
`b` and `g` stand only on a question an agent asked and could answer itself,
never on a call Fleet raises about a state. On a Job's question they answer with
`mode` `best` or `quick`, which Fleet turns into the instruction the Drone is told.
`m` shows the map, `w` brings a waiting call back and `?` lists the keys. None is
a palette row yet: each is read from the Cockpit's own sheet.

**The Logbook page has a scope of its own, `logbook`.** Its three keys act on the selected
entry: `e` edits its text in place, `l` locks it against rewriting or lets go, and `f` forgets it
after asking. `f` and not Backspace, which the text box in place takes. They stand down in a text
field and while a dialog is up.

**A plan waiting on its card has a scope of its own, `plan`.**
Its keys answer wherever focus is on the plan card or in the plan in full.
`r` opens the Judge's box on the plan, to read it again where a reading failed or read an older version.
`j`, `k` and the arrows move between the notes not yet acted on, in the order the plan draws them; `Enter` sends the one in focus to the Job and `d` or Backspace dismisses it.
They stand down in a text field.

**System, Projects, Reviews and Issues share one search bar,** `SearchField` in `classic-final:packages/components`: "Search" with the key drawn inside it, Esc clearing the words and a second Esc leaving it.
Its key is `/` on each page, and on a page with nothing focused the bar takes it.

**The Reviews tab has a scope of its own, `review`.** Its list takes `j`, `k`, `Enter` and `o` as
any list does; the rest are its own: `l r f` go to the list, the reader and the tools pane,
`L` opens the lists, `/` goes to the search bar that narrows the list on show and `N` is Natural Search, `Q` the tools pane's `+` menu, which lists the explanations first, `A` the question box, `D` the
description, `W` the places changes run and `J` the Judge of a pull request a Job holds.
The digits `1` to `9` open the tool in that place of the menu, and the key after the last adds a tool; they are not acts in the registry. They stand down in a text field and while a dialog is up.

**The Issues tab has a scope of its own, `issues`.** Its list takes `j`, `k`, `Enter` and `o` as any
list does; `l r` go to the list and the reader, `L` opens the queries, `/` goes to the search bar that narrows the loaded rows, `D` describes a query and `s`
starts a Job on the open issue. They stand down in a text field and while a dialog is up.

**The Projects tab has a scope of its own, `projects`.** `j`, `k` and the arrows move as any list does, through
the three views, the projects, the repositories and the cards, subtasks included; `l r` go to the left column and the
cards, `/` goes to the search field above the views and `1 2 3` show the three views.
In the search field, ↓ goes to the first result and Esc clears the words and goes back to the view that was open.
In the column, `Enter` opens a view, a project or a repository, `N` names a new
project, `e` renames the focused project and Backspace deletes it. `h` shows or hides the done tasks. A ⌘-click on a card selects it and a
⇧-click selects the range from the card last clicked. On a card, Space or `x` selects it, `Enter` edits a task's title in
place, `d` ticks a task, `a` goes to the field that adds a task and `A` opens one for a subtask inside the focused card,
`o` opens the Job holding it, `u` and `U` unlink its Job and its last pull request,
Backspace deletes a task or unlinks an issue, `⌥↑ ⌥↓` move it among its own list, `s` dispatches the cards selected, a request for each repository, or the focused one (a subtask on its own, with its parent as context),
and `D` and `K` answer a done ask. Esc leaves a field, closing it, then backs out a level. They stand down in a text
field and while a dialog is up.

**Kit has a scope of its own, `kit`, in the native Bridge.**
`j`, `k` and the arrows move between the pieces of a kind, between the kinds in the rail, and by a line in the read pane; `Tab` and `⇧Tab` move between the three panes.
`Space` turns the piece on or off for the project, `Backspace` or `Delete` removes it, `e` edits its file, `Enter` opens it in his editor, `/` goes to the filter and `a` adds a piece from a link.
`PageDown`, `PageUp`, `⌥↓`, `⌥↑`, `Home` and `End` scroll the file, and answer only while the read pane has the keys.
`⌘Z` is the `pane_undo` act, which restores the skill removed last.
The bare keys stand down in the filter, the add box and the file's text box, which take them as typing.
What stays in Kit's own screen, since it is a state of the screen and not a key: `Esc` and `Enter` on the question before a plugin is removed, `Esc` and `Enter` in the add box, `Esc` and `⌘S` while a file is edited, and `Esc` out of the filter.

**The Usage page has a scope of its own, `usage`, in the native Bridge.**
It has no tab and no key to reach it, as in the Electron Bridge: the palette finds it by the name Usage, or by tokens, burn, spend or plan usage.
`j`, `k` and the arrows move the row down the table of settings that change the burn and on down the kinds of waste.
`Enter` or `Space` on a kind opens the panel of the Jobs it hit and shuts it where it is open; on a setting it opens the list of values it takes, and `a` sends the value the list stands on.
The keys go on down the open panel's Jobs, and `Enter` or `Space` on one opens that Job's Tokens tab.
`d`, `w` and `f` read the day, the week and the fortnight.
`Esc` shuts the open panel, and with none open it goes on.

**A Job's Tokens tab has a scope of its own, `tokens`, in the native Bridge.**
`→` and `←` move the cursor along the buckets of time, held at either end, and the tooltip follows it.
The first move from nowhere lands on the first bucket, or on the last going left.

**A Job's Prototype tab has a scope of its own, `prototype`, in the native Bridge.**
`⌥⌘P` pops the scene out into a window of its own, where it is the same scope, so the note capture works over it.
The key is not global because `⌥⌘P` is the palette's Move to project everywhere else.

**A Job's API Client tab has a scope of its own, `api client`, in the native Bridge.**
`⌘E` cycles the environment: none, then each one in the order Fleet lists them, then none again.
`[` and `]` step the open request through its Headers, Body and Environment, wrapping at the ends, and stand down while a text box has the keys.
`⌘S` saves the open request into its collection, or asks for a name and a collection for one not saved yet.

**The Project place's board has a scope of its own, `project board`, in the native Bridge.**
`e` turns the board between drawn and edited.
While it is edited, the arrows move the block that has focus one cell on the six-column grid, and ⇧ with an arrow resizes it one cell.
Its arrows never meet a list's: the scope is the board alone, so `move_focus` keeps them everywhere else.
`⌘↵` is `send_message`'s chord, which the request line answers as Send while it has the keys; `⌘L` and `⌘N` stay the Layout menu's and Dispatch's, so the tab binds neither.
`↑` and `↓` move through the list or the saved requests an address finds, `↵` opens the row, and `Esc` gives the keys back to the thread.

**The Cockpit's home has a scope of its own, `cockpit home`, in the native Bridge.**
It is the right side of the Cockpit while no Job is open, and its keys are the project board's under their own names, so rebinding one never moves the other.
`e` turns the home between drawn and edited.
While it is edited, the arrows move the block that has focus one cell on the six-column grid, ⇧ with an arrow resizes it one cell, and `v` cycles the block's view where it has more than one.
The scope is the home alone, so the arrows keep `move_focus` everywhere else.

**The Features tab has a scope of its own, `features`, in the native Bridge.**
`j`, `k` and the arrows move the row between features, `Enter` opens the feature's page beside the list and `/` goes to the filter.
The bare keys stand down in the filter, which takes them as typing, and `Esc` gives the keys back to the list.
A feature's page has three parts, the list of sections, the filter chips and the rows, which `Tab` and `⇧Tab` move between; `j`, `k` and the arrows move the section or the row, `←` and `→` move along the chips and `Enter` applies the chip.
On an ask, `Enter` or `s` opens the Job it came from on its Story tab at that ask, as a press on the row's Story link does.
The asks show five rows and a line below them, Earlier, folded, which `Enter` opens; `Esc` folds them again before it leaves the page.
Each project has a chip over the list, and a press shows that project; `1` to `9` press the chips in their order from the list or the page, and the choice is kept for the next start.
`c` presses Catch up on the librarian card, which runs the project's librarian now.
Who's on what is the third row over the areas, beside Overview and Since you looked, and it has three layouts, Grid, By feature and By person, in a control in its head; `v` cycles them from the list or the page, and the choice is kept for the next start.
Every pull request number and Job chip on it is a stop of `j`, `k` and the arrows, and `Enter` opens what it names, as a press does; a feature's name opens its page.

**A note's card in the annotation layer takes the `features` key `f`.**
It opens the page of the feature the note's element belongs to beside the card, and the next feature on a press where the note maps to several.
`Tab` reaches each feature's chip and `Enter` opens it; `Esc` closes the page before it closes the card.

**A Job's Story tab takes the `features` keys.**
`j`, `k` and the arrows move between the ask heads, `Enter` folds or unfolds the ask the keys are on, and one ask is unfolded at a time.
`Tab` and `⇧Tab` go between the heads and the Filed under rows of the unfolded ask, where `j` and `k` move and `Enter` opens the feature's page; `Esc` goes back to the heads.

**A Job's Artifacts, Pull requests and Issues tabs take the `features` keys too.**
`j`, `k` and the arrows move over the group headings and the rows, `Enter` opens a row and `Space` or `Enter` folds a heading.
`Tab` and `⇧Tab` go between the rows, the filter chips and the sort menu, where `←` and `→` move along them.
`⌘F` puts the caret in the tab's Find box, and `Esc` clears it and gives the keys back to the rows.

**One overlay holds what opens from a Story or a feature's page.** A page opened from a Filed under row, and a Story opened from a page's Story link, replace each other on one stack, so there is never a second layer.
`Esc` and Back go back one, and the last closes the overlay.

**The flight deck is the Cockpit, and its keys are in the `deck` scope (#2301).**
The deck takes `w` and `?` and a list's `j`, `k` and `Enter`; the acts that need a row in
hand (`c` copy debug info) are not on the deck, so
the keymap does not count them against `c`. `l b c q f a d` go to a panel, `m` shows
the map, `0–9` press a flight control, `t` shows the timeline, `/` opens the list's Filter menu with its search focused, and `g` then `c`, `j`, `s` or `y` goes to the Cockpit, Jobs, Sessions or
System. A call pane in front takes the bare digits and letters the `call` scope names
while it is up, and the deck's handlers stand down for it. A replay takes Space, `←`, `→`,
Home and Esc while it is up. The rail, its `⌘1–⌘9` and `⌘\` went with it, and so did
the Dashboard panel's `[ ]` and `⌥1–3`: the deck has no filter to step.

**This is the map, not a pattern.** It was settled by drawing the Job
Board and the command palette together, which is what forced the two
halves into one artifact — the palette's actions panel and Settings draw a
binding beside every act, so an unreconciled map is a palette that cannot be drawn.

**Both blocks are transcribed from
`crates/core-model/domain/actions.toml`**, which is the artifact above
and the authority. They stay here because a binding is read beside the
rule that governs it rather than followed to a data file; the gate reads
both and fails where they disagree, on the binding, the verb and the
annotations in brackets.

**Job detail's bindings are in the map before the screen is rebuilt.**
The run tree, the chapters, the produced files and the phase strip each
carry one. The run tree roves on the same `j`/`k` as a list rather than
taking a second pair of keys — moving between steps and moving between
rows are one act — and expanding a step's facts is the same act as
opening a log entry's payload, so both are one binding on the other
axis. #265 builds the screen they belong to. **The run tree and the
chapters were retired with Overview's reframe of 29 Sep 2026**, and `[` `]`,
which moved between chapters, went with them: a key that lands on nothing
is not in the map. **The rest of this was retired on 2 Oct 2026**, when the
activity log went (#1761): with no run tree and no log on detail, `j`/`k`
roved nothing there and `h`/`l` opened nothing, so the owner had both
removed. `j`/`k` are the list's alone, and expand-and-collapse has no key.

**`not built` means the binding is registered and nothing answers it.**
The map was settled by drawing, so it holds acts nobody has written, and
the palette lists every act by name — a row a person
presses and gets nothing from is worse than one that is absent. The
registry's `unbuilt` column names the issue that gives each of them an
act, and the gate holds the annotation and the column to each other. So
the palette can draw these rows disabled, or leave them out, on a fact
rather than on a list of exceptions kept in the app.

Three reversals against what stood before, each with a reason:

- **`a` is deleted.** Nothing on a list approves. Approval is a second
  act from detail, which [Job Board](../../concepts/job-board.md) has always
  said and the built row contradicted.
- **`r` is review, and redirect moves to `d`.** Review is on every
  needs-you row and is the most-pressed contextual key in the app;
  redirect is reached from a job that has already gone wrong.
- **`⌘F` is deleted.** It duplicated `/`, and two bindings for one act
  breaks the one-artifact rule above. `/` is deleted too, on 28 Sep 2026:
  the Job Board held the only field it focused, and the command palette is
  what searches now. `⌘F` came back on 13 Nov 2026 as another act, at the
  owner's ask: find in a Job's thread, with no other key for it.

**`x` for kill and every safety rule below are unchanged.** Neither was
in play, and the destructive-key rule is what kept `x` off `k`.

**A Studio's keys are shifted, and `open studio` is a place rather than
an object.** Every other contextual scope names what the act acts on —
the focused row, the open job, the dispatch card. These act on the board
a person is looking at, and the node they make lands where they are
looking rather than at the origin. They are shifted because the letters
the design drew are all spoken for: `v` is observe, `s` is restart step and `r` is review and the
run sheet, so an unshifted key would answer twice on one press. `R` opens
the rail's Run menu rather than starting anything, as a press on Run does.
See [Studio](../../concepts/studio.md).

**`⌘1`–`⌘8` are the title bar's tabs and Settings is `⌘,`.** The tabs are Cockpit, Jobs,
Studios, Logbook, Reviews, Issues, Projects and System, in the order the bar draws them, and System opens
the page last used there. The rule is the tab's place in the bar, not the number: every tab
drawn takes the next digit, a tab that is not drawn takes none, and the digits behind it close up.
The owner decided this on 26 Oct 2026, when Reviews and Issues joined the bar and the digits stopped
matching what he saw. Studios and Retros took `⌘4` and `⌘5` on 15 Oct 2026
(the owner: *"Studios and retros should live in the main bar at the top of the app"*), which
moved System to `⌘6` and took Settings off `⌘5`; it has `⌘,`, the platform's own key for
preferences. Doctor left the System page the same day for the title bar's menu (*"Doctor
should live in the menu in the top right"*). Every other page is reached from a System
entry, a link on the deck or the palette by name, and takes no key.
While the palette is up, `⌘1` to `⌘9` open its results instead.

**The rail's digits are gone with the rail (#2301).** Until then `⌘1`–`⌘9` followed the
rail's rows, and each arrival of a row moved the digits behind it: Held worktrees (now
Worktree Slots) took `⌘5` on 2026-09-03, Overview took `⌘1` on 2026-09-13, Settings took
`⌘7` on 2026-09-14, Studios took `⌘3` on 2026-09-17, and Kit took `⌘8` on 2026-09-18. A
learned key does not move quietly, and this paragraph is the noise: a person who
pressed `⌘3` for Studios now presses it for Sessions, and Settings, which draws
the binding beside every act under Keyboard shortcuts, is where they find out. **The dock moved from `⌘6` to `⌘J`
on 2026-09-13** (#948) and keeps it.

**`1`–`6` and `⌘1`–`⌘6` are different acts on one row of keys.** One is
modified and one is not, which is the whole separation. It was drawn
that way deliberately rather than by omission.

## Safety rules for single-key actions

These are constraints on the map, not suggestions.

- **Destructive keys are never adjacent to navigation keys.** Kill is
  `x`, never `k`, because `k` sits against `j` and a mistyped navigation
  keystroke must not be able to end a running job.
- **Every destructive action confirms**, even from the keyboard. A
  confirmation is a dialog or a hold, never nothing. In the
  confirmation dialog **Cancel holds initial focus, so `Enter` cancels**
  — `Enter` fires whatever holds focus, and Cancel is what holds it. The
  kbd is drawn on Cancel, where the key actually fires; confirming is a
  deliberate move to the other control, and `Esc` cancels as well. A
  destructive action is never one keystroke from a focused row, which is
  what the two rules together mean.
  **A dialog that collects a field is the exception**, and it is not a
  weakening of the rule: the field *is* the confirmation, nothing is
  destroyed by pressing it, and the kbd is drawn on the confirm because
  that is where `Enter` fires there. Every dialog that collects a field
  before it confirms works this way: Redirect, Overrule, Report,
  Raise the cost cap, Raise the turn cap, Add task.
  This line read "**Cancel holds initial focus**, `Enter` confirms,
  `Esc` cancels" until 2026-09-02. Both halves were true of something
  and the sentence did not say which won, so the implementation guessed
  — it bound `Enter` on the window and confirmed past the focused
  Cancel, which is exactly the one-keystroke destruction the rule above
  refuses.
- **A hold confirms in place.** Kill on Job detail fills while held and
  commits only once it has been held for `--duration-hold`; releasing,
  leaving the control or cancelling the pointer before then does
  nothing, and it behaves the same from Space or Enter. It sits beside
  the dialog rather than replacing it: `x` and a row's menu still reach
  the dialog. **Under `prefers-reduced-motion` the hold is not offered**
  and the control opens the dialog, because the fill is the only thing
  that shows how long is left.
- **Single-key shortcuts are suppressed whenever a text input holds
  focus.** Typing "axe" into a filter box must not approve, kill, and
  open something.
- **Pilot is exempt.** Once the terminal has focus, every keystroke
  belongs to the terminal. Only `Esc Esc` releases it.

## Keys on a Job's thread cards

**Four `⌥` chords carry one meaning on every card in a Job's thread.**
Their scope is `thread`, and the registry ids are `thread_yes`, `thread_change`, `thread_send_back` and `thread_no`.

| Chord | Means | Where it lands |
|---|---|---|
| `⌥↵` | Yes | Approve a plan or a draft, Allow once, Answer, Send to job, End job, Retry |
| `⌥E` | Change | Suggest, Edit, Other |
| `⌥R` | Send back with a note | Not yet, and Note then Send back |
| `⌥X` | No | Deny, Skip, Dismiss, Keep going, Withdraw |

They are `⌥` chords because the caret usually sits in the Job's message box, where a single key is suppressed.
They join the Job view's `⌥` family under Two tiers.
`1`–`9` still pick a question's option, and `⌘↵` commits an open edit or note box.
In the review sheet, which `⇧⌘Y` opens, the open Job's asks stand in a list beside the chosen one; opened from the Jobs list, every Job's do.
`a` gives the chosen ask its own answer, `c` opens the Ask for changes box in its answer bar, `d` dismisses it, and `j` and `k` move.
On a draft `e` opens its words in the answer bar to fix, and `⌘↵` there approves it with his fixes.
In the box `⌘↵` sends and Esc closes it; Esc again returns focus to the key that opened the sheet.
Where `@` has a list open in the box, Esc closes the list first.
Each ask is answered on its own: there is no key that answers every ask at once.
In the In this build sheet, which opens on a preview build that holds branches Jobs offered, `1`–`9` run the chosen note's steps, `⌘E` marks it good, `⇧⌘E` marks it as needing work and puts the caret in its box, `⌥⌘O` closes the sheet and opens the note's Job, `↑` and `↓` move between notes, `⌘↵` sends the feedback and Esc closes it.
It takes the review sheet's scope, since it is the same kind of sheet, and its keys are heard only while it is up.
A draft's words in the review sheet are edited in place. While the caret is in them `⌘B`, `⌘I` and `⌘E` make the selection bold, italic or code, or the next words typed where nothing is selected.

**The target card is the waiting card that holds focus, and otherwise the newest card still waiting.**
It wears a ring, and only it draws kbds, so a person sees which card a key hits.

**`⌥↵` and `⌥X` always confirm, and the dialog never depends on a count.**
Every press opens a dialog that lists each waiting card with that act, the newest (or the target) picked.
`⌥↵` or Enter confirms, `1`–`9` picks a card and Esc cancels.
The owner chose this on 28 Oct 2026 over confirming only when several cards wait, so that three alike drafts cannot be approved by mistake.

**`⌥E` and `⌥R` open the card's own box and show no dialog.**
The box is the confirmation, which is the reasoning of *A dialog that collects a field is the exception* under Safety rules.

## Focus model

Focused and selected are different states and can coexist. A 1px ring
around a full-width table row is nearly invisible, so the row does
something stronger.

```
focused row   2px --accent left edge bar + --bg-hover
selected row  --select-ground fill, the accent tinted
focused ctrl  2px --accent ring at 2px offset, per the global focus rule
```

The command palette's rows are the exception: the row under the cursor is a neutral tint with no bar, per the Command palette spec below.

Focus is visible at all times during keyboard navigation, not only on
`:focus-visible` heuristics — if the person is driving with `j`/`k`, the
ring is the cursor.

## Command palette

A floating layer, so `--bg-overlay` and a shadow.

```
surface    glass (Depth): --bg-overlay · 1px light edge ·
           --radius-lg · --shadow-overlay
width      1.2 × --palette-width (560px) · max-height 400px · scroll-area beyond
anchor     opens horizontally centred across the window; field top-aligned at
           20% of viewport height; never vertically centered; stays where
           it was dragged (Where it sits, below)
input      --text-base · no border · --fg-default · placeholder --fg-subtle
           bottom rule --border-subtle
input row  48px · --text-base · set off by a hairline
row        32px · --radius-md · --text-sm · --fg-default
           16px leading glyph · title · muted subtitle · kind right-aligned
hover row  one flat step, --bg-step
active row --fg-default at 10%, a neutral tint · no left bar, no accent
section    28px · mono --text-2xs · --fg-subtle
```

Top-anchored rather than centered because a centered dialog shifts
vertically as the result count changes, and a target that moves while
you type is a target you misclick.

**What is typed can be dispatched as well as searched.** Once there is a
query, a row offers it as a Job, as a Session where Sessions are served, or as
an Autopilot where it is, and Tab steps through them. That row leads when nothing else matches or when the words are a link; otherwise it waits at the foot, so ↵ still opens
the match — a Job is searched by its title, and a title is a sentence. `⌘N` does not open the palette: it opens
the Dispatch sheet directly (the owner, 15 Oct 2026; it was a bare `n` until 31 Oct 2026). `⌘↵` dispatches the words whichever row is picked, by opening that
sheet holding them. The sheet reads the repository from them and asks in its own frame when there is none. The full composer for a file or a sketch is opened from a Studio's Sketch.

**What is typed can also be added to Projects.**
The query offers a Task and a Project beside the dispatch rows, and Tab to either moves it to the top so ↵ adds.
A Task then picks its project, or none, and goes to the repository the last task did. A Project is his and asks for no repository.
What a project is: [Project](../../concepts/project.md).

**Any task is found by its title.**
Tasks and subtasks of the Projects tab are listed while something is typed, in a Tasks block after the Jobs, each with its project or No project and its repository on a quiet second line.
Choosing one goes to the Projects tab on that task's project, or All tasks for a task in no project, shows done tasks if it is done, and scrolls its card into view with the focus on it.

**Contents, in order**, as `classic-final:packages/shell/src/Palette.tsx` lays its sections:

1. The open page's commands, titled with the page.
2. Acts on the current context, titled with what they act on, or *Nothing focused*.
3. Navigation.
4. Commands, where a Commands mod brings any.
5. Run in the checkout, where the page showing declares Checks or Commands.
6. Projects, listed only while something is typed: his own, the copies of another Mac's with *from* and that Mac's name, then repositories in no project.
   Pressing one scopes the window as the title bar's project picker does.
7. Repositories, where there is more than one to pick.
8. Jobs, by any word of the title or by id.
9. Pull requests, Issues and Tasks, found by title or number. Tasks are listed only while something is typed.
10. Settings.

A section with no row is not drawn.
Only work in hand is listed: a Job that is not over.

**The palette obeys the lexicon.** Displayed labels always use the
lexicon term — Kill, Drone, Job Board. The search index may carry aliases
so that "terminate" finds Kill, but the alias never renders. This is
where the lexicon earns its keep: one vocabulary, searchable, with the
same terms in the actions panel and in Settings.

**A matched span is marked by contrast**: `--fg-default` against the rest
of its label at `--fg-muted`, and never by a hue or a fill. Status hue is
never chosen and the accent is reserved to interactive affordance, so a
step within the row's one hue is the channel left. A danger row marks the
match by underline instead, because red has no contrast step. **An
alias hit marks nothing**, because the match was on a word that never
renders and there is nothing on the lexicon term to mark.

**The leading glyph read `12px` here until 2026-09-03.**
[Iconography](../iconography.md) is the authority on what a silhouette
means and at what size it holds, and this line was transcribing it
wrongly: every glyph the Navigation section draws is assigned 16px
there, and `hard-drive`'s row records that its interior marks merge into
the band above them below that size. The record was wrong rather than
holding a second opinion, so it is the record that moved. A 32px row
takes 16px comfortably.

**A row that cannot act draws dimmed and says why**, in `--fg-subtle` in its
subtitle, where the repository would be. Two kinds reach it: a binding the
registry carries that nothing answers, where `unbuilt` names the issue,
and an act the app cannot reach from where you are standing. Both are
facts rather than a list of exceptions, which is the same reasoning the
`not built` annotation carries under Two tiers.

**One exception: an act on a focused row is left out.**
Open and Close need a row to act on. With nothing under the cursor, dimmed rows
all saying *nothing focused* led the palette and told a person nothing they could
act on. A `not built` row is never left out. Settled 2026-09-17.

**The palette is the discovery surface.** It lists every action by name, so no
action may exist outside it. A binding is not drawn on a row at rest; it is read
in the actions panel, in Settings under Keyboard shortcuts, and from a tooltip.

### Row layout

> **Rule.** A row reads left to right: the state glyph or icon, the title, a muted subtitle, and the kind in a fixed column at the right edge.
> Why: one column per fact keeps a list of mixed kinds scannable, and the kind tells a Job from a page of the same name in Pinned and Recent.

| Part | Holds |
|---|---|
| Glyph | A Job's state as its registry glyph, with a tooltip naming it; else the row's icon. The slot keeps its width when empty |
| Title | The lexicon term, with the matched span marked |
| Subtitle | Repository, number, detail, a setting's value, or why the row is dormant. It gives way first when the row is short |
| Kind | One word per kind of row: `KIND` in `classic-final:packages/shell/src/Palette.tsx` |

> **Rule.** No binding is drawn on a row at rest.
> Why: a key on every row competed with the title, and a binding is read where a person asks for it.

> **Rule.** Holding ⌘ lays 1 to 9 over the kind of the first nine results, which blurs, and ⌘ with a digit opens that row as ↵ would.
> Why: a row is one press away for a person already holding the modifier, and nothing is drawn for anyone else.

> **Rule.** While the palette is up, ⌘1 to ⌘9 open its results and the tab digits stand down.
> Why: the palette takes the press first, in the capture phase, so one key never does two things.

> **Rule.** The foot names Open ↵, and Actions ⌘K where the row under the cursor has acts.
> Why: the two keys that always work are the two on screen.

> **Rule.** The row under the cursor is one neutral tint, with no left bar and no accent.
> Why: the highlight says where the cursor is rather than what state a row is in, and the accent is reserved to interactive affordance.

### Actions panel

> **Rule.** ⌘K on a row opens its actions panel inside the palette, and ⌘K again closes it.
> Why: an act belongs to the row under the cursor, so the panel is one key from it and not a second surface.

The panel draws the row's title, then its acts with their chords at the right, a rule between groups, and a field at the foot that narrows the acts by label.
↑ ↓ move through the acts and ↵ runs the one under the cursor.
Esc goes back to the results with the query kept; while an act is taking its answer, Esc goes back to the acts first.

> **Rule.** An act's chord runs it on the row under the cursor, from the results or from the panel.
> Why: a person who knows the chord never opens the panel. None is a Global binding, because a chord the palette took from the window would go deaf everywhere else.

> **Rule.** A destructive act confirms over the palette, which stays up behind the confirmation.
> Why: every destructive action confirms, even from the keyboard, and the confirmation answers Esc and a click while it is up.

The acts of each row are `actionsOf` in `classic-final:packages/shell/src/Palette.tsx`:

| Row | Acts and chords |
|---|---|
| Job | Open ↵, Pause or Resume ⌘P, Fork ⌥⌘F, Copy Job id ⇧⌘C, Pin or Unpin ⇧⌘F, Stop ⌘⌫ |
| Job holding a pull request | Adds Open pull request ⇧⌘P and Merge pull request ⇧⌘M |
| Pull request | Open in Reviews ↵, Open on the forge ⇧⌘O, Start a Job on it ⇧⌘N, Pin ⇧⌘F |
| Issue | Open ↵, Start a Job on it ⇧⌘N, Pin ⇧⌘F |
| Task | Open ↵, Dispatch ⇧⌘N, Tick ⌘D, Pin ⇧⌘F |
| Command | Run ↵, Pin ⇧⌘F |
| Setting | Switch on or Switch off ↵, or Choose ↵ or Change value ↵, which open its page; then Open in Settings ⌘, and Set alias |
| A page of Settings | Open in Settings ↵, Set alias |
| Any other row | Set alias and Record hotkey only |

Stop confirms. A Job's act that nothing answers is left out, and Pin and Unpin return to the results with the palette still up.

> **Rule.** Every setting is a row, found while something is typed, and Return changes it where it stands.
> A switch flips and the palette stays up on it.
> A choice opens a page of its own over the results, as Raycast pushes one: the field narrows its choices, the one in force is ticked, and Return saves the one under the cursor.
> A value's page is the field alone, starting from what it holds, and Return saves it; one it does not take is refused on the page.
> Return goes back to the results as they were, with the row saying its new value; Esc, or ⌫ in an empty field, goes back with no change.
> Each goes through Settings' own save, so a refusal is the one Settings gives, said on the row.
> Why: the owner asked on 26 Nov 2026 for every setting in the palette, and picked changing it there over opening Settings on it.
> On 27 Nov he asked that a choice open as a page, as Raycast's do, rather than a menu beside the results, and that a pick go back to the results.
> ⌘↵ is Dispatch while words are typed, so Open in Settings takes Settings' own key, ⌘,.
> A setting row takes no pin and no hotkey, which the opening list and a key pressed anywhere never reach.

### Alias and hotkey

> **Rule.** Every openable row offers Set alias and Record hotkey in its panel, and Remove alias and Remove hotkey once it holds one.
> Why: a person names the rows they open most so they are reached without searching. A dormant row cannot be opened and offers neither.

> **Rule.** A destructive row takes an alias and no hotkey.
> Why: a destroying act is never one keystroke away.

> **Rule.** An alias is one word that no other row holds, and typed whole it puts its row first, under no section head.
> Why: the list is never ranked, so this is the one order a person sets on purpose. A refusal reads *Needs a word*, *One word* or *Used by* and the row's name.

> **Rule.** A hotkey needs ⌘ or ⌃ and is refused for each reason below, by the one function the panel and Settings' table both call.
> Why: a key one refuses, both do. The function is `refuseHotkey` in `classic-final:packages/components/src/primitives/CommandPalette/hotkey.ts`.

| Refusal | Reason |
|---|---|
| Needs ⌘ or ⌃ | A bare or shifted key types into a field |
| ⌘1 to ⌘9 open results | Those chords open the first nine results |
| Bound to an act | An act answers it somewhere in Bridge, ⌘K included |
| Kept by the system | `SYSTEM` in `hotkey.ts`: copy, paste, cut, select all, undo, redo, quit, close, minimise, hide, Settings |
| Bound to another row | One key opens one row |

> **Rule.** A refusal is drawn at the right of the field that took the key.
> Why: it is read where the person is looking, and the key being recorded is read whole by that field, ⌘K included, so nothing under it hears the press.

> **Rule.** A hotkey runs its row anywhere in Bridge with the palette closed, as ↵ on the row would.
> Why: the palette exists to reach a row, and a key given to one should not need the palette.
> It is taken in the capture phase so a terminal or a field does not keep it, and it stands down while a key is recorded in Settings.

### What the empty query shows

> **Rule.** What the empty query shows is the setting *Palette opens with*, and it defaults to Pinned and recent.
> Why: the rows a person returns to are the ones to offer before they type.

| Setting | The empty query shows |
|---|---|
| Pinned and recent | Pinned, then Recent; the full list while both are empty. The native Bridge opens as below |
| This page first | The full list, headed by the open page's commands |
| Everything | The full list without the open page's commands |

> **Rule.** In the native Bridge, Pinned and recent opens on five blocks in order: Pinned; Recent, five rows; Needs you, the live Jobs waiting on him, failed or stuck, each saying why; Jobs, the other live Jobs, six, the latest turn first; and Go to, the places with Usage and Settings.
> A row stands once, in the first block that holds it, and a snoozed Job is not under Needs you.
> Why: as Raycast opens, the first look offers what he used, what asks him, what is running and where he can go, before he types.

> **Rule.** The Settings section *Command palette* holds that setting and a table of every row that holds a pin, an alias or a hotkey, each editable in place.
> Why: what was given in a panel needs one place to be read together and changed without finding the row.
> Pins, aliases, hotkeys and the setting are kept on this machine, in `classic-final:apps/desktop/src/renderer/src/palette-memory.ts`, and are not Fleet's.

### Where it sits

> **Rule.** The palette is dragged by any bare part of it, which is any part that is not a field, a row, a link or a button.
> Why: it covers what a person is reading, and the grab should not cost a handle.

> **Rule.** A drag snaps to the window's middle, across and down, and draws a guide in the accent while it is on that line.
> Why: the middle is the one place worth finding without looking.

> **Rule.** Where it is dropped is kept on this machine, as a share of the window, and a double click on a bare part puts it back.
> Why: it reopens where it was left, across a resize and a restart, and the default is one gesture away. `classic-final:packages/components/src/primitives/CommandPalette/place.ts` owns the distances.

### Page commands and Commands mods

> **Rule.** The first block follows the open page: it is titled with the page, and a Job open on the Cockpit's deck replaces the page's commands with its own.
> Why: what a person is looking at is what they most often mean to act on. A page with none draws no block, and `classic-final:apps/desktop/src/renderer/src/palette-page.ts` owns the list.

> **Rule.** A command a Commands mod brings is a row under Commands with the id `cmd:<mod>:<slug>`, its glyph chosen by its kind, and the acts Run ↵ and Pin.
> Why: the row is a palette row like any other, so it takes an alias and a hotkey. The file is described in `docs/concepts/mods.md`.

A command with a blank, a prompt, asks for it in a second step before it dispatches.

## kbd

The one non-shadcn primitive. Used in the palette's actions panel and quick digits, dropdown-menu items,
and tooltips.

```
surface  --bg-raised · --border-default · --radius-sm
lip      bottom edge at twice --border-width
type     --text-2xs mono · --fg-muted
size     20px height, border included · 4px horizontal padding
```

Never `--fg-default` — a shortcut hint is reference material sitting
beside the thing it describes, and rendering it at full contrast makes
it compete with the label.

**Raised, and edged like a card rather than ruled like a table.** This
was `--bg-sunken` behind `--border-subtle`, and on any hovered or
focused row the edge was not visible: `--border-subtle` is `#232B35`
and `--bg-hover` is `#212A34`. A key drawn on a row appears only while
that row is focused, so the one ground it was guaranteed to sit on was
the one it disappeared against, leaving a letter loose beside a button.
`--border-subtle` rules a table; an edge is `--border-default`.

The fill follows the same argument. A key is pressed, so it stands off
its surface; `--bg-sunken` is a well you type into, which is the
opposite claim. The doubled bottom edge is the lip, and it is what
makes the box read as a key rather than as a small chip.

## Consequences elsewhere in this document

- **Tooltips gain a trailing kbd** where the action has a binding. The
  400ms delay stands.
- **Dropdown-menu items gain a right-aligned kbd.** Item height is
  unchanged by it.
- **A confirmation's buttons gain a trailing kbd**, on the one control
  `Enter` fires — Cancel on a plain confirmation, the confirm on a
  dialog carrying a field. One per dialog, because two would be the
  ambiguity the safety rule above was rewritten to remove.
- **A control may draw its own Global binding while `⌘` is held**, and
  never at rest. The dock's reopen button and the Send
  button in a message box each do; the badge mounts on the hold and goes
  on release. This is not the rule under the debug payload — that one
  refuses a kbd standing permanently on a button, which is reference
  material sitting on the thing it describes. A hold is asked for: a
  person pressing `⌘` is looking for what it reaches, and a badge that is
  gone a moment later cannot compete with the label. Every reveal reads
  one listener through `ShortcutRevealProvider`, because a hold watched in
  two places ends in two places. Contextual bindings are never revealed
  this way — holding `⌘` fires none of them.
- **One exception: the Cockpit deck's key caps.** The deck's keys are
  contextual bindings, and their caps are hidden until `⌘` is held. The owner chose this on 26 Oct 2026, over the
  rule above, because the caps crowded the small deck. The cost: a held `⌘`
  then a letter is `⌘`+letter, so a person releases `⌘` before pressing the
  key. `docs/concepts/cockpit.md`, *Density*.
- **A second exception: kbds at rest on the target card's buttons.**
  The target card of a Job's thread draws the `⌥` chord of each button, held or not.
  The owner chose this on 28 Oct 2026, over the rule above, because he wants to see which card a key hits and what it does without pressing anything.
  Only the target card draws them, so one card at a time carries the cost.
  *Keys on a Job's thread cards*, above.
