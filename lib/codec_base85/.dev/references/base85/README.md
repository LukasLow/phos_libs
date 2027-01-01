# Base85 – getrennte Messungen für F1

Der [Folgevergleich F2](F2.md) behandelt die Blockverarbeitung.
[F3](F3.md) misst den Wiedereinstieg nach `z` und Leerraum getrennt
für Dekodierung und Validierung. [F4](F4.md) vergleicht unterschiedlich
dicht verteilten Leerraum und die Kosten von Kodierung und Roundtrip.

Am 29.12.2026 auf einem Apple M1 Max mit macOS 27.3.1 arm64, Legacy 0.0.2,
rustc 1.100.1, CPython 3.15.3 und Go 1.27.5 mit Standardoptimierung.
„Vorher“ ist der geprüfte Stand `850e398222248830f57cf86f09cd42873a4bede5`,
„nachher“ der Stand `19b711f942f248319719c7dec7e301d1a03f9d9f`. Beide Läufe verwenden dieselben
Messprogramme aus diesem Verzeichnis. Go wurde in beiden Läufen neu gemessen.

## Wiederholen

Ab `legacy/` mit Python ab 3.13 und Go. Statt `cargo run --locked --` kann
auch der Pfad zur gebauten Legacy-CLI übergeben werden. Für den älteren
Stand genügt die alte Standardbibliothek zu demselben Compiler.

```sh
old=$(mktemp -d)
git -C .. archive 850e398222248830f57cf86f09cd42873a4bede5 stdlib | tar -x -C "$old"
LEGACY_STDLIB="$old/stdlib" python3 tests/references/base85/compare.py cargo run --locked --
new=$(mktemp -d)
git -C .. archive 19b711f942f248319719c7dec7e301d1a03f9d9f stdlib | tar -x -C "$new"
LEGACY_STDLIB="$new/stdlib" python3 tests/references/base85/compare.py cargo run --locked --
```

[compare.py](compare.py) erzeugt Byte i als `(73*i + 19) % 256` und vergleicht
den vollständigen kodierten Text mit Python für jede Größe, Variante und jedes
Profil. [main.hl](main.phos) und [ascii85.go](ascii85.go) messen im Prozess.
Kodieren schließt den Vergleich mit dem Referenztext ein, Dekodieren den
Bytevergleich. Die dritte Messung kodiert und dekodiert direkt hintereinander
und prüft dann die Bytes. Alle Ergebnisse werden frisch erzeugt. Go bekommt
zum Dekodieren die bekannte Originallänge plus vier Bytes als Puffer.
Bauzeit, Einlesen und Ausgabe sind ausgenommen. Nach einer Aufwärmserie
folgen sieben Messserien mit je 10.000 Durchläufen für 0 und 64 Bytes
bzw. 16 Durchläufen für 65.536 Bytes. Die Messwerte sind keine CI-Schwellenwerte.

## Laufzeiten

Median [Minimum–Maximum] der sieben Serienmittel pro Aufruf.

### 0 B Eingabe, ns

| Format | Stand | Kodieren | Dekodieren | Beides |
| --- | --- | ---: | ---: | ---: |
| ASCII85 Dev | vorher | 30,0 [30,0–31,8] | 68,0 [67,9–68,0] | 91,4 [91,4–91,7] |
| ASCII85 Dev | nachher | 27,6 [27,5–27,9] | 28,5 [28,5–28,7] | 48,6 [47,0–52,6] |
| ASCII85 Prod | vorher | 4,3 [4,3–9,6] | 6,7 [6,5–6,8] | 8,3 [8,3–8,3] |
| ASCII85 Prod | nachher | 4,3 [4,3–4,3] | 6,3 [6,3–6,4] | 8,4 [8,2–9,5] |
| ASCII85 Go | vorher | 5,3 [5,3–6,3] | 5,4 [5,4–6,3] | 8,8 [8,6–9,7] |
| ASCII85 Go | nachher | 5,3 [5,3–5,3] | 5,3 [5,3–5,3] | 8,6 [8,6–8,6] |
| Base85 Dev | vorher | 30,0 [30,0–30,1] | 72,0 [71,9–78,4] | 94,2 [93,6–97,3] |
| Base85 Dev | nachher | 28,4 [28,0–28,7] | 29,4 [29,0–30,6] | 48,5 [47,5–53,9] |
| Base85 Prod | vorher | 4,2 [4,2–4,2] | 19,0 [18,9–25,7] | 20,8 [20,8–20,9] |
| Base85 Prod | nachher | 4,3 [4,2–4,4] | 6,3 [6,1–6,6] | 8,0 [8,0–8,2] |
| Z85 Dev | vorher | 30,1 [30,0–33,4] | 72,3 [70,3–72,4] | 93,6 [93,2–97,9] |
| Z85 Dev | nachher | 27,9 [27,8–29,7] | 29,4 [29,0–29,7] | 48,4 [47,5–48,8] |
| Z85 Prod | vorher | 4,1 [4,1–4,1] | 19,3 [19,3–26,3] | 21,2 [21,2–21,2] |
| Z85 Prod | nachher | 4,3 [4,2–5,1] | 6,3 [6,3–6,5] | 8,2 [8,2–8,3] |

### 64 B Eingabe, ns

| Format | Stand | Kodieren | Dekodieren | Beides |
| --- | --- | ---: | ---: | ---: |
| ASCII85 Dev | vorher | 10148,7 [10000,7–10221,7] | 7761,8 [7690,5–7812,4] | 17985,8 [17826,0–23589,6] |
| ASCII85 Dev | nachher | 3074,9 [3016,8–3157,0] | 3776,2 [3708,1–3834,1] | 6838,1 [6791,0–6944,6] |
| ASCII85 Prod | vorher | 658,1 [630,9–670,8] | 816,1 [801,0–843,0] | 1452,8 [1436,8–1464,4] |
| ASCII85 Prod | nachher | 307,4 [304,8–331,6] | 389,7 [380,6–406,9] | 710,3 [690,8–751,6] |
| ASCII85 Go | vorher | 127,2 [113,5–154,7] | 122,0 [118,0–147,2] | 272,6 [232,5–348,8] |
| ASCII85 Go | nachher | 127,2 [111,7–144,5] | 122,4 [117,9–155,0] | 245,7 [226,3–257,9] |
| Base85 Dev | vorher | 9873,1 [9802,7–10037,3] | 8524,0 [8428,0–8588,0] | 18630,2 [18509,1–18889,0] |
| Base85 Dev | nachher | 3107,3 [3048,4–3192,3] | 4717,1 [4428,2–6430,2] | 7543,9 [7479,7–7768,4] |
| Base85 Prod | vorher | 635,3 [632,5–643,7] | 866,4 [854,1–879,8] | 1486,8 [1470,8–1689,0] |
| Base85 Prod | nachher | 320,6 [312,2–325,3] | 457,4 [442,9–524,0] | 765,7 [753,7–777,8] |
| Z85 Dev | vorher | 9978,2 [9807,1–10078,6] | 8536,0 [8467,2–8687,8] | 18839,1 [18663,1–18879,6] |
| Z85 Dev | nachher | 3073,1 [3034,4–4086,9] | 4345,7 [4323,4–4511,3] | 7659,5 [7458,6–7936,0] |
| Z85 Prod | vorher | 627,7 [614,3–640,2] | 862,3 [835,9–877,6] | 1477,7 [1443,4–1496,8] |
| Z85 Prod | nachher | 306,7 [299,1–319,8] | 444,4 [436,4–480,2] | 755,0 [729,5–766,7] |

### 64 KiB Eingabe, µs

| Format | Stand | Kodieren | Dekodieren | Beides |
| --- | --- | ---: | ---: | ---: |
| ASCII85 Dev | vorher | 10179,0 [10103,1–10304,3] | 7728,8 [7675,3–7784,8] | 18023,5 [17776,5–18701,1] |
| ASCII85 Dev | nachher | 2982,2 [2936,4–3051,8] | 3709,2 [3652,1–3752,6] | 6787,7 [6729,7–6878,2] |
| ASCII85 Prod | vorher | 587,8 [576,9–595,0] | 672,0 [664,6–684,1] | 1264,0 [1229,1–1284,3] |
| ASCII85 Prod | nachher | 260,2 [257,0–278,0] | 362,2 [354,7–377,6] | 623,9 [603,1–634,9] |
| ASCII85 Go | vorher | 103,3 [92,3–108,5] | 107,3 [101,3–115,7] | 207,7 [203,2–209,1] |
| ASCII85 Go | nachher | 100,5 [92,3–112,0] | 107,1 [103,6–123,7] | 207,8 [201,7–219,2] |
| Base85 Dev | vorher | 10157,4 [10070,6–12028,9] | 8666,9 [8500,3–8712,9] | 18939,3 [18523,1–19115,1] |
| Base85 Dev | nachher | 3018,2 [2967,1–3055,0] | 4337,2 [4217,6–4454,8] | 7139,9 [7116,8–7225,7] |
| Base85 Prod | vorher | 575,3 [571,9–608,2] | 700,0 [694,7–710,0] | 1311,0 [1279,2–1431,3] |
| Base85 Prod | nachher | 264,4 [255,1–268,3] | 404,2 [388,9–410,2] | 665,5 [655,3–673,5] |
| Z85 Dev | vorher | 10163,8 [9932,9–10294,7] | 8451,2 [8430,4–8722,8] | 18853,2 [18647,8–18918,7] |
| Z85 Dev | nachher | 2903,2 [2865,3–3073,2] | 4394,4 [4291,3–4604,0] | 7254,5 [7180,5–7677,5] |
| Z85 Prod | vorher | 579,4 [569,7–616,5] | 701,9 [693,4–712,4] | 1271,7 [1261,2–1277,5] |
| Z85 Prod | nachher | 259,4 [253,9–266,6] | 403,7 [400,0–412,4] | 658,4 [652,0–674,3] |

## Speicher

[memory.hl](memory.phos) führt für Dev und Prod je einen gesonderten Aufruf
jeder Richtung pro Format und Größe aus. Der globale Zähler im eigenen
Messprogramm leitet die Anfragen an Rusts System-Allocator weiter. Er zählt
erfolgreiche Allokationen und Reallokationen, summiert deren angeforderte
Größen und misst den Höchststand gleichzeitig aktiver Nutzbytes im Aufruf.
Bei einer Reallokation ersetzt die neue Größe die alte. Eingaben, Stack,
Allocator-interne Kopien und Prozess-RSS sind ausgeklammert. Während der
Zeitmessung ist dieser Zähler nicht eingebunden.

**Anfragen / Summe in Bytes / Höchststand in Bytes**. Dev und Prod waren
bei diesen Zählern identisch. Base85 und Z85 haben hier dieselben Werte.

| Richtung | Stand | 0 B | 64 B | 64 KiB |
| --- | --- | ---: | ---: | ---: |
| Alle kodieren | vorher | 0 / 0 / 0 | 3 / 245 / 245 | 3 / 163925 / 163925 |
| Alle kodieren | nachher | 0 / 0 / 0 | 2 / 165 / 165 | 2 / 82005 / 82005 |
| ASCII85 dekodieren | vorher | 0 / 0 / 0 | 4 / 120 / 64 | 14 / 131064 / 65536 |
| ASCII85 dekodieren | nachher | 0 / 0 / 0 | 1 / 64 / 64 | 1 / 65536 / 65536 |
| Base85 und Z85 dekodieren | vorher | 1 / 94 / 94 | 5 / 214 / 158 | 15 / 131158 / 65630 |
| Base85 und Z85 dekodieren | nachher | 0 / 0 / 0 | 2 / 158 / 158 | 2 / 65630 / 65630 |

Go erfasst die Differenzen von `runtime.MemStats.Mallocs` und `TotalAlloc`
über eine weitere Serie. Sie enthalten Laufzeiteffekte und Größenklassen
und sind nur näherungsweise mit den angeforderten Größen vergleichbar.
Bei 64 KiB betrugen sie im zweiten Lauf pro Kodierung 2 Anfragen und
163.840 Bytes, pro Dekodierung 1 Anfrage und 73.728 Bytes. Ein separater
Go-Spitzenwert wurde nicht erhoben.

## Welche Änderung trägt wie viel bei?

Drei zusätzliche Kontrollläufe für ASCII85 Prod mit 64 KiB nahmen jeweils
eine Änderung am neuen Stand zurück. Gleiche Messmethode, Angaben in µs.

| Änderung gegenüber dem neuen Stand | Kodieren | Dekodieren |
| --- | ---: | ---: |
| Keine | 260,2 [257,0–278,0] | 362,2 [354,7–377,6] |
| Alte Vier-Bit-Umwandlungen für `widen` und `octet` | 599,3 [570,8–618,2] | 497,0 [469,8–516,2] |
| `core:text_from_bytes` kopiert das Ergebnis wieder | 282,3 [259,8–304,3] | unverändert im Code |
| Decoder beginnt wieder mit leerer Liste ohne Reservierung | unverändert im Code | 356,4 [347,0–398,9] |

Die größten Zeiteffekte zeigen die Byteumwandlungen. Die Messintervalle
bei der Ausgabekopie und der Reservierung überlappen sich mit dem neuen
Stand. Der belegte Vorteil dieser beiden Änderungen liegt im Speicher.
Die Kopie belegt weitere 81.920 Bytes, der Verzicht auf die Reservierung
erhöht die Zahl der Anfragen von 1 auf 14. Bei ASCII85 mit vielen `z`
kann die Liste weiterhin wachsen. Der Roundtrip in Prod dauert bei 64 KiB
weiterhin rund dreimal so lange wie der Go-Vergleich.
