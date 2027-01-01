"""Select local packages for CI from a verified Git comparison."""
import json
import os
from pathlib import Path, PurePosixPath
import posixpath
import re
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
ROOT_DOCS = {"README.md", "CONTRIBUTING.md", "CHANGELOG.md"}


def load_packages(root=ROOT):
    return tomllib.loads((root / "phos.workspace.toml").read_text(encoding="utf-8"))


def selected_packages(packages):
    path = os.environ.get("PHOS_CI_PACKAGES")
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


def local_dependencies(root, packages):
    dependencies = {}
    for name in packages:
        folder = root / name
        manifest = folder / "phos.toml"
        if folder.is_symlink() or manifest.is_symlink():
            raise ValueError(f"{name}: expected an ordinary package directory and manifest")
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
        deps = set()
        for alias, entry in data.get("deps", {}).items():
            if entry == "current":
                if alias not in packages:
                    raise ValueError(f"{name}: unknown workspace member {alias}")
                deps.add(alias)
                continue
            if not isinstance(entry, dict) or not isinstance(entry.get("path"), str):
                raise ValueError(f"{name}: cannot resolve dependency {alias}")
            target = posixpath.normpath(posixpath.join(name, entry["path"]))
            if target not in packages:
                raise ValueError(f"{name}: dependency {alias} is outside the package registry")
            deps.add(target)

        # Regression fixtures can import siblings directly through their test
        # project manifest, independently of the package's own dependencies.
        for source in (folder / ".dev/tests").rglob("*.rs"):
            identifiers = re.findall(r"\b[A-Za-z_][A-Za-z_0-9]*\b",
                                     source.read_text(encoding="utf-8"))
            deps.update(set(identifiers) & packages.keys())
        dependencies[name] = deps
    return dependencies


def select(root, packages, paths):
    if not paths or any(not re.fullmatch(r"[a-z][a-z0-9_]*", name)
                        or path not in {name, f"./{name}"} for name, path in packages.items()):
        return "all", sorted(packages)

    changed = set()
    for path in paths:
        parts = PurePosixPath(path).parts
        if len(parts) > 1 and parts[0] in packages:
            changed.add(parts[0])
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


if __name__ == "__main__":
    packages = load_packages()
    if not packages:
        raise SystemExit("The package registry is empty")
    mode, names = select(ROOT, packages, changed_paths(ROOT, os.environ.get("BASE_SHA", "")))
    print(f"Package selection ({mode}, {len(names)}/{len(packages)}): {', '.join(names) or 'none'}")
    Path(os.environ["PHOS_CI_PACKAGES"]).write_text(json.dumps(names), encoding="utf-8")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print(f"mode={mode}", file=output)
