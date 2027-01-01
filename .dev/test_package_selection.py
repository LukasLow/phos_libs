"""Offline regression tests for changed package selection."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from package_selection import ROOT, changed_paths, select, selected_packages


class Selection(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.packages = {name: f"./{name}" for name in ("core_lib", "mid_lib", "test_lib", "other_lib")}
        for name in self.packages:
            folder = self.root / name
            folder.mkdir()
            (folder / "phos.toml").write_text(f'[package]\nname = "{name}"\n')
        with (self.root / "mid_lib/phos.toml").open("a") as manifest:
            manifest.write('[deps]\nrenamed = { path = "../core_lib" }\n')
        tests = self.root / "test_lib/.dev/tests"
        tests.mkdir(parents=True)
        (tests / "probe.rs").write_text(r'import \"mid_lib\" as mid')

    def test_selects_transitive_manifest_and_regression_consumers(self):
        self.assertEqual(select(self.root, self.packages, ["core_lib/old.phos", "README.md"]),
                         ("changed", ["core_lib", "mid_lib", "test_lib"]))
        self.assertEqual(select(self.root, self.packages, ["other_lib/.dev/tests/new.rs"]),
                         ("changed", ["other_lib"]))

    def test_current_follows_local_members_and_rejects_unknown_ones(self):
        manifest = self.root / "mid_lib/phos.toml"
        manifest.write_text('[package]\nname = "mid_lib"\n[deps]\ncore_lib = "current"\n')
        self.assertEqual(select(self.root, self.packages, ["core_lib/file.phos"]),
                         ("changed", ["core_lib", "mid_lib", "test_lib"]))
        manifest.write_text('[package]\nname = "mid_lib"\n[deps]\nmissing = "current"\n')
        self.assertEqual(select(self.root, self.packages, ["core_lib/file.phos"]),
                         ("all", sorted(self.packages)))

    def test_shared_missing_and_unknown_inputs_use_all_packages(self):
        for paths in (None, [], ["phos.workspace.toml"], [".dev/check.py"], ["removed_lib/old.phos"]):
            with self.subTest(paths=paths):
                self.assertEqual(select(self.root, self.packages, paths), ("all", sorted(self.packages)))
        (self.root / "mid_lib/phos.toml").unlink()
        self.assertEqual(select(self.root, self.packages, ["core_lib/mod.phos"]),
                         ("all", sorted(self.packages)))

    def test_root_documentation_and_selected_package_plan(self):
        self.assertEqual(select(self.root, self.packages, ["README.md"]), ("docs", []))
        plan = self.root / "plan.json"
        with patch.dict(os.environ, {"PHOS_CI_PACKAGES": str(plan)}):
            plan.write_text(json.dumps(["mid_lib"]))
            self.assertEqual(selected_packages(self.packages), {"mid_lib": "./mid_lib"})
            plan.write_text(json.dumps(["missing_lib"]))
            with self.assertRaises(ValueError):
                selected_packages(self.packages)

    @unittest.skipUnless(shutil.which("git"), "requires Git")
    def test_git_comparison_reports_both_sides_of_a_rename(self):
        def git(*args):
            return subprocess.check_output(["git", *args], cwd=self.root, stderr=subprocess.PIPE)

        git("init", "-q")
        (self.root / "core_lib/old.phos").write_text("def main():\n    print(1)\n")
        git("add", ".")
        git("-c", "user.name=CI", "-c", "user.email=ci@example.invalid", "commit", "-qm", "base")
        base = git("rev-parse", "HEAD").decode().strip()
        git("mv", "core_lib/old.phos", "other_lib/new.phos")
        git("-c", "user.name=CI", "-c", "user.email=ci@example.invalid", "commit", "-qm", "move")
        self.assertEqual(changed_paths(self.root, base), ["core_lib/old.phos", "other_lib/new.phos"])
        self.assertIsNone(changed_paths(self.root, "0" * 40))

    def test_command_writes_a_full_plan_without_a_base(self):
        plan = self.root / "plan.json"
        output = self.root / "outputs"
        env = dict(os.environ, BASE_SHA="", PHOS_CI_PACKAGES=str(plan), GITHUB_OUTPUT=str(output))
        subprocess.run([sys.executable, "-B", ROOT / ".dev/package_selection.py"],
                       env=env, check=True, capture_output=True)
        self.assertIn("prim_bit", json.loads(plan.read_text()))
        self.assertEqual(output.read_text(), "mode=all\n")


if __name__ == "__main__":
    unittest.main()
