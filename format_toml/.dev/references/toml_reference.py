"""Cross-check the shared grammar with tomllib and TOML 1.0 separately.
python3 format_toml/.dev/references/toml_reference.py PHOS [toml-test/tests]
"""
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import tomllib

def vectors(root):
    """Selected toml-test 96fd088448ec vectors. Keep CRLF and original bytes."""
    manifest = (root / "files-toml-1.0.0").read_text().splitlines()
    expected = {
        "valid/string/basic-escape-01": ["1", r'test "\"one\"" 11 18 2', "Ok(())"],
        "valid/string/raw-empty": ["1", "empty '' 0 8 1", "Ok(())"],
        "invalid/string/basic-byte-escapes": ["Err(InvalidEscape(10, 1))"],
        "invalid/string/basic-unknown-escape": ["Err(InvalidEscape(5, 1))"],
        "invalid/string/basic-out-of-range-unicode-escape-01": ["Err(InvalidEscape(5, 1))"],
        "invalid/key/duplicate-keys-01": ["Err(DuplicateKey(13, 2))"],
    }
    for name, lines in expected.items():
        path = name + ".toml"
        assert path in manifest, path
        yield (root / path).read_bytes().decode(), lines

def points(s):
    return [ord(c) for c in s]

def cases():
    rng = random.Random(20261228)
    raw_values = [
        '""', "''", '"hello # value"', "'backslash \\q # literal'",
        r'"\b\t\n\f\r\"\\\u0041\U0001F600"', '"é😀"',
        "'tab\tinside'", r'"\u0000\uD7FF\uE000\U0010FFFF"',
        r'"\u007F"', "'single \"quote\"'",
    ]
    outputs = []
    for i in range(64):
        records = []
        chunks = []
        for j in range(1 + i % 5):
            if rng.randrange(2):
                chunks.append('# comment 😀' + rng.choice(['\n','\r\n']))
            key = f'k_{i}-{j}'
            value = raw_values[rng.randrange(len(raw_values))]
            indent = rng.choice(['',' ','\t'])
            line = indent + key + rng.choice(['=',' = ','\t=\t']) + value
            if rng.randrange(2):
                line += " # tail"
            chunks.append(line + rng.choice(['\n','\r\n']))
            records.append((key,value))
        document = ''.join(chunks)
        if i % 2:
            document = document.rstrip('\r\n')
        # Independent reference checks entire accepted document and each
        # individual raw lexeme, not only our decorated source offsets.
        parsed = tomllib.loads(document)
        assert list(parsed) == [key for key, _ in records]
        assert parsed == {key: tomllib.loads('v='+raw)['v'] for key,raw in records}
        byte_source = document.encode()
        cursor = 0
        lines = [str(len(records))]
        for key,raw in records:
            key_at = byte_source.index(key.encode(), cursor)
            value_at = byte_source.index(raw.encode(), key_at+len(key))
            line = byte_source[:key_at].count(b'\n')+1
            lines.append(f'{key} {raw} {key_at} {value_at} {line}')
            cursor=value_at+len(raw.encode())
        lines.append('Ok(())')
        outputs.append((document,lines))
    return outputs

def main():
    cli=Path(sys.argv[1]).resolve()
    valid=cases()
    # Later tomllib versions accept TOML 1.1 escapes. Never use them as
    # the oracle for the 1.0-only part of Legacy's contract.
    strict = [(s, ["Err(InvalidEscape(3, 1))"]) for s in (r'a="\e"', r'a="\x41"')]
    if len(sys.argv) > 2:
        strict.extend(vectors(Path(sys.argv[2])))
    print("tomllib from Python", sys.version.split()[0])
    invalid=[
        ("a='x'\na='y'","DuplicateKey(6, 2)"),
        (r'a="\q"',"InvalidEscape(3, 1)"),
        (r'a="\uD800"',"InvalidEscape(3, 1)"),
        (r'a="\U00110000"',"InvalidEscape(3, 1)"),
        ("a='x' b='y'","TrailingText(6, 1)"),
        ("#bad\x7f","InvalidCharacter(4, 1)"),
    ]
    unsupported=[("[table]\na='x'","UnsupportedSyntax(0, 1)"),
                 ('"quoted"="x"',"UnsupportedSyntax(0, 1)"),
                 ("a.b='x'","UnsupportedSyntax(1, 1)"),
                 ("a=42","UnsupportedSyntax(2, 1)"),
                 ("a='''x'''","UnsupportedSyntax(2, 1)"),
                 ("a=['x']","UnsupportedSyntax(2, 1)")]
    for text,_ in invalid:
        try: tomllib.loads(text)
        except tomllib.TOMLDecodeError: pass
        else: raise AssertionError(text)
    for text,_ in unsupported:
        assert tomllib.loads(text) # valid TOML; intentionally unsupported here
    with tempfile.TemporaryDirectory(prefix="legacy-toml-ref-") as d:
        root=Path(d)
        (root/"phos.toml").write_text('name = "toml_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["format_toml", "text_string"]:
            subprocess.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        source=['import "format_toml" as toml\nimport "text_string" as text',"","def check(points List[Int]) -> Result[None,toml:TomlErr]:",
                "    rows := toml:parse_strings(text:encode(points),1048576,4096)?",
                "    print(len(rows))","    for row in rows:",
                "        print(row.key,row.raw_value,row.key_offset,row.value_offset,row.line)",
                "    return Ok(None)","","def main():"]
        expected=[]
        for text,lines in valid + strict:
            source.append(f"    print(check({points(text)}))")
            expected.extend(lines)
        for text,error in invalid+unsupported:
            source.append(f"    print(toml:parse_strings(text:encode({points(text)}),1048576,4096))")
            expected.append(f"Err({error})")
        (root/"main.phos").write_text('\n'.join(source)+'\n')
        env=dict(os.environ,PHOS_HOME=str(root/"cache"));env.pop("PHOS_STDLIB",None)
        for profile in ("dev","prod"):
            out=subprocess.run([cli,"run","main.phos","-p",profile],cwd=root,env=env,capture_output=True,check=True)
            assert not out.stderr, out.stderr
            assert out.stdout == ('\n'.join(expected)+'\n').encode(), profile
            print(f"{profile}: tomllib overlap {len(valid)} valid, {len(invalid)} invalid, "
                  f"{len(unsupported)} valid-but-unsupported. Separate TOML 1.0 cases {len(strict)}")
if __name__=="__main__":
    main()
