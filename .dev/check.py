"""Run package tests and verify local imports without changing a user's project."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from package_selection import ROOT, load_packages, selected_packages

root = ROOT
compiler = Path(shutil.which(os.environ.get("PHOS", "phos")) or "phos").resolve()
packages = selected_packages(load_packages())
with tempfile.TemporaryDirectory() as work:
    app = Path(work) / "consumer"
    env = dict(os.environ, PHOS_HOME=str(Path(work) / "home"))

    def run(folder, *args):
        subprocess.run([compiler, *args], cwd=folder, check=True, env=env)

    run(work, "init", "consumer")
    run(app, "mod", "get", root)
    for name, path in packages.items():
        folder = (root / path).resolve()
        if folder != root / "lib" / name or "_" not in name:
            raise ValueError(f"Unexpected module directory {folder}")
        for profile in ("dev", "prod"):
            run(folder, "test", ".", "-p", profile)
    first, *rest = packages
    imports = f'from "phos_libs" import {first}\n'
    imports += "".join(f'import "phos_libs":{name}\n' for name in rest)
    program = imports + "\ndef main():\n    print(1)\n"
    expected = ["1"]
    if "prim_bit" in packages:
        program += "    word U64 := 13\n    print(prim_bit:count_ones(word))\n"
        expected.append("3")
    if "web_http" in packages:
        program += '    print(web_http:ok("Phos").status)\n'
        expected.append("200")
    (app / "main.phos").write_text(program, encoding="utf-8")
    for profile in ("dev", "prod"):
        output = subprocess.check_output([compiler, "run", "main.phos", "-p", profile],
                                         cwd=app, env=env, text=True)
        if output.strip().splitlines() != expected:
            raise ValueError(f"{profile}: unexpected consumer output {output!r}")
