#!/usr/bin/env python3
#
# `scripts/preview` against a throwaway repository and a stub `armada` that
# answers `worktree --status` from a file. Git only:
# nothing here builds, runs a Check or touches Fleet.
#
#   python3 scripts/test_preview.py

import http.server
import importlib.machinery
import importlib.util
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import unittest.mock

# A build that fails alone is read by running this; no test here runs cargo.
os.environ.setdefault("ARMADA_PREVIEW_CHECK", "true")

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PREVIEW = os.path.join(HERE, "scripts", "preview")
_preview_loader = importlib.machinery.SourceFileLoader("preview_script", PREVIEW)
PREVIEW_MODULE = importlib.util.module_from_spec(importlib.util.spec_from_loader("preview_script", _preview_loader))
_preview_loader.exec_module(PREVIEW_MODULE)

STUB_ARMADA = """#!/bin/sh
case "$1 $2" in
  "worktree --status") [ -f "$STUB_DIR/refuse" ] && { cat "$STUB_DIR/refuse" >&2; exit 2; }; cat "$STUB_DIR/slots" ;;
  *) echo "stub: not a form" >&2; exit 2 ;;
esac
"""

LEGACY = "crates/store/src/legacy_migrations.rs"
DIR = "crates/store/migrations"
# The frozen numbered entries a build lists, which is what the guard reads for them.
MIGRATIONS = (
    "pub(crate) const LEGACY: &[Migration] = &[\n"
    '    Migration::additive("schema.v1", crate::schema::V1),\n'
    '    Migration::additive("x.v2", crate::x::V2),\n'
    "];\n"
)

class Preview(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.repo = os.path.join(self.dir, "repo")
        self.stub = os.path.join(self.dir, "stub")
        os.makedirs(self.stub)
        for name in ("slots",):
            open(os.path.join(self.stub, name), "w").close()
        armada = os.path.join(self.stub, "armada")
        with open(armada, "w") as f:
            f.write(STUB_ARMADA)
        os.chmod(armada, 0o755)
        self.clock = 1_700_000_000
        os.makedirs(self.repo)
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "t")
        self.git("config", "user.email", "t@example.com")
        self.write("a.txt", "one\ntwo\nthree\n")
        self.write(f"{DIR}/.gitkeep", "")
        self.commit("main: start")
        self.slot_lines = []
        self.home = os.path.join(self.dir, "home")
        self.support = os.path.join(self.home, "Library", "Application Support", "Armada")
        os.makedirs(self.support)

    def tearDown(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def git(self, *args):
        return subprocess.run(
            ["git", *args], cwd=self.repo, check=True, capture_output=True, text=True
        ).stdout.strip()

    def write(self, path, text):
        full = os.path.join(self.repo, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w") as f:
            f.write(text)

    def commit(self, message):
        self.clock += 100
        stamp = f"{self.clock} +0000"
        subprocess.run(
            ["git", "add", "-A"], cwd=self.repo, check=True, capture_output=True
        )
        subprocess.run(
            ["git", "commit", "-q", "-m", message],
            cwd=self.repo, check=True, capture_output=True,
            env={**os.environ, "GIT_AUTHOR_DATE": stamp, "GIT_COMMITTER_DATE": stamp},
        )

    def branch(self, name, edits, base="main"):
        """Cut `name` from `base`, commit `edits` on it, return to main."""
        self.git("checkout", "-q", "-b", name, base)
        for path, text in edits.items():
            if text is None:
                os.remove(os.path.join(self.repo, path))
            else:
                self.write(path, text)
        self.commit(f"{name}: work")
        self.git("checkout", "-q", "main")

    def hold(self, *branches):
        self.slot_lines = [
            f"slot-{i + 1}  held     {self.repo}/slots/s{i}  {b}  by claude (pid 1) for 1m"
            for i, b in enumerate(branches)
        ]
        with open(os.path.join(self.stub, "slots"), "w") as f:
            f.write("\n".join(self.slot_lines) + "\n")

    def hold_rows(self, *rows):
        """Slot lines as `armada worktree --status` prints them: (state, branch, holder)."""
        lines = [f"slot-{i + 1}  {state}     {self.repo}/slots/s{i}  {b}  {holder}"
                 for i, (state, b, holder) in enumerate(rows)]
        with open(os.path.join(self.stub, "slots"), "w") as f:
            f.write("\n".join(lines) + "\n")

    def fleet(self, jobs, drones):
        """A Fleet answering `{job_id: status}`, with Drones for `drones`; HOME points at it."""
        server = roster_server(jobs, drones)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with open(os.path.join(self.support, "fleet.json"), "w") as f:
            json.dump({"pid": os.getpid(), "port": server.server_address[1]}, f)

    def run_preview(self, *args, offered=False):
        """Runs the script with `--all` unless the test names its own set (`--all`, `--only`,
        `--picked`) or is about the default, which takes what a Job offered."""
        if not offered and not {"--all", "--only", "--picked"} & set(args):
            args = ("--all", *args)
        env = {**os.environ,
               "HOME": self.home,
               "ARMADA_LAND_ARMADA": os.path.join(self.stub, "armada"),
               "STUB_DIR": self.stub}
        done = subprocess.run([sys.executable, PREVIEW, *args], cwd=self.repo,
                              capture_output=True, text=True, env=env)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return done.stdout

    def run_preview_refused(self, *args):
        env = {**os.environ, "HOME": self.home,
               "ARMADA_LAND_ARMADA": os.path.join(self.stub, "armada"), "STUB_DIR": self.stub}
        return subprocess.run([sys.executable, PREVIEW, *args], cwd=self.repo,
                              capture_output=True, text=True, env=env)

    def offer(self, *offers):
        """Writes `Armada/preview-offered`: (branch, tip, about) per line, as Fleet writes it."""
        with open(os.path.join(self.support, "preview-offered"), "w") as f:
            f.write("# one line for each checked offer\n\n")
            for branch, tip, about in offers:
                f.write(f"{branch}\t{tip}\tsession-1\t{about}\n")

    @property
    def wt(self):
        return os.path.join(self.repo, ".armada", "preview")

    def merged_in_order(self):
        subjects = subprocess.run(
            ["git", "log", "--first-parent", "--reverse", "--format=%s", "main..preview"],
            cwd=self.wt, capture_output=True, text=True, check=True).stdout.splitlines()
        return [s.split("'")[1] for s in subjects]

    def land_on_origin_main(self, name):
        """A commit only `origin/main` has, as a pull request landing after the checkout last pulled."""
        self.git("checkout", "-q", "-b", f"landed-{name}", "main")
        self.write(f"{name}.txt", f"{name}\n")
        self.commit(f"landed: {name}")
        self.git("update-ref", "refs/remotes/origin/main", f"refs/heads/landed-{name}")
        self.git("checkout", "-q", "main")

    def test_a_checkout_behind_origin_main_previews_what_has_landed(self):
        self.land_on_origin_main("landed")
        self.hold()
        self.run_preview()
        self.assertTrue(os.path.exists(os.path.join(self.wt, "landed.txt")))

    def test_a_local_main_ahead_of_origin_main_is_the_base(self):
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        self.write("ahead.txt", "ahead\n")
        self.commit("main: ahead of the remote")
        self.hold()
        self.run_preview()
        self.assertTrue(os.path.exists(os.path.join(self.wt, "ahead.txt")))

    def test_merges_oldest_commit_first_not_by_name(self):
        self.branch("feat/z-oldest", {"z.txt": "z\n"})
        self.branch("feat/a-newest", {"n.txt": "n\n"})
        self.hold("feat/a-newest", "feat/z-oldest")
        said = self.run_preview()
        self.assertEqual(self.merged_in_order(), ["feat/z-oldest", "feat/a-newest"])
        self.assertIn("Only committed work is included", said)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "PREVIEW.txt")))
        self.assertIn("preview head: " + self.git("rev-parse", "--short", "preview"), said)

    def test_a_conflict_is_skipped_and_never_resolved(self):
        self.branch("feat/one", {"a.txt": "one\nTWO-from-one\nthree\n"})
        self.branch("feat/two", {"a.txt": "one\nTWO-from-two\nthree\n"})
        self.branch("feat/other", {"o.txt": "o\n"})
        self.hold("feat/one", "feat/two", "feat/other")
        said = self.run_preview()
        self.assertRegex(said, r"feat/two\s+skipped \(conflict: a.txt\)")
        self.assertEqual(self.merged_in_order(), ["feat/one", "feat/other"])
        with open(os.path.join(self.wt, "a.txt")) as f:
            self.assertNotIn("<<<<<<<", f.read())
        status = subprocess.run(["git", "status", "--porcelain"], cwd=self.wt,
                                capture_output=True, text=True).stdout
        self.assertNotIn("UU", status)

    def test_a_migration_name_taken_twice_is_skipped_though_git_merges_it(self):
        self.branch("feat/m-first", {f"{DIR}/20261007T0100Z-p.same.sql": "CREATE TABLE a (x TEXT);"})
        self.branch("feat/m-second", {f"{DIR}/20261007T0200Z-p.same.sql": "CREATE TABLE b (x TEXT);"})
        self.hold("feat/m-first", "feat/m-second")
        said = self.run_preview()
        self.assertRegex(said, r"feat/m-second\s+skipped \(migration p.same is already taken by feat/m-first\)")
        self.assertEqual(self.merged_in_order(), ["feat/m-first"])
        # Git alone would have merged both.
        probe = os.path.join(self.dir, "probe")
        self.git("worktree", "add", "-q", "--detach", probe, "feat/m-first")
        self.assertEqual(subprocess.run(["git", "merge", "-q", "--no-edit", "feat/m-second"],
                                        cwd=probe, capture_output=True).returncode, 0)

    def test_only_and_skip(self):
        for name in ("feat/a", "feat/b", "feat/c"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        self.hold("feat/a", "feat/b", "feat/c")
        self.run_preview("--only", "feat/a,feat/c")
        self.assertEqual(self.merged_in_order(), ["feat/a", "feat/c"])
        said = self.run_preview("--skip", "feat/b", "--skip", "feat/c")
        self.assertEqual(self.merged_in_order(), ["feat/a"])
        self.assertIn("feat/b: skipped by --skip", said)

    def test_by_default_only_the_offered_branches_are_merged_at_their_offered_tips(self):
        for name in ("feat/offered", "feat/held-only", "feat/moved"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        offered_tip = self.git("rev-parse", "feat/offered")
        moved_tip = self.git("rev-parse", "feat/moved")
        self.git("checkout", "-q", "feat/moved")
        self.write("later.txt", "later\n")
        self.commit("feat/moved: later work")
        self.git("checkout", "-q", "main")
        self.hold("feat/offered", "feat/held-only", "feat/moved")
        self.offer(("feat/offered", offered_tip, "adds the offered file"), ("feat/moved", moved_tip, "adds moved"))
        said = self.run_preview(offered=True)
        self.assertEqual(self.merged_in_order(), ["feat/offered", "feat/moved"])
        self.assertTrue(os.path.exists(os.path.join(self.wt, "offered.txt")))
        self.assertFalse(os.path.exists(os.path.join(self.wt, "held-only.txt")))
        self.assertTrue(os.path.exists(os.path.join(self.wt, "moved.txt")))
        self.assertFalse(os.path.exists(os.path.join(self.wt, "later.txt")))
        self.assertIn(f"feat/moved: previewing the offered {moved_tip[:10]}; the branch has moved since", said)
        self.assertRegex(said, r"feat/offered\s+merged\s+-> \w+  \(adds the offered file\)")
        self.assertIn("+ offered branches", said)

    def test_a_missing_offers_file_is_main_alone_and_says_nothing_is_offered(self):
        self.branch("feat/held", {"h.txt": "h\n"})
        self.hold("feat/held")
        said = self.run_preview(offered=True)
        self.assertEqual(self.merged_in_order(), [])
        self.assertIn("nothing is offered", said)

    def test_all_takes_every_slot_branch_whether_or_not_it_is_offered(self):
        for name in ("feat/a", "feat/b"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        self.hold("feat/a", "feat/b")
        self.offer(("feat/a", self.git("rev-parse", "feat/a"), "a"))
        self.run_preview("--all")
        self.assertEqual(self.merged_in_order(), ["feat/a", "feat/b"])

    def test_only_takes_a_slot_branch_that_was_not_offered(self):
        for name in ("feat/a", "feat/b"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        self.hold("feat/a", "feat/b")
        self.offer(("feat/a", self.git("rev-parse", "feat/a"), "a"))
        self.run_preview("--only", "feat/b")
        self.assertEqual(self.merged_in_order(), ["feat/b"])

    def test_skip_removes_an_offered_branch(self):
        for name in ("feat/a", "feat/b"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        self.offer(("feat/a", self.git("rev-parse", "feat/a"), "a"), ("feat/b", self.git("rev-parse", "feat/b"), "b"))
        said = self.run_preview("--skip", "feat/a", offered=True)
        self.assertEqual(self.merged_in_order(), ["feat/b"])
        self.assertIn("feat/a: skipped by --skip", said)

    def test_an_offered_tip_already_on_main_or_unknown_is_skipped_with_a_note(self):
        self.branch("feat/landed", {"l.txt": "l\n"})
        landed = self.git("rev-parse", "feat/landed")
        self.git("merge", "-q", "--no-edit", "feat/landed")
        self.branch("feat/open", {"o.txt": "o\n"})
        self.offer(("feat/landed", landed, "landed"), ("feat/gone", "1" * 40, "gone"),
                   ("feat/open", self.git("rev-parse", "feat/open"), "open"))
        said = self.run_preview(offered=True)
        self.assertEqual(self.merged_in_order(), ["feat/open"])
        self.assertIn(f"feat/landed: the offered {landed[:10]} is already on main", said)
        self.assertIn(f"feat/gone: the offered {'1' * 10} is not in this repository", said)

    def test_all_with_only_or_picked_is_refused_in_one_line(self):
        for args in (("--all", "--only", "feat/a"), ("--all", "--picked", "nothing")):
            done = self.run_preview_refused(*args)
            self.assertNotEqual(done.returncode, 0)
            self.assertEqual(len(done.stderr.strip().splitlines()), 1, done.stderr)
            self.assertIn("--all", done.stderr)

    def test_the_records_name_the_sha_merged_not_the_branch_head(self):
        self.branch("feat/a", {"a.txt": "a\n"})
        tip = self.git("rev-parse", "feat/a")
        self.git("checkout", "-q", "feat/a")
        self.write("more.txt", "more\n")
        self.commit("feat/a: more")
        self.git("checkout", "-q", "main")
        self.offer(("feat/a", tip, "a"))
        self.restart_stub()
        self.run_preview("--restart", offered=True)
        with open(os.path.join(self.support, "preview-held")) as f:
            self.assertIn(f"feat/a\t{tip}\n", f.read())

    def test_only_the_held_and_ahead_are_in_flight(self):
        self.branch("feat/held", {"h.txt": "h\n"})
        self.branch("feat/idle", {"i.txt": "i\n"})
        self.git("branch", "feat/no-commits")
        self.hold("feat/held", "feat/no-commits", "main")
        self.run_preview()
        self.assertEqual(self.merged_in_order(), ["feat/held"])

    def test_a_branch_already_inside_another_is_nothing_new(self):
        self.branch("feat/base", {"b.txt": "b\n"})
        self.git("branch", "feat/same", "feat/base")
        self.hold("feat/base", "feat/same")
        said = self.run_preview()
        self.assertIn("nothing new", said)
        self.assertEqual(self.merged_in_order(), ["feat/base"])

    def test_uncommitted_work_is_warned_about_and_left_alone(self):
        self.branch("feat/dirty", {"d.txt": "d\n"})
        slot = os.path.join(self.repo, "slots", "s0")
        self.git("worktree", "add", "-q", slot, "feat/dirty")
        with open(os.path.join(slot, "wip.txt"), "w") as f:
            f.write("not committed\n")
        self.hold("feat/dirty")
        said = self.run_preview()
        self.assertIn("has 1 uncommitted files, not included", said)
        self.assertTrue(os.path.exists(os.path.join(slot, "wip.txt")))
        self.assertFalse(os.path.exists(os.path.join(self.wt, "wip.txt")))

    def test_each_run_starts_over_from_main_and_keeps_the_build_directories(self):
        self.branch("feat/gone", {"g.txt": "g\n"})
        self.hold("feat/gone")
        self.run_preview()
        self.assertTrue(os.path.exists(os.path.join(self.wt, "g.txt")))
        os.makedirs(os.path.join(self.wt, "target"))
        os.makedirs(os.path.join(self.wt, "node_modules"))
        # Each holds a stamp or a generated file the next restart compares or rewrites.
        kept = ("crates/bridge-native/target/stamp", "apps/pocket/dist/stamp", "crates/fleet/tests/session/mods.inc")
        for stray in ("target/warm", "node_modules/warm", "stray.txt", *kept):
            os.makedirs(os.path.dirname(os.path.join(self.wt, stray)), exist_ok=True)
            with open(os.path.join(self.wt, stray), "w") as f:
                f.write("x")

        self.write("m.txt", "moved\n")
        self.commit("main: moved")
        self.hold()  # the branch left the slots
        self.run_preview()
        self.assertFalse(os.path.exists(os.path.join(self.wt, "g.txt")))
        self.assertTrue(os.path.exists(os.path.join(self.wt, "m.txt")))
        self.assertEqual(self.git("rev-parse", "preview"), self.git("rev-parse", "main"))
        self.assertTrue(os.path.exists(os.path.join(self.wt, "target", "warm")))
        self.assertTrue(os.path.exists(os.path.join(self.wt, "node_modules", "warm")))
        self.assertFalse(os.path.exists(os.path.join(self.wt, "stray.txt")))
        for path in kept:
            self.assertTrue(os.path.exists(os.path.join(self.wt, path)), path)

    def mtime(self, path):
        return os.stat(os.path.join(self.wt, path)).st_mtime_ns

    def test_a_file_a_branch_changes_keeps_its_mtime_when_the_next_pass_leaves_it_as_it_was(self):
        self.branch("feat/same", {"same.txt": "same\n"})
        self.branch("feat/edit", {"edit.txt": "v1\n"})
        self.hold("feat/same", "feat/edit")
        self.run_preview()
        before = {p: self.mtime(p) for p in ("same.txt", "edit.txt", "a.txt")}
        time.sleep(0.05)

        self.write("m.txt", "moved\n")
        self.commit("main: moved")
        self.git("checkout", "-q", "feat/edit")
        self.write("edit.txt", "v2\n")
        self.commit("feat/edit: more")
        self.git("checkout", "-q", "main")
        self.run_preview()

        self.assertEqual(self.mtime("same.txt"), before["same.txt"])
        self.assertEqual(self.mtime("a.txt"), before["a.txt"])
        self.assertNotEqual(self.mtime("edit.txt"), before["edit.txt"])
        with open(os.path.join(self.wt, "edit.txt")) as f:
            self.assertEqual(f.read(), "v2\n")
        self.assertTrue(os.path.exists(os.path.join(self.wt, "m.txt")))
        self.assertEqual(self.merged_in_order(), ["feat/same", "feat/edit"])

    def test_a_conflicting_branch_names_every_conflicted_file_and_leaves_the_worktree_clean(self):
        self.write("b.txt", "one\ntwo\nthree\n")
        self.commit("main: b")
        self.branch("feat/one", {"a.txt": "one\nONE\nthree\n", "b.txt": "one\nONE\nthree\n"})
        self.branch("feat/two", {"a.txt": "one\nTWO\nthree\n", "b.txt": "one\nTWO\nthree\n", "t.txt": "t\n"})
        self.hold("feat/one", "feat/two")
        said = self.run_preview()
        self.assertRegex(said, r"feat/two\s+skipped \(conflict: a.txt, b.txt\)")
        self.assertFalse(os.path.exists(os.path.join(self.wt, "t.txt")))
        self.assertEqual(subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"],
                                        cwd=self.wt, capture_output=True, text=True).stdout, "")

    def test_a_note_pinned_on_the_preview_survives_a_rebuild(self):
        self.hold()
        self.run_preview()
        note = os.path.join(self.wt, ".armada", "annotations", "n1.json")
        os.makedirs(os.path.dirname(note))
        other = os.path.join(self.wt, ".armada", "other.log")
        for path in (note, other):
            with open(path, "w") as f:
                f.write("x")
        self.write("m.txt", "moved\n")
        self.commit("main: moved")
        self.run_preview()
        self.assertTrue(os.path.exists(note))
        self.assertFalse(os.path.exists(other))

    def test_restart_runs_the_restart_script_from_the_preview(self):
        self.branch("feat/r", {"r.txt": "r\n"})
        self.hold("feat/r")
        record = os.path.join(self.dir, "restart-args")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho "$@" > "{record}"\n')
        os.chmod(script, 0o755)
        os.environ["ARMADA_PREVIEW_RESTART"] = script
        try:
            self.run_preview("--restart", "--dry-run")
            with open(record) as f:
                self.assertEqual(f.read().split(), ["--from", os.path.realpath(self.wt), "--dry-run"])
            self.run_preview("--restart", "--adopt")
            with open(record) as f:
                self.assertEqual(f.read().split(), ["--from", os.path.realpath(self.wt), "--adopt"])
        finally:
            del os.environ["ARMADA_PREVIEW_RESTART"]

    def test_a_classic_refresh_brings_fleet_when_mains_wire_moved_past_the_running_one(self):
        self.write("scripts/protocol-id", "#!/bin/sh\necho wire-new\n")
        os.chmod(os.path.join(self.repo, "scripts", "protocol-id"), 0o755)
        self.commit("main: the wire moves")
        self.branch("feat/look", {"look.txt": "look\n"})
        tip = self.git("rev-parse", "feat/look")
        with open(os.path.join(self.support, "preview-offered-classic"), "w") as f:
            f.write(f"feat/look\t{tip}\tsession-1\tA new look\tfalse\n")
        with open(os.path.join(self.support, "restart-commit"), "w") as f:
            f.write(self.git("rev-parse", "main") + "\n")
        os.makedirs(os.path.join(self.support, "builds", "current"))
        build = os.path.join(self.support, "builds", "current", "build.toml")
        record = os.path.join(self.dir, "restart-args")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho "$@" > "{record}"\n')
        os.chmod(script, 0o755)
        os.environ["ARMADA_PREVIEW_RESTART"] = script
        try:
            for running, fleet_too in (("wire-new", False), ("wire-old", True)):
                with open(build, "w") as f:
                    f.write(f'protocol_id = "{running}"\n')
                self.run_preview("--app", "classic", "--restart", "--dry-run", offered=True)
                with open(record) as f:
                    self.assertEqual("--with-fleet" in f.read().split(), fleet_too, running)
        finally:
            del os.environ["ARMADA_PREVIEW_RESTART"]

    def behind_an_origin(self):
        """`main` a commit behind an origin whose `scripts/preview` is the newer one: it prints a marker and its arguments."""
        self.write("scripts/preview", "print('old script')\n")
        self.commit("main: the old script")
        origin = os.path.join(self.dir, "origin.git")
        subprocess.run(["git", "init", "-q", "--bare", origin], check=True)
        self.git("remote", "add", "origin", origin)
        self.git("push", "-q", "origin", "main")
        self.write("scripts/preview",
                   "import os, sys\nprint('new script ran', sys.argv[1:], os.environ.get('ARMADA_PREVIEW_PULLED'))\n")
        self.commit("main: the fixed script")
        self.git("push", "-q", "origin", "main")
        self.git("reset", "-q", "--hard", "HEAD~1")
        return self.git("rev-parse", "origin/main")

    def restart_stub(self):
        """A restart script that records it ran; `--restart` runs it in place of the real one."""
        record = os.path.join(self.dir, "restart-ran")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho ran > "{record}"\n')
        os.chmod(script, 0o755)
        patch = unittest.mock.patch.dict(os.environ, {"ARMADA_PREVIEW_RESTART": script})
        patch.start()
        self.addCleanup(patch.stop)
        return record

    def test_a_restart_pulls_a_main_checkout_behind_origin_and_runs_the_script_it_pulled(self):
        landed = self.behind_an_origin()
        self.hold()
        said = self.run_preview("--restart", "--keep-only")
        self.assertEqual(self.git("rev-parse", "HEAD"), landed)
        self.assertIn("new script ran ['--all', '--restart', '--keep-only'] 1", said)

    def test_a_restart_from_a_checkout_on_another_branch_leaves_it_and_warns(self):
        self.behind_an_origin()
        self.git("checkout", "-q", "-b", "side")
        before = self.git("rev-parse", "HEAD")
        record = self.restart_stub()
        self.hold()
        said = self.run_preview("--restart")
        self.assertEqual(self.git("rev-parse", "HEAD"), before)
        self.assertRegex(said, r"preview: warning: .*side")
        self.assertNotIn("new script ran", said)
        self.assertTrue(os.path.exists(record), "the refresh went on")

    def test_a_restart_from_a_diverged_main_warns_and_goes_on(self):
        self.behind_an_origin()
        self.write("local.txt", "local\n")
        self.commit("main: local only")
        before = self.git("rev-parse", "HEAD")
        record = self.restart_stub()
        self.hold()
        said = self.run_preview("--restart")
        self.assertEqual(self.git("rev-parse", "HEAD"), before)
        self.assertRegex(said, r"preview: warning: .*fast-forward")
        self.assertNotIn("new script ran", said)
        self.assertTrue(os.path.exists(record), "the refresh went on")

    def test_a_dry_run_pulls_nothing_and_says_it_would(self):
        self.behind_an_origin()
        before = self.git("rev-parse", "HEAD")
        self.restart_stub()
        self.hold()
        said = self.run_preview("--restart", "--dry-run")
        self.assertEqual(self.git("rev-parse", "HEAD"), before)
        self.assertRegex(said, r"preview: .*would .*fast-forward")
        self.assertNotIn("new script ran", said)

    def test_a_plain_preview_and_a_watch_pull_nothing(self):
        self.behind_an_origin()
        before = self.git("rev-parse", "HEAD")
        self.hold()
        self.run_preview()
        self.assertEqual(self.git("rev-parse", "HEAD"), before)

    def test_a_picked_file_names_the_branches_and_an_empty_one_is_main_alone(self):
        for name in ("feat/a", "feat/b"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        self.hold("feat/a", "feat/b")
        picked = os.path.join(self.dir, "picked")
        with open(picked, "w") as f:
            f.write("feat/b\n")
        self.run_preview("--picked", picked)
        self.assertEqual(self.merged_in_order(), ["feat/b"])
        with open(picked, "w") as f:
            f.write("")
        self.run_preview("--picked", picked)
        self.assertEqual(self.merged_in_order(), [])

    def test_a_picked_branch_no_slot_holds_is_taken_at_its_tip_on_origin(self):
        self.branch("feat/far", {"far.txt": "far\n"})
        self.git("update-ref", "refs/remotes/origin/feat/far", "refs/heads/feat/far")
        self.git("branch", "-D", "feat/far")
        self.branch("feat/near", {"near.txt": "near\n"})
        self.hold("feat/near")
        picked = os.path.join(self.dir, "picked")
        with open(picked, "w") as f:
            f.write("feat/far\nfeat/gone\n")
        said = self.run_preview("--picked", picked)
        self.assertEqual(self.merged_in_order(), ["feat/far"])
        self.assertTrue(os.path.exists(os.path.join(self.wt, "far.txt")))
        self.assertIn("feat/gone: named by --only, but it is not ahead of main in a slot or on origin", said)

    def test_a_kept_only_restart_says_so_and_keeps_its_record_beside_the_running_builds(self):
        self.branch("feat/k", {"k.txt": "k\n"})
        self.hold("feat/k")
        record = os.path.join(self.dir, "restart-args")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho "$@ $ARMADA_PREVIEW_HELD" > "{record}"\n')
        os.chmod(script, 0o755)
        held = os.path.join(self.support, "preview-held")
        with open(held, "w") as f:
            f.write("running\n")
        os.environ["ARMADA_PREVIEW_RESTART"] = script
        try:
            self.run_preview("--restart", "--keep-only")
        finally:
            del os.environ["ARMADA_PREVIEW_RESTART"]
        with open(record) as f:
            self.assertEqual(f.read().split(), ["--from", os.path.realpath(self.wt), "--keep-only", "snapshot-held"])
        with open(held) as f:
            self.assertEqual(f.read(), "running\n")
        with open(os.path.join(self.support, "snapshot-held")) as f:
            self.assertIn("feat/k\t", f.read())

    def failing_restart(self, named, always=False):
        """A restart script that fails with a compiler error naming `named` while `bad.rs` is
        in the tree it is told to build, and records each run. `always` fails whatever the tree."""
        runs = os.path.join(self.dir, "restart-runs")
        script = os.path.join(self.dir, "restart")
        broken = "true" if always else '[ -f "$2/bad.rs" ]'
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho run >> "{runs}"\n'
                    f'if {broken}; then\n'
                    f'  echo "warning: unused" >&2; echo " --> good.txt:1:1" >&2\n'
                    f'  echo "error[E0432]: unresolved import" >&2; echo " --> {named}:12:5" >&2\n'
                    f'  echo "error: could not compile" >&2; exit 101\nfi\n')
        os.chmod(script, 0o755)
        return script, runs

    def preview_restart(self, script):
        env = {**os.environ, "HOME": self.home, "ARMADA_LAND_ARMADA": os.path.join(self.stub, "armada"),
               "STUB_DIR": self.stub, "ARMADA_PREVIEW_RESTART": script}
        return subprocess.run([sys.executable, PREVIEW, "--restart", "--all"], cwd=self.repo,
                              capture_output=True, text=True, env=env)

    def count(self, runs):
        with open(runs) as f:
            return len(f.read().split())

    def test_a_branch_that_does_not_build_is_left_out_and_the_restart_run_once_more(self):
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/bad", "feat/good")
        script, runs = self.failing_restart("bad.rs")
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        # The detached run's log is one stream, which the foreground follows on stdout.
        self.assertIn("error[E0432]: unresolved import", done.stdout)
        self.assertIn("feat/bad   skipped (does not build: bad.rs: error[E0432]: unresolved import (bad.rs:12))", done.stdout)
        with open(os.path.join(self.wt, "PREVIEW.txt")) as f:
            self.assertIn("feat/bad   skipped (does not build: bad.rs: error[E0432]: unresolved import (bad.rs:12))", f.read())
        self.assertFalse(os.path.exists(os.path.join(self.wt, "bad.rs")))
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))

    def test_errors_that_name_no_merged_branchs_file_are_not_guessed_at(self):
        self.branch("feat/bad", {"bad.rs": "x\n"})
        script, runs = self.failing_restart("elsewhere.rs")
        # `elsewhere.rs` is nobody's, and a warning's `good.txt` is not an error's.
        self.branch("feat/other", {"good.txt": "g\n"})
        self.hold("feat/bad", "feat/other")
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 101, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 1)
        self.assertNotIn("does not build", done.stdout)

    def test_a_path_relative_to_the_package_still_finds_the_branch(self):
        self.branch("feat/bad", {"bad.rs": "x\n", "apps/desktop/src/App.tsx": "x\n"})
        self.branch("feat/other", {"elsewhere/src/Other.tsx": "x\n"})
        self.hold("feat/bad", "feat/other")
        script, runs = self.failing_restart("src/App.tsx")
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        self.assertIn("skipped (does not build: apps/desktop/src/App.tsx: error[E0432]: unresolved import (src/App.tsx:12))", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "elsewhere/src/Other.tsx")))

    def test_a_branch_whose_import_has_no_file_is_left_out_and_the_restart_run_once_more(self):
        index = "apps/desktop/src/preload/index.ts"
        self.branch("feat/bad", {index: 'import { logbookPreload } from "./logbook";\n'})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/bad", "feat/good")
        runs = os.path.join(self.dir, "restart-runs")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho run >> "{runs}"\n'
                    f'if [ -f "$2/{index}" ]; then\n'
                    f'  echo "error during build:" >&2\n'
                    f'  echo \'Could not resolve "./logbook" from "src/preload/index.ts"\' >&2\n'
                    f'  echo "file: $2/{index}" >&2; exit 1\nfi\n')
        os.chmod(script, 0o755)
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        self.assertIn(f"feat/bad   skipped (does not build: {index})", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))

    def test_a_failure_that_names_no_branch_left_is_reported(self):
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.hold("feat/bad")
        script, runs = self.failing_restart("bad.rs", always=True)
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 101, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)

    def broke(self):
        """The blocks of `Armada/preview-broke`: (commit, error, {branch: (tip, what)})."""
        with open(os.path.join(self.home, "Library", "Application Support", "Armada", "preview-broke")) as f:
            blocks = [b.splitlines() for b in f.read().split("\n\n") if b.strip()]
        return [(b[0], b[1], {l.split("\t")[0]: tuple(l.split("\t")[1:]) for l in b[2:]}) for b in blocks]

    def test_two_branches_that_build_alone_and_not_together_are_both_named_for_fleet(self):
        self.branch("feat/field", {"crates/ipc/src/start.rs": "pub struct StartSession {\n    pub workflow: Option<String>,\n}\n"})
        self.branch("feat/literal", {"crates/bridge-native/src/system.rs": "let s = StartSession {};\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/field", "feat/literal", "feat/good")
        script, runs = self.rust_failure(
            "error[E0063]: missing field `workflow` in initializer of `StartSession`\n   --> src/system.rs:697:25",
            '[ -f "$2/crates/bridge-native/src/system.rs" ]')
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        tip = lambda b: run(self.repo, "rev-parse", f"refs/heads/{b}").strip()
        [(commit, error, named)] = self.broke()
        self.assertEqual(error, "error[E0063]: missing field `workflow` in initializer of `StartSession` (src/system.rs:697)")
        self.assertEqual(named, {
            "feat/literal": (tip("feat/literal"), f"left out: does not build: crates/bridge-native/src/system.rs: {error}"),
            "feat/field": (tip("feat/field"), "changed StartSession, which src/system.rs uses"),
        })
        self.assertNotEqual(commit, run(self.wt, "rev-parse", "HEAD").strip())

    def test_a_failure_that_names_no_branch_names_every_branch_merged(self):
        self.branch("feat/a", {"a.txt": "a\n"})
        self.branch("feat/b", {"b.txt": "b\n"})
        self.hold("feat/a", "feat/b")
        script, _ = self.failing_restart("elsewhere.rs", always=True)
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 101, done.stdout + done.stderr)
        [(commit, error, named)] = self.broke()
        self.assertEqual(commit, run(self.wt, "rev-parse", "HEAD").strip())
        self.assertEqual(error, "error[E0432]: unresolved import (elsewhere.rs:12)")
        self.assertEqual({b: what for b, (_, what) in named.items()}, {"feat/a": "was in it", "feat/b": "was in it"})

    def test_a_train_build_that_drops_a_car_tells_fleet_and_keeps_only(self):
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        tip = lambda b: run(self.repo, "rev-parse", f"refs/heads/{b}").strip()
        self.offer(("feat/bad", tip("feat/bad"), "bad"), ("feat/good", tip("feat/good"), "good"))
        script, runs = self.failing_restart("bad.rs")
        env = {**os.environ, "HOME": self.home, "ARMADA_LAND_ARMADA": os.path.join(self.stub, "armada"),
               "STUB_DIR": self.stub, "ARMADA_PREVIEW_RESTART": script}
        done = subprocess.run([sys.executable, PREVIEW, "--restart", "--keep-only", "--train"], cwd=self.repo,
                              capture_output=True, text=True, env=env)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        [(_, error, named)] = self.broke()
        self.assertEqual(error, "error[E0432]: unresolved import (bad.rs:12)")
        self.assertEqual(set(named), {"feat/bad"})
        self.assertTrue(os.path.exists(os.path.join(self.support, "snapshot-held")))

    def test_train_is_refused_outside_a_kept_only_build_of_the_offers(self):
        for args in (["--train"], ["--restart", "--train"], ["--restart", "--keep-only", "--train", "--all"],
                     ["--restart", "--keep-only", "--train", "--only", "feat/a"]):
            done = self.run_preview_refused(*args)
            self.assertNotEqual(done.returncode, 0, args)
            self.assertIn("--train", done.stderr, args)

    def test_a_preview_that_builds_leaves_nothing_for_fleet_to_tell(self):
        self.branch("feat/a", {"a.txt": "a\n"})
        self.hold("feat/a")
        path = os.path.join(self.home, "Library", "Application Support", "Armada", "preview-broke")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write("old\nerror\nfeat/a\tabc\twas in it\n\n")
        script, _ = self.failing_restart("elsewhere.rs")
        self.assertEqual(self.preview_restart(script).returncode, 0)
        self.assertEqual(self.broke(), [])

    def rust_failure(self, errors, broken):
        """A restart script that prints `errors` and fails while the shell test `broken` (on the
        tree it is told to build, `$2`) holds, and records each run."""
        runs = os.path.join(self.dir, "restart-runs")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho run >> "{runs}"\nif {broken}; then\ncat >&2 <<\'EOF\'\n{errors}\nEOF\n'
                    f'echo "error: could not compile" >&2; exit 101\nfi\n')
        os.chmod(script, 0o755)
        return script, runs

    MISSING_MODULE = """error[E0583]: file not found for module `operator_positions`
   --> crates/ipc/src/lib.rs:153:1
    |
153 | pub mod operator_positions;
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: to create the module `operator_positions`, create file "crates/ipc/src/operator_positions.rs" or "crates/ipc/src/operator_positions/mod.rs"
"""

    UNRESOLVED = """error[E0432]: unresolved import `config::WorkspaceFile`
  --> crates/fleet/src/lifecycles/serving.rs:14:5
   |
14 | use config::WorkspaceFile;
   |     ^^^^^^^^^^^^^^^^^^^^^ no `WorkspaceFile` in the root

error[E0425]: cannot find function `parse_workspace` in crate `config`
  --> crates/fleet/src/lifecycles/serving.rs:40:21

error[E0599]: no variant, associated function, or constant named `Workspace` found for enum `config::Reach` in the current scope
  --> crates/fleet/src/lifecycles/serving.rs:52:30
"""

    def test_a_branch_that_deleted_a_module_file_still_declared_is_left_out(self):
        self.write("crates/ipc/src/lib.rs", "pub mod operator_positions;\n")
        self.write("crates/ipc/src/operator_positions.rs", "pub struct P;\n")
        self.commit("main: ipc")
        self.branch("feat/delete", {"crates/ipc/src/operator_positions.rs": None})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/delete", "feat/good")
        script, runs = self.rust_failure(
            self.MISSING_MODULE, '[ ! -f "$2/crates/ipc/src/operator_positions.rs" ]')
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        self.assertIn("skipped (does not build: removed crates/ipc/src/operator_positions.rs "
                      "that crates/ipc/src/lib.rs still uses)", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "crates/ipc/src/operator_positions.rs")))
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))

    def test_a_branch_that_removed_an_item_another_crate_imports_is_left_out(self):
        self.write("crates/config/src/lib.rs", "pub struct WorkspaceFile;\npub struct Other;\n")
        self.write("crates/fleet/src/lifecycles/serving.rs", "use config::WorkspaceFile;\n")
        self.commit("main: config")
        self.branch("feat/rename", {"crates/config/src/lib.rs": "pub struct Other;\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/rename", "feat/good")
        script, runs = self.rust_failure(
            self.UNRESOLVED, '! grep -q WorkspaceFile "$2/crates/config/src/lib.rs"')
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        self.assertIn("skipped (does not build: removed WorkspaceFile "
                      "that crates/fleet/src/lifecycles/serving.rs still uses)", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))

    def test_a_branch_that_removed_a_name_and_added_it_elsewhere_in_the_crate_is_not_blamed(self):
        self.write("crates/config/src/lib.rs", "pub struct WorkspaceFile;\n")
        self.commit("main: config")
        self.branch("feat/move", {"crates/config/src/lib.rs": "mod files;\n",
                                  "crates/config/src/files.rs": "pub struct WorkspaceFile;\n"})
        self.hold("feat/move")
        script, runs = self.rust_failure(self.UNRESOLVED, "true")
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 101, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 1)
        self.assertNotIn("does not build", done.stdout)

    def test_a_failure_naming_nothing_a_branch_removed_is_reported(self):
        self.write("crates/config/src/lib.rs", "pub struct Gone;\n")
        self.write("crates/ipc/src/lib.rs", "pub mod kept;\n")
        self.commit("main: config")
        self.branch("feat/other", {"crates/config/src/lib.rs": "pub struct Other;\n"})
        self.hold("feat/other")
        script, runs = self.rust_failure(self.UNRESOLVED + self.MISSING_MODULE, "true")
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 101, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 1)
        self.assertNotIn("does not build", done.stdout)

    def alone_check(self):
        """A check command that fails in a tree holding `bad.rs`, and records each run."""
        runs = os.path.join(self.dir, "check-runs")
        script = os.path.join(self.dir, "check")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho run >> "{runs}"\nif [ -f bad.rs ]; then\n'
                    'echo "error[E0432]: unresolved import" >&2; echo " --> crates/fleet/src/x.rs:3:5" >&2; exit 101\nfi\n')
        os.chmod(script, 0o755)
        patch = unittest.mock.patch.dict(os.environ, {"ARMADA_PREVIEW_CHECK": script})
        patch.start()
        self.addCleanup(patch.stop)
        return runs

    def test_a_branch_that_fails_alone_in_files_it_never_touched_is_left_out_and_named(self):
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/bad", "feat/good")
        script, runs = self.rust_failure(self.UNRESOLVED, '[ -f "$2/bad.rs" ]')
        checks = self.alone_check()
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        self.assertEqual(self.count(checks), 2)
        self.assertIn("skipped (does not build alone: error[E0432]: unresolved import (crates/fleet/src/x.rs:3))", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))
        self.assertFalse(os.path.exists(os.path.join(self.wt, "bad.rs")))

    def test_branches_that_build_alone_and_fail_together_are_not_blamed(self):
        self.branch("feat/a", {"a.txt": "a\n"})
        self.branch("feat/b", {"b.txt": "b\n"})
        self.hold("feat/a", "feat/b")
        script, runs = self.rust_failure(self.UNRESOLVED, "true")
        checks = self.alone_check()
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 101, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 1)
        self.assertEqual(self.count(checks), 2)
        self.assertNotIn("does not build", done.stdout)

    def guarded_restart(self):
        """A restart script whose migration guard refuses while `mig.sql` is in the tree, and
        whose build fails on `bad.rs` as `failing_restart`'s does. Records each run."""
        runs = os.path.join(self.dir, "restart-runs")
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f'#!/bin/sh\necho run >> "{runs}"\n'
                    'if [ -f "$2/mig.sql" ]; then\n'
                    '  echo "restart: leave out feat/mig: breaking migration m.rebuild is not on main" >&2\n'
                    '  echo "restart: refusing — m.rebuild from feat/mig: breaking" >&2; exit 1\nfi\n'
                    'if [ -f "$2/bad.rs" ]; then\n'
                    '  echo "error[E0432]: unresolved import" >&2; echo " --> bad.rs:12:5" >&2; exit 101\nfi\n')
        os.chmod(script, 0o755)
        return script, runs

    def test_a_branch_the_migration_guard_names_is_left_out_and_the_restart_run_once_more(self):
        self.branch("feat/mig", {"mig.sql": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/mig", "feat/good")
        script, runs = self.guarded_restart()
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 2)
        self.assertIn("feat/mig   skipped (breaking migration m.rebuild is not on main)", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))

    def test_it_goes_again_until_the_preview_builds(self):
        self.branch("feat/mig", {"mig.sql": "x\n"})
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/mig", "feat/bad", "feat/good")
        script, runs = self.guarded_restart()
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.count(runs), 3)
        self.assertIn("feat/mig   skipped (breaking migration m.rebuild is not on main)", done.stdout)
        self.assertIn("feat/bad   skipped (does not build: bad.rs: error[E0432]: unresolved import (bad.rs:12))", done.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "good.txt")))

    def test_the_branches_left_out_are_written_down_for_the_preview_commit(self):
        self.branch("feat/mig", {"mig.sql": "x\n"})
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/mig", "feat/bad", "feat/good")
        script, _ = self.guarded_restart()
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        with open(os.path.join(self.home, "Library", "Application Support", "Armada", "preview-left-out")) as f:
            lines = f.read().splitlines()
        self.assertEqual(lines[0], run(self.wt, "rev-parse", "HEAD").strip())
        tip = lambda b: run(self.repo, "rev-parse", f"refs/heads/{b}")
        self.assertEqual(sorted(lines[1:]), [f"feat/bad\t{tip('feat/bad')}\tdoes not build: bad.rs: error[E0432]: unresolved import (bad.rs:12)",
                                             f"feat/mig\t{tip('feat/mig')}\tbreaking migration m.rebuild is not on main"])

    def test_the_main_commit_and_the_branches_merged_are_written_down_for_the_preview_commit(self):
        self.branch("feat/bad", {"bad.rs": "x\n"})
        self.branch("feat/good", {"good.txt": "g\n"})
        self.hold("feat/bad", "feat/good")
        script, _ = self.failing_restart("bad.rs")
        done = self.preview_restart(script)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        with open(os.path.join(self.home, "Library", "Application Support", "Armada", "preview-held")) as f:
            lines = f.read().splitlines()
        self.assertEqual(lines[0], run(self.wt, "rev-parse", "HEAD").strip())
        self.assertEqual(lines[1], run(self.repo, "rev-parse", "main").strip())
        tip = run(self.repo, "rev-parse", "refs/heads/feat/good").strip()
        self.assertEqual(lines[2:], [f"feat/good\t{tip}"], "the branch left out for not building is not held")

    def with_origin(self):
        """A bare origin holding `main`, as the other Mac and this one both see it."""
        origin = os.path.join(self.dir, "origin.git")
        subprocess.run(["git", "init", "-q", "--bare", origin], check=True)
        self.git("remote", "add", "origin", origin)
        self.git("push", "-q", "origin", "main")
        return origin

    def on_origin(self, origin, ref):
        return subprocess.run(["git", "--git-dir", origin, "rev-parse", "--verify", "--quiet", ref],
                              capture_output=True, text=True).stdout.strip()

    def undetached_restart(self, body):
        """A restart script running `body`, which `--restart` runs in place of the real one, in this
        process group, so nothing is detached and the test reads what it did."""
        script = os.path.join(self.dir, "restart")
        with open(script, "w") as f:
            f.write(f"#!/bin/sh\n{body}\n")
        os.chmod(script, 0o755)
        patch = unittest.mock.patch.dict(os.environ, {"ARMADA_PREVIEW_RESTART": script, "ARMADA_RESTART_DETACHED": "1"})
        patch.start()
        self.addCleanup(patch.stop)

    def test_push_as_pushes_the_merged_commit_to_a_ref_of_that_name_on_origin_over_what_was_there(self):
        origin = self.with_origin()
        self.branch("feat/a", {"a.txt": "a\n"})
        self.branch("feat/old", {"old.txt": "old\n"})
        self.git("push", "-q", "origin", "feat/old:refs/heads/preview/mac-a")
        self.hold("feat/a")
        said = self.run_preview("--push-as", "mac-a")
        head = run(self.wt, "rev-parse", "HEAD")
        self.assertEqual(self.merged_in_order(), ["feat/a"])
        self.assertEqual(self.on_origin(origin, "refs/heads/preview/mac-a"), head, "forced over the diverged ref")
        self.assertIn(f"preview: pushed {run(self.wt, 'rev-parse', '--short', 'HEAD')} to preview/mac-a", said)

    def test_the_push_comes_before_the_restart_and_a_dry_run_pushes_nothing(self):
        origin = self.with_origin()
        self.branch("feat/a", {"a.txt": "a\n"})
        self.hold("feat/a")
        seen = os.path.join(self.dir, "pushed-when-restarted")
        self.undetached_restart(f'git --git-dir "{origin}" rev-parse --verify --quiet refs/heads/preview/mac-a > "{seen}"; true')
        said = self.run_preview("--restart", "--dry-run", "--push-as", "mac-a")
        self.assertIn("preview: would push", said)
        self.assertEqual(self.on_origin(origin, "refs/heads/preview/mac-a"), "")
        self.run_preview("--restart", "--push-as", "mac-a")
        with open(seen) as f:
            self.assertEqual(f.read().strip(), run(self.wt, "rev-parse", "HEAD"))

    def test_a_push_that_fails_warns_and_the_restart_goes_on(self):
        self.git("remote", "add", "origin", os.path.join(self.dir, "no-such-origin.git"))
        self.branch("feat/a", {"a.txt": "a\n"})
        self.hold("feat/a")
        ran = os.path.join(self.dir, "restart-ran")
        self.undetached_restart(f'echo ran > "{ran}"')
        said = self.run_preview("--restart", "--push-as", "mac-a")
        self.assertRegex(said, r"preview: warning: could not push \w+ to preview/mac-a")
        self.assertTrue(os.path.exists(ran))

    def test_a_pushed_preview_ref_is_never_a_branch_in_flight(self):
        self.with_origin()
        self.branch("feat/a", {"a.txt": "a\n"})
        self.git("push", "-q", "origin", "feat/a:refs/heads/preview/mac-a")
        self.git("fetch", "-q", "origin")
        self.hold()
        said = self.run_preview("--only", "preview/mac-a")
        self.assertEqual(self.merged_in_order(), [])
        self.assertIn("preview/mac-a: named by --only, but it is not ahead of main", said)
        self.offer(("preview/mac-a", self.git("rev-parse", "feat/a"), "pushed"))
        self.assertIn("no offered branch is ahead of main", self.run_preview(offered=True))
        self.assertEqual(self.merged_in_order(), [])

    def pushed_by_the_other_mac(self, origin):
        """A merged preview commit only origin has, on `preview/mac-a`, as the other Mac pushed it."""
        other = os.path.join(self.dir, "other")
        subprocess.run(["git", "clone", "-q", origin, other], check=True)
        with open(os.path.join(other, "x.txt"), "w") as f:
            f.write("x\n")
        run(other, "add", "x.txt")
        run(other, "commit", "-q", "-m", "the other Mac's merge")
        run(other, "push", "-q", "origin", "HEAD:refs/heads/preview/mac-a")
        return run(other, "rev-parse", "HEAD")

    def test_at_lands_on_exactly_that_commit_fetched_from_the_ref_and_merges_nothing(self):
        origin = self.with_origin()
        commit = self.pushed_by_the_other_mac(origin)
        self.branch("feat/a", {"offered.txt": "a\n"})
        self.offer(("feat/a", self.git("rev-parse", "feat/a"), "offered here"))
        self.hold("feat/a")
        ran = os.path.join(self.dir, "restart-args")
        self.undetached_restart(f'echo "$@" > "{ran}"')
        self.assertNotEqual(subprocess.run(["git", "cat-file", "-e", commit], cwd=self.repo, capture_output=True).returncode, 0,
                            "the commit is only on origin")
        said = self.run_preview("--restart", "--at", commit, "--ref", "preview/mac-a", offered=True)
        self.assertEqual(run(self.wt, "rev-parse", "HEAD"), commit)
        self.assertTrue(os.path.exists(os.path.join(self.wt, "x.txt")))
        self.assertFalse(os.path.exists(os.path.join(self.wt, "offered.txt")), "an offered branch is not merged on top")
        with open(ran) as f:
            self.assertEqual(f.read().split(), ["--from", os.path.realpath(self.wt)])
        with open(os.path.join(self.support, "preview-held")) as f:
            self.assertEqual(f.read().splitlines(), [commit, self.git("rev-parse", "main")])
        with open(os.path.join(self.support, "preview-left-out")) as f:
            self.assertEqual(f.read().splitlines(), [commit])
        # With the commit here already, the ref is not asked for again.
        subprocess.run(["git", "--git-dir", origin, "update-ref", "-d", "refs/heads/preview/mac-a"], check=True)
        self.run_preview("--at", commit, "--ref", "preview/mac-a", offered=True)
        self.assertEqual(run(self.wt, "rev-parse", "HEAD"), commit)

    def test_at_holds_the_branches_the_other_mac_merged_into_that_commit(self):
        origin = self.with_origin()
        other = os.path.join(self.dir, "other")
        subprocess.run(["git", "clone", "-q", "--branch", "main", origin, other], check=True)
        main = run(other, "rev-parse", "HEAD")
        run(other, "checkout", "-q", "-b", "feat/a")
        with open(os.path.join(other, "a.txt"), "w") as f:
            f.write("a\n")
        run(other, "add", "a.txt")
        run(other, "commit", "-q", "-m", "feat a")
        tip = run(other, "rev-parse", "HEAD")
        commit = run(other, "commit-tree", run(other, "rev-parse", "HEAD^{tree}"), "-p", main, "-p", tip,
                     "-m", "Merge branch 'feat/a' into preview")
        run(other, "push", "-q", "origin", f"{commit}:refs/heads/preview/mac-a")
        self.undetached_restart("true")
        self.run_preview("--restart", "--at", commit, "--ref", "preview/mac-a", offered=True)
        with open(os.path.join(self.support, "preview-held")) as f:
            self.assertEqual(f.read().splitlines(), [commit, main, f"feat/a\t{tip}"])

    def test_at_a_commit_nothing_has_is_refused_in_one_line(self):
        self.with_origin()
        done = self.run_preview_refused("--at", "1234567890abcdef1234567890abcdef12345678", "--ref", "preview/mac-a")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("preview: the commit 1234567890 is not in this repository", done.stderr)

    def test_at_a_commit_the_ref_has_since_moved_past_stands_down_instead_of_failing(self):
        origin = self.with_origin()
        older = self.pushed_by_the_other_mac(origin)
        other = os.path.join(self.dir, "other")
        # The second Refresh's commit is built beside the first, so the force-push drops the first.
        run(other, "checkout", "-q", "--orphan", "newer")
        with open(os.path.join(other, "y.txt"), "w") as f:
            f.write("y\n")
        run(other, "add", "y.txt")
        run(other, "commit", "-q", "-m", "a newer Refresh")
        run(other, "push", "-q", "--force", "origin", "HEAD:refs/heads/preview/mac-a")
        newer = run(other, "rev-parse", "HEAD")
        self.assertNotEqual(older, newer)
        self.hold()
        ran = os.path.join(self.dir, "restart-ran")
        self.undetached_restart(f'echo ran > "{ran}"')
        done = self.run_preview_refused("--restart", "--at", older, "--ref", "preview/mac-a")
        self.assertEqual(done.returncode, 75, done.stderr)
        self.assertIn(f"preview: superseded: {older[:10]} was replaced by {newer[:10]} on preview/mac-a", done.stdout + done.stderr)
        self.assertNotIn("is not in this repository", done.stderr)
        self.assertFalse(os.path.exists(ran), "a superseded request builds nothing")

    def test_at_and_the_flags_that_pick_branches_are_refused_together(self):
        for other in (["--all"], ["--only", "a"], ["--skip", "a"], ["--picked", "f"], ["--watch"], ["--push-as", "x"]):
            done = self.run_preview_refused("--at", "1234567", *other)
            self.assertNotEqual(done.returncode, 0, other)
            self.assertIn("--at", done.stderr, other)
        done = self.run_preview_refused("--ref", "preview/x")
        self.assertIn("--ref is for --at", done.stderr)

    def test_error_paths_are_the_errors_not_the_warnings(self):
        wt = os.path.join(self.dir, "wt")
        output = (
            "warning: unused\n --> w/warn.rs:1:1\n"
            "\x1b[31merror[E0432]\x1b[0m: unresolved\n --> crates/x/src/y.rs:12:5\n"
            " --> /Users/someone/.cargo/registry/dep.rs:3:3\n"
            "apps/desktop/src/a.ts(12,5): error TS2304: Cannot find name 'x'.\n"
            f"error during build:\n{wt}/apps/desktop/src/b.tsx:3:4\n"
        )
        self.assertEqual(PREVIEW_MODULE.error_paths(output, wt),
                         ["crates/x/src/y.rs", "apps/desktop/src/a.ts", "apps/desktop/src/b.tsx"])

    def test_an_import_rollup_cannot_resolve_names_the_importing_file(self):
        wt = os.path.join(self.dir, "wt")
        # What `electron-vite build` said when a branch imported a file it never committed.
        output = (
            "✗ Build failed in 9ms\nerror during build:\n"
            'Could not resolve "./logbook" from "src/preload/index.ts"\n'
            f"file: {wt}/apps/desktop/src/preload/index.ts\n"
        )
        self.assertEqual(PREVIEW_MODULE.error_paths(output, wt), ["apps/desktop/src/preload/index.ts"])

    def test_a_kept_slot_and_a_stopped_jobs_slot_are_left_out_and_named(self):
        for name in ("feat/live", "feat/kept", "feat/dead", "feat/orphan", "feat/review"):
            self.branch(name, {name.split("/")[1] + ".txt": "x\n"})
        self.fleet({"JLIVE": "running", "JKEPT": "completed_failed", "JDEAD": "killed",
                    "JORPHAN": "running", "JREVIEW": "awaiting_review"}, drones=["JLIVE"])
        self.hold_rows(
            ("held", "feat/live", "by /usr/bin/claude (pid 1) for 1m"),
            ("kept", "feat/kept", "by job JKEPT for 2h, which ended and could not give it back: 2 uncommitted"),
            ("held", "feat/dead", "by job JDEAD for 2h"),
            ("held", "feat/orphan", "by job JORPHAN for 7h"),
            ("held", "feat/review", "by job JREVIEW for 1h"))
        said = self.run_preview()
        self.assertEqual(self.merged_in_order(), ["feat/live", "feat/review"])
        for name in ("kept", "dead", "orphan"):
            self.assertIn(f"left out: feat/{name}: held by a stopped Job", said)

    def test_a_stranded_branch_stays_when_a_live_slot_holds_it(self):
        self.branch("feat/both", {"b.txt": "b\n"})
        self.hold_rows(
            ("kept", "feat/both", "by job J2 for 2h, which ended and could not give it back: x"),
            ("held", "feat/both", "by /usr/bin/claude (pid 1) for 1m"))
        said = self.run_preview()
        self.assertEqual(self.merged_in_order(), ["feat/both"])
        self.assertNotIn("stopped Job", said)

    def test_a_job_slot_is_kept_when_fleet_does_not_answer(self):
        self.branch("feat/job", {"j.txt": "j\n"})
        self.hold_rows(("held", "feat/job", "by job J1 for 7h"))
        self.run_preview()
        self.assertEqual(self.merged_in_order(), ["feat/job"])

    def test_an_armada_that_does_not_answer_is_refused_whatever_it_exits(self):
        self.branch("feat/a", {"a.txt": "a\n"})
        with open(os.path.join(self.stub, "refuse"), "w") as f:
            f.write("`--status` is not a flag this verb takes\n")
        env = {**os.environ, "HOME": self.home,
               "ARMADA_LAND_ARMADA": os.path.join(self.stub, "armada"),
               "STUB_DIR": self.stub}
        done = subprocess.run([sys.executable, PREVIEW], cwd=self.repo,
                              capture_output=True, text=True, env=env)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("said:", done.stderr)

    def preview_refused_for_a_new_key(self, install):
        self.branch("feat/a", {"a.txt": "a\n"})
        refuse = os.path.join(self.stub, "refuse")
        with open(refuse, "w") as f:
            f.write("armada.yml was refused; `connectors` is not a key Armada reads.\n")
        env = {**os.environ, "HOME": self.home,
               "ARMADA_LAND_ARMADA": os.path.join(self.stub, "armada"),
               "ARMADA_PREVIEW_INSTALL": install.format(refuse=refuse),
               "STUB_DIR": self.stub}
        return subprocess.run([sys.executable, PREVIEW], cwd=self.repo,
                              capture_output=True, text=True, env=env)

    def test_an_armada_too_old_for_the_manifest_is_installed_again_and_the_preview_goes_on(self):
        done = self.preview_refused_for_a_new_key("rm {refuse}")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("preview head:", done.stdout)

    def test_an_armada_still_refusing_after_one_install_says_why(self):
        done = self.preview_refused_for_a_new_key("true")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("is not a key Armada reads", done.stderr)
        self.assertEqual(done.stdout.count("installing it from the checkout"), 1)


RESTART =os.path.join(HERE, "scripts", "restart")


def roster_server(jobs, drones=None, drones_error=None, delay=0):
    """A Fleet's two reads, `/drones` and `/jobs/<id>`, from {job_id: status}.
    `drones` names the Jobs that have a Drone; every Job has one by default.
    `drones_error` is an HTTP status `/drones` answers with instead.
    `delay` is the seconds `/drones` waits before it answers, as a busy Fleet does."""
    drones = list(jobs) if drones is None else drones
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/drones" and delay:
                time.sleep(delay)
            if self.path == "/drones" and drones_error:
                self.send_error(drones_error)
                return
            if self.path == "/drones":
                body = {"drones": [{"handle": f"drone-{j}", "job_id": j} for j in drones]}
            elif self.path.startswith("/jobs/") and self.path[6:] in jobs:
                body = {"job": {"status": jobs[self.path[6:]]}}
            else:
                self.send_error(404)
                return
            data = json.dumps(body).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def run(cwd, *args):
    return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=cwd,
                          check=True, capture_output=True, text=True).stdout.strip()


def scratch_root(base, main_list):
    """A repository of its own holding a copy of `scripts/restart`, with
    `origin/main` at `main_list`, so the guard never reads the real one."""
    root = os.path.join(base, "root")
    os.makedirs(os.path.join(root, "scripts"))
    shutil.copy(RESTART, os.path.join(root, "scripts", "restart"))
    for helper in ("detach", "running-bridge", "retire-classic"):
        shutil.copy(os.path.join(HERE, "scripts", helper), os.path.join(root, "scripts", helper))
    run(root, "init", "-q", "-b", "main")
    os.makedirs(os.path.join(root, os.path.dirname(LEGACY)))
    with open(os.path.join(root, LEGACY), "w") as f:
        f.write(main_list)
    run(root, "add", ".")
    run(root, "commit", "-q", "-m", "main")
    run(root, "update-ref", "refs/remotes/origin/main", "HEAD")
    return os.path.join(root, "scripts", "restart")


class RestartAdopt(unittest.TestCase):
    """`scripts/restart` under a scratch HOME against a stubbed roster. Never the real one."""

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.home = os.path.join(self.dir, "home")
        support = os.path.join(self.home, "Library", "Application Support", "Armada")
        os.makedirs(support)
        self.support = support
        self.tree = os.path.join(self.dir, "tree")
        os.makedirs(os.path.join(self.tree, "crates", "armada"))
        os.makedirs(os.path.join(self.tree, "crates", "store", "src"))
        os.makedirs(os.path.join(self.tree, "crates", "bridge-native"))
        open(os.path.join(self.tree, "crates", "armada", "Cargo.toml"), "w").close()
        with open(os.path.join(self.tree, LEGACY), "w") as f:
            f.write(MIGRATIONS)
        # The build steps run before the late roster check; stubs keep them off.
        self.bin = os.path.join(self.dir, "bin")
        os.makedirs(self.bin)
        for name in ("cargo", "pnpm"):
            path = os.path.join(self.bin, name)
            with open(path, "w") as f:
                f.write("#!/bin/sh\nexit 0\n")
            os.chmod(path, 0o755)

    def fleet(self, jobs, drones_error=None, delay=0):
        server = roster_server(jobs, drones_error=drones_error, delay=delay)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with open(os.path.join(self.support, "fleet.json"), "w") as f:
            json.dump({"pid": os.getpid(), "port": server.server_address[1]}, f)

    def restart(self, *args):
        env = dict(os.environ, HOME=self.home, PATH=self.bin + os.pathsep + os.environ["PATH"])
        script = scratch_root(self.dir, MIGRATIONS) if not hasattr(self, "script") else self.script
        self.script = script
        done = subprocess.run([script, "--from", self.tree, *args], env=env, capture_output=True, text=True)
        return done.returncode, done.stdout + done.stderr

    def plain_restart(self, *args):
        """`scripts/restart` with no `--from`, with a stub standing in for `scripts/preview`."""
        script = scratch_root(self.dir, MIGRATIONS) if not hasattr(self, "script") else self.script
        self.script = script
        record = os.path.join(self.dir, "preview-args")
        stub = os.path.join(self.dir, "preview")
        with open(stub, "w") as f:
            f.write(f'#!/bin/sh\necho "$@" > "{record}"\n')
        os.chmod(stub, 0o755)
        env = dict(os.environ, HOME=self.home, PATH=self.bin + os.pathsep + os.environ["PATH"],
                   ARMADA_RESTART_PREVIEW=stub)
        done = subprocess.run([script, *args], env=env, capture_output=True, text=True)
        passed = None
        if os.path.exists(record):
            with open(record) as f:
                passed = f.read().strip()
        return done.returncode, passed, done.stdout + done.stderr

    def test_a_plain_restart_while_the_preview_runs_refreshes_the_preview(self):
        with open(os.path.join(self.support, "restart-source"), "w") as f:
            f.write("/somewhere/.armada/preview\n")
        code, passed, said = self.plain_restart("--dry-run", "--adopt")
        self.assertEqual(code, 0, said)
        self.assertEqual(passed, "--restart --dry-run --adopt")

    def test_main_leaves_the_preview(self):
        with open(os.path.join(self.support, "restart-source"), "w") as f:
            f.write("/somewhere/.armada/preview\n")
        code, passed, said = self.plain_restart("--main", "--dry-run")
        self.assertIsNone(passed, said)
        self.assertIn("--dry-run is for --from", said)

    def test_a_plain_restart_with_no_preview_running_does_not_run_the_preview(self):
        code, passed, said = self.plain_restart("--dry-run")
        self.assertIsNone(passed, said)

    def test_the_phone_app_is_built_on_every_mac_and_no_gateway_job_is_written(self):
        self.fleet({})
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertNotIn("com.armada.pocket", said)
        self.assertIn("would copy %s to %s" % (os.path.join(self.tree, "apps", "pocket", "dist"),
                                               os.path.join(self.support, "pocket-app")), said)
        self.assertIn("pnpm -C apps/pocket", said)

    def test_the_old_gateway_job_is_retired(self):
        self.fleet({})
        open(os.path.join(self.support, "com.armada.pocket.plist"), "w").close()
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("would boot gui/", said)
        self.assertIn("com.armada.pocket out if it is loaded and delete %s"
                      % os.path.join(self.support, "com.armada.pocket.plist"), said)

    def test_a_label_override_retires_its_own_gateway_job(self):
        self.fleet({})
        open(os.path.join(self.support, "com.armada.test.pocket.plist"), "w").close()
        open(os.path.join(self.support, "com.armada.pocket.plist"), "w").close()
        env = dict(os.environ, HOME=self.home, ARMADA_FLEET_LABEL="com.armada.test",
                   PATH=self.bin + os.pathsep + os.environ["PATH"])
        script = scratch_root(self.dir, MIGRATIONS)
        done = subprocess.run([script, "--from", self.tree, "--dry-run"], env=env, capture_output=True, text=True)
        self.assertIn("com.armada.test.pocket.plist", done.stdout + done.stderr)
        self.assertNotIn("/com.armada.pocket", done.stdout + done.stderr)

    def test_a_working_drone_refuses_without_adopt(self):
        self.fleet({"j1": "running", "j2": "escalated"})
        code, said = self.restart()
        self.assertNotEqual(code, 0)
        self.assertIn("refusing — drone-j1's Drone is working", said)
        self.assertNotIn("unheard", said)

    def test_the_refusal_comes_before_the_build(self):
        self.fleet({"j1": "running"})
        built = os.path.join(self.dir, "built")
        with open(os.path.join(self.bin, "cargo"), "w") as f:
            f.write(f'#!/bin/sh\ntouch "{built}"\n')
        code, said = self.restart()
        self.assertNotEqual(code, 0)
        self.assertFalse(os.path.exists(built), said)

    def test_dry_run_without_adopt_says_it_would_refuse(self):
        self.fleet({"j1": "running"})
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0)
        self.assertIn("the restart would refuse", said)

    def test_adopt_skips_the_refusal_and_prints_jobs_and_costs_once(self):
        self.fleet({"j1": "running", "j2": "running", "j3": "escalated"})
        # Past the check the script touches launchd, so the dry run stands for "proceeds".
        code, said = self.restart("--adopt", "--dry-run")
        self.assertEqual(code, 0)
        self.assertIn("drone-j1 (j1)", said)
        self.assertIn("drone-j2 (j2)", said)
        # The Job's own words, not a bare "j3": the temp directory's random name can hold it.
        self.assertNotIn("drone-j3", said)
        self.assertNotIn("(j3)", said)
        self.assertIn("the working Drones above would be adopted and the refusal skipped", said)
        for cost in ("cannot be redirected, poked or handed a verdict", "undercount", "`unheard`",
                     "servers stop when Fleet stops", "gate re-runs from scratch",
                     "a Drone that cannot be adopted is ended"):
            self.assertEqual(said.count(cost), 1, cost)

    def test_dry_run_says_fleet_is_booted_out_and_in_not_kickstarted(self):
        self.fleet({"j1": "escalated"})
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("out if it is loaded, then bootstrap it from", said)

    def wire_id(self, wire):
        """The tree's `scripts/protocol-id`, which `restart` runs to ask what its wire files hash to."""
        scripts = os.path.join(self.tree, "scripts")
        os.makedirs(scripts, exist_ok=True)
        path = os.path.join(scripts, "protocol-id")
        with open(path, "w") as f:
            f.write(f"#!/bin/sh\necho {wire}\n")
        os.chmod(path, 0o755)

    def built_native(self, built_for="wire1"):
        """A native Bridge built for `built_for`, stamped after every source, in a tree whose wire
        files hash to `wire1`."""
        self.wire_id("wire1")
        release = os.path.join(self.tree, "crates", "bridge-native", "target", "release")
        os.makedirs(release)
        open(os.path.join(release, "bridge-native"), "w").close()
        for source in ("crates/bridge-native/src/main.rs", "crates/ipc/src/lib.rs", "crates/core-model/src/lib.rs",
                       "packages/tokens/tokens.json"):
            os.makedirs(os.path.dirname(os.path.join(self.tree, source)), exist_ok=True)
            open(os.path.join(self.tree, source), "w").close()
        open(os.path.join(self.tree, "crates", "bridge-native", "Cargo.toml"), "w").close()
        stamp = os.path.join(release, ".armada-restart-stamp")
        with open(stamp, "w") as f:
            f.write(f"{built_for}\n")
        later = time.time() + 60
        os.utime(stamp, (later, later))

    def test_a_tree_with_no_native_bridge_keeps_none(self):
        self.fleet({"j1": "escalated"})
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("would keep no native Bridge", said)
        self.assertNotIn("Armada.app", said)

    def native_cargo(self):
        """A cargo that records the incremental switch of each native build, one line each, and leaves the binary."""
        record = os.path.join(self.dir, "native-cargo-env")
        with open(os.path.join(self.bin, "cargo"), "w") as f:
            f.write("#!/bin/sh\n"
                    'case "$*" in *bridge-native*) echo "${CARGO_PROFILE_RELEASE_INCREMENTAL-unset} $*" >> "' + record + '"\n'
                    '  mkdir -p crates/bridge-native/target/release; touch crates/bridge-native/target/release/bridge-native ;;\n'
                    "esac\nexit 0\n")
        return record

    def test_the_native_bridge_is_built_optimised_and_incremental(self):
        record = self.native_cargo()
        open(os.path.join(self.tree, "crates", "bridge-native", "Cargo.toml"), "w").close()
        self.wire_id("wire1")
        self.fleet({})
        # `--keep-only` stops at keeping the build, which the scratch root has no script for.
        code, said = self.restart("--keep-only")
        # The walk profile's warm-up runs after it in the background, and must not stand in for it (armada-he4s).
        with open(record) as f:
            seen = f.read().splitlines()
        self.assertTrue(any(line.startswith("true ") and "--release" in line for line in seen), seen)

    def test_a_root_cargo_toml_is_a_reason_to_rebuild_the_native_bridge(self):
        self.fleet({"j1": "escalated"})
        self.built_native()
        root = os.path.join(self.tree, "Cargo.toml")
        open(root, "w").close()
        later = time.time() + 120
        os.utime(root, (later, later))
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("would build the native Bridge from", said)
        self.assertIn("the root Cargo.toml", said)

    def test_a_native_bridge_never_built_is_built(self):
        self.fleet({"j1": "escalated"})
        open(os.path.join(self.tree, "crates", "bridge-native", "Cargo.toml"), "w").close()
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn(f"would build the native Bridge from {self.tree} \u2014 no build stamp there", said)

    def test_a_native_bridge_built_for_another_protocol_is_rebuilt_though_no_source_moved(self):
        self.fleet({"j1": "escalated"})
        self.built_native("wire0")
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("would build the native Bridge from", said)
        self.assertIn("built for another protocol than wire1", said)

    def test_a_native_bridge_built_for_the_trees_protocol_is_left(self):
        self.fleet({"j1": "escalated"})
        self.built_native()
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("would not build the native Bridge", said)

    def test_each_crate_the_native_bridge_links_is_a_reason_to_rebuild_it(self):
        self.fleet({"j1": "escalated"})
        self.built_native()
        for source in ("crates/bridge-native/src/main.rs", "crates/ipc/src/lib.rs", "crates/core-model/src/lib.rs",
                       "packages/tokens/tokens.json"):
            with self.subTest(source=source):
                moved = os.path.join(self.tree, source)
                later = time.time() + 120
                os.utime(moved, (later, later))
                code, said = self.restart("--dry-run")
                self.assertEqual(code, 0, said)
                self.assertIn("would build the native Bridge from", said)
                self.assertIn("moved since its last build", said)
                os.utime(moved, (later - 3600, later - 3600))

    def test_what_cargo_wrote_in_the_native_target_is_not_a_reason_to_rebuild_it(self):
        self.fleet({"j1": "escalated"})
        self.built_native()
        built = os.path.join(self.tree, "crates", "bridge-native", "target", "release", "bridge-native")
        later = time.time() + 120
        os.utime(built, (later, later))
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("would not build the native Bridge", said)

    def test_the_dry_run_says_where_the_native_bridge_is_kept_and_how_it_is_opened(self):
        self.fleet({"j1": "escalated"})
        self.built_native()
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("builds/current/Armada.app", said)
        self.assertIn("com.armada.fleet.native.plist", said)
        self.assertIn("reopened by launchd when it stops without a quit", said)
        self.assertIn("booted out and in, never kickstarted", said)

    def test_adopt_with_no_drone_working_prints_no_costs(self):
        self.fleet({"j1": "escalated"})
        code, said = self.restart("--adopt", "--dry-run")
        self.assertEqual(code, 0)
        self.assertNotIn("undercount", said)
        self.assertNotIn("would be adopted", said)
        self.assertIn("no Drone is working, so there is nothing to skip", said)

    def test_a_fleet_with_no_drones_route_has_no_drone_working(self):
        self.fleet({}, drones_error=404)
        code, said = self.restart("--adopt", "--dry-run")
        self.assertEqual(code, 0, said)
        self.assertIn("This Fleet runs no Drones", said)
        self.assertNotIn("did not answer", said)
        code, said = self.restart("--dry-run")
        self.assertIn("no Drone is working, so the restart would go ahead", said)

    def test_a_fleet_whose_roster_fails_for_another_reason_still_refuses(self):
        self.fleet({}, drones_error=500)
        code, said = self.restart("--adopt")
        self.assertNotEqual(code, 0)
        self.assertIn("did not answer", said)
        code, said = self.restart("--dry-run")
        self.assertIn("the restart would refuse", said)

    def test_a_fleet_slow_to_answer_is_waited_for_not_refused(self):
        self.fleet({"j1": "escalated"}, delay=7)
        code, said = self.restart("--dry-run")
        self.assertEqual(code, 0, said)
        self.assertNotIn("did not answer", said)

    def test_adopt_still_refuses_when_the_roster_does_not_answer(self):
        self.fleet({})
        server = roster_server({})
        port = server.server_address[1]
        server.shutdown()
        server.server_close()
        with open(os.path.join(self.support, "fleet.json"), "w") as f:
            json.dump({"pid": os.getpid(), "port": port}, f)
        code, said = self.restart("--adopt")
        self.assertNotEqual(code, 0)
        self.assertIn("did not answer", said)
        code, said = self.restart("--adopt", "--dry-run")
        self.assertIn("would still refuse", said)


class MigrationGuard(unittest.TestCase):
    """The names guard of `scripts/restart --from`, as `--dry-run` runs it, under a
    scratch HOME and a scratch root whose `origin/main` is the base. Never the real database."""

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.home = os.path.join(self.dir, "home")
        self.support = os.path.join(self.home, "Library", "Application Support", "Armada")
        os.makedirs(self.support)
        self.script = scratch_root(self.dir, MIGRATIONS)
        self.tree = os.path.join(self.dir, "tree")
        os.makedirs(os.path.join(self.tree, "crates", "armada"))
        os.makedirs(os.path.join(self.tree, "crates", "bridge-native"))
        os.makedirs(os.path.join(self.tree, DIR))
        os.makedirs(os.path.join(self.tree, os.path.dirname(LEGACY)))
        open(os.path.join(self.tree, "crates", "armada", "Cargo.toml"), "w").close()
        with open(os.path.join(self.tree, LEGACY), "w") as f:
            f.write(MIGRATIONS)
        open(os.path.join(self.tree, DIR, ".gitkeep"), "w").close()
        run(self.tree, "init", "-q", "-b", "main")
        run(self.tree, "add", ".")
        run(self.tree, "commit", "-q", "-m", "base")

    def on_branch(self, branch, name, breaking=False):
        """The build being previewed: a branch that adds one migration file."""
        run(self.tree, "checkout", "-q", "-b", branch)
        with open(os.path.join(self.tree, DIR, f"20261007T0130Z-{name}.sql"), "w") as f:
            f.write(("-- breaking\n" if breaking else "") + "CREATE TABLE t (x TEXT);\n")
        run(self.tree, "add", ".")
        run(self.tree, "commit", "-q", "-m", branch)

    def database(self, rows=None, numbered=None):
        db = os.path.join(self.support, "armada.db")
        con = sqlite3.connect(db)
        con.execute("CREATE TABLE armada_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
        if numbered is not None:
            con.execute("INSERT INTO armada_meta VALUES ('schema_version', ?)", (str(numbered),))
        else:
            con.execute("CREATE TABLE armada_migrations (name TEXT PRIMARY KEY, additive INTEGER NOT NULL)")
            con.executemany("INSERT INTO armada_migrations VALUES (?, ?)", rows or [])
        con.commit()
        con.close()

    def guard(self):
        env = dict(os.environ, HOME=self.home)
        done = subprocess.run([self.script, "--from", self.tree, "--dry-run"], env=env,
                              capture_output=True, text=True)
        return done.returncode, done.stdout + done.stderr

    def test_a_build_with_nothing_unlanded_passes(self):
        self.database([("schema.v1", 1), ("x.v2", 1)])
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertIn("Migration guard: 2 migrations listed, 2 applied", said)

    def test_an_unlanded_breaking_migration_is_refused_naming_it_and_its_branch(self):
        self.database([("schema.v1", 1), ("x.v2", 1)])
        self.on_branch("fleet/rebuilds-a-table", "y.rebuild", breaking=True)
        code, said = self.guard()
        self.assertNotEqual(code, 0)
        self.assertIn("y.rebuild from fleet/rebuilds-a-table", said)
        self.assertIn("unlanded work", said)

    def test_the_breaking_refusal_keeps_its_migration_and_branch_in_the_line_bridge_shows(self):
        self.database([("schema.v1", 1), ("x.v2", 1)])
        self.on_branch("projects/rework-notes", "projects.span_repositories", breaking=True)
        code, said = self.guard()
        self.assertNotEqual(code, 0)
        line = RESTART_BUILD_MODULE.one_line(said)
        self.assertIn("projects.span_repositories from projects/rework-notes", line)

    def test_the_breaking_refusal_names_each_branch_to_leave_out(self):
        self.database([("schema.v1", 1), ("x.v2", 1)])
        self.on_branch("projects/rework-notes", "projects.span_repositories", breaking=True)
        code, said = self.guard()
        self.assertNotEqual(code, 0)
        self.assertIn("restart: leave out projects/rework-notes: "
                      "breaking migration projects.span_repositories is not on main\n", said)

    def test_a_migration_file_already_on_origin_main_is_not_unlanded(self):
        self.database([("schema.v1", 1), ("x.v2", 1), ("y.rebuild", 1)])
        name = f"{DIR}/20261007T0130Z-y.rebuild.sql"
        root = os.path.dirname(os.path.dirname(self.script))
        os.makedirs(os.path.join(root, DIR))
        for base in (root, self.tree):
            with open(os.path.join(base, name), "w") as f:
                f.write("-- breaking\nDROP TABLE t;\n")
            run(base, "add", ".")
            run(base, "commit", "-q", "-m", "landed")
        run(root, "update-ref", "refs/remotes/origin/main", "HEAD")
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertNotIn("unlanded", said)

    def test_an_unlanded_additive_migration_is_allowed_and_said_to_be_safe(self):
        self.database([("schema.v1", 1), ("x.v2", 1)])
        self.on_branch("fleet/step-baseline", "step_baseline.survives_restart")
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertIn("unlanded and additive, so safe to go back from: step_baseline.survives_restart", said)

    def test_an_unlanded_breaking_migration_the_database_already_has_applies_nothing_new(self):
        self.database([("schema.v1", 1), ("x.v2", 1), ("y.rebuild", 0)])
        self.on_branch("fleet/rebuilds-a-table", "y.rebuild", breaking=True)
        code, said = self.guard()
        self.assertEqual(code, 0, said)

    def test_a_database_with_extra_additive_names_is_not_a_refusal(self):
        self.database([("schema.v1", 1), ("x.v2", 1), ("step_baseline.survives_restart", 1)])
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertIn("applied and not listed here, all additive: step_baseline.survives_restart", said)

    def test_a_database_with_an_extra_breaking_name_is_refused(self):
        self.database([("schema.v1", 1), ("x.v2", 1), ("z.rewrote", 0)])
        code, said = self.guard()
        self.assertNotEqual(code, 0)
        self.assertIn("breaking migrations", said)
        self.assertIn("z.rewrote", said)

    def test_a_numbered_database_converts_in_the_read(self):
        self.database(numbered=2)
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertIn("2 applied", said)

    def test_a_numbered_database_past_the_old_list_is_refused(self):
        self.database(numbered=114)
        code, said = self.guard()
        self.assertNotEqual(code, 0)
        self.assertIn("114", said)

    def test_no_database_is_not_a_refusal(self):
        code, said = self.guard()
        self.assertEqual(code, 0, said)

    def test_a_database_with_a_live_wal_reads(self):
        self.database([("schema.v1", 1), ("x.v2", 1)])
        con = sqlite3.connect(os.path.join(self.support, "armada.db"))
        con.execute("PRAGMA journal_mode=WAL")
        con.execute("INSERT INTO armada_migrations VALUES ('w.late', 1)")
        con.commit()
        self.addCleanup(con.close)
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertIn("w.late", said)

    def test_a_wal_with_no_shm_in_a_directory_that_cannot_be_written_reads_from_a_copy(self):
        # The 6 Oct failure: `unable to open database file (14)` read-only, because a WAL
        # with no usable -shm cannot be opened without creating one.
        self.database([("schema.v1", 1), ("x.v2", 1)])
        db = os.path.join(self.support, "armada.db")
        con = sqlite3.connect(db)
        con.execute("PRAGMA journal_mode=WAL")
        con.execute("INSERT INTO armada_migrations VALUES ('w.late', 1)")
        con.commit()
        shutil.copy(db, db + ".keep")
        shutil.copy(db + "-wal", db + "-wal.keep")
        con.close()
        for suffix in ("", "-wal", "-shm"):
            if os.path.exists(db + suffix):
                os.remove(db + suffix)
        shutil.move(db + ".keep", db)
        shutil.move(db + "-wal.keep", db + "-wal")
        os.chmod(self.support, 0o555)
        self.addCleanup(os.chmod, self.support, 0o755)
        code, said = self.guard()
        self.assertEqual(code, 0, said)
        self.assertIn("w.late", said)

    def test_an_origin_main_that_cannot_be_read_is_refused_not_guessed(self):
        run(os.path.dirname(os.path.dirname(self.script)), "update-ref", "-d", "refs/remotes/origin/main")
        code, said = self.guard()
        self.assertNotEqual(code, 0)
        self.assertIn("origin/main", said)


RESTART_BUILD = os.path.join(HERE, "scripts", "restart-build")
_loader = importlib.machinery.SourceFileLoader("restart_build", RESTART_BUILD)
RESTART_BUILD_MODULE = importlib.util.module_from_spec(importlib.util.spec_from_loader("restart_build", _loader))
_loader.exec_module(RESTART_BUILD_MODULE)


class RestartBuild(unittest.TestCase):
    """`scripts/restart-build` under a scratch HOME, with stubs for the two scripts it runs and for `cargo`."""

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.home = os.path.join(self.dir, "home")
        self.support = os.path.join(self.home, "Library", "Application Support", "Armada")
        os.makedirs(self.support)
        self.root = os.path.join(self.dir, "repo")
        os.makedirs(os.path.join(self.root, "scripts"))
        shutil.copy(RESTART_BUILD, os.path.join(self.root, "scripts", "restart-build"))
        for args in (["init", "-q", "-b", "main"], ["config", "user.name", "t"], ["config", "user.email", "t@example.com"],
                     ["commit", "-q", "--allow-empty", "-m", "start"]):
            subprocess.run(["git", "-C", self.root, *args], check=True, capture_output=True)
        self.bin = os.path.join(self.dir, "bin")
        os.makedirs(self.bin)
        self.ran = os.path.join(self.dir, "ran")
        self.cleaned = os.path.join(self.dir, "cleaned")
        self.stub("cargo", f'echo "$PWD: $@" >> "{self.cleaned}"')
        self.status_file = os.path.join(self.support, "restart-build.status")

    def stub(self, name, body):
        path = os.path.join(self.bin, name)
        with open(path, "w") as f:
            f.write(f"#!/bin/sh\n{body}\n")
        os.chmod(path, 0o755)
        return path

    def build(self, which, *args, script="exit 0", env=None):
        """Run the wrapper with `script` standing in for what it wraps."""
        stub = self.stub("wrapped", f'echo "$@" >> "{self.ran}"\n{script}')
        env = dict(os.environ, HOME=self.home, PATH=self.bin + os.pathsep + os.environ["PATH"],
                   ARMADA_RESTART_SCRIPT=stub, ARMADA_PREVIEW_SCRIPT=stub, ARMADA_RESTART_POLL="0.02", **(env or {}))
        done = subprocess.run([os.path.join(self.root, "scripts", "restart-build"), which, *args],
                              env=env, capture_output=True, text=True)
        return done.returncode

    def runs(self):
        if not os.path.exists(self.ran):
            return []
        with open(self.ran) as f:
            return f.read().split("\n")[:-1]

    def status(self):
        if not os.path.exists(self.status_file):
            return None
        with open(self.status_file) as f:
            return f.read()

    def test_main_runs_a_plain_restart_with_main_and_leaves_no_status(self):
        self.assertEqual(self.build("main"), 0)
        self.assertEqual(self.runs(), ["--main"])
        self.assertIsNone(self.status())

    def test_adopt_is_passed_through(self):
        self.assertEqual(self.build("main", "--adopt"), 0)
        self.assertEqual(self.build("preview", "--adopt"), 0)
        self.assertEqual(self.runs(), ["--main --adopt", "--restart --adopt"])

    def test_preview_runs_the_previews_restart(self):
        self.assertEqual(self.build("preview"), 0)
        self.assertEqual(self.runs(), ["--restart"])

    def test_a_refusal_is_one_plain_line_and_names_the_build_it_failed_on(self):
        with open(os.path.join(self.support, "restart-commit"), "w") as f:
            f.write("a" * 40 + "\n")
        code = self.build("main", script='echo "restart: refusing \u2014 drone-3\'s Drone is working" >&2; exit 1')
        self.assertEqual(code, 1)
        self.assertEqual(self.status(), "failed\nmain\n" + "a" * 40 + "\nrefusing \u2014 drone-3's Drone is working\n")

    def test_a_failure_with_no_line_of_its_own_says_its_last_line(self):
        self.assertEqual(self.build("preview", script='printf "one\\n\\033[31mtwo\\033[0m\\n"; exit 3'), 1)
        self.assertEqual(self.status(), "failed\npreview\n\ntwo\n")

    def test_the_wrapper_line_is_skipped_when_an_earlier_line_says_more(self):
        script = ('echo "restart: fleet.json names a live pid but the API did not answer" >&2; '
                  'echo "preview: restart exited 1"; exit 1')
        self.assertEqual(self.build("preview", script=script), 1)
        self.assertEqual(self.status(), "failed\npreview\n\nfleet.json names a live pid but the API did not answer\n")

    def test_the_wrapper_line_alone_is_still_reported(self):
        self.assertEqual(self.build("preview", script='echo "preview: restart exited 1"; exit 1'), 1)
        self.assertEqual(self.status(), "failed\npreview\n\nrestart exited 1\n")

    def test_a_compile_failure_names_the_first_error_and_its_file(self):
        script = ('echo "error[E0432]: unresolved import \\`crate::drone\\`" >&2; '
                  'echo "  --> crates/x/src/y.rs:12:5" >&2; '
                  'echo "error: could not compile \\`x\\` (lib) due to 1 previous error" >&2; '
                  'echo "preview: restart exited 101"; exit 101')
        self.assertEqual(self.build("preview", script=script), 1)
        self.assertEqual(self.status(), "failed\npreview\n\nerror[E0432]: unresolved import `crate::drone` (crates/x/src/y.rs:12:5)\n")

    def test_a_long_compile_error_is_cut_but_keeps_the_file(self):
        log = "error: " + "x" * 300 + "\n  --> crates/x/src/y.rs:1:1\n"
        said = RESTART_BUILD_MODULE.one_line(log)
        self.assertEqual(len(said), 200)
        self.assertTrue(said.endswith(" (crates/x/src/y.rs:1:1)"), said)

    def test_only_the_last_runs_errors_count(self):
        log = ("$ preview --restart\nerror: failed to run custom build command for libsqlite3-sys\n"
               "$ cargo clean -p libsqlite3-sys  (in /t)\n$ preview --restart\n"
               "restart: refusing \u2014 drone-3's Drone is working\npreview: restart exited 1\n")
        self.assertEqual(RESTART_BUILD_MODULE.one_line(log), "refusing \u2014 drone-3's Drone is working")

    def test_a_typescript_error_is_a_compile_error_too(self):
        log = "apps/desktop/src/a.ts(12,5): error TS2304: Cannot find name 'x'.\npreview: restart exited 1\n"
        self.assertEqual(RESTART_BUILD_MODULE.one_line(log), "apps/desktop/src/a.ts(12,5): error TS2304: Cannot find name 'x'.")

    def test_main_is_refused_from_a_checkout_on_another_branch_and_nothing_runs(self):
        subprocess.run(["git", "-C", self.root, "checkout", "-q", "-b", "feature"], check=True)
        self.assertEqual(self.build("main"), 1)
        self.assertEqual(self.runs(), [])
        self.assertEqual(self.status(), "failed\nmain\n\nthe checkout is on feature, not main\n")

    def test_a_stale_sqlite_build_script_is_cleaned_in_the_tree_and_tried_once_more(self):
        os.makedirs(os.path.join(self.root, ".armada", "preview"))
        marker = os.path.join(self.dir, "first")
        script = (f'if [ ! -f "{marker}" ]; then touch "{marker}"; '
                  'echo "error: failed to run custom build command for libsqlite3-sys" >&2; exit 101; fi')
        self.assertEqual(self.build("preview", script=script), 0)
        self.assertEqual(self.runs(), ["--restart", "--restart"])
        with open(self.cleaned) as f:
            cleaned = f.read().strip()
        self.assertTrue(cleaned.endswith(f"{os.sep}repo{os.sep}.armada{os.sep}preview: clean -p libsqlite3-sys"), cleaned)
        self.assertIsNone(self.status())

    def test_the_retry_is_once_and_a_second_failure_is_reported(self):
        os.makedirs(os.path.join(self.root, ".armada", "preview"))
        script = 'echo "error: failed to run custom build command for libsqlite3-sys" >&2; exit 101'
        self.assertEqual(self.build("preview", script=script), 1)
        self.assertEqual(self.runs(), ["--restart", "--restart"])
        self.assertEqual(self.status(), "failed\npreview\n\nerror: failed to run custom build command for libsqlite3-sys\n")

    def incremental_dir(self):
        """The native app's incremental cache in the preview's tree, with a file in it."""
        path = os.path.join(self.root, ".armada", "preview", "crates", "bridge-native", "target", "release", "incremental")
        os.makedirs(path)
        with open(os.path.join(path, "dep-graph.bin"), "w") as f:
            f.write("half written")
        return path

    def test_a_broken_incremental_cache_is_removed_and_the_build_tried_once_more(self):
        cache = self.incremental_dir()
        marker = os.path.join(self.dir, "first")
        script = (f'if [ ! -f "{marker}" ]; then touch "{marker}"; '
                  'echo "error: internal compiler error: Found unstable fingerprints for type_of(x)" >&2; exit 101; fi')
        self.assertEqual(self.build("preview", script=script), 0)
        self.assertEqual(self.runs(), ["--restart", "--restart"])
        self.assertFalse(os.path.exists(cache))
        self.assertFalse(os.path.exists(self.cleaned))
        self.assertIsNone(self.status())

    def test_missing_lto_bitcode_in_the_incremental_cache_retries_the_preview(self):
        cache = self.incremental_dir()
        marker = os.path.join(self.dir, "first")
        script = (f'if [ ! -f "{marker}" ]; then touch "{marker}"; '
                  f"echo 'failed to open LTO bitcode file `{cache}/ipc/s-working/x.pre-lto.bc`: "
                  "No such file or directory (os error 2)' >&2; exit 101; fi")
        self.assertEqual(self.build("preview", script=script), 0)
        self.assertEqual(self.runs(), ["--restart", "--restart"])
        self.assertFalse(os.path.exists(cache))

    def test_each_wording_of_a_broken_incremental_cache_is_matched(self):
        for said in ("error: internal compiler error: encountered incremental compilation error with typeck(x)",
                     "warning: could not load dep-graph from `/t/dep-graph.bin`: truncated",
                     "error: failed to load the dep graph"):
            with self.subTest(said=said):
                self.assertTrue(RESTART_BUILD_MODULE.INCREMENTAL.search(said))

    def test_the_incremental_retry_is_once_and_a_second_failure_is_reported(self):
        self.incremental_dir()
        script = 'echo "error: internal compiler error: Found unstable fingerprints for x" >&2; exit 101'
        self.assertEqual(self.build("preview", script=script), 1)
        self.assertEqual(self.runs(), ["--restart", "--restart"])

    def test_a_failure_that_says_nothing_of_the_incremental_cache_leaves_it_alone(self):
        cache = self.incremental_dir()
        script = ('echo "error[E0432]: unresolved import" >&2; '
                  'echo "failed to open LTO bitcode file /tmp/x.pre-lto.bc: No such file or directory" >&2; exit 101')
        self.assertEqual(self.build("preview", script=script), 1)
        self.assertEqual(self.runs(), ["--restart"])
        self.assertTrue(os.path.exists(cache))

    def stages_seen(self, which, headings, plain=(), **kwargs):
        """The stages the status file shows, in order, as a stub prints `headings` bold and `plain` unbold.
        The stub waits after each line, long enough for the wrapper's poll to have read it."""
        seen = os.path.join(self.dir, "seen")
        if os.path.exists(seen):
            os.remove(seen)
        save = f'sleep 0.3; cat "{self.status_file}" >> "{seen}"; echo --- >> "{seen}"'
        lines = [f"printf '\\n\\033[1m%s\\033[0m\\n' '{h}' >&2; {save}" for h in headings]
        lines += [f"printf '%s\\n' '{p}' >&2; {save}" for p in plain]
        code = self.build(which, script="\n".join(lines), **kwargs)
        self.assertEqual(code, 0)
        with open(seen) as f:
            records = [r.split("\n") for r in f.read().split("---\n") if r]
        return [r[2] if len(r) > 2 else None for r in records]

    PREVIEW_RUN = ["Installing armada from /x", "Copying the Claude Code mod from /x", "ipc was last built at protocol a",
                   "Building Bridge \u2014 apps/ moved", "Snapshot of the database: x", "Booting org.armada out and back in",
                   "Quitting the running Bridge (pid 1) for this repository", "Reopening Bridge from /x", "Done"]

    def test_a_preview_restart_starts_merging_and_follows_the_headings(self):
        self.assertEqual(self.stages_seen("preview", self.PREVIEW_RUN),
                         ["building_fleet", "building_fleet", "building_fleet", "building_bridge", "restarting_fleet",
                          "restarting_fleet", "reopening_bridge", "reopening_bridge", "reopening_bridge"])

    def test_the_first_stage_is_merging_for_preview_and_fetching_main_for_main(self):
        for which, first in (("preview", "merging"), ("main", "fetching_main")):
            seen = self.stages_seen(which, [], plain=["something that is no heading"])
            self.assertEqual(seen, [first], which)

    def test_a_main_restart_goes_from_the_fast_forward_through_the_same_stages(self):
        stages = self.stages_seen("main", ["Fast-forwarding main to origin/main", "Fleet is running (pid 1) \u2014 checking for a working Drone",
                                           *self.PREVIEW_RUN])
        self.assertEqual(stages[:2], ["fetching_main", "fetching_main"])
        self.assertEqual(stages[2], "building_fleet")
        self.assertEqual(stages[-1], "reopening_bridge")

    def test_the_native_bridge_builds_and_reopens_in_the_bridge_stages(self):
        stages = self.stages_seen("main", ["Installing armada from /x", "Building the native Bridge \u2014 no build stamp there",
                                           "Booting org.armada out and back in", "Reopening the native Bridge from /x/Armada.app"])
        self.assertEqual(stages, ["building_fleet", "building_bridge", "restarting_fleet", "reopening_bridge"])

    def test_a_line_that_is_not_bold_never_sets_a_stage(self):
        seen = self.stages_seen("main", [], plain=["Building Bridge", "Installing armada from /x", "Booting x",
                                                   "  Installing armada v0.0.0", "\x1b[1m\x1b[32m   Installing\x1b[0m armada"])
        self.assertEqual(seen, ["fetching_main"] * 5)

    def test_cargos_own_bold_output_is_not_a_heading(self):
        stub = ("printf '\\033[1m\\033[32m   Installing\\033[0m armada v1\\n' >&2\n"
                f"sleep 0.3; cat \"{self.status_file}\" > \"{self.dir}/seen\"")
        self.assertEqual(self.build("main", script=stub), 0)
        with open(os.path.join(self.dir, "seen")) as f:
            self.assertEqual(f.read(), "running\nmain\nfetching_main\n")

    def test_retrying_holds_through_the_second_installing_heading_and_gives_way_to_bridge(self):
        os.makedirs(os.path.join(self.root, ".armada", "preview"))
        marker = os.path.join(self.dir, "first")
        seen = os.path.join(self.dir, "seen")
        save = f'sleep 0.3; cat "{self.status_file}" >> "{seen}"; echo --- >> "{seen}"'
        say = lambda h: f"printf '\\n\\033[1m%s\\033[0m\\n' '{h}' >&2; {save}"
        script = (f'if [ ! -f "{marker}" ]; then touch "{marker}"; {say("Installing armada from /x")}\n'
                  'echo "error: failed to run custom build command for libsqlite3-sys" >&2; exit 101; fi\n'
                  f'{say("Installing armada from /x")}\n{say("Fast-forwarding main to origin/main")}\n{say("Building Bridge")}')
        self.assertEqual(self.build("preview", script=script), 0)
        with open(seen) as f:
            records = [r.split("\n") for r in f.read().split("---\n") if r]
        self.assertEqual([r[2] for r in records], ["building_fleet", "retrying", "retrying", "building_bridge"])

    def test_a_failure_after_a_stage_is_still_one_failed_record(self):
        code = self.build("main", script='printf "\\n\\033[1mInstalling armada from /x\\033[0m\\n" >&2; sleep 0.3; echo "restart: !!! nope" >&2; exit 1')
        self.assertEqual(code, 1)
        self.assertEqual(self.status(), "failed\nmain\n\nnope\n")

    # Two Macs on one preview build.
    def pushes(self, *before):
        """A preview stub that says it pushed each of `before`, then the preview worktree's commit, to preview/mac-a."""
        tree = os.path.join(self.root, ".armada", "preview")
        said = [f'echo "preview: pushed {sha} to preview/mac-a"' for sha in before]
        return "\n".join(said + [f'echo "preview: pushed $(git -C "{tree}" rev-parse --short HEAD) to preview/mac-a"'])

    def tell_server(self):
        """A Fleet that keeps the bodies posted to `/macs/update`; returns (its url, the bodies)."""
        posted = []

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                posted.append((self.path, json.loads(self.rfile.read(int(self.headers["Content-Length"])))))
                self.send_response(200)
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, *args):
                pass

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return f"http://127.0.0.1:{server.server_address[1]}", posted

    def preview_commit(self):
        """The commit the preview worktree is on, which `--tell` reads and tells the other Mac."""
        tree = os.path.join(self.root, ".armada", "preview")
        os.makedirs(tree)
        for args in (["init", "-q", "-b", "preview"], ["config", "user.name", "t"], ["config", "user.email", "t@example.com"],
                     ["commit", "-q", "--allow-empty", "-m", "merged preview"]):
            subprocess.run(["git", "-C", tree, *args], check=True, capture_output=True)
        return subprocess.run(["git", "-C", tree, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()

    def log(self):
        with open(os.path.join(self.home, "Library", "Logs", "Armada", "restart-build.log")) as f:
            return f.read()

    def test_push_as_is_passed_through_to_a_preview_restart(self):
        self.assertEqual(self.build("preview", "--push-as", "mac-a"), 0)
        self.assertEqual(self.build("preview", "--adopt", "--push-as", "mac-a"), 0)
        self.assertEqual(self.runs(), ["--restart --push-as mac-a", "--restart --push-as mac-a --adopt"])

    def test_at_and_ref_are_passed_through_to_a_preview_restart(self):
        self.assertEqual(self.build("preview", "--adopt", "--at", "abc1234", "--ref", "preview/mac-a"), 0)
        self.assertEqual(self.runs(), ["--restart --at abc1234 --ref preview/mac-a --adopt"])

    def test_tell_builds_here_with_the_leave_out_loop_then_tells_the_other_mac_the_commit_it_built(self):
        commit = self.preview_commit()
        url, posted = self.tell_server()
        code = self.build("preview", "--adopt", "--push-as", "mac-a", "--tell", "mac-b",
                          script=self.pushes(), env={"ARMADA_FLEET_URL": url})
        self.assertEqual(code, 0, self.log())
        self.assertEqual(self.runs(), ["--restart --push-as mac-a --adopt"])
        self.assertEqual(posted, [("/macs/update", {"mac": "mac-b", "build": "preview", "commit": commit, "ref": "preview/mac-a"})])
        self.assertIsNone(self.status())

    def test_after_a_branch_is_left_out_the_other_mac_is_told_the_commit_that_built_not_the_first_pushed(self):
        commit = self.preview_commit()
        url, posted = self.tell_server()
        code = self.build("preview", "--push-as", "mac-a", "--tell", "mac-b",
                          script=self.pushes("deadbee"), env={"ARMADA_FLEET_URL": url})
        self.assertEqual(code, 0, self.log())
        self.assertEqual([body["commit"] for _, body in posted], [commit])

    def test_tell_reaches_the_fleet_named_in_fleet_json_when_no_url_is_given(self):
        commit = self.preview_commit()
        url, posted = self.tell_server()
        with open(os.path.join(self.support, "fleet.json"), "w") as f:
            json.dump({"port": int(url.rsplit(":", 1)[1])}, f)
        self.assertEqual(self.build("preview", "--push-as", "mac-a", "--tell", "mac-b", script=self.pushes()), 0)
        self.assertEqual([body["commit"] for _, body in posted], [commit])

    def test_a_post_that_fails_is_logged_and_the_run_still_succeeds(self):
        self.preview_commit()
        code = self.build("preview", "--push-as", "mac-a", "--tell", "mac-b",
                          script=self.pushes(), env={"ARMADA_FLEET_URL": "http://127.0.0.1:9"})
        self.assertEqual(code, 0)
        self.assertEqual(self.runs(), ["--restart --push-as mac-a"])
        self.assertIn("could not tell mac-b", self.log())

    def test_a_push_that_failed_tells_nobody_and_the_run_still_succeeds(self):
        self.preview_commit()
        url, posted = self.tell_server()
        code = self.build("preview", "--push-as", "mac-a", "--tell", "mac-b",
                          script='echo "preview: warning: could not push 1234567 to preview/mac-a: no"',
                          env={"ARMADA_FLEET_URL": url})
        self.assertEqual(code, 0)
        self.assertEqual(posted, [])
        self.assertIn("not telling mac-b", self.log())

    def test_a_build_that_fails_here_is_the_runs_failure_and_the_other_mac_is_told_nothing(self):
        self.preview_commit()
        url, posted = self.tell_server()
        code = self.build("preview", "--push-as", "mac-a", "--tell", "mac-b",
                          script=self.pushes() + '\necho "preview: restart exited 101"; exit 1', env={"ARMADA_FLEET_URL": url})
        self.assertEqual(code, 1)
        self.assertEqual(self.runs(), ["--restart --push-as mac-a"])
        self.assertEqual(posted, [])
        self.assertIn("failed\npreview\n", self.status())

    def test_train_runs_the_trains_kept_only_build_under_the_snapshots_record(self):
        self.assertEqual(self.build("train"), 0)
        self.assertEqual(self.build("train", "--adopt"), 1)
        self.assertEqual(self.runs(), ["--restart --keep-only --train"])
        self.assertIsNone(self.status())
        self.assertTrue(os.path.exists(os.path.join(self.home, "Library", "Logs", "Armada", "snapshot.log")))

    def test_the_new_flags_are_refused_on_main_and_snapshot_and_when_they_do_not_belong_together(self):
        for which, args in (("main", ["--push-as", "x"]), ("main", ["--at", "abc1234", "--ref", "r"]), ("main", ["--tell", "m"]),
                            ("snapshot", ["--push-as", "x"]), ("snapshot", ["--ref", "r"]),
                            ("preview", ["--tell", "mac-b"]), ("preview", ["--at", "abc1234"]), ("preview", ["--ref", "r"]),
                            ("preview", ["--at", "abc1234", "--ref", "r", "--push-as", "x"]), ("preview", ["--push-as"])):
            self.assertNotEqual(self.build(which, *args), 0, (which, args))
        self.assertEqual(self.runs(), [])

    def with_origin_holding(self, ref):
        """A bare origin whose `ref` is at a first commit, and a second commit that exists there too. Returns
        (origin path, first, second)."""
        origin = os.path.join(self.dir, "origin.git")
        subprocess.run(["git", "init", "-q", "--bare", origin], check=True, capture_output=True)
        git = lambda *a: subprocess.run(["git", "-C", self.root, *a], check=True, capture_output=True, text=True).stdout.strip()
        first = git("rev-parse", "HEAD")
        git("commit", "-q", "--allow-empty", "-m", "newer")
        second = git("rev-parse", "HEAD")
        git("remote", "add", "origin", origin)
        git("push", "-q", "origin", f"{second}:refs/heads/other", f"{first}:refs/heads/{ref}")
        return origin, first, second

    def test_an_at_build_whose_ref_moved_on_during_the_build_builds_the_new_tip_when_it_ends(self):
        ref = "preview/mac-a"
        origin, first, second = self.with_origin_holding(ref)
        moved = os.path.join(self.dir, "moved")
        # The first build takes long enough for the other Mac's next Refresh to push over the ref.
        script = (f'if [ ! -e "{moved}" ]; then touch "{moved}"; '
                  f'git --git-dir "{origin}" update-ref refs/heads/{ref} {second}; fi')
        self.assertEqual(self.build("preview", "--at", first, "--ref", ref, "--adopt", script=script), 0)
        self.assertEqual(self.runs(), [f"--restart --at {first} --ref {ref} --adopt", f"--restart --at {second} --ref {ref} --adopt"])
        self.assertIsNone(self.status())
        with open(os.path.join(self.home, "Library", "Logs", "Armada", "restart-build.log")) as f:
            self.assertIn(f"restart-build: {ref} moved from {first[:10]} to {second[:10]} during the build; building {second[:10]}", f.read())

    def test_an_at_build_whose_ref_stayed_is_built_once(self):
        ref = "preview/mac-a"
        _, first, _ = self.with_origin_holding(ref)
        self.assertEqual(self.build("preview", "--at", first, "--ref", ref), 0)
        self.assertEqual(self.runs(), [f"--restart --at {first} --ref {ref}"])

    def test_an_unknown_build_is_refused(self):
        self.assertNotEqual(self.build("feature"), 0)
        self.assertEqual(self.runs(), [])


class PreviewAdopt(unittest.TestCase):
    def run_preview(self, *args):
        return subprocess.run([PREVIEW, *args], capture_output=True, text=True)

    def test_adopt_is_only_for_restart(self):
        done = self.run_preview("--adopt")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("--adopt is for --restart", done.stderr)

    def test_adopt_is_refused_with_watch(self):
        done = self.run_preview("--watch", "--restart", "--adopt")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("--watch never restarts Fleet", done.stderr)


class BridgeLaunch(unittest.TestCase):
    """`scripts/bridge-launch`: exit 0 on a quit Bridge marked, 1 on any other exit so launchd
    reopens it, and 0 after three quick exits in a row so it does not open and close forever."""

    LAUNCH = os.path.join(HERE, "scripts", "bridge-launch")

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir)
        self.mark = os.path.join(self.dir, "bridge-quit")

    def launch(self, *command):
        env = {**os.environ, "ARMADA_BRIDGE_QUIT_MARK": self.mark}
        return subprocess.run([self.LAUNCH, *command], env=env, capture_output=True, text=True).returncode

    def test_a_marked_quit_stays_closed(self):
        self.assertEqual(self.launch("sh", "-c", 'touch "$ARMADA_BRIDGE_QUIT_MARK"'), 0)
        self.assertFalse(os.path.exists(self.mark), "the mark is spent")

    def test_an_exit_without_the_mark_is_reopened(self):
        self.assertEqual(self.launch("true"), 1)
        self.assertEqual(self.launch("false"), 1)

    def test_three_quick_exits_in_a_row_leave_it_closed(self):
        self.assertEqual([self.launch("true") for _ in range(3)], [1, 1, 0])
        self.assertEqual(self.launch("true"), 1, "the count starts again after it gives up")

    def test_a_marked_quit_clears_the_quick_exits(self):
        self.assertEqual([self.launch("true") for _ in range(2)], [1, 1])
        self.launch("sh", "-c", 'touch "$ARMADA_BRIDGE_QUIT_MARK"')
        self.assertEqual([self.launch("true") for _ in range(2)], [1, 1])

    def test_a_stale_mark_from_an_earlier_quit_is_not_read(self):
        open(self.mark, "w").close()
        self.assertEqual(self.launch("true"), 1)


# `scripts/prune-build` against a made-up cargo profile directory: what the build named stays,
# what it superseded goes, and input naming no unit drops nothing.
PRUNE_SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "prune-build")
UNIT_LIVE, UNIT_OLD, UNIT_DEP = "1111111111111111", "2222222222222222", "3333333333333333"
UNIT_APP, UNIT_OLD_APP = "4444444444444444", "5555555555555555"


def made(path, age=0):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write("x")
    when = time.time() - age
    os.utime(path, (when, when))


class PruneBuild(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.profile = os.path.join(self.tmp.name, "release")
        p = self.profile
        made(f"{p}/.cargo-lock")
        for h in (UNIT_LIVE, UNIT_OLD):
            made(f"{p}/deps/libipc-{h}.rlib")
            made(f"{p}/deps/ipc-{h}.d")
            made(f"{p}/.fingerprint/ipc-{h}/lib-ipc")
        made(f"{p}/deps/libserde-{UNIT_DEP}.rlib")
        made(f"{p}/build/ipc-{UNIT_LIVE}/out/protocol_id.rs")
        made(f"{p}/build/ipc-{UNIT_OLD}/out/protocol_id.rs")
        made(f"{p}/deps/app-{UNIT_APP}")
        made(f"{p}/.fingerprint/app-{UNIT_APP}/bin-app")
        made(f"{p}/deps/app-{UNIT_OLD_APP}")
        made(f"{p}/.fingerprint/app-{UNIT_OLD_APP}/bin-app", age=3600)
        made(f"{p}/app")
        # ipc's cache now and a superseded one; the app's cache with an older session beside it.
        made(f"{p}/incremental/ipc-aaaa/s-new-x-svh/dep-graph.bin")
        made(f"{p}/incremental/ipc-bbbb/s-old-x-svh/dep-graph.bin", age=3600)
        os.utime(f"{p}/incremental/ipc-bbbb", (time.time() - 3600,) * 2)
        made(f"{p}/incremental/app-cccc/s-older-y-svh/dep-graph.bin", age=600)
        made(f"{p}/incremental/app-cccc/s-older-y.lock", age=600)
        os.utime(f"{p}/incremental/app-cccc/s-older-y-svh", (time.time() - 600,) * 2)
        made(f"{p}/incremental/app-cccc/s-newer-z-svh/dep-graph.bin")
        made(f"{p}/incremental/app-cccc/s-newer-z.lock")

    def tearDown(self):
        self.tmp.cleanup()

    def run_with(self, messages):
        units = os.path.join(self.tmp.name, "units.json")
        with open(units, "w") as f:
            f.write("".join(json.dumps(m) + "\n" for m in messages))
        subprocess.run([PRUNE_SCRIPT, self.profile, units], check=True, capture_output=True)

    def exists(self, rel):
        return os.path.lexists(os.path.join(self.profile, rel))

    def messages(self):
        p = self.profile
        return [
            {"reason": "compiler-artifact", "package_id": "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0",
             "target": {"kind": ["lib"], "name": "serde"}, "filenames": [f"{p}/deps/libserde-{UNIT_DEP}.rlib"], "fresh": True},
            {"reason": "compiler-artifact", "package_id": "path+file:///repo/crates/ipc#0.0.0",
             "target": {"kind": ["lib"], "name": "ipc"}, "filenames": [f"{p}/deps/libipc-{UNIT_LIVE}.rlib"], "fresh": True},
            {"reason": "build-script-executed", "package_id": "path+file:///repo/crates/ipc#0.0.0",
             "out_dir": f"{p}/build/ipc-{UNIT_LIVE}/out"},
            {"reason": "compiler-artifact", "package_id": "path+file:///repo/crates/app#0.0.0",
             "target": {"kind": ["bin"], "name": "app"}, "filenames": [f"{p}/app"], "executable": f"{p}/app", "fresh": False},
            {"reason": "build-finished", "success": True},
        ]

    def test_what_the_build_named_stays(self):
        self.run_with(self.messages())
        for rel in (f"deps/libipc-{UNIT_LIVE}.rlib", f"deps/ipc-{UNIT_LIVE}.d", f".fingerprint/ipc-{UNIT_LIVE}/lib-ipc",
                    f"deps/libserde-{UNIT_DEP}.rlib", f"build/ipc-{UNIT_LIVE}/out/protocol_id.rs", "app",
                    f"deps/app-{UNIT_APP}", f".fingerprint/app-{UNIT_APP}/bin-app",
                    "incremental/ipc-aaaa/s-new-x-svh", "incremental/app-cccc/s-newer-z-svh",
                    "incremental/app-cccc/s-newer-z.lock"):
            self.assertTrue(self.exists(rel), rel)

    def test_what_it_superseded_goes(self):
        self.run_with(self.messages())
        for rel in (f"deps/libipc-{UNIT_OLD}.rlib", f"deps/ipc-{UNIT_OLD}.d", f".fingerprint/ipc-{UNIT_OLD}",
                    f"build/ipc-{UNIT_OLD}", f"deps/app-{UNIT_OLD_APP}", f".fingerprint/app-{UNIT_OLD_APP}",
                    "incremental/ipc-bbbb", "incremental/app-cccc/s-older-y-svh",
                    "incremental/app-cccc/s-older-y.lock"):
            self.assertFalse(self.exists(rel), rel)

    def test_a_build_into_another_folder_drops_nothing(self):
        other = [dict(m) for m in self.messages()]
        for m in other:
            m["filenames"] = [f.replace(self.profile, "/elsewhere/release") for f in m.get("filenames", [])]
            m.pop("executable", None)
            m.pop("out_dir", None)
        self.run_with(other)
        self.assertTrue(self.exists(f"deps/libipc-{UNIT_LIVE}.rlib"))
        self.assertTrue(self.exists(f"deps/libipc-{UNIT_OLD}.rlib"))

    def test_input_naming_no_unit_drops_nothing(self):
        self.run_with([])
        self.assertTrue(self.exists(f"deps/libipc-{UNIT_OLD}.rlib"))
        self.assertTrue(self.exists("incremental/ipc-bbbb"))


if __name__ == "__main__":
    unittest.main()
