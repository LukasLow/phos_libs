"""Run package tests and verify local imports without changing a user's project."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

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
    for name, path in packages.items():
        folder = (root / path).resolve()
        if (folder != root / name or "_" not in name
                or not (folder / "__init__.phos").is_file()
                or tomllib.loads((folder / "phos.toml").read_text())["package"]["name"] != name):
            raise ValueError(f"{name}: expected {name}/__init__.phos")
        run(app, "mod", "get", folder)
        for profile in ("dev", "prod"):
            run(folder, "test", ".", "-p", profile)
    imports = "".join(f'import "{name}"\n' for name in packages)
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
