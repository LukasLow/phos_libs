# Symboltabellen und Datei-Overlays

Die [ergänzende Overlay-Messung](overlays.md) vergleicht einzelne neue
Schlüssel, wenige Änderungen und disjunkte Mengen mit einer geordneten
Go-Variante. Sie beschreibt die aktuelle Pufferreservierung.

Die erste F1-Messung vergleicht den ursprünglichen Stand mit der
kombinierten Overlay-Operation und einer Go-Implementierung.
[Alle Einzelwerte](results.txt) enthalten
auch die leere Eingabe, die bisherige Baum-API und den unveränderten
Zweischritt aus Kopieren und Merge auf dem neuen Stand.

## Ergebnisse vom 29.12.2026

Apple M1 Max, arm64, macOS 27.3.1, Rust 1.100.1, Go 1.27.5, Legacy 0.0.2
Prod. Neun Stichproben je Variante. Die Tabelle zeigt Median und
Quartile Q1–Q3 je Gesamtdurchlauf. RSS ist der maximale residente
Prozessspeicher, als Median über die neun Prozesse.

| Pfade | Fall | µs | Q1–Q3 µs | Allokationen | Bytes kumuliert | RSS KiB |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 512 | Dicht vorher | 81,0 | 79,6–81,9 | 515 | 36998 | 1840 |
| 512 | Dicht jetzt | 39,6 | 39,6–40,5 | 515 | 36998 | 1872 |
| 512 | Go | 31,6 | 31,4–32,2 | 516 | 39640 | 8032 |
| 512 | Overlay vorher | 127,9 | 126,9–129,0 | 1303 | 82263 | 1904 |
| 512 | Overlay kombiniert | 125,9 | 125,7–127,7 | 1159 | 105356 | 1984 |
| 512 | Go Overlay | 42,2 | 41,6–43,5 | 661 | 83576 | 8544 |
| 32768 | Dicht vorher | 8510 | 8224–8750 | 32771 | 2429380 | 8384 |
| 32768 | Dicht jetzt | 4289 | 4136–4640 | 32771 | 2429380 | 8416 |
| 32768 | Go | 3453 | 3404–3831 | 32898 | 2533936 | 16256 |
| 32768 | Overlay vorher | 13164 | 13053–13482 | 85023 | 6027843 | 10944 |
| 32768 | Overlay kombiniert | 12325 | 12255–12410 | 74788 | 7141272 | 11568 |
| 32768 | Go Overlay | 4552 | 4511–4596 | 41301 | 5351576 | 19888 |

### Wo die Zeit bleibt

Mediane für 32768 Pfade in µs. Der Gesamtwert umfasst auch Freigaben
und Messaufwand. Die Mediane einzelner Phasen sind nicht additiv.

| Schritt | Vorher | Jetzt | Go |
| --- | ---: | ---: | ---: |
| Dichten Index aufbauen | 1723 | 1205 | 1528 |
| 98304 Treffer prüfen | 6575 | 2771 | 1938 |
| Ausgangstabelle für Overlay aufbauen | 5479 | 5455 | 1511 |
| Änderungen aufbauen | 1198 | 1194 | 802 |
| Ausgangstabelle kopieren | 667 | entfällt | 426 |
| Änderungen einfügen | 982 | entfällt | 420 |
| Unabhängige Sicht insgesamt erzeugen | 1668 | 1152 | 841 |
| Alle Einträge nach Schlüssel entnehmen | 4146 | 3890 | 1382 |

**Dichter Pfad.** Für vertrauenswürdige Symbole verarbeitet string_hash
die UTF-8-Bytes wortweise. Das letzte Wort kann sich mit dem vorigen
überlappen. Das spart eine Kopie des Endstücks. Ein isolierter Vorversuch
mit gepuffertem Endstück benötigte für die große Suche 3244 µs, die
überlappende Variante in zwei Läufen 2780 und 2771 µs. Die bisherige
DefaultHasher-Variante brauchte in den beiden Vergleichsläufen 5803
und 6575 µs. Der Import und der frei wählbare Hash-Callback bleiben
erhalten. Hashwerte sind kein persistentes Format. SecureMap und der
Leser für fremde HLM1-Daten benutzen den geschlüsselten RandomState.

Die Suche allokiert in beiden Sprachen nichts. Jede Legacy-Suche ruft
den gewählten Hasher auf und vergleicht die Schlüssel in der Bucket-Kette.
Für eine Kette der Länge d braucht ein vollständiger Durchlauf d(d+1)/2
Vergleiche. Aus der gemessenen Belegung folgen für die drei Durchläufe
134607 Vergleiche vorher und 134556 jetzt. Die größte Kette wuchs von
sechs auf sieben. Bei 512 Schlüsseln waren es 2079 und 2076 Vergleiche.
Der Zeitgewinn kommt also bei nahezu gleicher Vergleichszahl zustande.
Beim Aufbau sind 32768 eigene Schlüsselkopien und drei Puffer die 32771
Anforderungen. Der dichte Index bleibt bei beiden Größen etwa 25 Prozent
langsamer als Go. Die Messung isoliert keine einzelnen CPU-Instruktionen.

**Overlay.** `map:overlay` liefert eine eigenständige sortierte Baum-Map.
Es übernimmt die 8192 geänderten Paare und kopiert nur die 24576
überlebenden Basiseinträge. `clone` plus `merge(Replace)` kopiert zuerst
alle 32768. Der kombinierte Weg senkt die Allokationen für die Sicht
von 37794 auf 27559. Der Puffer für sortierte Paare und die Sammlung
in den Baum erhöhen aber die kumulierten Anforderungen um 1113429 Bytes
und den gemessenen Prozesshöchststand um 624 KiB. Für 512 Pfade überlappen
die Zeitquartile. Die bisherige Kombination bleibt verfügbar. Go teilt bei
maps.Clone unveränderliche Stringdaten und braucht in dieser Phase nur 130
Allokationen für den großen Fall.

Die größten verbleibenden Unterschiede beim Overlay liegen im Aufbau des
geordneten Baums und der Entnahme nach Schlüssel. Zusammen dauerten beide
9,35 ms gegenüber 2,89 ms für die Go-Hashtabelle. Sie bleiben selbst bei
kostenloser Kopie bestehen. Bei festen Schlüssellängen kosten diese beiden
Schritte im Baum O(n log n), im Hashindex im Mittel O(n), bei vollständiger
Kollision O(n²). Das Zusammenführen der sortierten Folgen benötigt O(n + m)
Zeit und temporäre Plätze vor dem Einsammeln in den Baum. Die Ergebnisse
sind lokale Messungen ohne Leistungsfreigabe.

## Reproduktion

Diese historischen Messungen benötigen einen passenden lokalen Legacy-Checkout
mit der ursprünglichen Benchmark-Quelle, einen gebauten Legacy-Compiler,
Rust, Python 3.9+, Git, tar und Go 1.21+ auf macOS oder Linux.
Aus dem Ordner `legacy/` dieses Checkouts aufrufen. `PHOS_LIBS` zeigt auf
den absoluten Pfad zu diesem Paket-Repository. `BASE` bezeichnet eine lokale
Git-Revision vor Einführung der kombinierten Overlay-Operation.

```sh
python3 "$PHOS_LIBS/lib/data_map/.dev/legacy/benchmarks/measure.py" "$PWD/target/debug/legacy" --base "$BASE"
```

[measure.py](../.dev/legacy/benchmarks/measure.py) liest die frühere Stdlib über
`git archive` und baut
mit demselben CLI beide Bibliotheken in getrennten leeren Caches.
[workload.rs](workload.rs) bindet jeweils die erzeugte Prod-rlib mit
`rustc -O` ein. [benchmark.go](benchmark.go) läuft mit `GOMAXPROCS=1`.
Die Reihenfolge wechselt pro Stichprobe. Nach einem Aufwärmlauf folgen
10000, 96 bzw. 6 Wiederholungen. Q1 und Q3 sind der dritte und siebte
sortierte Wert. Der leere Fall zeigt vor allem die Kosten der Zeitstempel.

Für jedes n gibt es n verschiedene Pfade `src/pkg{i % 53}/module{i}.hl`.
Beide Seiten kopieren die Schlüssel beim Einfügen. Jede Stichprobe prüft
jeden gelesenen Wert und jeder Prozess meldet eine Prüfsumme, die der
Treiber unabhängig berechnet. Ein fehlender Schlüssel bricht die Messung ab.

- Symboltabelle aufbauen und dreimal in der Folge `137*i mod n` abfragen.
  `legacy` verwendet insert und get, `tree` verwendet put und get. Beide
  bauen den unveränderten B-Baum auf. `dense` reserviert n Plätze mit
  string_hash, Seed 7 und Lastgrenze 75 Prozent. Go gibt n als Hinweis an make.
- `overlay` und `fused` bauen den Ausgangsbaum und setzen in einem zweiten
  Baum jeden vierten Eintrag auf −i−1. `materialize` umfasst bei `overlay`
  die beiden einzeln gemessenen Schritte clone und merge. `fused` verwendet
  den kombinierten Aufruf. Go nutzt maps.Clone und maps.Copy. In jedem Fall
  bleibt die Quelle bis zur vollständigen Entnahme der Kopie in Pfadfolge
  erhalten. Jeder Wert und der leere Endzustand werden geprüft.
- Allokationen werden pro Stichprobe in einem separaten Durchlauf erfasst.
  Rust zählt Anforderungen am System-Allocator mit `--cfg memory`, Go die
  Differenzen von Mallocs und TotalAlloc einschließlich Größenklassen und
  Laufzeitkosten. Peak-RSS stammt aus wait4 für den Zeitmessprozess und
  umfasst Eingaben, Laufzeit, Aufwärmen und bei Go die spätere Zählung.
  Er ist kein Maß für die isolierte Größe der Map.
