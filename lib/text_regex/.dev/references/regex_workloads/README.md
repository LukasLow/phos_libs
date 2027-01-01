# Historisch · Festes Regex-Subset: Kompilieren und Wiederverwenden

Stand 29.12.2026 auf Compiler-/Stdlib-Commit
`319c5a3f00c9f994103b3d621ece4f2a3e5d1fbb` (Stackbasis scan
`0b9c5dafbcd6eee5b1cef7924064403a1a63799c`). Nur gewöhnliche kurze
Textbeispiele für die damals implementierte Teilgrammatik, keine
allgemeine RegExp-Kompatibilität, keine Aussage über andere Musterformen.

## Gemeinsame Referenzfälle und beobachtbare Arbeit

Vier kurze Muster (`café`, `[A-C]ä`, `^Grün$`, `blau|rot`) mit
je einem Treffer und einem Nichttreffer auf kurzen alltagssprachlichen
UTF-8-Texten. Ohne Zeilenumbrüche, ohne Gruppen oder Wiederholungen.
Alle Suchen beginnen bei Byte 0. Die Anker bezeichnen absolute
Textgrenzen. Die Python-Referenz nutzt dafür `\Z` statt des dort
weiteren Standard-$-Verhaltens. Go verwendet seine reguläre
`regexp`-Standardbibliothek und nur diese gemeinsame Teilgrammatik
(linksbündig frühester Treffer, Zweige in Quellreihenfolge).

Vor jeder Messreihe wurde jede der acht einzelnen Byte-Spannen
in Dev, Prod und Go direkt geprüft, einschließlich Nichttreffer.
Die Python-Referenz übersetzt ihre Skalarpositionen in UTF-8-Bytes;
die tatsächlichen 24 Ergebnisse sind einzeln in den Rohdaten archiviert.
Die Legacy-Aufrufe nutzen Pattern-/Textbytebudget 64 und Arbeitsbudget
4096; Go hat diese expliziten API-Budgets nicht.

Je 5.000 Schleifen über die acht Muster-/Text-Paare:

- `compile`: 40.000 öffentliche Kompilieraufrufe und **keine**
  Suche. Legacy beobachtet die Länge der öffentlichen Atomliste,
  Go die Bytezahl des erhaltenen Musters (`Regexp.String()`).
  Diese beobachteten Vertragsdetails unterscheiden sich ausdrücklich;
  die Prüfsummen werden je Implementierung unabhängig erwartet.
  Kein Vergleich gleicher interner Repräsentationen.
- `compile_find`: 40.000 Kompilier- und 40.000 Suchaufrufe mit
  je einer neu kompilierten Pattern-Instanz.
- `reuse_find`: je Muster einmal kompilieren (4 Kompilieraufrufe
  insgesamt), dann dieselben 40.000 Suchaufrufe in derselben Reihenfolge;
  die vier bereits erstellten Muster werden wiederverwendet.

Die rollende Prüfsumme lautet `(digest * 131 + value) % 1000000007`,
initial null. Bei Suche werden Treffer-Start und -Ende jeweils um 1
erhöht gefaltet; Nichttreffer ergeben zwei Nullen. Die Zahl der Treffer,
Such- und Kompilieraufrufe wird ebenfalls ausgegeben. `compile_find`
und `reuse_find` stimmen bis auf die separat ausgegebene Zahl der
Kompilieraufrufe exakt überein: Digest 982278304, Treffer 20000,
Suchen 40000, Kompilierungen 40000 bzw. 4. In `compile` beträgt
der erwartete Digest 247435662 in Dev/Prod und 150767321 in Go,
je 40000 Kompilierungen. Jeder Messlauf wird gegen die unabhängige
Python-Referenz geprüft. Die zusätzliche direkte Einzelspannenkontrolle
ist nicht Teil der Zeitmessung.

## Tatsächliche Messung

Linux x86_64, Kernel 6.18.64, Rust 1.101.0, Go 1.27.4,
Legacy 0.0.2-WIP (exakter obiger Git-Stand). Geteilter Rechner,
gemessene Prozesse per taskset an logische CPU 0 gebunden,
GOMAXPROCS=1. Das sichert keine exklusive CPU-Zeit.
Ein voriger Pilot (100 Schleifen, eine Messrotation) bestätigte, dass
alle drei Fälle im begrenzten Zeitrahmen ausführbar sind.
Die nachstehende finale Reihe wurde mit unverändertem Harness
inklusive direkter Spannenkontrolle neu ausgeführt. Vorab gebaute
Programme, je Fall ein Warm-up pro Profil/Sprache, drei Messrunden
mit Reihenfolge Dev/Prod/Go, Prod/Go/Dev, Go/Dev/Prod.
Betriebssystem-Caches wurden nicht zurückgesetzt.

Millisekunden Median [Min–Max], inklusive Prozessstart, Einrichtung
(auch die vier vorbereiteten Muster im Reuse-Fall), Schleife,
Prüfsummen und einer Endausgabe; keine Compiler-/Linkerzeit:

| Modus | Legacy Dev (ms) | Legacy Prod (ms) | Go (ms) |
|---|---:|---:|---:|
| compile | 32.644 [31.561–34.354] | 8.418 [7.115–8.564] | 67.097 [66.028–68.943] |
| compile_find | 117.566 [117.485–118.787] | 18.100 [18.069–18.402] | 63.906 [62.971–64.943] |
| reuse_find | 92.156 [87.957–97.261] | 13.518 [13.398–13.692] | 9.639 [8.602–13.096] |

Alle neun Warm-ups, 27 gemessenen Prozesse und die 24 einzelnen
Referenzspannen bestanden. Innerhalb dieser festen Aufgabe senkt die
Wiederverwendung gegenüber dem Neukompilieren pro Suche den gemessenen
Gesamtzeit-Median in beiden Legacy-Profilen (Dev grob 22 %, Prod grob
25 %), in Go stärker. Der Unterschied ist **keine isolierte
Kompilierzeit**: Lebensdauer, Allokation, Schleifen-/Prüfaufwand und
Programmaufbau unterscheiden sich. Legacys öffentliche Suche prüft
auch bei Wiederverwendung das gespeicherte Tokenmuster und die
expliziten Grenzen, also nicht bloß den Vergleich der Textzeichen.
Go benutzt eine andere Engine mit breiterem Funktionsumfang und
anderen Repräsentationen; aus den drei lokalen Laufzeiten folgt
keine allgemeine Leistungsrangfolge. Kurze Prozesse und geteilte
CPU schwanken. Keine maschinenabhängige Zeitgrenze.

Die Zeitreihe oben verwendet **keine Allokations-Instrumentierung**.
Die nachstehende, unabhängige Messreihe zählt Anfragen an den
Rust-Allocator, nicht Laufzeiten und nicht physische Speicherbelegung.

## Separat gezählte Allokationsanfragen

Gleiche acht gewöhnliche Muster-/Text-Paare und dieselben expliziten
Suchbudgets wie oben, derselbe exakte Produkt-Commit. In dieser
separaten Reihe 1.000 Schleifen über die acht Paare, also 8.000
Such- bzw. Neukompilieraufrufe je nach Modus. Die gezählten Programme
werden ausschließlich lokal aus der unveränderten Fixture
`measure.py` erzeugt; `measure_allocations.py` fügt zwei
Messpunkte und den bereits vorhandenen
[System-Allocator-Zähler](../../../../text_diff/.dev/references/text_diff/allocations.rs) hinzu.
Keine Instrumentierung fremder Prozesse und keine Änderung am
Produktcode. Die vollständige Zeitmessreihe und ihre Rohdaten
bleiben unverändert.

Der Zähler wird vor dem definierten Messfenster auf null gesetzt
und vor der Endausgabe abgefragt. Für `compile` und `compile_find`
beginnt das Fenster unmittelbar vor der Schleife. Für
`reuse_loop` beginnt es erst nach den vier vorbereiteten Mustern:
nur die 8.000 Suchaufrufe und ihr Schleifen-/Prüfsummenaufwand.
`reuse_total` zählt dasselbe Programm in einem separaten Build
mit Reset unmittelbar **vor** den vier Kompilierungen; damit
sind die vier Kompilierungen und die anschließende Suchschleife
eingeschlossen. Andere Einrichtung ist jeweils vorher abgeschlossen.
Ausgabe und Zählwertausgabe erfolgen erst nach der Abfrage;
es werden keine Zeitwerte dieser Builds aufgezeichnet.

Der lokale Zähler beobachtet `GlobalAlloc::alloc`,
`alloc_zeroed` und `realloc` und leitet sie unverändert an
Rust `System` weiter. Bei `realloc` zählt die angeforderte
Ersatzgröße, nicht die Differenz zur alten Größe. Keine Zählung
von Deallokationen, C-/OS-internen Operationen, Stack-,
Peak-/Live-Speicher oder RSS; keine Aussage über physische
Speicherseiten. Go wurde nicht instrumentiert, kein Vergleich
seiner Allokationen mit Legacy. Kein Rückschluss von diesen
Zahlen auf sämtliche Muster, Eingaben oder Optimierungsprofile.

Positivkontrolle: Eine separate lokale Liste nach Reset um 32
Ganzzahlen wachsen lassen; die Ausgabe war Länge 32 und Summe
496. Der Zähler meldete in Dev und Prod je 4 Anfragen und
480 angeforderte Bytes. Damit wurde auch im getesteten
optimierten Build tatsächlich eine positive Zählung beobachtet.

Je Variante und Profil drei unabhängige gezählte Ausführungen
(24 insgesamt) mit Python-Prüfung aller Ausgaben.
Alle Zählwerte wiederholten sich exakt in Dev und Prod.
Die folgenden Werte gelten jeweils **pro ganzem Workload**
eines Profils, nicht pro Einzelaufruf:

| Gezähltes Fenster | Anfragen (alloc/alloc_zeroed/realloc) | Angeforderte Bytes |
|---|---:|---:|
| compile | 22,000 | 374,000 |
| compile_find | 30,000 | 476,000 |
| reuse_loop | 8,000 | 102,000 |
| reuse_total | 8,011 | 102,187 |

Im `compile`-Fenster entsprechen 22.000 Anfragen und 374.000
angeforderte Bytes bei 8.000 Kompilieraufrufen in dieser
Fixture durchschnittlich 2,75 Anfragen und 46,75 Bytes pro
Aufruf. Die Suchschleife mit wiederverwendeten Mustern und
Textliteralen in den Aufrufargumenten ergibt in diesem Fenster
durchschnittlich 1 Anfrage und 12,75 angeforderte Bytes je
Schleifensuche, **nicht** null. Diese Zählung umfasst die
Materialisierung von Eingabewerten am Aufrufort; sie ist
keine isolierte Zählung innerhalb der Regex-Implementierung.
Die folgende Kontrollmessung trennt diese Fälle genauer.
Die zusätzliche Einbeziehung der vier vorbereitenden
Kompilierungen ergibt 8.011 statt 8.000 Anfragen und
102.187 statt 102.000 angeforderte Bytes. Diese beobachtete
Differenz zweier separat gezählter Ausführungen ist kein
Nachweis bestimmter Allokationsstellen im inneren Algorithmus.
Bei Neukompilieren und Suche gegenüber Wiederverwendung
sind die beobachteten Treffer und Byte-Spannen unverändert:
Digest 295073009, 4.000 Treffer und 8.000 Suchen, 8.000
bzw. vier Kompilierungen. `compile` bestätigt Digest
693676810 und 8.000 Kompilierungen. Alle Ausgaben stimmen
mit der unabhängigen Referenz überein.

[measure_allocations.py](../../legacy/references/regex_workloads/measure_allocations.py) und
[separate Allokations-Rohdaten](allocations-2026-12-29.json)
enthalten die vollständigen Quell-/Binär-/Werkzeug-Hashes,
beide Positivkontrollen, Zählwerte aller 24 Ausführungen,
Messfenster und erwartete/beobachtete Prüfsummen. Kein
Zeitvergleich instrumentierter Programme oder Speicheräquivalenz
der unterschiedlichen Engines.

## Ergänzender Kontrollversuch: bereits vorhandene Eingabetexte

Die acht wörtlichen Eingabetexte des vorigen Reuse-Falls umfassen
zusammen genau 102 UTF-8-Bytes pro Runde. Der gemessene Wert
von 102.000 angeforderten Bytes bei 1.000 Runden legt deshalb
nahe, dass dieser Fall auch die Erzeugung der Strings am
Aufrufort umfasst.

Dies wurde mit einer zweiten, getrennten, kalibrierten A/B-Messung
geprüft: ein Literal-Build hat exakt dieselbe erzeugte Quelle
wie der bereits gemessene `reuse_loop`-Fall. Im Prebound-Build
werden ausschließlich die acht unveränderten Texte als
acht lokale `Str`-Bindungen **vor** dem Reset eingerichtet.
Innerhalb der identischen Schleife werden statt der Literale
die gebundenen Identifikatoren an `find` übergeben. Beide Fälle
kompilieren die vier Regex-Muster vor dem Reset und suchen
8.000-mal, mit derselben Reihenfolge, denselben Budgets und
derselben Prüfsumme. Die Vorbereitungsallokationen für Muster
und bereits vorhandene Texte sind in diesem Messfenster
ausdrücklich nicht enthalten.

Die tatsächliche Rust-Ausgabe von `legacy emit` für genau
diese Fixture-Quellen bestätigt in Dev **und** Prod
exemplarisch den Unterschied:

```rust
// Literal: im Schleifenrumpf.
regex::find(&pattern0, &String::from("Ein café am Markt"), 0, 64, 4096)
// Prebound: String::from vor dem Reset, danach im Schleifenrumpf.
let mut input00 = String::from("Ein café am Markt");
regex::find(&pattern0, &input00, 0, 64, 4096)
```

Der zweite Aufruf leiht den vorhandenen String. Das ist der
konkrete beobachtete Codegen-Fall, keine allgemeine Aussage
über andere Typen oder Aufrufkontexte. Der Compilerstand und
der Zähler sind dieselben wie in der vorigen Messreihe.

Die separate Positivkontrolle war erneut in Dev/Prod jeweils
4 Anfragen / 480 angeforderte Bytes, Ausgabe Länge 32 und
Summe 496. Drei Ausführungen je Variante und Profil, 12
gezählte Prozesse insgesamt; alle Zählwerte wiederholten sich
exakt. Jeweils pro gesamter Schleife:

| Eingabe | Dev Anfragen / angeforderte Bytes | Prod Anfragen / angeforderte Bytes |
|---|---:|---:|
| Literal im Schleifenaufruf | 8,000 / 102,000 | 8,000 / 102,000 |
| Acht vorab gebundene Texte | 0 / 0 | 0 / 0 |

Alle Ausgaben: Digest 295073009, 4.000 Treffer und 8.000
Suchaufrufe, vier vorbereitet kompilierte Muster. Die unveränderte
Fixture bestätigt also den früheren Literalwert; wenn die Texte
vorhanden sind, beobachtete der Zähler **in der gemessenen
Suchschleife dieser festen Fälle** keine Anfragen.
Das lokalisiert die vorherigen Anfragen in diesem kontrollierten
Vergleich zur Eingabematerialisierung am Aufrufort. Es ist weder
eine Allokationsfreiheit aller Regex-APIs und Eingaben noch ein
Nachweis über Stack-/C-/OS-internen oder physischen Speicher.
Auch die Allokationen der acht vorherigen Textbindungen und
vier Muster sind hier absichtlich außerhalb des Fensters.
Keine Zeiten der gezählten Programme und keine Go-
Allokationsmessung.

[measure_prebound_text.py](../../legacy/references/regex_workloads/measure_prebound_text.py) und
[separate A/B-Rohdaten](prebound-text-2026-12-29.json) erfassen
die Quell-, Werkzeug- und Binär-Hashes, beide Kalibrierungen,
alle 12 ausgeführten Zählungen und identischen Prüfsummen.
Die ursprünglichen Zeit- und Alloc-Rohdaten bleiben unverändert.

## Reproduktion

[measure.py](../../legacy/references/regex_workloads/measure.py) generiert die Legacy-Programme,
[reference.go](reference.go) implementiert den Go-Vergleich.
[Unveränderte finale Rohdaten](results-2026-12-29.json) enthalten
einzelne Laufzeiten, Ausgaben, bytegenaue Referenzen,
Kompilier-/Suchzählwerte, Werkzeug-/Quell-/Binär-Hashes sowie
Reihenfolge und Zusammenfassung. Die Fixtures sind keine
Build-/Testabhängigkeit des Produkts und benötigen kein Netzwerk.

Baue die Debug-CLI aus dem oben angegebenen Produkt-Commit
mit Rust 1.101.0 in einem separaten Checkout, dann führe das
Skript aus diesem Benchmark-Checkout aus:

```sh
python3 legacy/tests/references/regex_workloads/measure.py \
  --legacy /pfad/zur/exakten/legacy-cli \
  --go "$(command -v go)" \
  --product-commit 319c5a3f00c9f994103b3d621ece4f2a3e5d1fbb \
  --cpu 0 --rounds 5000 --repeats 3 --output regex-workloads-local.json
```

CPU-Nummer an den erlaubten lokalen CPU-Satz anpassen oder
`--cpu` weglassen. Das Skript prüft die Git-Kennung der angegebenen
CLI, erfasst ihre Hashes, erzeugt einen neuen lokalen Buildcache
und schreibt nach jeder abgeschlossenen Messgruppe Rohdaten
mit `complete`-Status. Die Zeitwerte sind lokal und nicht reproduzierbar
bitgleich; die acht Spannen und die ausgegebenen Zähl-/Digestwerte
müssen dagegen vollständig übereinstimmen.

Separat, mit derselben exakten Produkt-CLI (ohne Go-Programm,
ohne taskset oder Zeitmessung):

```sh
python3 legacy/tests/references/regex_workloads/measure_allocations.py \
  --legacy /pfad/zur/exakten/legacy-cli \
  --product-commit 319c5a3f00c9f994103b3d621ece4f2a3e5d1fbb \
  --rounds 1000 --repeats 3 --output regex-allocations-local.json
```

Der Zähler-Lauf verifiziert die ursprüngliche Fixture anhand ihrer
Quell- und Fallliste aus der Zeitreihe und die Git-Kennung der CLI.
Er baut alle gezählten Programme und die Positivkontrolle in einem
neuen lokalen Cache; andere Systeme können andere Zählwerte ergeben,
die Ausgabe-/Digestprüfungen müssen weiterhin vollständig stimmen.

Der separate Prebound-Kontrollversuch (gleiche exakte CLI,
vorige Count-Fixture und ihre Rohdaten als Referenz):

```sh
python3 legacy/tests/references/regex_workloads/measure_prebound_text.py \
  --legacy /pfad/zur/exakten/legacy-cli \
  --product-commit 319c5a3f00c9f994103b3d621ece4f2a3e5d1fbb \
  --repeats 3 --output regex-prebound-local.json
```

Das Skript prüft den wörtlichen Kontroll-Quellhash gegen den
vorherigen `reuse_loop`-Build. Die acht Textwerte werden nur
im Prebound-Fall vor den Reset verschoben. Wie bei der vorigen
Zählung sind die konkreten Zählerwerte lokal, die erwarteten
Ausgaben müssen vollständig übereinstimmen.
