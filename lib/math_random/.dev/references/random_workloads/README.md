# Aktuelle Simulations-Workloads: Zeit und Allokationsaufrufe

Stand 29.12.2026, Compiler- und stdlib-Stand
`19899dcb65ebb51747f43a9e1d683faeb116d01c`. Das ist eine zusätzliche,
reproduzierbare lokale Messung, keine allgemeine Leistungszusage.
Sie ersetzt nicht die früheren historischen Messwerte in
REVIEW.md (`stdlib/random/REVIEW.md`). Der Produktcode ist in
diesem Nachtrag unverändert.

## Vergleichbare beobachtbare Arbeit

Acht vorab gebaute Legacy-Programme je Profil und ein Go-Programm
mit acht Workload-Modi nutzen denselben expliziten Seed 42. Jede Ausführung prüft **Ausgabe und exakten abschließenden
Rohzustand** gegen eine unabhängige Python-Referenz mit beliebig großen
Ganzzahlen (64-Bit-Modulo und Ablehnungspräfix). Go verwendet eine
separate SplitMix64-Implementierung mit Go-`uint64`-Arithmetik, nicht
`math/rand` oder dessen Verteilungen. Keine Aussage über die Leistung
der Go-Standardbibliothek oder über unterschiedliche Generatoren.

- `raw`: XOR aller 1 Mio. ausgegebenen U64-Wörter.
- `range`: U64-Bereich [7,104) und 200.000 Ergebnisse.
- `choice`: 20.000 relative Indexwahlen auf acht Elementen.
- `shuffle`: je 2.000 Fisher–Yates-Aufrufe auf derselben wiederverwendeten,
  fortlaufend permutierten Acht-Elemente-Liste; alle acht Werte pro
  Aufruf gehen geordnet in den Prüfsummenwert ein.
- `sample`: je 2.000 Vierer-Stichproben ohne Zurücklegen aus acht
  Positionen; Go benutzt einen expliziten Swap-Tail-Referenzpool
  statt Legacys rückwärts dekodierter Ausgabe.
- `weighted`: 20.000 relative Indexwahlen mit ganzzahligen Gewichten
  [0,1,3,7,0,9,2,4].
- `weighted_distinct`: je 2.000 Vierer-Stichproben aus denselben
  Gewichten; je Aufruf werden verbleibende Gewichte genullt und der
  Gesamtwert entsprechend reduziert. Go nutzt eine feste Kopie des
  Arrays, nicht Legacys dynamischen U64-Arbeitspuffer.
- `normal`: je 2.000 konfigurierte Paare mit Mittelwert 10 und
  Standardabweichung 2, zwei separate Summen der Felder. Beide Zahlen
  werden mit relativer Toleranz 1e-12 und absoluter Toleranz 1e-8
  geprüft (die exakte Rohzustandsprüfung bleibt bestehen). Kein
  plattformübergreifender Bitgleichheits- oder Statistiktest.

Die rollende Prüfsumme der übrigen ganzzahligen Fälle ist
`(digest * 131 + value) % 1000000007`, initial null; sie berücksichtigt
alle abgegebenen Indizes/Werte in Reihenfolge. Der Prüfsummen- und
Prozessaufwand ist bewusst enthalten. Go und Legacy haben dieselbe
beobachtbare Aufgabe, aber nicht denselben internen Algorithmus und
nicht dieselben Kosten für Typkonversion, Speicher oder Fehlerprüfung.

## Tatsächlicher Messlauf

Linux x86_64, Kernel 6.18.64, Rust 1.101.0, Go 1.27.4,
Legacy 0.0.2-WIP mit genau obigem Git-Stand. Geteilter Rechner,
alle gemessenen Prozesse mit taskset an logische CPU 0 gebunden; Go GOMAXPROCS=1.
Die Bindung garantiert keine exklusive CPU-Zeit.
Pro Fall je ein Warm-up, dann drei rotierende Reihenfolgen Dev/Prod/Go,
Prod/Go/Dev, Go/Dev/Prod. Kein Prozess wird zur Laufzeit kompiliert.
Zeit umfasst Prozessstart, Berechnung, Prüfsummen und eine Endausgabe,
nicht ausschließlich die Zufallsfunktion; Betriebssystem-Caches wurden
nicht zurückgesetzt. Kurze Prozesse und geteilte CPU schwanken.

Millisekunden Median [Min–Max], letzte Spalte gemessene **Anzahl /
angeforderte Bytes** pro vollständigem Workload (nicht je API-Aufruf) in den
separaten Allokations-Builds; Dev und Prod waren gleich:

| Fall | API-Aufrufe | Legacy Dev (ms) | Legacy Prod (ms) | Go (ms) | Alloc/Realloc / Bytes |
|---|---:|---:|---:|---:|---:|
| raw | 1,000,000 | 390.103 [364.208–423.626] | 65.187 [57.848–75.514] | 5.917 [4.578–8.961] | 0 / 0 |
| range | 200,000 | 80.706 [80.337–87.419] | 14.355 [13.873–15.834] | 4.361 [3.773–10.071] | 0 / 0 |
| choice | 20,000 | 181.981 [164.320–183.512] | 20.622 [19.127–20.681] | 2.777 [2.660–2.956] | 0 / 0 |
| shuffle | 2,000 | 138.824 [136.744–143.727] | 20.456 [15.790–25.293] | 2.837 [2.611–4.346] | 0 / 0 |
| sample | 2,000 | 85.346 [79.636–154.027] | 12.872 [12.526–15.378] | 3.419 [2.424–12.937] | 0 / 0 |
| weighted | 20,000 | 13.838 [13.627–16.170] | 4.115 [3.957–5.778] | 2.907 [2.740–5.091] | 0 / 0 |
| weighted_distinct | 2,000 | 6.827 [6.519–7.319] | 2.652 [2.570–4.443] | 2.201 [2.109–5.695] | 4,000 / 192,000 |
| normal | 2,000 | 15.471 [11.365–18.722] | 4.762 [3.983–5.691] | 6.169 [3.471–6.711] | 0 / 0 |

Alle 24 Warm-ups, 72 Zeitmessungen und 16 getrennten gezählten
Build-Ausführungen bestanden die Ausgabe-/Zustandsprüfung. In dieser
Aufgabe ist die rohe Go-Referenz deutlich schneller als Legacy,
besonders gegenüber Dev. Die kleinen gewichteten/Normal-Aufgaben
liegen nahe dem Prozessstart-Aufwand; daraus lässt sich kein
isolierter Funktionsdurchsatz und kein verlässliches allgemeines
Ranking ableiten. Die früheren Durchsatzmessungen benutzten andere
Compilerstände und Aufrufzahlen; keine kontrollierte Vorher/Nachher-
Optimierung wurde hier gemessen. Keine maschinenabhängige Zeitgrenze.

## Tatsächliche Allokationsmessung

Die separate Messversion fügt ausschließlich in den lokal gebauten
Testprogrammen den bereits vorhandenen
[System-Allocator-Zähler](../../../../text_diff/.dev/references/text_diff/allocations.rs) hinzu.
Der Zähler wird nach der Einrichtung der Eingabe-/Ausgabepuffer auf null
gesetzt, vor Ausgabe abgefragt. Er zählt beobachtete Rust-GlobalAlloc-
Anfragen für alloc, alloc_zeroed oder realloc und die dafür angeforderten
Größen (realloc zählt die neue Größe, **nicht** das Wachstum).
Deallokationen, C-/OS-interne Speicheroperationen, Stack/Peak/RSS,
vorherige Einrichtung und spätere Ausgabe sind nicht gemessen.
Kein dynamisches Einhängen in Prozesse, keine Änderungen am Produkt.
Die Zeitmessungen verwenden **keine** Zähler-Instrumentierung.
Go-Allokationen wurden nicht gemessen.

Kontrollmessung: eine separate lokale Liste nach Reset um 32
Ganzzahlen wachsen lassen; Ausgabe 32 und Summe 496. Der Zähler
meldet in Dev und Prod jeweils 4 Aufrufe, 480 angeforderte Bytes.
Damit ist der Zähler auch auf dem getesteten optimierten Pfad
beobachtbar positiv. Bei `weighted_distinct` wurden je 2.000 Aufrufe
4.000 Anfragen und 192.000 angeforderte Bytes in beiden Profilen
gezählt (hier im Mittel 2 Anfragen / 96 angeforderte Bytes pro Aufruf).
Bei den sieben anderen festen Fällen war der Zähler im Messfenster
null. Das ist keine Garantie für alle Eingabegrößen, Ressourcenarten,
Optimierungsprofile oder Plattformen und keine Messung physischer
Speicherseiten. Die gewichtete Stichprobe verwendet bekanntlich einen
begrenzt großen, temporären Arbeitspuffer; aus der Zählung folgt kein
Widerspruch zu den API-Verträgen.

## Reproduktion

[measure.py](../../legacy/references/random_workloads/measure.py) erzeugt die Legacy-Fixtures und prüft
Go-/Legacy-Ausgaben unabhängig in Python; [reference.go](reference.go)
ist der separate Go-Vergleich. [Unveränderte Rohdaten](results-2026-12-29.json)
enthalten die einzelnen positiven Laufzeiten, Ausgaben, Zählwerte,
Compiler-/Quell-/Binär-Hashes, Reihenfolge und Zusammenfassung. Die
Messung erfordert lokale Rust-, Go- und Python-Werkzeuge; kein
Download oder Produkt-/CI-Dependency. Für genau historischen
Compilerstand zunächst einen separaten Checkout des oben genannten
Produkt-Commits bauen; Benchmarkskript aus diesem Nachtrag aufrufen:

```sh
# CLI auf dem oben dokumentierten Produkt-Commit bauen; Rust 1.101.0.
# Dann aus diesem Benchmark-Checkout:
python3 legacy/tests/references/random_workloads/measure.py \
  --legacy /pfad/zur/exakten/legacy-cli \
  --go "$(command -v go)" \
  --product-commit 19899dcb65ebb51747f43a9e1d683faeb116d01c \
  --cpu 0 --repeats 3 --output random-workloads-local.json
```

CPU-Nummer an den erlaubten lokalen CPU-Satz anpassen oder
`--cpu` weglassen (dann ohne taskset); `--skip-count` lässt die
separaten Allokations-Builds weg; `--cases` erlaubt einzelne Fälle.
Das Skript prüft die Git-Kennung der Debug-CLI passend zum Produktstand,
erfasst deren Hash, benutzt einen neuen lokalen Buildcache und
schreibt nach jedem erfolgreichen Fall Rohdaten mit `complete`-Status.
Ein anderer Rechner wird andere Zeitwerte liefern.
Ausschließlich gewöhnliche reproduzierbare Simulationen.
