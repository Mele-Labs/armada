"""Self-test for native_hot.py. Run: python3 -m unittest discover -s .github/ci"""
import os
import re
import subprocess
import unittest

import native_hot

GATED = {"crates/bridge-native/src/walk/check.rs"}


class Deciding(unittest.TestCase):
    def test_any_manifest_or_lockfile_needs_it(self):
        for path in ("Cargo.toml", "Cargo.lock", "crates/bridge-native/Cargo.toml", "crates/bridge-native/Cargo.lock", "crates/ipc/Cargo.toml"):
            self.assertTrue(native_hot.needs_hot([path], GATED), path)

    def test_cargo_config_and_toolchain_need_it(self):
        for path in (".cargo/config.toml", "rust-toolchain.toml"):
            self.assertTrue(native_hot.needs_hot([path], GATED), path)

    def test_a_gated_file_needs_it(self):
        self.assertTrue(native_hot.needs_hot(["crates/bridge-native/src/walk/check.rs"], GATED))

    def test_other_code_does_not(self):
        self.assertFalse(native_hot.needs_hot(["crates/bridge-native/src/job_view/choose.rs", "crates/ipc/src/lib.rs", "docs/practices/ci.md"], GATED))
        self.assertFalse(native_hot.needs_hot([], GATED))

    def test_a_name_that_only_ends_like_a_manifest_does_not(self):
        self.assertFalse(native_hot.needs_hot(["crates/bridge-native/src/MyCargo.toml.rs"], GATED))


class Reading(unittest.TestCase):
    """Against this repository's own tree."""

    def setUp(self):
        top = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip()
        self.here = os.getcwd()
        os.chdir(top)

    def tearDown(self):
        os.chdir(self.here)

    def test_every_gated_file_names_the_feature_and_check_rs_is_one(self):
        found = native_hot.gated()
        self.assertIn("crates/bridge-native/src/walk/check.rs", found)
        for path in found:
            with open(path) as text:
                self.assertRegex(text.read(), re.compile(native_hot.GATED))


if __name__ == "__main__":
    unittest.main()
