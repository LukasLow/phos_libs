"""Compare actual CLI pure deadline operations against Python exact integers."""
import argparse
import os
from pathlib import Path
import random
import subprocess
import tempfile

MIN = -(1 << 63)
MAX = (1 << 63) - 1


def literal(value):
    return "-9223372036854775807 - 1" if value == MIN else str(value)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--compiler", required=True, type=Path)
    compiler = parser.parse_args().compiler.resolve()
    rng = random.Random(26)
    pairs = [(a, b) for a in (MIN, MIN + 1, -1, 0, 1, MAX - 1, MAX)
             for b in (MIN, MIN + 1, -1, 0, 1, MAX - 1, MAX)]
    pairs += [(rng.randint(MIN, MAX), rng.randint(MIN, MAX)) for _ in range(64)]
    source = ["""import "time_clock" as time
import "time_duration" as duration
import "time_deadline" as deadline
from "time_deadline" import Limit
def show_limit(result Result[deadline:Deadline, deadline:DeadlineErr]):
    match result:
        Ok(limit): print(limit.expires_at.nanoseconds)
        Err(error): print(error)
def show_rest(result Result[duration:Duration, deadline:DeadlineErr]):
    match result:
        Ok(span): print(span.nanoseconds)
        Err(error): print(error)
def show_plan(first deadline:Deadline, second time:Instant) -> Result[None, deadline:DeadlineErr]:
    parent := deadline:Limit.Finite(deadline:at(first.expires_at))
    child := deadline:Limit.Finite(deadline:at(second))
    limit deadline:Limit := deadline:min(parent, child)?
    match limit:
        Limit.Finite(bound): print(bound.expires_at.nanoseconds)
        Limit.Unlimited: print("unlimited")
    print(deadline:wait_at(parent, second, duration:Unit.Millisecond, deadline:Event.Pending))
    return Ok(None)
def main() -> Result[None, deadline:DeadlineErr]:"""]
    expected = []
    for index, (left, right) in enumerate(pairs):
        source += [
            f"    left_{index} I64 := {literal(left)}",
            f"    right_{index} I64 := {literal(right)}",
            f"    sample_{index} := time:Instant(left_{index}, 23)",
            f"    other_{index} := time:Instant(right_{index}, 23)",
            f"    show_limit(deadline:after_at(sample_{index}, duration:Duration(right_{index})))",
            f"    limit_{index} := deadline:at(sample_{index})",
            f"    show_rest(deadline:remaining_at(limit_{index}, other_{index}))",
            f"    print(deadline:expired_at(limit_{index}, other_{index}))",
            f"    show_plan(limit_{index}, other_{index})?",
        ]
        rest = max(0, left - right)
        expected += [
            "NegativeTimeout" if right < 0 else
            (str(left + right) if MIN <= left + right <= MAX else "Overflow"),
            str(rest) if rest <= MAX else "Overflow",
            "Ok(true)" if right >= left else "Ok(false)",
            str(min(left, right)),
            "Err(Overflow)" if rest > MAX else "Ok(Timeout)" if not rest else
            f"Ok(ForUnits({(rest + 999_999) // 1_000_000}))",
        ]
    source.append("    return Ok(None)")
    with tempfile.TemporaryDirectory(prefix="deadline-reference-") as directory:
        root = Path(directory)
        (root / "phos.toml").write_text('name = "deadline_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["time_clock", "time_duration", "time_deadline"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        (root / "main.phos").write_text("\n".join(source) + "\n")
        env = dict(os.environ, PHOS_HOME=str(root / "cache"))
        env.pop("PHOS_STDLIB", None)
        for profile in ("dev", "prod"):
            output = subprocess.run([compiler, "run", "main.phos", "-p", profile],
                                    cwd=root, env=env, text=True, capture_output=True)
            if output.returncode or output.stderr:
                raise SystemExit(f"{profile}: exit {output.returncode}, stderr: {output.stderr}")
            actual = output.stdout.splitlines()
            if len(actual) != len(expected):
                raise SystemExit(f"{profile}: expected {len(expected)} lines, got {len(actual)}")
            for line, (got, want) in enumerate(zip(actual, expected), start=1):
                if got != want:
                    raise SystemExit(f"{profile}: line {line}: expected {want!r}, got {got!r}")
            print(f"{profile}: {len(pairs)} exact coordinate pairs, {len(expected)} results PASS")


if __name__ == "__main__":
    main()
