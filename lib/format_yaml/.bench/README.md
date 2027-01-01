# format:yaml · Historischer Vergleich vom 29.12.2026

Apple M1 Max, Darwin 27.3.0 arm64, Legacy 0.0.2 auf der Basis von
`scan` 3a84df0ff454, rustc 1.100.1, Go 1.27.5, GOMAXPROCS=1. Die
Planungsfassung 25c7971 besitzt keinen YAML-Export für einen Vorhervergleich.

Die folgenden Messwerte stammen aus der Zeit vor den Änderungen an
`utf8_next`, `utf8_peek` und dem YAML-Parser. Eine neue Messung auf der
Scannerbasis `0b9c5dafbcd6` steht noch aus.

## Wiederholung auf dem ARM64-Mac

Aus `legacy/` in einem sauberen Checkout ohne parallele Builds, Tests oder
andere Last ausführen. Die Go-Referenz `go.yaml.in/yaml/v3@v3.0.5` muss
im lokalen Modulcache vorliegen. Bei eigenem Build-Verzeichnis vorher
`compiler` auf den frisch aus diesem Checkout gebauten Legacy setzen.

```sh
(
  set -eu
  test "$(uname -sm)" = "Darwin arm64"
  test -z "$(git status --porcelain)"
  if test -z "${compiler:-}"; then
    cargo build --locked
    compiler="$PWD/target/debug/legacy"
  fi
  out=$(mktemp -d "${TMPDIR:-/tmp}/yaml.XXXXXXXX")
  echo "$out"
  {
    git log -1 --format='%H %T %P'
    uname -srm
    sysctl -n machdep.cpu.brand_string
    rustc -Vv
    go version
    python3 --version
  } > "$out/host.txt"
  python3 -E benchmarks/yaml/run.py "$compiler" "$out/results.csv" > "$out/summary.txt"
  test "$(wc -l < "$out/results.csv")" -eq 232
  cat "$out/summary.txt"
)
```

Der neue Ordner enthält Host und Revision, 231 Einzelmessungen und
eine Zusammenfassung je Eingabe, Containeranzahl, Bytezahl, Engine und
Operation. Die letzten fünf Spalten geben Median, Minimum und Maximum
der Nanosekunden sowie die Mediane von Allokationen und angeforderten
Bytes je Operation an. Die historischen Daten bleiben erhalten.

Der Treiber legt ein temporäres, offline gebautes Referenzprogramm an.
Go-Pakete werden nicht heruntergeladen. Build und Tests von Legacy
benötigen weder Go noch eine YAML-Bibliothek. Der Rust-Messrahmen
linkt direkt die vom aufgerufenen Compiler erzeugten Dev- bzw. Prod-rlibs.
Er selbst wird jeweils mit Optimierungsstufe 3 und Überlaufprüfungen gebaut.

## Methode

Eine leere Liste, drei und 1.024 Container. Pro Eintrag ein boolesches Feld,
ein Image mit Doppelpunkt, eine Liste zweier Zahlen und eine individuelle
Zone. Die kompakten Eingaben sind gleichzeitig gültiges JSON und YAML.
Für den zweiten Lesetest schreibt Go-YAML dieselben Daten im Blockstil.
Alle Parser erhalten je Format identische Bytes. Der Encoder bekommt
jeweils einen bereits aufgebauten Baum. Go-YAML schreibt Blockstil,
Legacy und Go-JSON erzeugen dieselben kompakten Bytes.

Python liefert das unabhängige kompakte Soll, Rust konstruiert den
vollständigen typisierten Sollbaum separat. Der Messrahmen vergleicht
vor und nach jeder Serie Baum bzw. Bytes. Go prüft den vollständigen
Inhalt gegen das Soll, zusätzlich den Rückweg und die Ausgabebytes.
Die Prüfung und das Lesen der Dateien liegen außerhalb der Zeitmessung.
Der Test behandelt ein Dokument. Go verwendet dynamische Listen und
Maps, Legacy geordnete Knoten mit eigenem Zahlentext.

Sieben Durchläufe mit rotierender Startreihenfolge und 1.000, 250 bzw.
3 Operationen pro Stichprobe. Die [231 Rohmessungen](results.csv)
enthalten Nanosekunden und Speicher pro Operation. Go misst TotalAlloc
und Mallocs über runtime.MemStats. Legacy zählt Allokationen einschließlich
Reallokationen und angeforderte Bytes separat in einem zweiten Binary.
Die Zeitmessung läuft ohne diesen Zähler. Die Speicherwerte beschreiben
kumulierte Anforderungen, keinen Spitzenverbrauch oder RSS. Go rundet
Größenklassen und kann Speicher später einsammeln. Legacy gibt das
Ergebnis im Messzyklus wieder frei. Die Laufzeiten enthalten keine
Prozessstarts. Einzelne Ausreißer sind in den Rohdaten enthalten.

## Ergebnisse

Median in µs für 1.024 Einträge, jeweils Minimum bis Maximum in Klammern.

| Operation | Legacy Dev | Legacy Prod | Go-YAML | Go-JSON |
| --- | ---: | ---: | ---: | ---: |
| Lesen, 64.427 B kompakt | 10.846 (10.746–11.119) | 1.447 (1.376–1.592) | 6.773 (6.365–7.447) | 1.309 (1.284–1.366) |
| Lesen, 72.618 B Block | 13.822 (13.520–49.478) | 1.642 (1.538–2.083) | 7.553 (7.211–8.417) | entfällt |
| Schreiben | 5.872 (5.770–5.957) | 806 (767–889) | 7.586 (7.073–8.563) | 415 (414–454) |

Median der Speicheranforderungen als Anzahl und Bytes für 1.024 Einträge.

| Operation | Dev und Prod | Go-YAML | Go-JSON |
| --- | ---: | ---: | ---: |
| Kompakt lesen | 24.586 / 1.227.776 | 62.518 / 3.298.917 | 20.492 / 649.842 |
| Block lesen | 30.730 / 1.234.858 | 73.777 / 3.258.474 | entfällt |
| Schreiben | 6.158 / 450.552 | 26.672 / 19.063.906 | 1.027 / 73.845 |

Für drei Einträge liegen die Prod-Mediane beim Lesen von 184 kompakten
Bytes und beim Schreiben bei 4,39 und 2,64 µs. Go-YAML braucht 26,33 und
15,40 µs, Go-JSON 4,32 und 1,39 µs. Für die leere Liste sind es in Prod
77 und 43 ns gegenüber 3.155 und 1.452 ns für Go-YAML.

Legacy Prod ist in diesen Fällen schneller als das umfangreichere
Go-YAML. Die Zusatzkosten des geordneten Baums und der Duplikatprüfung
bleiben gegenüber Go-JSON sichtbar, insbesondere beim Schreiben.
Im ersten Versuch mit temporären Strings für Satzzeichen fielen beim
großen Schreiben 31.759 Anforderungen und 476.153 Bytes an. Direkt
geschriebene Zeichen verringern vor allem die Anzahl. Es gibt keine
allgemeine Aussage zur vollständigen YAML-Grammatik und kein Zeit-Gate.
