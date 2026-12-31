"""Compile one isolated Rust test binary for the selected local packages."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib
import threading

from probe import stage

root = Path(__file__).resolve().parents[1]
packages = tomllib.loads((root / "phos.mod.toml").read_text())
compiler = shutil.which(os.environ.get("PHOS","phos"))
if not compiler:
    raise SystemExit("Set PHOS to the compiler executable or install phos on PATH.")
with tempfile.TemporaryDirectory(prefix="phos-tests-") as directory:
    work = Path(directory)
    stage(work, ["codec_encoding", "markup_template"])
    manifest = ['name = "regression"', '[deps]']
    modules = ['#[path = "cli-project.rs"] mod cli_project;']
    for name, path in packages.items():
        package = (root / path).resolve()
        manifest.append(f'{name} = {{ path = {json.dumps(package.as_posix(), ensure_ascii=False)} }}')
        for source in sorted((package / ".dev/tests").glob("*.rs")):
            module = name + "_" + source.stem.replace("-", "_")
            modules.append(f'#[path = {json.dumps(source.as_posix(), ensure_ascii=False)}] mod {module};')
    shutil.copyfile(root / ".dev/cli-project.rs",work / "cli-project.rs")
    (work / "manifest.toml").write_text("\n".join(manifest)+"\n")
    (work / "suite.rs").write_text("\n".join(modules)+"\n")
    binary = work / ("suite.exe" if os.name == "nt" else "suite")
    subprocess.run(["rustc", "--edition=2024", "--test", "suite.rs", "-o", binary],cwd=work,check=True)
    env = dict(os.environ, PHOS=str(Path(compiler).resolve()), PHOS_TEST_WORK=str(work))
    env.pop("PHOS_STDLIB",None)
    env.setdefault("RUST_TEST_THREADS","3")
    flags = sys.argv[1:]
    if "--list" in flags or "--help" in flags:
        sys.exit(subprocess.run([binary, *flags], cwd=work, env=env).returncode)
    listing = subprocess.check_output([binary, "--list", *flags], cwd=work, env=env, text=True)
    names = [line.removesuffix(": test") for line in listing.splitlines() if line.endswith(": test")]
    if not names:
        raise SystemExit("No regression tests matched")
    def run(name):
        options = ["--include-ignored"] if "--include-ignored" in flags or "--ignored" in flags else []
        # A compiler build holds the cache lock while producing its artifacts.
        # Share warm caches within each worker, never between concurrent builds.
        worker_env = dict(env, PHOS_HOME=str(work / f"home-{threading.get_ident()}"))
        result = subprocess.run([binary, "--exact", name, "--nocapture", *options], cwd=work, env=worker_env,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        if result.returncode:
            print(f"FAILED {name}\n{result.stdout}", flush=True)
            return "failed"
        status = "ignored" if "1 ignored" in result.stdout else "ok"
        print(status, name, flush=True)
        return status
    with ThreadPoolExecutor(max_workers=int(env["RUST_TEST_THREADS"])) as pool:
        results = list(pool.map(run, names))
    print({k: results.count(k) for k in ("ok", "ignored", "failed")})
    sys.exit(int("failed" in results))
