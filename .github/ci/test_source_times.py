"""Self-test for source_times.py. Run: python3 -m unittest discover -s .github/ci"""
import os
import subprocess
import tempfile
import unittest

import source_times


def git(*args, cwd):
    subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True)


class Dating(unittest.TestCase):
    def setUp(self):
        self.here = os.getcwd()
        self.repo = tempfile.TemporaryDirectory()
        self.cache = tempfile.TemporaryDirectory()
        os.chdir(self.repo.name)
        git("init", "-q", cwd=".")
        os.makedirs("crates/ipc/src")
        for name, text in {"crates/ipc/src/lib.rs": "a", "crates/ipc/src/wire.rs": "b", "Cargo.toml": "c"}.items():
            with open(name, "w") as out:
                out.write(text)
        os.symlink("Cargo.toml", "link.toml")
        git("add", ".", cwd=".")

    def tearDown(self):
        os.chdir(self.here)
        self.repo.cleanup()
        self.cache.cleanup()

    def mtime(self, name):
        return os.stat(name).st_mtime

    def test_a_file_the_cache_built_is_dated_back_and_a_changed_one_is_not(self):
        source_times.record(self.cache.name)
        with open("crates/ipc/src/wire.rs", "w") as out:
            out.write("changed")
        git("add", ".", cwd=".")
        source_times.restore(self.cache.name)
        self.assertEqual(self.mtime("crates/ipc/src/lib.rs"), source_times.LONG_AGO)
        self.assertEqual(self.mtime("Cargo.toml"), source_times.LONG_AGO)
        self.assertGreater(self.mtime("crates/ipc/src/wire.rs"), source_times.LONG_AGO)

    def test_a_file_the_cache_never_saw_keeps_its_time(self):
        source_times.record(self.cache.name)
        with open("crates/ipc/src/new.rs", "w") as out:
            out.write("new")
        git("add", ".", cwd=".")
        source_times.restore(self.cache.name)
        self.assertGreater(self.mtime("crates/ipc/src/new.rs"), source_times.LONG_AGO)

    def test_no_record_leaves_every_file_alone(self):
        source_times.restore(self.cache.name)
        self.assertGreater(self.mtime("crates/ipc/src/lib.rs"), source_times.LONG_AGO)

    def test_a_symlink_is_not_recorded(self):
        self.assertNotIn("link.toml", source_times.tracked())
        self.assertIn("Cargo.toml", source_times.tracked())

    def test_unchanged_compares_by_blob(self):
        self.assertEqual(source_times.unchanged({"a": "1", "b": "2", "c": "3"}, {"a": "1", "b": "9"}), ["a"])


if __name__ == "__main__":
    unittest.main()
