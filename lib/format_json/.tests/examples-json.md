# JSON-Wertmodell und String-/Zahlentokens

```phos
import "phos_libs":format_json as json

def main():
    print(json:encode_string("ä😀\n"))
    print(json:decode_string("\"\\uD83D\\uDE00\""))
    print(json:decode_string("\"\\uD800\""))
    print(json:decode_string("\"ok\"!"))
```

## Wertmodell und Zahlen

```phos
import "phos_libs":format_json as json

def main():
    print(json:validate_number("-0.125e+009", 11))
    print(json:validate_number("01", 2))
    print(json:number_as_int("9007199254740993", 16))
    print(json:number_as_float("1e9999", 6))
    first := json:JsonMember(name="n", value=json:JsonValue.Number("-0e+1"))
    second := json:JsonMember(name="n", value=json:JsonValue.Null)
    members List[json:JsonMember] := [first!take, second!take]
    print(json:object_from_members(members!take, 2, 2))
```

## Begrenztes vollständiges Dokument

```phos
import "phos_libs":format_json as json

def main():
    limits := json:JsonLimits(1024, 8, 128, 128, 100, 16)
    print(json:parse("{\"job\":[null,true,-0e+1,\"\\uD83D\\uDE00\"]}", limits))
    print(json:parse("{\"x\":1,\"\\u0078\":2}", limits))
    print(json:parse("null true", limits))
    print(json:parse_bytes([34,255,34], limits))
```

## Begrenzte Ausgabe

```phos
import "phos_libs":format_json as json

def main():
    plimits := json:JsonLimits(128, 8, 128, 128, 128, 16)
    wlimits := json:JsonWriteLimits(128, 8, 128, 16, 128, 128, 128)
    value := json:parse("{\"z\":-0e+1,\"a\":[true,null]}", plimits) || json:JsonValue.Null
    print(json:stringify(value, wlimits, json:JsonWriteOptions(0, false)))
    print(json:stringify(value, wlimits, json:JsonWriteOptions(2, true)))
    print(json:stringify(json:JsonValue.Number("NaN"), wlimits, json:JsonWriteOptions(0, false)))
    print(json:stringify(value, json:JsonWriteLimits(2,8,128,16,128,128,128), json:JsonWriteOptions(0, false)))
```

## Typisierte, geliehene Pfadzugriffe

```phos
import "phos_libs":format_json as json

def main():
    root := json:parse("{\"items\":[{\"id\":9007199254740993,\"active\":true}]}",json:JsonLimits(128,8,128,64,64,16)) || json:JsonValue.Null
    path List[json:JsonPathStep] := [json:JsonPathStep.Key("items"),json:JsonPathStep.Index(0),json:JsonPathStep.Key("id")]
    limits := json:JsonAccessLimits(3,3,64,32)
    print(json:int_at(root,path,limits))
    print(json:number_at(root,path,limits))
    print(json:bool_at(root,path,limits))
    print(json:kind_at(root,[json:JsonPathStep.Key("items"),json:JsonPathStep.Index(1)],limits))
```

## Explizite JSON Lines (Alpha)

```phos
import "phos_libs":format_json as json

def inspect_lines() -> Result[None, json:JsonLinesErr]:
    data List[U8] := [49,13,10,50]
    cursor := json:open_json_lines(data!take,json:JsonLinesLimits(4,1,2),json:JsonLimits(1,2,4,4,4,4))?
    while true:
        entry := json:next_json_line(cursor!mut)?
        match entry!take:
            None:
                return None
            Some(record):
                print(record.line,record.byte_offset,json:stringify(record.value,json:JsonWriteLimits(8,2,4,4,4,4,4),json:JsonWriteOptions(0,false)))
    return None

def main():
    print(inspect_lines())
```

## Einzelne JSON-Lines-Zeile schreiben (Alpha)

```phos
import "phos_libs":format_json as json

def main():
    value := json:JsonValue.String("März\nKeller")
    options := json:JsonWriteOptions(0,false)
    print(json:stringify_json_line(value,json:JsonWriteLimits(16,2,4,4,16,16,16),options))
    print(json:stringify_json_line(value,json:JsonWriteLimits(15,2,4,4,16,16,16),options))
```

## Lexikalische Tokens lesen (Alpha)

```phos
import "phos_libs":format_json as json

def show() -> Result[None,json:JsonTokenErr]:
    cursor := json:open_json_tokens([91,49,44,50,93],json:JsonTokenLimits(5,5,1,0))?
    while true:
        result := json:next_json_token_value(cursor!mut)?
        match result!take:
            None: return None
            Some(token): print(token.begin,token.end,token.value)
    return None

def main():
    print(show())
```

## Einzelnes lexikalisches Token schreiben (Alpha)

```phos
import "phos_libs":format_json as json

def main():
    value := json:JsonTokenValue.String("März\nKeller")
    print(json:stringify_json_token_value(value,15,12,0))
    print(json:stringify_json_token_value(value,14,12,0))
    print(json:stringify_json_token_value(json:JsonTokenValue.Number("-0.125e+009"),11,0,11))
```

## Begrenzte lexikalische Tokenfolge schreiben (Alpha)

```phos
import "phos_libs":format_json as json

def main():
    tokens List[json:JsonTokenValue] := [json:JsonTokenValue.ArrayStart,json:JsonTokenValue.Number("1"),json:JsonTokenValue.Comma,json:JsonTokenValue.Number("2"),json:JsonTokenValue.ArrayEnd]
    print(json:stringify_json_token_values(tokens,5,5,0,1))
    print(json:stringify_json_token_values(tokens,4,5,0,1))
    adjacent List[json:JsonTokenValue] := [json:JsonTokenValue.Number("1"),json:JsonTokenValue.Number("2")]
    print(json:stringify_json_token_values(adjacent,3,2,0,1))
```

## Inkrementeller lexikalischer Tokenwriter (Alpha)

```phos
import "phos_libs":format_json as json

def main() -> Result[None, json:JsonTokenWriterErr]:
    writer := json:open_json_token_writer(3,2,2,1)?
    first := json:write_json_token_fragment(writer!mut,json:JsonTokenValue.Number("1"))?
    second := json:write_json_token_fragment(writer!mut,json:JsonTokenValue.Number("2"))?
    json:finish_json_token_writer(writer!take)?
    print(first + second)
    return None
```

## Inkrementeller lexikalischer Tokenreader (Alpha)

```phos
import "phos_libs":format_json as json

def main() -> Result[None,json:JsonTokenReaderErr]:
    reader := json:open_json_token_reader(json:JsonTokenLimits(20,4,8,8))?
    data List[U8] := [49,50,32,116,114,117,101]
    print(json:read_json_token_chunk(reader!mut,data[0..2]))
    print(json:read_json_token_chunk(reader!mut,data[2..7]))
    print(json:read_json_token_chunk(reader!mut,data[2..7]))
    print(json:finish_json_token_reader(reader!take))
    return None
```

## Beispiel: begrenztes JSON-Lines-Ereignisjournal im Speicher

```phos
import "phos_libs":format_json as json
import "phos_libs":text_string as text

# Lokale Umwandlung der bereits begrenzten, fertigen UTF-8-Zeilen.
def!rs journal_bytes(value Str) -> List[U8]:
    return rs(value) -> List[U8] { value.as_bytes().to_vec() }

def event(label Str, identifier Str, done Bool) -> json:JsonValue:
    meta List[json:JsonMember] := [json:JsonMember(name="id",value=json:JsonValue.Number(identifier!copy)),json:JsonMember(name="done",value=json:JsonValue.Bool(done))]
    fields List[json:JsonMember] := [json:JsonMember(name="meta",value=json:JsonValue.Object(meta!take)),json:JsonMember(name="label",value=json:JsonValue.String(label!copy))]
    return json:JsonValue.Object(fields!take)

def inspect_journal(journal Str) -> Result[None,json:JsonLinesErr]:
    bytes := journal_bytes(journal)
    cursor := json:open_json_lines(bytes!take,json:JsonLinesLimits(256,96,3),json:JsonLimits(96,4,32,64,64,4))?
    label List[json:JsonPathStep] := [json:JsonPathStep.Key("label")]
    identifier List[json:JsonPathStep] := [json:JsonPathStep.Key("meta"),json:JsonPathStep.Key("id")]
    done List[json:JsonPathStep] := [json:JsonPathStep.Key("meta"),json:JsonPathStep.Key("done")]
    limits := json:JsonAccessLimits(2,8,64,32)
    while true:
        entry := json:next_json_line(cursor!mut)?
        match entry!take:
            None:
                print(json:next_json_line(cursor!mut))
                return None
            Some(record):
                print(record.line,record.byte_offset,json:string_at(record.value,label,limits),json:int_at(record.value,identifier,limits),json:number_at(record.value,identifier,limits),json:bool_at(record.value,done,limits))
    return None

def main() -> Result[None,json:JsonWriteErr]:
    limits := json:JsonWriteLimits(96,4,32,4,64,64,32)
    options := json:JsonWriteOptions(0,true)
    received := json:stringify_json_line(event("Notiz März","9007199254740993",false),limits,options)?
    worked := json:stringify_json_line(event("Arbeit fertig","9007199254740994",true),limits,options)?
    summary := json:stringify_json_line(event("Zusammenfassung 😀","9007199254740995",true),limits,options)?
    journal := text:join([received!take,worked!take,summary!take],"")
    print(journal)
    print(inspect_journal(journal))
    return None
```
