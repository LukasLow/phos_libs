"""Opt-in native library workloads with independently fixed output witnesses."""
from dataclasses import dataclass
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import time
import tomllib

ROOT = Path(__file__).resolve().parents[2]
A = (0,47,48,57,58,64,65,90,91,96,97,97,98,255,128,127,
     49,50,51,52,53,54,55,56,57,48,49,50,51,52,53,54,
     90,65,65,64,32,31,0,0,255,255,128,129,130,7,7,1,
     97,48,57,88,89,90,91,122,123,200,201,15,16,17,254,13)

def literal(values):
    return "[" + ", ".join(str(value) for value in values) + "]"

@dataclass(frozen=True)
class Workload:
    packages: tuple
    source: str
    expected: tuple

def workloads():
    a = literal(A)
    early = literal((1, *A[1:]))
    late = literal((*A[:-1], 12))
    absent = literal(254 if value == 255 else value for value in A)
    s = "BäQ" * 16
    expanded = "BabcQ" * 16
    return {
        "bytes": Workload(("prim_byte",), f'''import "phos_libs":prim_byte as byte

def main():
    data List[U8] := {a}
    equal List[U8] := {a}
    early List[U8] := {early}
    late List[U8] := {late}
    absent List[U8] := {absent}
    needle List[U8] := [255, 97, 98, 99]
    hit List[U8] := [97, 97, 98]
    single List[U8] := [97]
    print(byte:common_prefix_len(data, equal))
    print(byte:common_prefix_len(data, early))
    print(byte:common_prefix_len(data, late))
    print(byte:common_suffix_len(data, equal))
    print(byte:compare(data, late))
    print(byte:find(absent, needle))
    print(byte:count(data, single))
    print(byte:find(data, hit))
''', (("prefix_equal", "64"), ("prefix_early", "0"), ("prefix_late", "63"),
       ("suffix_equal", "64"), ("compare_late", "1"), ("find_absent", "None"),
       ("count_byte", "Ok(3)"), ("find_present_witness", "Some(10)"))),
        "text": Workload(("text_string", "prim_core"), f'''import "phos_libs":text_string as text
import "phos_libs":prim_core as core

def weighted(value Str) -> Int:
    total := 0
    size := text:byte_len(value)
    for index in 0..size:
        item := core:text_byte(value, index) || -1000000
        total += (index + 1) * item
    return total

def main():
    data := "{s}"
    replacement := "abc"
    expanded := text:replace(data, "ä", replacement) || ""
    unchanged := text:replace(data, "ö", replacement) || ""
    print(text:code_point_count(data))
    print(text:count(data, "ä"))
    print(weighted(expanded))
    print(weighted(unchanged))
    print(text:count(data, "ä"))
    print(text:count(data, "ö"))
    print(expanded == "{expanded}")
    print(unchanged == data)
    print(text:byte_len(expanded))
    print(text:byte_len(unchanged))
    contrast := "Aä😀éö"
    print(text:code_point_count(contrast))
    print(text:byte_len(contrast))
    print(text:count(contrast, "ö"))
''', (("utf8_scalars", "48"), ("utf8_matches", "Ok(16)"),
       ("utf8_replace_expand", "286280"), ("utf8_replace_absent", "263232"),
       ("utf8_count_literal_dense", "Ok(16)"), ("utf8_count_literal_absent", "Ok(0)"),
       ("expanded_exact_witness", "true"), ("unchanged_exact_witness", "true"),
       ("expanded_bytes_witness", "80"), ("unchanged_bytes_witness", "64"),
       ("unicode_scalars_witness", "6"), ("unicode_bytes_witness", "12"),
       ("unicode_count_witness", "Ok(1)"))),
        "numeric": Workload(("hash_crc", "prim_core"), f'''import "phos_libs":hash_crc as checksum
import "phos_libs":prim_core as core

def recurrence(steps Int) -> U64:
    value F64 := 0.125
    for _step in 0..steps:
        value = core:sqrt64(core:fma64(value, 0.5, 0.125))
    return core:bits64(value)

def main():
    data List[U8] := {a}
    standard List[U8] := [49, 50, 51, 52, 53, 54, 55, 56, 57]
    empty List[U8] := []
    print(checksum:crc32(data))
    print(recurrence(len(data)))
    print(checksum:crc32(standard))
    print(checksum:crc32(empty))
    print(recurrence(0))
    print(recurrence(1))
''', (("crc32_ieee", "4200964035"), ("sqrt_fma_bits", "4604327251044738645"),
       ("crc_standard_witness", "3421780262"), ("crc_empty_witness", "0"),
       ("fma_zero_witness", "4593671619917905920"), ("fma_one_witness", "4601472083289459882"))),
        "iteration": Workload((), f'''
def main():
    data List[Int] := {a}
    appended List[Int] := []
    for item in data:
        appended.append(item)
    appended_sum := 0
    for item in appended:
        appended_sum += item
    sum_values := 0
    threshold := 0
    for item in data:
        sum_values += item
        if item >= 128:
            threshold += 1
    print(appended_sum)
    print(sum_values)
    print(threshold)
    print(len(appended))
    print(appended == data)
''', (("append_sum", "5032"), ("sum_iter", "5032"), ("threshold_iter", "10"),
       ("append_length_witness", "64"), ("append_exact_witness", "true"))),
    }

def digest(data):
    return hashlib.sha256(data).hexdigest()

def validate_output(raw, expected):
    values = [value for _, value in expected]
    if raw not in (("\n".join(values) + "\n").encode("utf-8"),
                   ("\r\n".join(values) + "\r\n").encode("utf-8")):
        raise ValueError(f"expected output {expected!r}, received {raw!r}")
    return dict(zip((name for name, _ in expected), values, strict=True))

def run(command, cwd, env, timeout):
    start = time.perf_counter_ns()
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        result = subprocess.run(command, cwd=cwd, env=env, stdout=out, stderr=err,
                                timeout=timeout, check=False)
        elapsed = time.perf_counter_ns() - start
        out.seek(0)
        err.seek(0)
        stdout, stderr = out.read(65537), err.read(65537)
    if len(stdout) > 65536 or len(stderr) > 65536:
        raise ValueError("command produced more than 64 KiB of output")
    if result.returncode:
        raise RuntimeError(f"{command[1:]} exited {result.returncode}: "
                           f"{stderr.decode(errors='replace')} {stdout.decode(errors='replace')}")
    return elapsed, stdout, stderr

def package_identity(name, root=ROOT):
    # Every selected module shares the same project manifest and root entry.
    # Record the full library source tree, including transitive local modules.
    folder = root / "lib"
    entry = folder / name / "__init__.phos"
    roots = [root / "phos.toml", root / "__init__.phos", folder]
    if root.is_symlink() or any(path.is_symlink() for path in roots) or any(
        path.is_symlink() for path in folder.rglob("*")
    ):
        raise ValueError(f"{name}: symlinks are outside this workload scope")
    if not entry.is_file() or not (root / "__init__.phos").is_file():
        raise ValueError(f"missing module root: {name}")
    manifest = (root / "phos.toml").read_text(encoding="utf-8")
    fields = tomllib.loads(manifest)
    if fields["package"]["name"] != "phos_libs":
        raise ValueError("invalid library identity")
    headers = (line.split("#", 1)[0].strip().strip("[]").strip()
               for line in manifest.splitlines() if line.strip().startswith("["))
    if "deps" in fields or any(
        header == "deps" or header.startswith("deps.") for header in headers
    ):
        raise ValueError("shared library must be dependency-free")
    files = sorted([*roots[:2], *(path for path in folder.rglob("*") if path.is_file())])
    return {path.relative_to(root).as_posix(): digest(path.read_bytes()) for path in files}

def rustc_identity(root, env, timeout):
    # Match the native compiler's PATH lookup; do not install a toolchain.
    executable = shutil.which("rustc", path=env.get("PATH"))
    if executable is None:
        raise ValueError("rustc not available on PATH")
    _, version, error = run(["rustc", "-vV"], root, env, timeout)
    if error or not version.strip():
        raise ValueError("rustc identity unavailable")
    return {"version": version.decode("utf-8").strip(),
            "path_executable_sha256": digest(Path(executable).read_bytes())}

def measure(compiler, names, report, timeout):
    if report.exists():
        raise FileExistsError(report)
    if timeout <= 0 or not names or len(set(names)) != len(names):
        raise ValueError("expected distinct workload groups and positive timeout")
    cases = workloads()
    if any(name not in cases for name in names):
        raise ValueError("unknown workload group")
    compiler_hash = digest(compiler.read_bytes())
    harness_hash = digest(Path(__file__).read_bytes())
    all_packages = sorted({package for name in names for package in cases[name].packages})
    identities = {name: package_identity(name) for name in all_packages}
    rows = []
    with tempfile.TemporaryDirectory(prefix="phos-library-workloads-") as directory:
        root = Path(directory)
        stdlib = root / "empty-stdlib"
        stdlib.mkdir()
        env = dict(os.environ, PHOS_STDLIB=str(stdlib), PHOS_HOME=str(root / "setup"))
        _, version, _ = run([compiler, "--version"], root, env, timeout)
        rustc = rustc_identity(root, env, timeout)
        for name in names:
            case = cases[name]
            run([compiler, "init", name], root, env, timeout)
            app = root / name
            if case.packages:
                run([compiler, "mod", "get", ROOT], app, env, timeout)
            manifest = app / "phos.toml"
            deps = tomllib.loads(manifest.read_text(encoding="utf-8")).get("deps", {})
            expected_deps = {"phos_libs"} if case.packages else set()
            if set(deps) != expected_deps or any(
                set(dep) != {"path"} or (app / dep["path"]).resolve() != ROOT.resolve()
                for dep in deps.values()
            ):
                raise ValueError(f"{name}: expected only the shared local library when needed")
            source = app / "main.phos"
            source.write_text(case.source, encoding="utf-8")
            manifest_hash = digest(manifest.read_bytes())
            source_hash = digest(source.read_bytes())
            for profile in ("dev", "prod"):
                for state in ("cold", "warm", "clean"):
                    cache = root / f"{name}-{profile}-{'clean' if state == 'clean' else 'shared'}"
                    artifact = root / f"program-{name}-{profile}-{state}"
                    sample_env = dict(env, PHOS_HOME=str(cache))
                    build_ns, _, _ = run([compiler, "build", "main.phos", "-p", profile, "-o", artifact],
                                         app, sample_env, timeout)
                    run_ns, output, error = run([artifact], app, sample_env, timeout)
                    if error:
                        raise ValueError(f"unexpected program stderr for {name}: {error!r}")
                    values = validate_output(output, case.expected)
                    if (source_hash != digest(source.read_bytes())
                            or manifest_hash != digest(manifest.read_bytes())):
                        raise ValueError("consumer source or manifest changed")
                    rows.append({"group": name, "profile": profile, "state": state,
                                 "build_ns": build_ns, "program_ns": run_ns, "values": values,
                                 "source_sha256": source_hash, "manifest_sha256": manifest_hash})
        if (compiler_hash != digest(compiler.read_bytes())
                or harness_hash != digest(Path(__file__).read_bytes())
                or rustc != rustc_identity(root, env, timeout)
                or identities != {name: package_identity(name) for name in all_packages}):
            raise ValueError("compiler, toolchain, harness or selected package source changed")
    result = {"compiler_version": version.decode("utf-8").strip(), "compiler_sha256": compiler_hash,
              "rustc": rustc, "harness_sha256": harness_hash,
              "platform": {"os": platform.system(), "arch": platform.machine(), "python": platform.python_version()},
              "fixture_bytes_sha256": digest(bytes(A)), "packages": identities, "rows": rows}
    with report.open("x", encoding="utf-8") as file:
        json.dump(result, file, ensure_ascii=False, indent=2)
        file.write("\n")
    return result

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--group", choices=workloads(), action="append")
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args()
    if args.timeout <= 0 or args.report.exists():
        parser.error("timeout must be positive and report must not exist")
    names = args.group or list(workloads())
    if len(set(names)) != len(names):
        parser.error("duplicate group")
    result = measure(args.compiler.resolve(strict=True), names, args.report, args.timeout)
    print(f"{len(result['rows'])} valid samples")

if __name__ == "__main__":
    main()
