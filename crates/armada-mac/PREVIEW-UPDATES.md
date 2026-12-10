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
   Complete the [required UX review](FOUNDATIONS.md#required-ux-review) for UI changes before staging.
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

The lower-left rail opens **Update App** during setup and from the project workspace. It highlights the entry when the selected release channel has a staged candidate. The staging command publishes to Preview. Stable and Beta can be selected, but this local install has no release feed for them.

**Restart to update** switches to the staged app and checks that it opens.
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
Build and rehearse the Fleet candidate as a kept snapshot, then test the Mac candidate with that exact Fleet build in an isolated setup.
The paired candidate must include the Fleet binary that implements the paired transition.
First apply and open a Mac-only update that enables paired offers.
The staging command checks that the installed Mac build supports the pair before publishing it.
After verification, use the same staging command with the current kept Fleet build name and the tested snapshot name.

```bash
scripts/stage-mac-preview \
  crates/armada-mac/target/debug/armada-mac \
  "$HOME/Applications/Armada Preview.app" \
  "Use the new Voyage operation in the Mac app." \
  --fleet "$tested_current_fleet_build" "$tested_snapshot_fleet_build"
```

The Updates screen says the update will restart Fleet.
On Update, Fleet checks that its current build and kept snapshot still match the offer, switches without replacing Classic, and verifies that the new Fleet answers before the Mac app opens.
A stale pair is refused.
When the app fails to start after Fleet switched, restore the prior app and the paired Fleet build.
Revert checks the same pair in the opposite direction.
Exercise paired update and rollback in an isolated setup before offering them against the working Fleet.
