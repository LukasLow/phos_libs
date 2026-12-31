#!/bin/sh
# Usage: from source root, provide LEGACY_BIN (absolute or relative) and Go on PATH.
# This is optional independent reference evidence, not a build dependency.
set -eu
: "${LEGACY_BIN:?provide built legacy binary}"
export LEGACY_BIN="$(realpath "$LEGACY_BIN")"
export LEGACY_STDLIB="$(realpath stdlib)"
export GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off GOMAXPROCS=2 GOFLAGS="-p=2"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"
cat > oracle.go <<'GO'
package main
import("encoding/json";"os";"regexp")
type Case struct { Pattern, Text string; Start int }
func main(){ var cases []Case; if err:=json.NewDecoder(os.Stdin).Decode(&cases);err!=nil{panic(err)}; out:=make([][]int,0,len(cases)); for _,c:=range cases{r,err:=regexp.Compile(c.Pattern);if err!=nil{panic(err)};m:=r.FindStringIndex(c.Text[c.Start:]);if m!=nil{m[0]+=c.Start;m[1]+=c.Start};out=append(out,m)};if err:=json.NewEncoder(os.Stdout).Encode(out);err!=nil{panic(err)}}
GO
go build -o oracle oracle.go
cat > check.py <<'PY'
import os, json, re, subprocess
from pathlib import Path
patterns = ["", "a", ".", "..", "ä.", r"\\.", r"\.", r"\n", r"\r\t", "😀é", "é.", "aaa"]
# Same ordinary fixture family and an independent scalar-class complement.
patterns += ["[^a]", "[^a-c]", "[^ä😀]", r"[^\n]", r"[^\^]", "[^a][b-c]", "[^a]|a", "[^.]"]
texts = ["", "a", "ba", "ä😀", "\r\n\t.", "\\x\n", "é😀é", "aaa\n", "zzz", "aaaaaaa", "中😀é", "\r\n😀"]
cases=[]; expected=[]; source=["import text","import regex", "", "def main() -> Result[None, regex:RegexErr]:"]
literal=lambda s:json.dumps(s,ensure_ascii=False)
for pi,pat in enumerate(patterns):
    source.append(f"    p{pi} := regex:compile({literal(pat)},4096)?")
    for value in texts:
        for index in range(len(value)+1):
            start=len(value[:index].encode())
            case={"Pattern":pat,"Text":value,"Start":start}
            cases.append(case)
            hit=re.search(pat,value[index:])
            if hit is None: expected.append(None)
            else: expected.append([len(value[:index+hit.start()].encode()),len(value[:index+hit.end()].encode())])
            source.append(f"    print(regex:find(p{pi},{literal(value)},{start},1048576,10000))")
# Separate ordinary ASCII-digit cases; all historical generated rows stay unchanged.
for pi,pat in enumerate((r"\d",r"\d\d",r"ä\d",r"\d|a")):
    pname=f"digit{pi}"
    source.append(f"    {pname} := regex:compile({literal(pat)},4096)?")
    for value in ("A5","ä7😀١","12 and ٣","７", ""):
        for index in range(len(value)+1):
            start=len(value[:index].encode())
            cases.append({"Pattern":pat,"Text":value,"Start":start})
            hit=re.search(pat,value[index:],re.ASCII)
            expected.append(None if hit is None else [len(value[:index+hit.start()].encode()),len(value[:index+hit.end()].encode())])
            source.append(f"    print(regex:find({pname},{literal(value)},{start},1048576,10000))")
# Separate ordinary ASCII word/space cases. Python uses explicit classes:
# re.ASCII's whitespace also includes vertical tab, unlike Go/RE2.
for pi,pat in enumerate((r"\w",r"\w\w",r"ä\w",r"\w|a",r"\s",r"\w\s",r"\s\w",r"\s|x")):
    pname=f"wordspace{pi}"
    source.append(f"    {pname} := regex:compile({literal(pat)},4096)?")
    python_pat=pat.replace(r"\w",r"[A-Za-z0-9_]").replace(r"\s",r"[\t\n\f\r ]")
    for value in ("A_7","äA_😀","A B\tC","Grün\n","a\r b"," ä",""):
        for index in range(len(value)+1):
            start=len(value[:index].encode())
            cases.append({"Pattern":pat,"Text":value,"Start":start})
            hit=re.search(python_pat,value[index:])
            expected.append(None if hit is None else [len(value[:index+hit.start()].encode()),len(value[:index+hit.end()].encode())])
            source.append(f"    print(regex:find({pname},{literal(value)},{start},1048576,10000))")
# Grouped ordinary examples; absolute anchors only use start=0 in the
# suffix-slicing Go adapter. Existing explicit Legacy controls cover ^ at start>0.
grouped_cases = [
    ("pre(?:cat|dog)post", "😀predogpost", False),
    ("(?:a|ab)c", "zabc", False),
    ("(?s:.)", "\n😀", False),
    ("(?s:..)", "\n😀", False),
    ("(?s:.(?-s:.).)", "\nA\n", False),
    ("(?s:.(?-s:.)).", "\nAB", False),
    ("(?s:.)(?:.)", "\n\n", False),
    ("(?s:(?-s:.)(?:.))", "A\n", False),
    ("(?s:(?:.))", "\n", False),
    ("(?s:(?-s:(?s:.)))", "\n", False),
    ("(?-s:.)", "\nA", False),
    ("(?s:[.])", "\n.", False),
    ("(?s:.+?)", "\n😀x", False),
    ("(?s:.*?x)", "\n😀x", False),
    ("(?s:.{2})", "\n😀x", False),
    ("(?s:.{1,2}?)", "\n😀x", False),
    ("(?s:.)+", "\n😀", False),
    ("(?:ab|a)", "ab", False),
    ("(?:a|ab)", "ab", False),
    ("(?:red|blue)-(?:A|B)", "xblue-B", False),
    ("(?:tea|(?:hot|cold) water)", "cold water", False),
    ("cat|(?:do|dog)g", "dog", False),
    ("^(?:cat|dog)$", "dog", True),
    ("(?:ä.)", "Xä😀", False),
    (r"(?:[a-c]|\d)ä", "x😀7ä", False),
    ("(?:[^x]|x)z", "äz", False),
    ("(?:^|$)", "ä", True),
    ("(?:cat|dog)", "cat, dog, cat", False),
]
for pi,(pat,value,anchored) in enumerate(grouped_cases):
    name=f"group{pi}"
    source.append(f"    {name} := regex:compile({literal(pat)},4096)?")
    for index in ([0] if anchored else range(len(value)+1)):
        start=len(value[:index].encode())
        cases.append({"Pattern":pat,"Text":value,"Start":start})
        hit=re.search(pat,value[index:],re.ASCII)
        expected.append(None if hit is None else [
            len(value[:index+hit.start()].encode()),
            len(value[:index+hit.end()].encode())])
        source.append(f"    print(regex:find({name},{literal(value)},{start},1048576,10000))")

# Complement cases use ASCII digit/word and explicit Go/RE2 whitespace:
# Python re.ASCII treats VT as whitespace, while Go/RE2 does not.
complements = [
    (r"\D","7ä٣"), (r"\W","A_9😀é"), (r"\S"," \t\n\v\f\r\u00a0"),
    (r"\D\d","A1 ä7"), (r"\W\w","éA 🙂_"), (r"\S\s","a b\t"),
    (r"(?:\D|\d)\W\S","7🙂ä"), (r"(?:\W|_)(?:\S|\s)","é\t"),
    (r"\D",""), (r"\W",""), (r"\S",""),
]
for pi,(pat,value) in enumerate(complements):
    name=f"complement{pi}"
    source.append(f"    {name} := regex:compile({literal(pat)},4096)?")
    python_pat=pat.replace(r"\S",r"[^\t\n\f\r ]").replace(r"\s",r"[\t\n\f\r ]")
    for index in range(len(value)+1):
        start=len(value[:index].encode())
        cases.append({"Pattern":pat,"Text":value,"Start":start})
        hit=re.search(python_pat,value[index:],re.ASCII)
        expected.append(None if hit is None else [
            len(value[:index+hit.start()].encode()),
            len(value[:index+hit.end()].encode())])
        # Legacy source cannot require arbitrary JSON escape spelling.
        # Existing fixture generator's literal() uses json.dumps; VT/FF are
        # materialized as byte lists through text:from_utf8 instead if needed.
        if "\v" in value or "\f" in value:
            # One ordinary actual UTF-8 byte list, not a new pattern escape.
            byte_name=f"complement_text{pi}_{index}"
            source.append(f"    {byte_name}_raw List[U8] := {list(value.encode())}")
            source.append(f'    {byte_name} := text:from_utf8({byte_name}_raw) || ""')
            source.append(f"    print(regex:find({name},{byte_name},{start},1048576,10000))")
        else:
            source.append(f"    print(regex:find({name},{literal(value)},{start},1048576,10000))")

optional_cases = [
    ("colou?r","color colour",False),
    ("a?ab","ab",False),
    ("a?a","aa",False),
    ("(?:cat|dog)? nap","😀 nap dog nap",False),
    ("(?:a|ab)?c","zabc",False),
    ("(?:red|blue)?-(?:A|B)?","-B blue-A",False),
    ("(?:tea|(?:hot|cold) water)? break","cold water break",False),
    ("[ä😀]?x","😀x x",False),
    ("[^x]?x","äx",False),
    (".?x","äx",False),
    (r"\D?\d","7 ä7",False),
    (r"\w?\W","! A!",False),
    ("(?:^)?a","ba",True),
    ("a?","ä",False),
    ("^a?$","",True),
    (r"\?","x?y",False),
    ("a??a","aa",False),
    ("colou??r","color colour",False),
    ("[ä😀]??x","😀x x",False),
    (r"\d??Z","Ä 7Z",False),
    ("(?:a|ab)??c","abc c",False),
    ("(?:(?:a??)b)??c","abc bc",False),
    ("(?:^|$)??a","ba",True),
    ("a??b+?","abb",False),
]
for pi,(pat,value,anchored) in enumerate(optional_cases):
    name=f"optional{pi}"
    source.append(f"    {name} := regex:compile({literal(pat)},4096)?")
    for index in ([0] if anchored else range(len(value)+1)):
        start=len(value[:index].encode())
        cases.append({"Pattern":pat,"Text":value,"Start":start})
        hit=re.search(pat,value[index:],re.ASCII)
        expected.append(None if hit is None else [
            len(value[:index+hit.start()].encode()),
            len(value[:index+hit.end()].encode())])
        source.append(f"    print(regex:find({name},{literal(value)},{start},1048576,10000))")

# Ordinary one-or-more consuming atoms. The long record is anchored so
# only the complete text at start zero is checked, not every suffix.
plus_cases = [
    ("a+","baaa!",False),
    ("a+ab","aaab",False),
    ("[ä😀]+x","zä😀äx",False),
    ("[^x]+x","äbx",False),
    (".+x","ä😀x",False),
    (r"\w+","Ä Room7",False),
    (r"\d+","Room 12, 3",False),
    ("(?:red+|blue)-A","redd-A",False),
    ("^a+$","aa",True),
    ("^a+$","",True),
    ("^a+$","a"*96,True),
    (r"\+","a+b",False),
    ("(?:ab|cd)+","zabcdab",False),
    ("(?:ab){2}","zabab",False),
    ("(?:ab|cd){1,2}","abcdab",False),
    ("(?:ab|cd){1,2}?","abcdab",False),
    ("(?:ab|cd){1,2}?x","abcdx",False),
    ("(?:äb){1,}","zäbäb",False),
    ("(?:äb){1,}?","äbäb",False),
    ("(?:ab){0}","ab",False),
    ("(?:ab){0,}?","ab",False),
    ("(?:(?:ab){1,2}c){2}","abcababc",False),
    ("(?:a{1,2}b){2}","aabab",False),
    ("(?:a|aa){2}b","aaab",False),
    ("(?:(?:ab)+c){2}","ababcabc",False),
    ("(?:(?:ab){1,2}?c){2}","abcababc",False),
    ("(?s:.){2}","\n😀x",False),
    ("(?:ab|cd)*","abcdx",False),
    ("(?:ab|cd)+?","abcdab",False),
    ("(?:ab|cd)*?","abcdab",False),
    ("(?:ab|cd)*?x","abcdx",False),
    ("(?:(?:ä|😀)b)+","zäb😀b",False),
    ("(?:a?b)+","abb",False),
    ("(?:a{0,2}b)+","aabb",False),
    ("(?:a{1,2})+","aaa",False),
    ("(?:(?:ab)+c)+","ababcabc",False),
    ("(?:^a|b)+","ab",True),
    ("ä{2}","zäää",False),
    ("a{1,3}","aaaa",False),
    ("a{1,3}?b","aab",False),
    ("a{1,3}ab","aaab",False),
    ("[ä😀]{2,}","zä😀ä",False),
    ("[ä😀]{1,}?","ä😀",False),
    (r"\d{2}","Ä 12",False),
    (".{1,2}","😀x!",False),
    ("(?:a{2}|b{2})c","bbc",False),
    ("a{1,2}a{2}","aaaa",False),
    ("a{0}","aä",False),
    ("a{0,}?","aä",False),
    ("ä+?","zää",False),
    ("[ab]+?b","aabb",False),
    (".+?","😀x",False),
    (r"\d+?","Room 12",False),
    ("(?:a+?|ab)","ab",False),
    ("^a+?$","aa",True),
]
for pi,(pat,value,anchored) in enumerate(plus_cases):
    name=f"plus{pi}"
    source.append(f"    {name} := regex:compile({literal(pat)},4096)?")
    for index in ([0] if anchored else range(len(value)+1)):
        start=len(value[:index].encode())
        cases.append({"Pattern":pat,"Text":value,"Start":start})
        hit=re.search(pat,value[index:],re.ASCII)
        expected.append(None if hit is None else [
            len(value[:index+hit.start()].encode()),
            len(value[:index+hit.end()].encode())])
        source.append(f"    print(regex:find({name},{literal(value)},{start},1048576,10000))")

# Ordinary zero-or-more. One-hit references share the same greedy semantics.
# Legacy's explicit adjacent empty-hit policy in find_all is tested separately.
star_cases = [
    ("a*","baaa",False),
    ("a*ab","aaab",False),
    ("a*ab","ab",False),
    ("[ä😀]*x","zä😀x",False),
    ("[^x]*x","äbx",False),
    (".*x","ä😀x",False),
    (r"\w*Z","Ä RoomZ",False),
    ("(?:red*|blue)-A","re-A redd-A",False),
    ("^a*$","aa",True),
    ("^a*$","",True),
    ("^a*$","a"*96,True),
    (r"\*","a*b",False),
    ("a*?","aä",False),
    ("[ab]*?b","aabb",False),
    (".*?x","😀x",False),
    (r"\d*?Z","Ä 12Z",False),
    ("(?:a*?|ab)","ab",False),
    ("^a*?$","aa",True),
]
for pi,(pat,value,anchored) in enumerate(star_cases):
    name=f"star{pi}"
    source.append(f"    {name} := regex:compile({literal(pat)},4096)?")
    for index in ([0] if anchored else range(len(value)+1)):
        start=len(value[:index].encode())
        cases.append({"Pattern":pat,"Text":value,"Start":start})
        hit=re.search(pat,value[index:],re.ASCII)
        expected.append(None if hit is None else [
            len(value[:index+hit.start()].encode()),
            len(value[:index+hit.end()].encode())])
        source.append(f"    print(regex:find({name},{literal(value)},{start},1048576,10000))")

# Ordinary shorthand union members within classes. Python's ASCII
# whitespace differs only for VT, so the two direct whitespace controls
# use explicit RE2 sets for that ordinary control sequence.
class_shortcut_cases = [
    (r"[\d]",r"[\d]","ä7١"),
    (r"[^\D]",r"[^\D]","٣7"),
    (r"[a-c\w]",r"[a-c\w]","ä_7"),
    (r"[x\D]",r"[x\D]","7ä"),
    (r"[^\W]",r"[^\W]","äA"),
    (r"[\W]",r"[\W]","A😀"),
    (r"[\s]",r"[\t\n\f\r ]"," \t\n\v\f\r"),
    (r"[\S]",r"[^\t\n\f\r ]"," \t\n\v\f\r"),
    (r"[\sA]",r"[\sA]","ä A\t"),
    (r"(?:[\d]+)",r"(?:[\d]+)","Room12"),
    (r"[\w]*Z",r"[\w]*Z","ä-AZ"),
    (r"[\s]?x",r"[\s]?x","ä x"),
    (r"(?:[^\D]+)",r"(?:[^\D]+)","ä12"),
]
for pi,(pat,python_pat,value) in enumerate(class_shortcut_cases):
    name=f"class_shortcut{pi}"
    source.append(f"    {name} := regex:compile({literal(pat)},4096)?")
    if "\v" in value or "\f" in value:
        byte_name=f"class_shortcut_text{pi}"
        source.append(f"    {byte_name}_raw List[U8] := {list(value.encode())}")
        source.append(f'    {byte_name} := text:from_utf8({byte_name}_raw) || ""')
        source_value=byte_name
    else:
        source_value=literal(value)
    for index in range(len(value)+1):
        start=len(value[:index].encode())
        cases.append({"Pattern":pat,"Text":value,"Start":start})
        hit=re.search(python_pat,value[index:],re.ASCII)
        expected.append(None if hit is None else [
            len(value[:index+hit.start()].encode()),
            len(value[:index+hit.end()].encode())])
        source.append(f"    print(regex:find({name},{source_value},{start},1048576,10000))")

go=json.loads(subprocess.check_output(["./oracle"],input=json.dumps(cases),text=True))
assert go==expected, "independent Go/Python mismatch"
expected_lines=[f"Ok(Some(RegexMatch {{ begin: {m[0]}, end: {m[1]} }}))" if m else "Ok(None)" for m in expected]
source.append("    return None")
Path("main.hl").write_text("\n".join(source)+"\n")
Path("legacy.toml").write_text('[package]\nname="regexreference"\n')
for profile in ("dev","prod"):
    run=subprocess.run([os.environ["LEGACY_BIN"],"run","main.hl","-p",profile],env=dict(os.environ,LEGACY_CACHE=str(Path("cache").resolve())),capture_output=True,text=True)
    assert run.returncode==0, run.stderr
    got=run.stdout.splitlines()
    if got!=expected_lines:
        for n,(a,b) in enumerate(zip(got,expected_lines)):
            if a!=b: raise AssertionError((profile,n,cases[n],a,b))
        raise AssertionError((profile,len(got),len(expected_lines)))
    print(f"{profile}: PASS {len(cases)} exact Go/Python/Legacy byte-span cases")
PY
python3 check.py
