"""Generate paired Legacy and Go workloads. No measurements without --measure."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
COUNTER = HERE.parent / "text_diff" / "allocations.rs"
# name, operation, pattern, repeated unit, copies, expected token count or first span
# All/split/replace validate every result against the unit construction below.
CASES = [
    ("compile", "compile", "(?:ab|ä)+", "", 0, 7),
    ("empty", "all", "", "", 0, None),
    ("empty_utf8", "all", "", "ä😀", 512, None),
    ("count", "find", "(?:(?:ab){1,2}c){2}", "ababc", 2, (0, 10)),
    ("split", "split", ",", "ä,", 1024, None),
    ("replace", "replace", ",", "ä,", 1024, None),
]
for size in (32, 1024, 65536):
    for name, pattern, unit, hit in [
        ("flat", "b", "a", None),
        ("star_miss", "a*b", "a", None),
        ("plus_miss", "a+b", "a", None),
        ("long", "a+", "a", (0, size)),
        ("lazy", "a+?", "a", (0, 1)),
        ("group", "(?:ab|ä)+", "abä", (0, size * 4)),
    ]:
        CASES.append((f"{name}_{size}", "find", pattern, unit, size, hit))


def quote(value):
    return json.dumps(value, ensure_ascii=False)


def operation(case, go):
    """Check all spans, pieces or replacement bytes in the measured loop."""
    _, op, _, _, _, expected = case
    if op == "compile":
        return ('compiled := regexp.MustCompile(pattern)\nvalid = compiled.String() == pattern'
                if go else f'compiled := regex:compile(pattern,4096)?\nvalid = len(compiled.atoms) == {expected}')
    if op == "find":
        if go:
            check = 'hit == nil' if expected is None else (
                f'len(hit) == 2 && hit[0] == {expected[0]} && hit[1] == {expected[1]}')
            return 'hit := compiled.FindStringIndex(source)\nvalid = ' + check
        if expected is None:
            return 'hit := regex:find(compiled,source,0,1048576,16777216)?\nvalid = hit == None'
        return f"""hit := regex:find(compiled,source,0,1048576,16777216)?
match hit!take:
    Some(span):
        valid = span.begin == {expected[0]} and span.end == {expected[1]}
    None:
        valid = false"""
    if op == "replace":
        return ('valid = compiled.ReplaceAllLiteralString(source,replacement) == expected'
                if go else 'output := regex:replace_all_literal(compiled,source,replacement,1048576,16777216,4096,1048576)?\nvalid = output == expected')
    if op == "split":
        if go:
            return """parts := compiled.Split(source,-1)
valid = len(parts) == copies+1
for index, part := range parts {
    if index == copies { valid = valid && part == "" } else { valid = valid && part == piece }
}"""
        return """parts := regex:split(compiled,source,1048576,16777216,4096,1048576)?
valid = len(parts) == copies + 1
for index in 0..len(parts):
    if index == copies:
        valid = valid and parts[index] == empty
    else:
        valid = valid and parts[index] == piece"""
    # Empty pattern on (ä😀)* visits byte boundaries 0,2,6,8,...,6*n.
    if go:
        return """hits := compiled.FindAllStringIndex(source,-1)
valid = len(hits) == 2*copies+1
for index, span := range hits {
    offset := (index/2)*6 + (index%2)*2
    valid = valid && span[0] == offset && span[1] == offset
}"""
    return """hits := regex:find_all(compiled,source,0,1048576,16777216,4096)?
valid = len(hits) == 2 * copies + 1
for index in 0..len(hits):
    offset := (index // 2) * 6 + (index % 2) * 2
    valid = valid and hits[index].begin == offset and hits[index].end == offset"""


def indent(code, spaces):
    return "\n".join(" " * spaces + line for line in code.splitlines())


def legacy_source(rounds, mode):
    code = ['import core', 'import text', 'import regex']
    if mode == "alloc":
        code.append('''def!rs probe(done Bool):
    extern "./allocations.rs"
    rs(done) { allocations::probe(done) }''')
    if mode == "time":
        code.append('''def!rs tick() -> Int:
    return rs() -> Int {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as i64
    }''')
    code.append('''def main() -> Result[None, regex:RegexErr]:
    name := text:from_utf8(core:argument_bytes(0)) || ""''')
    for case in CASES:
        name, op, pattern, unit, copies, _ = case
        lines = [f'pattern := {quote(pattern)}', 'valid := true']
        if op != "compile":
            lines += [f'copies := {copies}', f'source := text:repeat({quote(unit)},copies) || ""',
                      f'if text:byte_len(source) != {len(unit.encode()) * copies}:', '    return None',
                      'compiled := regex:compile(pattern,4096)?']
        if op == "replace":
            lines += ['replacement := "$1"', 'expected := text:repeat("ä$1",copies) || ""']
        if op == "split":
            lines += ['piece := "ä"', 'empty := ""']
        if mode == "alloc":
            lines.append("probe(false)")
        if mode == "time":
            lines.append("start := tick()")
        lines += [f'for iteration in 0..{rounds}:', indent(operation(case, False), 4),
                  '    if not valid:', '        break']
        if mode == "alloc":
            lines.append("probe(true)")
        if mode == "time":
            lines.append('print(tick() - start)')
        lines += ['print(valid)', 'return None']
        code += [f'    if name == {quote(name)}:', indent("\n".join(lines), 8)]
    return "\n".join(code + ["    return None", ""])


def go_source(rounds, mode):
    imports = ['"fmt"', '"os"', '"regexp"', '"strings"']
    if mode == "alloc":
        imports.append('"runtime"')
    if mode == "time":
        imports.append('"time"')
    code = ['package main', 'import (' + ';'.join(imports) + ')',
            'func main() {', 'valid := true', 'switch os.Args[1] {']
    for case in CASES:
        name, op, pattern, unit, copies, _ = case
        code += [f'case {quote(name)}:', f'pattern := {quote(pattern)}']
        if op != "compile":
            code += [f'copies := {copies}', f'source := strings.Repeat({quote(unit)},copies)',
                     'compiled := regexp.MustCompile(pattern)']
        if op == "replace":
            code += ['replacement := "$1"', 'expected := strings.Repeat("ä$1",copies)']
        if op == "split":
            code.append('piece := "ä"')
        if mode == "alloc":
            code += ['var before, after runtime.MemStats', 'runtime.ReadMemStats(&before)']
        if mode == "time":
            code.append('start := time.Now()')
        code += [f'for iteration := 0; iteration < {rounds}; iteration++ {{',
                 operation(case, True), 'if !valid { break }', '}']
        if mode == "alloc":
            code += ['runtime.ReadMemStats(&after)',
                     'fmt.Fprintln(os.Stderr,after.Mallocs-before.Mallocs,after.TotalAlloc-before.TotalAlloc)']
        if mode == "time":
            code.append('fmt.Println(time.Since(start).Nanoseconds())')
    return "\n".join(code + ['default: panic("case")', '}', 'fmt.Println(valid)', '}', ''])


def sample(binary, name, mode, env):
    # wait4 reports the peak for this child only, including setup and runtime.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        with subprocess.Popen([binary, name], stdout=out, stderr=err, env=env) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        err.seek(0)
        values, diagnostics = out.read().split(), err.read().split()
    if child.returncode or values[-1:] != [b'true'] or len(values) != 1 + (mode == 'time') or len(diagnostics) != 2 * (mode == 'alloc'):
        raise RuntimeError((binary, name, values, diagnostics))
    if mode == 'check':
        return {}
    result = {'peak_rss_bytes': usage.ru_maxrss * (1 if platform.system() == 'Darwin' else 1024)}
    if mode == 'time':
        result['ns'] = int(values[0])
    else:
        result['allocations'], result['bytes'] = map(int, diagnostics)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy', required=True, type=Path)
    parser.add_argument('--measure', type=Path, help='write raw samples and spread as JSON')
    parser.add_argument('--rounds', type=int, default=20)
    parser.add_argument('--repeats', type=int, default=7)
    parser.add_argument('--case', action='append', choices=[case[0] for case in CASES])
    args = parser.parse_args()
    if args.rounds < 1 or args.repeats < 2:
        parser.error('positive rounds and at least two repeats required')
    binary = args.legacy.resolve()
    names = args.case or [case[0] for case in CASES]
    env = dict(os.environ, GOPROXY='off', GOTOOLCHAIN='local', GOMAXPROCS='1')
    env.pop('LEGACY_STDLIB', None)

    def info(*cmd):
        return subprocess.check_output(cmd, cwd=ROOT, env=env, text=True).strip()

    cpu = (info('sysctl', '-n', 'machdep.cpu.brand_string') if platform.system() == 'Darwin'
           else next((line for line in Path('/proc/cpuinfo').read_text().splitlines()
                      if line.startswith(('model name', 'Hardware'))), platform.machine()))
    report = dict(fixture_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  counter_sha256=hashlib.sha256(COUNTER.read_bytes()).hexdigest(), cpu=cpu, platform=platform.platform(), rust=info('rustc', '--version'),
                  go=info('go', 'version'), cli=info(binary, '--version'),
                  head=info('git', 'rev-parse', 'HEAD'), rounds=args.rounds,
                  cli_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                  cases=[case[:5] for case in CASES if case[0] in names], samples=[], spread={})
    if args.measure and ('git ' + report['head'][:12]) not in report['cli']:
        parser.error('CLI and checkout revision must match for measurement')
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        env['LEGACY_CACHE'] = str(work / 'cache')
        (work / 'legacy.toml').write_text('name = "regex_frontier"\n')
        (work / 'allocations.rs').write_bytes(COUNTER.read_bytes())
        for mode in (['check', 'time', 'alloc'] if args.measure else ['check']):
            rounds = 1 if mode == 'check' else args.rounds
            (work / 'main.hl').write_text(legacy_source(rounds, mode))
            (work / 'main.go').write_text(go_source(rounds, mode))
            for profile in ('dev', 'prod'):
                subprocess.run([binary, 'build', 'main.hl', '-p', profile, '-o', str(work / profile)],
                               check=True, cwd=work, env=env)
            subprocess.run(['go', 'build', '-o', 'reference', 'main.go'], check=True, cwd=work, env=env)
            if mode == 'alloc':
                for profile in ('dev', 'prod', 'reference'):
                    control = sample(work / profile, 'compile', mode, env)
                    if min(control['allocations'], control['bytes']) <= 0:
                        raise RuntimeError(('allocation control', profile, control))
            for name in names:
                order = ['dev', 'prod', 'reference']
                for index in range(1 if mode == 'check' else args.repeats + 1):
                    for profile in order:
                        values = sample(work / profile, name, mode, env)
                        report['samples'].append(dict(mode=mode, case=name, profile=profile,
                                                      index=index, **values))
                    order = order[1:] + order[:1]
                for profile in order:
                    rows = [s for s in report['samples'] if s['mode'] == mode and s['case'] == name
                            and s['profile'] == profile and s['index'] > 0]
                    for key in values:
                        data = [s[key] for s in rows]
                        report['spread'][f'{mode}/{name}/{profile}/{key}'] = dict(
                            low=min(data), median=statistics.median(data), high=max(data),
                            stdev=statistics.stdev(data))
                if args.measure:
                    args.measure.write_text(json.dumps(report, indent=2, ensure_ascii=False) + '\n')
            print(mode, len(names), 'cases per implementation')


if __name__ == '__main__':
    main()
