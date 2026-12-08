#!/usr/bin/env python3
#
# `scripts/mac-app` against a scratch folder, never an installed app.
#
#   python3 scripts/test_mac_app.py
#
# By hand, on a Mac: it needs codesign, so a machine without one skips it and CI does not run it.

import os
import plistlib
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAC_APP = os.path.join(HERE, "scripts", "mac-app")
BRAND_ICON = os.path.join(HERE, "packages", "brand", "macos", "DawnIcon.icns")


@unittest.skipUnless(shutil.which("codesign"), "the bundle is signed, and only a Mac can")
class MacApp(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp)
        self.out = os.path.join(self.tmp, "out dir")
        # A real, signed Mach-O to stand in for the cargo binary.
        self.binary = os.path.join(self.tmp, "armada-mac")
        shutil.copyfile("/usr/bin/true", self.binary)
        os.chmod(self.binary, 0o755)

    def run_script(self, *args):
        return subprocess.run([MAC_APP, *args], capture_output=True, text=True)

    def make(self, *extra):
        done = self.run_script(self.binary, self.out, *extra)
        self.assertEqual(done.returncode, 0, done.stderr)
        return done.stdout.strip()

    def info(self, app):
        with open(os.path.join(app, "Contents", "Info.plist"), "rb") as f:
            return plistlib.load(f)

    def test_it_makes_armada_app_in_the_folder_and_prints_where(self):
        app = self.make()
        self.assertEqual(app, os.path.join(self.out, "Armada.app"))
        contents = os.path.join(app, "Contents")
        self.assertEqual(sorted(os.listdir(contents)), ["Info.plist", "MacOS", "Resources", "_CodeSignature"])
        self.assertEqual(os.listdir(os.path.join(contents, "MacOS")), ["Armada"])
        self.assertTrue(os.access(os.path.join(contents, "MacOS", "Armada"), os.X_OK))

    def test_the_plist_names_it_armada_under_an_id_of_its_own(self):
        info = self.info(self.make())
        self.assertEqual(info["CFBundleName"], "Armada")
        self.assertEqual(info["CFBundleDisplayName"], "Armada")
        self.assertEqual(info["CFBundleExecutable"], "Armada")
        self.assertEqual(info["CFBundleIdentifier"], "dev.armada.mac")
        # A restart quits this app by that id, and both Bridges and Electron's are open beside it.
        self.assertNotIn(info["CFBundleIdentifier"], ("dev.armada.bridge.native", "dev.armada.bridge", "dev.armada.fleet", "com.github.Electron"))

    def test_preview_has_its_own_bundle_and_leaves_armada_in_place(self):
        armada = self.make()
        done = self.run_script("--preview", self.binary, self.out)
        self.assertEqual(done.returncode, 0, done.stderr)
        preview = done.stdout.strip()
        self.assertEqual(preview, os.path.join(self.out, "Armada Preview.app"))
        self.assertEqual(self.info(armada)["CFBundleIdentifier"], "dev.armada.mac")
        info = self.info(preview)
        self.assertEqual(info["CFBundleIdentifier"], "dev.armada.mac.preview")
        self.assertEqual(info["CFBundleDisplayName"], "Armada Preview")
        self.assertEqual(info["CFBundleExecutable"], "Armada Preview")
        verified = subprocess.run(["codesign", "--verify", "--deep", "--strict", preview], capture_output=True, text=True)
        self.assertEqual(verified.returncode, 0, verified.stderr)

    def test_it_is_never_named_armada_classic(self):
        # `scripts/retire-classic` and `scripts/install.sh` quit and remove an app by that name.
        app = self.make()
        self.assertNotIn("Classic", os.path.basename(app))
        for value in self.info(app).values():
            self.assertNotIn("Classic", str(value))

    def test_the_icon_is_the_brands_unless_one_is_given(self):
        app = self.make()
        self.assertEqual(self.info(app)["CFBundleIconFile"], "AppIcon")
        with open(BRAND_ICON, "rb") as brand, open(os.path.join(app, "Contents", "Resources", "AppIcon.icns"), "rb") as kept:
            self.assertEqual(kept.read(), brand.read())
        other = os.path.join(self.tmp, "Other.icns")
        with open(other, "w") as f:
            f.write("other\n")
        app = self.make(other)
        with open(os.path.join(app, "Contents", "Resources", "AppIcon.icns")) as f:
            self.assertEqual(f.read(), "other\n")

    def test_it_claims_no_url_scheme_the_native_bridge_owns(self):
        self.assertNotIn("CFBundleURLTypes", self.info(self.make()))

    def test_it_is_signed_under_its_own_identifier_and_the_signature_holds(self):
        app = self.make()
        verified = subprocess.run(["codesign", "--verify", "--deep", "--strict", app], capture_output=True, text=True)
        self.assertEqual(verified.returncode, 0, verified.stderr)
        shown = subprocess.run(["codesign", "-dvv", app], capture_output=True, text=True)
        self.assertIn("Identifier=dev.armada.mac", shown.stderr)
        self.assertTrue("Signature=adhoc" in shown.stderr or "Authority=Armada Local Signing" in shown.stderr, shown.stderr)

    def test_making_it_again_replaces_it(self):
        app = self.make()
        with open(os.path.join(app, "stray"), "w") as f:
            f.write("left\n")
        self.make()
        self.assertFalse(os.path.exists(os.path.join(app, "stray")))

    def test_a_binary_or_icon_that_is_not_there_makes_nothing(self):
        done = self.run_script(os.path.join(self.tmp, "nope"), self.out)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("is not a file", done.stderr)
        done = self.run_script(self.binary, self.out, os.path.join(self.tmp, "nope.icns"))
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("nope.icns is missing", done.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.out, "Armada.app")))

    def test_the_wrong_number_of_arguments_says_how_it_is_used(self):
        done = self.run_script(self.binary)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("usage: mac-app", done.stderr)


if __name__ == "__main__":
    unittest.main()
