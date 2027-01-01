"""Link native measurement programs to Phos-generated package libraries."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from package_selection import ROOT, load_packages, module_imports

PACKAGES = load_packages()


def probe_imports(text, deps):
    def modules(match):
        return "\n".join(f"import probe:{item.strip()}" for item in match[1].split(",") if item.strip())

    text = re.sub(r'^from\s+"phos_libs"\s+import\s+([^#\n]+)', modules, text, flags=re.M)
    if not deps:
        return text
    names = "|".join(re.escape(dep) for dep in sorted(deps))
    target = re.compile(rf'(?<!\S)(?:"phos_libs":|\.\.)({names})\b')
    lines = []
    block = False
    for line in text.splitlines(keepends=True):
        if line.strip() and not line.startswith((" ", "\t", "#")):
            block = line.strip() in ("import:", "include:")
        if block or line.startswith(("from ", "import ", "include ")):
            line = target.sub(r'probe:\1', line)
        lines.append(line)
    return "".join(lines)


def stage(work, names):
    # External packages normally compile into the application in Prod. Native
    # allocation probes need one rlib per package. Use only a temporary override.
    directory = work / "lib" / "probe"
    pending = list(names)
    while pending:
        name = pending.pop()
        source = ROOT / PACKAGES[name]
        dest = directory / name
        if dest.exists():
            continue
        dest.mkdir(parents=True)
        deps = module_imports(source, recursive=False)
        pending.extend(deps)
        for file in source.iterdir():
            if not file.is_file() or file.suffix not in {".phos", ".rs", ".c", ".h"}:
                continue
            if file.suffix != ".phos":
                shutil.copyfile(file, dest / file.name)
                continue
            text = file.read_text()
            # The stdlib loader compiles listed submodules in declaration order.
            # Include the private access helper in this throwaway build only.
            if file.name == "__init__.phos" and (source / "access.phos").exists():
                text = "from .access import _at\n" + text
            text = probe_imports(text, deps)
            (dest / file.name).write_text(text)
    return directory.parent


def build(work, names, profile, compiler):
    env = dict(os.environ, PHOS_HOME=str(work), PHOS_STDLIB=str(stage(work, names)))
    (work / "phos.toml").write_text('name = "measurement"\n')
    imports = ''.join(f'import probe:{name}\n' for name in sorted(names))
    (work / "main.phos").write_text(imports + 'def main():\n    print(1)\n')
    subprocess.run([compiler, "check", "main.phos", "-p", profile], check=True,
                   cwd=work, env=env, stdout=subprocess.DEVNULL)
    cache = work / "cache/std"
    flags = [f"-Ldependency={cache / 'runtime'}"]
    for folder in sorted((cache / "pkgs").iterdir()):
        flags.append(f"-Ldependency={folder}")
    for name in names:
        lib, = (cache / "pkgs" / ("probe__" + name)).glob("*.rlib")
        flags.extend(["--extern", f"{name}={lib}"])
    return flags


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-p", "--profile", choices=["dev", "prod"], default="prod")
    parser.add_argument("--cfg", action="append", default=[])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--output", type=Path, help="write the executable instead of running it")
    mode.add_argument("--check", action="store_true", help="only compile the probe")
    parser.add_argument("source", type=Path)
    parser.add_argument("args", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    source = args.source.resolve()
    text = source.read_text()
    names = {name for name in PACKAGES if re.search(rf'\b{name}(?:\b::| as |;)', text)}
    compiler = shutil.which(os.environ.get("PHOS", "phos"))
    if not compiler or not names:
        parser.error("Expected PHOS on PATH and a Rust probe with package imports")
    with tempfile.TemporaryDirectory(prefix="phos-probe-") as directory:
        work = Path(directory)
        flags = build(work, names, args.profile, str(Path(compiler).resolve()))
        if "code_embed" in names:
            for file in source.parent.glob("*.rs"):
                shutil.copyfile(file, work / file.name)
            source = work / source.name
            (work / "data").mkdir()
            for filename, size in [("empty", 0), ("help", 4096), ("large", 1048576)]:
                (work / "data" / filename).write_bytes(bytes(range(256)) * (size // 256))
        binary = args.output.resolve() if args.output else work / ("measure.exe" if os.name == "nt" else "measure")
        for cfg in args.cfg:
            flags.extend(["--cfg", cfg])
        subprocess.run(["rustc", "--edition=2024", "-O", "-C", "overflow-checks=yes", source, "-o", binary, *flags],
                       check=True, cwd=work)
        if not args.check and not args.output:
            subprocess.run([binary, *args.args], check=True, cwd=work)


if __name__ == "__main__":
    main()
