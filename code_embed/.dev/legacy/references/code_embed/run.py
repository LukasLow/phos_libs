"""Run from legacy/ with the CLI built by the filtered suite. No network."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

cli = Path(sys.argv[1]).resolve()
source = Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    env = dict(os.environ, GOMAXPROCS="1", LEGACY_CACHE=str(root / "cache"))
    env.pop("LEGACY_STDLIB", None)

    def run(*args):
        return subprocess.check_output(args, cwd=root, env=env, text=True)

    for name in ["bench.rs", "memory.rs", "bench.go"]:
        shutil.copy(source / name, root)
    (root / "data").mkdir()
    names = ["empty", "help", "large"]
    for name, size in zip(names, [0, 4096, 1048576]):
        (root / "data" / name).write_bytes(bytes(range(256)) * (size // 256))
    (root / "legacy.toml").write_text('name = "embedbench"\n')
    (root / "main.hl").write_text(
        "import code:embed\ndef main():\n    print(embed:filesystem([]))\n"
    )
    if not run(cli, "run", "./main.hl", "-p", "prod").startswith("Ok("):
        raise ValueError("could not load code:embed")
    libs = root / "cache/std"
    package, = (libs / "pkgs/code__embed").glob("*.rlib")
    search = [f"-Ldependency={p}" for p in (libs / "pkgs").iterdir()]
    search.append(f"-Ldependency={libs}/runtime")
    build = ["rustc", "--edition=2024", "-O", "bench.rs", *search,
             "--extern", f"legacy_std_code__embed={package}"]
    run(*build, "-o", "timing")
    run(*build, "--cfg", "measure", "-o", "memory")
    run("go", "build", "-o", "reference", "bench.go")
    for exe in ["reference", "timing", "memory"]:
        print(exe, run(f"./{exe}"), sep="\n")
    for case in ["list", "write", "stat", *["read-" + n for n in names],
                 *["range-" + n for n in names], *["direct-" + n for n in names]]:
        reference = (root / f"go-{case}").read_bytes()
        for backend in ["rs", "mem"]:
            if (root / f"{backend}-{case}").read_bytes() != reference:
                raise ValueError(f"{backend} differs for {case}")
    print("All output bytes match.")
