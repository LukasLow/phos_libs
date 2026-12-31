"""Optional Go/Python independent complete-UTF8 reference across chunk splits.

Run from repository root: python3 text_scan/.dev/benchmarks/incremental_reference.py PHOS.
No external packages, no I/O provider in the Legacy scanner.
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile

GO = r"""package main
import("encoding/hex";"encoding/json";"fmt";"os";"unicode/utf8")
func main(){
    var inputs []string
    if err:=json.NewDecoder(os.Stdin).Decode(&inputs);err!=nil{panic(err)}
    outputs:=make([][]string,0,len(inputs))
    for _,input:=range inputs{
        raw,err:=hex.DecodeString(input);if err!=nil||!utf8.Valid(raw){panic("bad valid fixture")}
        rows:=make([]string,0);line,col:=1,1
        for offset,point:=range string(raw){
            rows=append(rows,fmt.Sprintf("S %d %d %d %d %d",point,offset,offset+utf8.RuneLen(point),line,col))
            if point=='\n'{line++;col=1}else{col++}
        }
        begin:=0
        for i,b:=range raw{
            if b=='\n'{
                end:=i;ending:="Lf"
                if i>begin && raw[i-1]=='\r'{end--;ending="CrLf"}
                rows=append(rows,fmt.Sprintf("L %d %d %s",begin,end,ending));begin=i+1
            }
        }
        if begin<len(raw){rows=append(rows,fmt.Sprintf("L %d %d Unterminated",begin,len(raw)))}
        outputs=append(outputs,rows)
    }
    if err:=json.NewEncoder(os.Stdout).Encode(outputs);err!=nil{panic(err)}
}"""

def reference(raw):
    rows=[]
    offset=0
    line=col=1
    for ch in raw.decode("utf-8","strict"):
        end=offset+len(ch.encode())
        rows.append(f"S {ord(ch)} {offset} {end} {line} {col}")
        offset=end
        if ch=="\n":
            line+=1
            col=1
        else:
            col+=1
    begin=0
    for i,b in enumerate(raw):
        if b==10:
            end=i
            ending="Lf"
            if i>begin and raw[i-1]==13:
                end-=1
                ending="CrLf"
            rows.append(f"L {begin} {end} {ending}")
            begin=i+1
    if begin<len(raw):
        rows.append(f"L {begin} {len(raw)} Unterminated")
    return rows

HL=r"""import "text_scan" as scan

def scalars(chunks List[List[U8]], budget Int) -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_cursor(budget)?
    for chunk in chunks:
        offset := 0
        while offset < len(chunk):
            next := scan:utf8_chunk_next(state!mut,chunk[offset..len(chunk)],false)?
            if next.consumed <= 0:
                print("progress error")
                return None
            offset += next.consumed
            match next.outcome!take:
                scan:Utf8ChunkOutcome.Scalar(point,span,position):
                    print("S",point,span.begin,span.end,position.line,position.column)
                scan:Utf8ChunkOutcome.NeedInput:
                    if offset != len(chunk):
                        print("unexpected remainder")
                        return None
                scan:Utf8ChunkOutcome.EndOfInput:
                    print("early end")
                    return None
    last_result := scan:utf8_chunk_next(state!mut,[],true)?
    match last_result.outcome!take:
        scan:Utf8ChunkOutcome.EndOfInput:
            return None
        scan:Utf8ChunkOutcome.NeedInput:
            print("unexpected need")
        scan:Utf8ChunkOutcome.Scalar(_point,_span,_position):
            print("unexpected scalar")
    return None

def lines(chunks List[List[U8]], budget Int) -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_line_cursor(budget,budget)?
    for chunk in chunks:
        offset := 0
        while offset < len(chunk):
            next := scan:utf8_chunk_take_line(state!mut,chunk[offset..len(chunk)],false)?
            if next.consumed <= 0:
                print("progress error")
                return None
            offset += next.consumed
            match next.outcome!take:
                scan:Utf8ChunkLineOutcome.Line(span,ending):
                    print("L",span.begin,span.end,ending)
                scan:Utf8ChunkLineOutcome.NeedInput:
                    if offset != len(chunk):
                        print("unexpected remainder")
                        return None
                scan:Utf8ChunkLineOutcome.EndOfInput:
                    print("early end")
                    return None
    for _index in 0..2:
        last_result := scan:utf8_chunk_take_line(state!mut,[],true)?
        match last_result.outcome!take:
            scan:Utf8ChunkLineOutcome.Line(span,ending):
                print("L",span.begin,span.end,ending)
            scan:Utf8ChunkLineOutcome.EndOfInput:
                return None
            scan:Utf8ChunkLineOutcome.NeedInput:
                print("unexpected need")
                return None
    print("missing end")
    return None

def main() -> Result[None, scan:Utf8ChunkErr]:
"""

def main():
    if len(sys.argv)!=2:
        raise SystemExit("usage: incremental_reference.py PHOS")
    cli=pathlib.Path(sys.argv[1]).resolve()
    short="\ufeffé😀\r\n\nA\rB\t\0".encode()
    long=("aé😀\r\n"+"x\r"+"b\n")*50+"tail\r"
    fixtures=[short,long.encode(),b"\r\n\r\n",b"\r",b"\n"]
    refs=[reference(raw) for raw in fixtures]
    cases=[]
    cases.append((0,[short]))
    for i in range(1,len(short)):
        cases.append((0,[short[:i],short[i:]]))
    for i in range(1,len(short)):
        for j in range(i+1,len(short)):
            cases.append((0,[short[:i],short[i:j],short[j:]]))
    for size in (1,2,3,7,31,128):
        raw=fixtures[1]
        cases.append((1,[raw[i:i+size] for i in range(0,len(raw),size)]))
    for idx in (2,3,4):
        raw=fixtures[idx]
        cases.append((idx,[raw[i:i+1] for i in range(len(raw))]))
    with tempfile.TemporaryDirectory(prefix="legacy-scan-split-ref-") as directory:
        root=pathlib.Path(directory)
        (root/"reference.go").write_text(GO)
        helper=root/"reference"
        subprocess.run(["go","build","-o",str(helper),"reference.go"],cwd=root,check=True)
        actual=json.loads(subprocess.check_output([helper],input=json.dumps([raw.hex() for raw in fixtures]).encode(),cwd=root))
        assert actual==refs
        (root/"phos.toml").write_text('name = "scan_split_reference"\n')
        packages = pathlib.Path(__file__).resolve().parents[3]
        for package in ["text_scan"]:
            subprocess.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        env=dict(os.environ,PHOS_HOME=str(root/"cache"));env.pop("PHOS_STDLIB",None)
        rows_total=0
        # Batches keep fixture and compiler size bounded.
        for begin in range(0,len(cases),12):
            source=[HL];expected=[]
            for n,(idx,chunks) in enumerate(cases[begin:begin+12],begin):
                source.append(f"    chunks{n} List[List[U8]] := {[list(chunk) for chunk in chunks]}")
                source.append(f'    print("case",{n})')
                source.append(f"    scalars(chunks{n},{len(fixtures[idx])})?")
                source.append(f"    lines(chunks{n},{len(fixtures[idx])})?")
                expected.append(f"case {n}");expected.extend(refs[idx])
            source.append("    return None")
            (root/"main.phos").write_text("\n".join(source)+"\n")
            for profile in ("dev","prod"):
                out=subprocess.check_output([cli,"run","main.phos","-p",profile],cwd=root,env=env)
                assert out.decode().splitlines()==expected,(begin,profile)
            rows_total+=len(expected)
        print(f"Dev/Prod: {len(cases)} partitions, {rows_total} exact rows each; Go/Python complete-source parity")

if __name__=="__main__":
    main()
