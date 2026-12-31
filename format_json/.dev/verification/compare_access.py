"""Independent Go/Python JSON path projection reference; no build dependency.

Run from repository root: python3 format_json/.dev/verification/compare_access.py PHOS.
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile

GO = r"""package main
import("encoding/json";"os";"strings")
type Step struct { Key string; Index *int }
type Query struct { Document string; Paths [][]Step }
type Projection struct { Kind string; Text string; Truth bool; Length int }
func main() {
    var queries []Query
    if err:=json.NewDecoder(os.Stdin).Decode(&queries);err!=nil{panic(err)}
    result:=make([]Projection,0)
    for _,q:=range queries {
        decoder:=json.NewDecoder(strings.NewReader(q.Document));decoder.UseNumber()
        var root any
        if err:=decoder.Decode(&root);err!=nil{panic(err)}
        for _,path:=range q.Paths {
            node:=root
            for _,step:=range path {
                if step.Index!=nil{node=node.([]any)[*step.Index]}else{node=node.(map[string]any)[step.Key]}
            }
            p:=Projection{}
            switch n:=node.(type) {
            case nil:p.Kind="Null"
            case bool:p.Kind="Bool";p.Truth=n
            case json.Number:p.Kind="Number";p.Text=string(n)
            case string:p.Kind="String";p.Text=n
            case []any:p.Kind="Array";p.Length=len(n)
            case map[string]any:p.Kind="Object";p.Length=len(n)
            default:panic("unknown kind")
            }
            result=append(result,p)
        }
    }
    if err:=json.NewEncoder(os.Stdout).Encode(result);err!=nil{panic(err)}
}"""

class Number(str):
    pass

def project(node):
    p={"Kind":"","Text":"","Truth":False,"Length":0}
    if node is None:
        p["Kind"]="Null"
    elif isinstance(node,bool):
        p.update(Kind="Bool",Truth=node)
    elif isinstance(node,Number):
        p.update(Kind="Number",Text=str(node))
    elif isinstance(node,str):
        p.update(Kind="String",Text=node)
    elif isinstance(node,list):
        p.update(Kind="Array",Length=len(node))
    else:
        p.update(Kind="Object",Length=len(node))
    return p

def enumerate_paths(node,path=()):
    yield path,project(node)
    if isinstance(node,list):
        for i,child in enumerate(node):
            yield from enumerate_paths(child,(*path,i))
    if isinstance(node,dict):
        for name,child in node.items():
            yield from enumerate_paths(child,(*path,name))

def points(value):
    return str(list(map(ord,value)))

def main():
    if len(sys.argv)!=2:
        raise SystemExit("usage: compare_access.py PHOS")
    cli=pathlib.Path(sys.argv[1]).resolve()
    documents=[
        'null','true','false','-0','1e+9999','"é"','[]','{}',
        '{"é":1,"é":2,"a/b~":3,"":4,"\\u0000":"\\u0000","😀":"𐀀"}',
        '{"a":[null,true,false,{"x":9007199254740993,"y":-0.00e+2,"z":["é",{},[]]}]}',
        '{"0":0,"nested":[{"":"", "key.with.dots":[1,-2,3.14159,1E-999]}]}',
    ]
    documents += [f'{{"record":[{{"key/{i}~":{i}e+2}},["é",true,null,{i}]],"text":"😀{i}"}}' for i in range(12)]
    queries=[]; expected=[]; planned=[]
    for document in documents:
        root=json.loads(document,parse_int=Number,parse_float=Number)
        paths=list(enumerate_paths(root))
        queries.append({"Document":document,"Paths":[[{"Index":step} if isinstance(step,int) else {"Key":step} for step in path] for path,_ in paths]})
        expected.extend(p for _,p in paths)
        planned.append(paths)
    with tempfile.TemporaryDirectory(prefix="legacy-json-access-ref-") as directory:
        root=pathlib.Path(directory)
        (root/"reference.go").write_text(GO)
        helper=root/"reference"
        subprocess.run(["go","build","-o",str(helper),"reference.go"],cwd=root,check=True)
        go=subprocess.check_output([helper],input=json.dumps(queries).encode(),cwd=root)
        assert json.loads(go)==expected
        (root/"phos.toml").write_text('name = "json_access_reference"\n')
        packages = pathlib.Path(__file__).resolve().parents[3]
        for package in ["format_json", "text_string"]:
            subprocess.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        rows=[]
        source=['import "format_json" as json\nimport "text_string" as text',"def main():",
                "    plimits := json:JsonLimits(10000,128,10000,10000,10000,1000)",
                "    limits := json:JsonAccessLimits(128,1000,10000,10000)"]
        count=0
        for i,(document,paths) in enumerate(zip(documents,planned)):
            source.append(f"    root{i} := json:parse(text:encode({points(document)}),plimits) || json:JsonValue.Null")
            for path,p in paths:
                segments=", ".join(f"json:JsonPathStep.Index({s})" if isinstance(s,int) else f"json:JsonPathStep.Key(text:encode({points(s)}))" for s in path)
                source.append(f"    path{count} List[json:JsonPathStep] := [{segments}]")
                args=f"root{i},path{count},limits"
                source.append(f"    print(json:kind_at({args}))")
                rows.append(f'Ok({p["Kind"]})')
                kind=p["Kind"]
                if kind in ("String","Number"):
                    function="string_at" if kind=="String" else "number_at"
                    source.append(f'    value{count} := json:{function}({args}) || "!!invalid path!!"')
                    source.append(f'    print(value{count} == text:encode({points(p["Text"])}))')
                    rows.append("true")
                elif kind=="Bool":
                    source.append(f"    print(json:bool_at({args}))")
                    rows.append("Ok(true)" if p["Truth"] else "Ok(false)")
                elif kind in ("Object","Array"):
                    source.append(f"    print(json:{kind.lower()}_length_at({args}))")
                    rows.append(f'Ok({p["Length"]})')
                count+=1
        (root/"main.phos").write_text("\n".join(source)+"\n")
        env=dict(os.environ,PHOS_HOME=str(root/"cache"));env.pop("PHOS_STDLIB",None)
        for profile in ("dev","prod"):
            actual=subprocess.check_output([cli,"run","main.phos","-p",profile],cwd=root,env=env)
            assert actual.decode().splitlines()==rows,profile
            print(f"{profile}: {count} typed paths, {len(rows)} exact projections; Go/Python parity")

if __name__=="__main__":
    main()
