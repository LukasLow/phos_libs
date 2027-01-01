# Textvorlagen mit benannten Platzhaltern

```phos
import "phos_libs":markup_template as template

def main():
    values Map[Str, Str] := {"name": "Welt", "next": "{name}", "empty": ""}
    print(template:render("Hallo {name}! {{{name}}}", values))
    print(template:render("{next}/{empty}", values))
    print(template:render("{unbekannt}", values))
    print(template:render("{}", values))
```

```text
Ok("Hallo Welt! {Welt}")
Ok("{name}/")
Err(UnknownName("unbekannt", 0))
Err(MissingName(0))
```

## Begrenzte Ausgabe

```phos
import "phos_libs":markup_template as template

def main():
    values Map[Str, Str] := {"name": "ä🙂", "empty": ""}
    print(template:render_limited("{name}", values, 6))
    print(template:render_limited("{name}", values, 5))
    print(template:render_limited("{empty}", values, 0))
```

```text
Ok("ä🙂")
Err(OutputLimitExceeded(5, 0))
Ok("")
```

## Wiederverwendbare kompilierte Vorlage

```phos
import "phos_libs":markup_template as template

def main() -> Result[None, template:TemplateCompileErr]:
    pattern := "{name}/{name}"
    compiled := template:compile_template(pattern!take, 20, 3)?
    first Map[Str, Str] := {"name": "ä🙂"}
    second Map[Str, Str] := {"name": "A"}
    print(template:render_compiled(compiled, first, 13))
    print(template:render_compiled(compiled, first, 12))
    print(template:render_compiled(compiled, second, 3))
    print(template:compile_template("a}", 2, 1))
    print(template:compile_template("a}", 2, 2))
    return None
```

```text
Ok("ä🙂/ä🙂")
Err(BoundedTemplateErr(OutputLimitExceeded(12, 7)))
Ok("A/A")
Err(TokenLimitExceeded(1, 1))
Err(Template(UnexpectedClose(1)))
```

## Schlüssel und Writer

```phos
import "phos_libs":markup_template as template
import "phos_libs":io_stream as io

type Sink all:
    data List[U8]

def Sink.write(self!mut, buf Slice[U8]) -> Result[Int, io:IoErr]:
    pos := 0
    if pos in 0..len(buf):
        self.data.append(buf[pos])
        return 1
    return 0

def main():
    plan := template:compile_template("{x}{x}", 6, 2) || template:CompiledTemplate("", [])
    values Map[Str, Str] := {"x": "ä"}
    sink := Sink([])
    print(template:required_keys(plan))
    print(template:write_compiled(plan, values, 3, sink!mut))
    print(sink.data)
    print(template:write_compiled(plan, values, 4, sink!mut))
    print(sink.data)
```

```text
Ok(["x"])
Err(CompiledRenderErr(BoundedTemplateErr(OutputLimitExceeded(3, 3))))
[]
Ok(4)
[195, 164, 195, 164]
```

## Pfade und Blöcke (Alpha)

```phos
import "phos_libs":markup_template as template

def main():
    values Map[Str, Str] := {"user.name": "Ada"}
    lists Map[Str, List[Str]] := {"items": ["A", "<"]}
    match template:compile_blocks("{?user.name}{user.name}{#items} {html:.}{/}{/}", 64, 8, 2):
        Ok(plan):
            print(template:render_blocks(plan, values, lists, 10, 2))
            print(template:render_blocks(plan, values, lists, 10, 1))
        Err(error):
            print(error)
```

```text
Ok("Ada A &lt;")
Err(IterationLimitExceeded(1, 23))
```
