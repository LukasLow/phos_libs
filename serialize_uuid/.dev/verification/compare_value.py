"""Pure Go/Python UUID value and caller-supplied v4/v7 reference.

Run from repository root: python3 serialize_uuid/.dev/verification/compare_value.py PHOS.
No provider, system time, randomness, or build/CI dependency.
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import uuid

GO = r"""package main
import("bytes";"encoding/binary";"encoding/hex";"encoding/json";"os")
type Case struct { Raw string; Millis uint64 }
type Result struct { Canonical,Compact,Urn,Braced,Variant,V4,V7 string; Version,Compare int; Millis uint64 }
func canonical(b []byte)string{
    h:=hex.EncodeToString(b)
    return h[:8]+"-"+h[8:12]+"-"+h[12:16]+"-"+h[16:20]+"-"+h[20:]
}
func mask(b []byte,version byte){b[6]=(b[6]&15)|(version<<4);b[8]=(b[8]&63)|128}
func main(){
    var cases []Case
    if err:=json.NewDecoder(os.Stdin).Decode(&cases);err!=nil{panic(err)}
    result:=make([]Result,0,len(cases));prev:=make([]byte,16)
    for _,c:=range cases{
        raw,err:=hex.DecodeString(c.Raw);if err!=nil||len(raw)!=16{panic("bad fixture")}
        text:=canonical(raw);variant:="Future"
        switch {case raw[8]&128==0:variant="Ncs";case raw[8]&192==128:variant="Rfc9562";case raw[8]&224==192:variant="Microsoft"}
        v4:=append([]byte(nil),raw...);mask(v4,4)
        stamp:=make([]byte,8);binary.BigEndian.PutUint64(stamp,c.Millis)
        v7:=append(append([]byte(nil),stamp[2:]...),raw[6:]...);mask(v7,7)
        var padded [8]byte;copy(padded[2:],v7[:6])
        result=append(result,Result{text,c.Raw,"urn:uuid:"+text,"{"+text+"}",variant,canonical(v4),canonical(v7),int(raw[6]>>4),bytes.Compare(raw,prev),binary.BigEndian.Uint64(padded[:])})
        prev=raw
    }
    if err:=json.NewEncoder(os.Stdout).Encode(result);err!=nil{panic(err)}
}"""

def reference(raw,millis,previous):
    value=uuid.UUID(bytes=raw)
    variant={uuid.RESERVED_NCS:"Ncs",uuid.RFC_4122:"Rfc9562",
             uuid.RESERVED_MICROSOFT:"Microsoft",uuid.RESERVED_FUTURE:"Future"}[value.variant]
    v4=uuid.UUID(bytes=raw,version=4)
    v7=bytearray(millis.to_bytes(6,"big")+raw[6:])
    v7[6]=(v7[6]&15)|112
    v7[8]=(v7[8]&63)|128
    return {"Canonical":str(value),"Compact":value.hex,"Urn":value.urn,
            "Braced":"{"+str(value)+"}","Variant":variant,"V4":str(v4),
            "V7":str(uuid.UUID(bytes=bytes(v7))),"Version":raw[6]>>4,
            "Compare":(raw>previous)-(raw<previous),"Millis":int.from_bytes(v7[:6],"big")}

def main():
    if len(sys.argv)!=2:
        raise SystemExit("usage: compare_value.py PHOS")
    cli=pathlib.Path(sys.argv[1]).resolve()
    values=[bytes(16),bytes([255])*16,bytes(range(16)),bytes.fromhex("919108f752d133205bacf847db4148a8")]
    values += [bytes((seed*17+i*31)&255 for i in range(16)) for seed in range(32)]
    epochs=[0,1,2**32-1,2**32,1645557742000,2**48-1]
    cases=[(raw,epochs[i%len(epochs)]) for i,raw in enumerate(values)]
    expected=[];previous=bytes(16)
    for raw,millis in cases:
        expected.append(reference(raw,millis,previous));previous=raw
    with tempfile.TemporaryDirectory(prefix="legacy-uuid-value-ref-") as directory:
        root=pathlib.Path(directory)
        (root/"reference.go").write_text(GO)
        helper=root/"reference"
        subprocess.run(["go","build","-o",str(helper),"reference.go"],cwd=root,check=True)
        payload=[{"Raw":raw.hex(),"Millis":millis} for raw,millis in cases]
        actual=json.loads(subprocess.check_output([helper],input=json.dumps(payload).encode(),cwd=root))
        assert actual==expected
        (root/"phos.toml").write_text('name = "uuid_reference"\n')
        packages = pathlib.Path(__file__).resolve().parents[3]
        for package in ["serialize_uuid"]:
            subprocess.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        source=['import "serialize_uuid" as uuid',"def main():","    previous := uuid:nil()"]
        rows=[]
        for i,((raw,millis),ref) in enumerate(zip(cases,expected)):
            # A decoder failure must not look like a successful Nil UUID.
            fallback = "uuid:max()" if raw == bytes(16) else "uuid:nil()"
            source.extend([f"    value{i} := uuid:from_bytes({list(raw)}) || {fallback}",
                           f"    print(uuid:to_bytes(value{i}))",
                           f"    print(uuid:format_value(value{i}))",
                           f"    print(uuid:format_compact(value{i}))",
                           f"    print(uuid:format_urn(value{i}))",
                           f"    print(uuid:format_braced(value{i}))",
                           f"    print(uuid:version(value{i}),uuid:variant(value{i}))",
                           f"    print(uuid:compare(value{i},previous))",
                           f"    previous = value{i}!copy"])
            rows.extend([str(list(raw)),f'Ok("{ref["Canonical"]}")',f'Ok("{ref["Compact"]}")',
                         f'Ok("{ref["Urn"]}")',f'Ok("{ref["Braced"]}")',
                         f'{ref["Version"]} {ref["Variant"]}',str(ref["Compare"])])
            for form in ("Canonical","Compact","Urn","Braced"):
                function={"Canonical":"parse_value","Compact":"parse_compact","Urn":"parse_urn","Braced":"parse_braced"}[form]
                source.extend([f'    parsed{i}{form.lower()} := uuid:{function}("{ref[form].upper()}") || {fallback}',
                               f'    print(uuid:compare(value{i},parsed{i}{form.lower()}))'])
                rows.append("0")
            source.extend([f"    v4{i} := uuid:v4_from_bytes({list(raw)}) || uuid:nil()",
                           f"    v7{i} := uuid:v7_from_bytes({millis},{list(raw[6:])}) || uuid:nil()",
                           f"    print(uuid:format_value(v4{i}))",
                           f"    print(uuid:format_value(v7{i}))",
                           f"    print(uuid:v7_timestamp(v7{i}))"])
            rows.extend([f'Ok("{ref["V4"]}")',f'Ok("{ref["V7"]}")',f'Ok({millis})'])
        (root/"main.phos").write_text("\n".join(source)+"\n")
        env=dict(os.environ,PHOS_HOME=str(root/"cache"));env.pop("PHOS_STDLIB",None)
        for profile in ("dev","prod"):
            actual=subprocess.check_output([cli,"run","main.phos","-p",profile],cwd=root,env=env)
            assert actual.decode().splitlines()==rows,profile
            print(f"{profile}: {len(cases)} deterministic bit patterns, {len(rows)} exact results; Go/Python parity")

if __name__=="__main__":
    main()
