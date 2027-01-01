# Begrenzte Mustersuche (Alpha)

## Mustersyntax und Phos-Strings

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    escaped := regex:compile("\\\\\\.\\n\\r\\t",10)?
    print(escaped)
    print(regex:find(escaped,"\\.\n\r\t",0,5,32))
    wildcard := regex:compile("\\\\.",3)?
    print(wildcard)
    print(regex:find(wildcard,"\\x",0,2,16))
    return None
```

## Negierte Skalar-Zeichenklassen

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    outside := regex:compile("[^a-c]",6)?
    print(regex:find(outside,"abä",0,4,50))
    print(regex:find(outside,"b",0,1,50))
    return None
```

## ASCII-Ziffern-Kurzform außerhalb von Klassen

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    digit := regex:compile("\\d",2)?
    print(regex:find(digit,"ä７7",0,6,40))
    print(regex:find(digit,"７",0,3,40))
    return None
```

## ASCII-Wort- und Leerraum-Kurzformen außerhalb von Klassen

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    word := regex:compile("\\w",2)?
    space := regex:compile("\\s",2)?
    print(regex:find(word,"ä_",0,3,40))
    print(regex:find(word,"ä",0,2,40))
    print(regex:find(space,"ä ",0,3,40))
    return None
```

## Literalen Text quotieren

## Einfache Alternativen

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    pattern := regex:compile("ä.",3)?
    print(regex:find(pattern,"xä😀",0,7,10))
    print(regex:is_match(pattern,"ä\n",0,3,10))
    print(regex:compile("ä\\",3))
    return None
```

## Begrenztes Split ohne Captures

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    comma := regex:compile(",",1)?
    print(regex:split(comma,",ä,,b,",7,40,4,3))
    print(regex:split(comma,",ä,,b,",7,40,4,2))
    return None
```

## Begrenztes literales Ersetzen

```phos
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    label := regex:compile("ä",2)?
    print(regex:replace_all_literal(label,"ä,ä","$1",5,40,2,5))
    print(regex:replace_all_literal(label,"ä,ä","$1",5,40,2,4))
    return None
```

## Nichtfangende Gruppen (Alpha)

## Greedy optionales Atom oder nichtfangende Gruppe (Alpha)

## Lazy optionales Atom oder nichtfangende Gruppe (Alpha)

## Greedy eins-oder-mehr eines verbrauchenden Atoms (Alpha)

## Lazy eins-oder-mehr eines verbrauchenden Atoms (Alpha)

## Greedy null-oder-mehr eines verbrauchenden Atoms (Alpha)

## ASCII-Kurzformen als Klassenmitglieder (Alpha)

## Lazy null-oder-mehr eines verbrauchenden Atoms (Alpha)

## Gezählte Wiederholungen eines verbrauchenden Atoms (Alpha)

## Plus und Stern für nachweislich verbrauchende Gruppen (Alpha)

## Lexikalisch begrenztes Dot-all-Flag (Alpha)

## Gezählte Wiederholungen nachweislich verbrauchender Gruppen (Alpha)
