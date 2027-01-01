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

from package_selection import ROOT, changed_paths, select, selected_packages, shards
from probe import probe_imports, stage


class Selection(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.packages = {name: f"lib/{name}" for name in ("core_lib", "mid_lib", "test_lib", "other_lib")}
        for name in self.packages:
            folder = self.root / "lib" / name
            folder.mkdir(parents=True)
            (folder / "__init__.phos").touch()
        (self.root / "lib/mid_lib/__init__.phos").write_text('import "phos_libs":core_lib as core\n')
        tests = self.root / "lib/test_lib/.tests"
        tests.mkdir(parents=True)
        (tests / "probe.rs").write_text(r'import \"phos_libs\":mid_lib as mid')

    def test_selects_transitive_import_and_regression_consumers(self):
        self.assertEqual(select(self.root, self.packages, ["lib/core_lib/old.phos", "README.md"]),
                         ("changed", ["core_lib", "mid_lib", "test_lib"]))
        self.assertEqual(select(self.root, self.packages, ["lib/other_lib/.tests/new.rs"]),
                         ("changed", ["other_lib"]))

    def test_relative_import_and_unresolved_module(self):
        module = self.root / "lib/mid_lib/__init__.phos"
        module.write_text('from ..core_lib import value\n')
        self.assertEqual(select(self.root, self.packages, ["lib/core_lib/file.phos"]),
                         ("changed", ["core_lib", "mid_lib", "test_lib"]))
        module.write_text('import "phos_libs":missing\n')
        self.assertEqual(select(self.root, self.packages, ["lib/core_lib/file.phos"]),
                         ("all", sorted(self.packages)))

    def test_module_tools_and_exports(self):
        module = self.root / "lib/mid_lib/__init__.phos"
        for statement in ('import:\n    ..core_lib', 'import ..test_lib ..core_lib', 'from ..core_lib include value',
                          'from "phos_libs" import core_lib as core'):
            module.write_text(statement + "\n")
            for area in (".dev", ".bench", ".tests", "cmd"):
                with self.subTest(statement=statement, area=area):
                    self.assertEqual(select(self.root, self.packages, [f"lib/core_lib/{area}/new.phos"]),
                                     ("changed", ["core_lib", "mid_lib", "test_lib"]))

    def test_probe_module_aliases_and_blocks(self):
        source = 'from "phos_libs" import core_lib as core, mid_lib\nimport:\n    ..core_lib as c\n'
        self.assertEqual(probe_imports(source, {"core_lib", "mid_lib"}),
                         'import probe:core_lib as core\nimport probe:mid_lib\nimport:\n    probe:core_lib as c\n')

    def test_probe_preserves_private_helpers_and_explicit_exports(self):
        staged = stage(self.root / "work", ["prim_byte", "text_string", "net_iprange"]) / "probe"
        for name in ("prim_byte", "text_string"):
            source = (staged / name / "__init__.phos").read_text()
            self.assertTrue(source.startswith("from .access import _at\n"))
            self.assertIn(" include ", source)
        self.assertTrue((staged / "net_ip").is_dir())
        for file in staged.rglob("*.phos"):
            self.assertNotRegex(file.read_text(), r'(?m)^(?:from|import|include) "phos_libs"')
        self.assertFalse(any(p.name.startswith(".") for p in staged.rglob("*")))

    def test_shared_missing_and_unknown_inputs_use_all_packages(self):
        for paths in (None, [], ["phos.toml"], ["__init__.phos"], [".dev/check.py"], ["lib/removed_lib/old.phos"]):
            with self.subTest(paths=paths):
                self.assertEqual(select(self.root, self.packages, paths), ("all", sorted(self.packages)))
        (self.root / "lib/mid_lib/__init__.phos").unlink()
        self.assertEqual(select(self.root, self.packages, ["lib/core_lib/mod.phos"]),
                         ("all", sorted(self.packages)))

    def test_root_documentation_and_selected_package_plan(self):
        self.assertEqual(select(self.root, self.packages, ["README.md", "CONTRIBUTORS.md"]), ("docs", []))
        plan = self.root / "plan.json"
        with patch.dict(os.environ, {"PHOS_CI_PACKAGES": str(plan)}):
            plan.write_text(json.dumps(["mid_lib"]))
            self.assertEqual(selected_packages(self.packages), {"mid_lib": "lib/mid_lib"})
            plan.write_text(json.dumps(["missing_lib"]))
            with self.assertRaises(ValueError):
                selected_packages(self.packages)

    @unittest.skipUnless(shutil.which("git"), "requires Git")
    def test_git_comparison_reports_both_sides_of_a_rename(self):
        def git(*args):
            return subprocess.check_output(["git", *args], cwd=self.root, stderr=subprocess.PIPE)

        git("init", "-q")
        (self.root / "lib/core_lib/old.phos").write_text("def main():\n    print(1)\n")
        git("add", ".")
        git("-c", "user.name=CI", "-c", "user.email=ci@example.invalid", "commit", "-qm", "base")
        base = git("rev-parse", "HEAD").decode().strip()
        git("mv", "lib/core_lib/old.phos", "lib/other_lib/new.phos")
        git("-c", "user.name=CI", "-c", "user.email=ci@example.invalid", "commit", "-qm", "move")
        self.assertEqual(changed_paths(self.root, base), ["lib/core_lib/old.phos", "lib/other_lib/new.phos"])
        self.assertIsNone(changed_paths(self.root, "0" * 40))

    def test_command_writes_a_full_plan_without_a_base(self):
        plan = self.root / "plan.json"
        output = self.root / "outputs"
        env = dict(os.environ, BASE_SHA="", PHOS_CI_PACKAGES=str(plan), GITHUB_OUTPUT=str(output))
        subprocess.run([sys.executable, "-B", ROOT / ".dev/package_selection.py"],
                       env=env, check=True, capture_output=True)
        self.assertIn("prim_byte", json.loads(plan.read_text()))
        self.assertNotIn("prim_bit", json.loads(plan.read_text()))
        values = dict(line.split("=", 1) for line in output.read_text().splitlines())
        self.assertEqual(values["mode"], "all")
        matrix = json.loads(values["matrix"])
        self.assertEqual([row["id"] for row in matrix], [1, 2, 3])
        self.assertCountEqual([name for row in matrix for name in row["modules"]],
                              json.loads(plan.read_text()))

    def test_shards_cover_only_the_selection_once(self):
        for size in range(5):
            names = list(self.packages)[:size]
            groups = shards(self.root, self.packages, names)
            self.assertEqual(len(groups), min(size, 3))
            self.assertTrue(all(groups))
            self.assertEqual(groups, shards(self.root, self.packages, names[::-1]))
            self.assertCountEqual(sum(groups, []), names)
        for invalid in [["missing"], ["mid_lib", "mid_lib"]]:
            with self.assertRaises(ValueError):
                shards(self.root, self.packages, invalid)

    def test_costly_module_gets_its_own_runner(self):
        (self.root / "lib/test_lib/.tests/probe.rs").write_text("#[test]\n" * 100)
        groups = shards(self.root, self.packages, list(self.packages))
        self.assertIn(["test_lib"], groups)



if __name__ == "__main__":
    unittest.main()
