# Stage an Armada Preview update

Use this runbook to put a tested Mac build behind the **Update** button in Armada Preview.
Staging prepares a signed candidate alongside the installed bundle.
The current build stays open until the person applies it.
See the [foundations](FOUNDATIONS.md#fast-iteration) for the product decisions.

## First install

Armada Preview is a separate signed app bundle with ID `dev.armada.mac.preview`.
Its usual local install is `~/Applications/Armada Preview.app`.
The bundle packaging script replaces a same-named bundle in its output directory, so use the following command for a first install only.
For an existing install, publish a candidate through the staging command instead.

Run the commands in your leased worktree.
The following builds the Mac binary and exercises its walk listing directly, with the Mac crate's locked dependencies.
Listing fixture names verifies that the binary starts its command-line entry point.
Run the tests and exercise the screen or path you changed before marking a candidate ready.

```bash
cargo run --locked --manifest-path crates/armada-mac/Cargo.toml -- --list-walks
test ! -e "$HOME/Applications/Armada Preview.app" &&
  scripts/mac-app --preview crates/armada-mac/target/debug/armada-mac "$HOME/Applications"
```

## Build, verify, stage

1. Identify the exact candidate and describe the visible change in one line.
   Record the Voyage or Skiff, source revision, relevant test results, and any behavior that runs on fixture data.
2. Build from the source you intend to stage.
   Run the relevant named tests through `armada check crates/armada-mac:test`.
   Exercise the native behavior and compare the screen with the approved design where it changed.
   If you change the source after checking it, rebuild and verify the candidate again.
3. Confirm this is a Mac-only update compatible with the currently running Fleet.
   Save the tested binary under your own worktree before further edits or builds can replace it.
   Once it is ready, stage that exact binary and a release note against the intended install.

```bash
scripts/stage-mac-preview \
  crates/armada-mac/target/debug/armada-mac \
  "$HOME/Applications/Armada Preview.app" \
  "Home shows valid insertion gaps while you drag a block."
```

Use the saved binary's path in place of the build output path if you copied it aside.
The staging script signs the bundle and publishes one ready candidate for the install.
A new ready candidate replaces the existing pending candidate.
Check which change is already queued before using the same install's staging lane from another Voyage or Skiff.
Leave the running app alone and tell the person what change is ready.
There is no merge prerequisite for a local Mac-only candidate.

## What the person sees

**Update available** opens the Updates screen and shows the release note.
The **Update** button switches to the staged app and checks that it opens.
If the candidate fails at startup, the updater restores the previous bundle.
A successful switch keeps the previous bundle so the person can choose **Revert**.
An application restart currently starts the preview session over.

For an updater change, use a scratch install with its own update folder.
Verify that staging leaves the current build running, that Update consumes the candidate, that Revert restores the previous bundle, and that a startup failure restores the working bundle and leaves an error.
If staging reports that the update directory is busy, check whether an apply or revert is in progress.
A retained recovery bundle may also hold that lock.
Preserve it while diagnosing the failure.

## Updates from Voyages and Skiffs

A Voyage or Skiff publishes a candidate after its checks and the applicable native verification.
The offer needs the source revision, build identity, originating work, release note, and evidence of what passed.
Building or pushing work does not apply it to the installed app.
If multiple candidates are ready, coordinate what is offered before replacing the pending one.
The same **Update** and **Revert** behavior applies to builds offered by crew work.

Updates that require Fleet need a paired offer.
Bind the exact tested app and Fleet builds to the same offer and identify the matching rollback pair.
Show that Fleet will also update before the person applies it.
Fleet coordination is pending.
Only Mac-only candidates can use the local staging command today.
