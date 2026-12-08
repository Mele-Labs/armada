#!/usr/bin/env python3
#
# `scripts/copy-part` against a small crate written into a scratch folder, never the native Bridge.
#
#   python3 scripts/test_copy_part.py
#
# By hand, after changing the script: no Check runs it yet.

import json
import os
import subprocess
import tempfile
import textwrap
import unittest

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
COPY_PART = os.path.join(HERE, "scripts", "copy-part")

CRATE = {
    "Cargo.toml": """
        [package]
        name = "fixture"

        [dependencies]
        gpui = { package = "gpui-pre", version = "=0.3.11" }
        serde = { version = "1", features = ["derive"] }
        unused-crate = "1"
    """,
    "src/lib.rs": """
        mod look;
        mod util;
        pub(crate) mod view;

        pub fn init_app() {}
    """,
    "src/look/mod.rs": """
        mod colors;
        pub use self::colors::Palette;

        pub fn token() -> u32 { 1 }
    """,
    "src/look/colors.rs": """
        #[derive(serde::Serialize)]
        pub struct Palette;
    """,
    "src/util.rs": """
        pub fn helper() {}
    """,
    "src/view/mod.rs": """
        pub(crate) mod head;
        pub(crate) mod panel;

        pub struct View;
        pub enum Page { Chat }
    """,
    "src/view/head.rs": """
        pub fn tip() {}
        pub fn drawn() {}
    """,
    "src/view/panel.rs": """
        use gpui::Render;
        use super::head;
        use super::{Page, View};
        use crate::look::Palette;

        // crate::nowhere::is_followed, being a comment
        const NOTE: &str = "crate::nor::a_string";

        pub fn draw(view: &View, _p: Palette) -> Page {
            head::tip();
            crate::look::token();
            crate::util::helper();
            crate::init_app();
            Page::Chat
        }

        #[cfg(test)]
        mod tests {
            use super::*;
        }
    """,
}


def write_crate(root):
    for rel, text in CRATE.items():
        path = os.path.join(root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(textwrap.dedent(text).lstrip())


def lines_of(text):
    """The 1-based line in the panel fixture that holds `text`."""
    lines = textwrap.dedent(CRATE["src/view/panel.rs"]).lstrip().splitlines()
    return next(i + 1 for i, line in enumerate(lines) if text in line)


class CopyPart(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.crate = os.path.join(self.tmp.name, "fixture")
        self.into = os.path.join(self.tmp.name, "into")
        write_crate(self.crate)

    def tearDown(self):
        self.tmp.cleanup()

    def run_part(self, *args):
        return subprocess.run([COPY_PART, "--from", self.crate, *args], capture_output=True, text=True)

    def report(self, *args):
        done = self.run_part(*args, "--json")
        self.assertEqual(done.returncode, 0, done.stderr)
        return json.loads(done.stdout)

    def test_a_folder_module_resolves_through_mod_rs_and_takes_its_children(self):
        r = self.report("look")
        self.assertEqual([f["path"] for f in r["files"]], ["src/look/colors.rs", "src/look/mod.rs"])
        self.assertEqual(r["total_lines"], 4 + 2)
        self.assertEqual(r["owed_mod_lines"], {"src/lib.rs": ["mod look;"]})
        self.assertEqual([c["name"] for c in r["crates"]], ["serde"])

    def test_a_start_inside_its_cut_is_copied_and_its_siblings_are_not(self):
        r = self.report("view/panel.rs", "--cut", "view")
        self.assertEqual(
            [f["path"] for f in r["files"]],
            ["src/look/colors.rs", "src/look/mod.rs", "src/util.rs", "src/view/panel.rs"],
        )
        # `super::head` is the sibling `view/head.rs`, one hop up from `view/panel.rs`, not a module called `head`.
        self.assertEqual(
            r["crossings"]["view"],
            {
                "head::tip": [f"src/view/panel.rs:{lines_of('head::tip();')}"],
                "Page": [f"src/view/panel.rs:{lines_of('-> Page')}", f"src/view/panel.rs:{lines_of('Page::Chat')}"],
                "View": [f"src/view/panel.rs:{lines_of('-> Page')}"],
            },
        )
        self.assertEqual(r["crossings"]["lib.rs"], {"init_app": [f"src/view/panel.rs:{lines_of('crate::init_app')}"]})
        self.assertEqual(r["owed_mod_lines"]["src/view/mod.rs"], ["pub(crate) mod panel;"])
        self.assertEqual([c["name"] for c in r["crates"]], ["gpui", "serde"])

    def test_without_the_cut_the_siblings_come_too(self):
        r = self.report("view/panel.rs")
        self.assertIn("src/view/head.rs", [f["path"] for f in r["files"]])
        self.assertIn("src/view/mod.rs", [f["path"] for f in r["files"]])

    def test_the_dry_run_writes_nothing(self):
        done = self.run_part("look", "--into", self.into)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("2 files, 6 lines", done.stdout)
        self.assertFalse(os.path.exists(self.into))

    def test_write_keeps_paths_and_skips_a_changed_file_without_force(self):
        done = self.run_part("look", "--into", self.into, "--write")
        self.assertEqual(done.returncode, 0, done.stderr)
        copied = os.path.join(self.into, "src", "look", "colors.rs")
        self.assertTrue(os.path.exists(copied))
        with open(copied, "a") as f:
            f.write("// changed here\n")

        again = self.run_part("look", "--into", self.into, "--write")
        self.assertEqual(again.returncode, 1)
        self.assertIn("skipped, differs at the destination", again.stdout)
        self.assertIn("colors.rs", again.stdout)
        with open(copied) as f:
            self.assertIn("changed here", f.read())

        forced = self.run_part("look", "--into", self.into, "--write", "--force")
        self.assertEqual(forced.returncode, 0, forced.stderr)
        with open(copied) as f:
            self.assertNotIn("changed here", f.read())

    def test_it_never_writes_into_the_crate_it_copies_from(self):
        done = self.run_part("look", "--into", self.crate, "--write")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("refusing", done.stderr)

    def test_a_module_the_crate_does_not_reach_is_refused(self):
        done = self.run_part("nowhere")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("not a module", done.stderr)


if __name__ == "__main__":
    unittest.main()
