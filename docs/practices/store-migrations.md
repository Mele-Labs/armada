# Store migrations

A migration has a **name**, not a number, and is **one file**:
`crates/store/migrations/<UTC yyyymmddThhmmZ>-<module.slug>.sql`, for example
`20261007T0130Z-main_ci.state.sql`. The file holds the SQL. A `-- breaking`
line among its leading comments declares it breaking; without one it is
additive. `build.rs` reads the directory at compile time and lists the files in
file-name order, after the first 113, which are the old numbered list under
`module.vN` names in `src/legacy_migrations.rs`, frozen and never edited.

## Adding one

Add a file. **No number to take, and no shared file to
touch**, so two branches that each add one merge cleanly in git and on GitHub,
which ignores `merge=union`. A name used twice fails the build. Pick the
timestamp when you write it and `module.slug` unique across the list.

**Order between independent branches does not matter.** The store applies by
missing name, never by position, so a branch that lands with an earlier
timestamp than one already applied is still applied. **A migration must not
depend on one from another branch that has not landed**: it may use only
tables that are on `main`.

## What the store records

A table `armada_migrations (name, additive)`, one row per applied name, made by
the store itself and not by a migration. At open the store applies, in the
list's order, every name not in the table. Each is its own transaction and
writes its row with it.

**The count is gone.** `armada_meta.schema_version` is read once, to convert a
file written before names (a file recording `n` is given the first `n` names
without re-running them), and is written only for the first 113 entries so a
build that predates names still reads a fresh file. A numbered file past 113 is
refused: the conversion cannot say which entries it has.

## Additive, and what it buys

**A migration is additive unless it says `Migration::breaking`.** Additive means
it creates tables or indexes, adds columns with defaults, or inserts rows. It
never drops, renames, updates or deletes. `tests::named_migrations` refuses an
additive entry whose SQL does, so the flag is read off the SQL and not off a
promise. 26 of the first 113 are breaking by that test.

**A file that has applied names this build does not list is opened when every
such name was additive**, and Fleet prints them at startup. It is refused, as
before, when one was breaking. That is what makes going back safe: a preview of
unlanded work may apply an additive migration to the real database, and `main`
still opens it. The older build ignores the extra tables and columns.

A breaking migration is a deliberate act: declare it `breaking`, and it lands
only after the migration it follows is on every build that must still open the
file.

### Rows from a newer build

**An older build leaves out a row it cannot read, and reads the rest.** A newer
build may write a value an older one does not have into a column both share, such
as a new enum spelling. A list read that meets one skips that row (`row::known`)
rather than failing the whole list, so after a revert nothing disappears that the
build before could read, and the row is there again for the build that wrote it.
Any other damage still fails. A Manifest's word over a Kit server that this build
cannot read is taken as `restricted`, never as Kit's default, which may be wider.
A value read straight into a string, such as a timeline kind, is the reader's to
skip, as `fleet` does with `from_wire(..)?`.

## A column already there

**A migration that only adds columns is recorded without running when the file already has every one of them.**
That is the file an interim version of an earlier migration left: `20261128T1600Z-vitals.tables.sql` briefly made `limit_changes.from_saved` itself, and `limit_changes_from_saved.table` then failed with `duplicate column name` on every open.
Short of every column, the migration runs and any error refuses the open as before.
The fix belongs in the runner, never in a shipped migration's SQL.

## Where it is checked

`scripts/restart --from` (the preview) refuses to switch Fleet onto a build whose
list holds names `origin/main` lacks unless all are additive.
`docs/practices/running-locally.md`, *A preview of unlanded work*.
