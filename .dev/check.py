"""Run package tests and verify local imports without changing a user's project."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[1]
compiler = Path(shutil.which(os.environ.get("PHOS", "phos")) or "phos").resolve()
packages = tomllib.loads((root / "phos.mod.toml").read_text(encoding="utf-8"))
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
    (app / "main.phos").write_text(imports + """
def main():
    word U64 := 13
    print(prim_bit:count_ones(word))
    print(web_http:ok("Phos").status)
""", encoding="utf-8")
    for profile in ("dev", "prod"):
        output = subprocess.check_output([compiler, "run", "main.phos", "-p", profile],
                                         cwd=app, env=env, text=True)
        if output.strip() != "3\n200":
            raise ValueError(f"{profile}: unexpected consumer output {output!r}")
