"""Select local packages for CI from a verified Git comparison."""
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
ROOT_DOCS = {"README.md", "CONTRIBUTING.md", "CONTRIBUTORS.md", "CHANGELOG.md"}


def load_packages(root=ROOT):
    project = tomllib.loads((root / "phos.toml").read_text(encoding="utf-8"))
    if project["package"]["name"] != "phos_libs":
        raise ValueError("Expected phos_libs in lib/")
    return {entry.parent.name: entry.parent.relative_to(root).as_posix()
            for entry in sorted((root / "lib").glob("*/__init__.phos"))}


def selected_packages(packages, variable="PHOS_CI_PACKAGES"):
    path = os.environ.get(variable)
    if path is None:
        return packages
    names = json.loads(Path(path).read_text(encoding="utf-8"))
    if (not isinstance(names, list) or not names
            or any(not isinstance(name, str) or name not in packages for name in names)
            or len(set(names)) != len(names)):
        raise ValueError("Invalid package selection")
    return {name: packages[name] for name in names}


def changed_paths(root, base):
    if not re.fullmatch(r"[0-9a-f]{40}", base):
        return None
    ancestor = subprocess.run(["git", "merge-base", "--is-ancestor", base, "HEAD"],
                              cwd=root, capture_output=True, check=False)
    if ancestor.returncode:
        return None
    diff = subprocess.check_output(["git", "diff", "--name-only", "--no-renames", "-z",
                                    base, "HEAD", "--"], cwd=root)
    return [os.fsdecode(path) for path in diff.split(b"\0") if path]


def module_imports(folder, *, recursive=True):
    deps = set()
    for file in folder.glob("**/*.phos" if recursive else "*.phos"):
        if any(part.startswith(".") for part in file.relative_to(folder).parts):
            continue
        text = file.read_text(encoding="utf-8")
        deps.update(re.findall(r'"phos_libs"\s*:\s*(\w+)', text))
        for names in re.findall(r'^\s*from\s+"phos_libs"\s+(?:import|include)\s+([^#\n]+)', text, re.M):
            deps.update(item.split()[0] for item in names.split(",") if item.strip())
        # Two dots from a module file reach lib/, one more per subfolder.
        dots = "." * (2 + len(file.parent.relative_to(folder).parts))
        deps.update(re.findall(r'(?<!\S)' + re.escape(dots) + r'(\w+)', text))
    return deps


def local_dependencies(root, packages):
    dependencies = {}
    for name, path in packages.items():
        folder = root / path
        if folder.is_symlink() or not (folder / "__init__.phos").is_file():
            raise ValueError(f"{name}: missing module")
        deps = module_imports(folder)
        if deps - packages.keys():
            raise ValueError(f"{name}: unknown module")
        for area in (".tests", ".bench", ".dev"):
            for source in (folder / area).rglob("*"):
                if source.suffix in {".rs", ".phos", ".md"} and source.is_file():
                    identifiers = re.findall(r"\b[A-Za-z_][A-Za-z_0-9]*\b",
                                             source.read_text(encoding="utf-8"))
                    deps.update(set(identifiers) & packages.keys())
        dependencies[name] = deps
    return dependencies


def select(root, packages, paths):
    if not paths or any(not re.fullmatch(r"[a-z][a-z0-9_]*", name)
                        or path != f"lib/{name}" for name, path in packages.items()):
        return "all", sorted(packages)

    changed = set()
    for path in paths:
        parts = PurePosixPath(path).parts
        if len(parts) > 2 and parts[0] == "lib" and parts[1] in packages:
            changed.add(parts[1])
        elif path not in ROOT_DOCS:
            return "all", sorted(packages)
    if not changed:
        return "docs", []

    try:
        dependencies = local_dependencies(root, packages)
    except (OSError, ValueError, AttributeError):
        return "all", sorted(packages)
    affected = set(changed)
    while True:
        dependents = {name for name, deps in dependencies.items() if deps & affected}
        if dependents <= affected:
            return "changed", sorted(affected)
        affected.update(dependents)


def shards(root, packages, names):
    """Place expensive modules first and keep each module on one runner."""
    if len(names) != len(set(names)) or set(names) - packages.keys():
        raise ValueError("Invalid modules for CI")
    groups = [[] for _ in range(min(3, len(names)))]
    loads = [0] * len(groups)
    costs = {}
    for name in names:
        folder = root / packages[name]
        # Native cases often compile their own programs. Source count also
        # approximates the cost of building the consumer in both profiles.
        cases = sum(file.read_text(encoding="utf-8").count("#[test]")
                    for file in (folder / ".tests").glob("*.rs"))
        costs[name] = 1 + 3 * cases + len(list(folder.glob("*.phos")))
    for name in sorted(names, key=lambda n: (-costs[n], n)):
        index = loads.index(min(loads))
        groups[index].append(name)
        loads[index] += costs[name]
    return [sorted(group) for group in groups]


if __name__ == "__main__":
    packages = load_packages()
    if not packages:
        raise SystemExit("The package registry is empty")
    mode, names = select(ROOT, packages, changed_paths(ROOT, os.environ.get("BASE_SHA", "")))
    print(f"Package selection ({mode}, {len(names)}/{len(packages)}): {', '.join(names) or 'none'}")
    Path(os.environ["PHOS_CI_PACKAGES"]).write_text(json.dumps(names), encoding="utf-8")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        groups = shards(ROOT, packages, names)
        print(f"mode={mode}", file=output)
        matrix = [{"id": i, "modules": group} for i, group in enumerate(groups, 1)]
        print(f"matrix={json.dumps(matrix)}", file=output)
