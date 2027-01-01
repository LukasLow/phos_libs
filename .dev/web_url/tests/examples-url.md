# Prozentkodierung einzelner URL-Pfadsegmente

```phos
import "phos_libs":web_url as url

def main():
    print(url:path_segment_encode("a/b+c% ä"))
    print(url:path_segment_decode("a%2Fb%2Bc%25%20%C3%A4"))
    print(url:path_segment_decode("a+b"))
    print(url:path_segment_decode("a%2"))
```

```text
Ok("a%2Fb%2Bc%25%20%C3%A4")
Ok("a/b+c% ä")
Ok("a+b")
Err(TruncatedEscape(1))
```

## Rohe URI-Referenzen (Alpha, Schritt 1)

```phos
import "phos_libs":web_url as url

def inspect() -> Result[Str, url:UriErr]:
    parsed := url:uri_parse("https://example.test:00080/a%2Fb?x=+#")?
    print(parsed.scheme, parsed.path, parsed.query, parsed.fragment)
    return url:uri_build(parsed)?

def main():
    print(inspect())
```

## Geordnete rohe Query-Paare (Alpha, Schritt 3a)

```phos
import "phos_libs":web_url as url

def inspect_query() -> Result[Str, url:UriErr]:
    pairs := url:query_split("tag=heat&tag=&flag", 40, 4)?
    print(pairs)
    return url:query_join(pairs, 40, 4)?

def main():
    print(inspect_query())
```

## Einzelne Formular-Komponenten (Alpha, Schritt 3b)

```phos
import "phos_libs":web_url as url

def main():
    print(url:form_component_encode("Mira + März", 32))
    print(url:form_component_decode("Mira+%2B+M%C3%A4rz", 32))
    print(url:path_segment_decode("a+b"))
```

## Geordnete Formular-Paare (Alpha, Schritt 3c)

```phos
import "phos_libs":web_url as url

def inspect_form() -> Result[Str, url:FormQueryErr]:
    pairs := url:form_query_decode("tag=heat&tag=&flag&label=Mira+Example", 64, 64, 4)?
    print(pairs)
    return url:form_query_encode(pairs, 64, 64, 4)?

def main():
    print(inspect_form())
```

## Beispiel: lokale Metadaten als rohe und dekodierte Paare

```phos
import "phos_libs":web_url as url

def inspect_raw(encoded Str) -> Result[Str,url:UriErr]:
    pairs := url:query_split(encoded,54,4)?
    print(pairs)
    return url:query_join(pairs,54,4)?

def main() -> Result[None,url:FormQueryErr]:
    labels List[url:FormPair] := [url:FormPair("label",Some("Notiz März")),url:FormPair("label",Some("Arbeit + Plan")),url:FormPair("flag",None),url:FormPair("note",Some(""))]
    encoded := url:form_query_encode(labels,54,42,4)?
    print(encoded)
    raw_result := inspect_raw(encoded)
    match raw_result!take:
        Err(error):
            return Err(url:FormQueryErr.Raw(error!take))
        Ok(joined):
            print(joined == encoded)
            decoded := url:form_query_decode(joined,54,42,4)?
            print(decoded)
    return None
```
