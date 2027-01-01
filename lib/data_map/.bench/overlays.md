# Overlay mit neuen und ersetzten Schlüsseln

Die erste Messung verwendete ausschließlich Ersetzungen. Dieser Nachtest
vergleicht die bisherige Reservierung für die größere Eingabe mit der
neuen Reservierung für die Summe beider Eingabegrößen.
[Alle Phasen und Quartile](overlay-results.txt) sind in ns angegeben.
Die Messung verwendet dieselben Tools und Profile wie der
[erste Vergleich](README.md). Die [Voraussetzungen](README.md#reproduktion)
gelten auch hier. Als `BASE` den Stand mit kombinierter Overlay-Operation
vor der Änderung der Pufferreservierung wählen.

```sh
python3 "$PHOS_LIBS/lib/data_map/.dev/legacy/benchmarks/measure.py" "$PWD/target/debug/legacy" --base "$BASE" --overlays
```

## Eingaben und Gegenproben

Alle Tabellen besitzen ihre Schlüssel. Der Ausgangsbaum enthält n Pfade
`src/pkg{i % 53}/module{i}.hl` mit Wert i. Die Änderungen schreiben −i−1.

| Fall | Geänderte Schlüssel | Neue Schlüssel |
| --- | --- | --- |
| replace | Jeder vierte ab 0 | keine |
| one | keine | n |
| sparse | Jeder 256. ab 0 | gleich viele fortlaufende ab n |
| disjoint | keine | alle von n bis 2n−1 |

- `before fused` reserviert max(n, m). `after fused` reserviert n + m für
  die Paarfolge. Beide übernehmen alle m Änderungen und kopieren nur die
  verbleibenden Paare. Das Ergebnis ist weiterhin ein eigener B-Baum.
  `after overlay` verwendet clone und danach merge mit Replace.
- [Go ordered](ordered.go) sortiert die zwei Eingaben separat, führt sie
  linear zusammen und klont die überlebenden Basisschlüssel. Die neuen
  Strings stammen aus den übernommenen Änderungen. Die sortierte Folge
  bleibt unabhängig vom Original. Ein Hashindex auf die Positionen erlaubt
  das Entfernen in Eingabereihenfolge. Dabei werden Position und Zeile
  gelöscht. Diese Variante vergleicht dieselbe Reihenfolge und denselben
  Besitz im gemessenen Ablauf. Sie bildet keinen dynamisch veränderbaren
  B-Baum nach.
- [Go overlay](benchmark.go) ist der separate Vergleich mit maps.Clone
  und maps.Copy. Die Kopie darf die unveränderlichen Strings weiter
  verwenden und hat keine definierte Schlüsselreihenfolge.
- Der Aufwärmlauf prüft die Ordnung der sortierten Ergebnisse und die
  Ausgangsdaten. Alle Durchläufe entnehmen jeden Wert in Pfadfolge,
  prüfen ihn und verlangen ein leeres Endergebnis. Der Treiber berechnet
  die Prüfsumme über ein eigenes Python-Wörterbuch.

## Gesamtlaufzeiten

Am 29.12.2026 auf Apple M1 Max mit macOS 27.3.1, Rust 1.100.1 und Go 1.27.5.
Je neun Stichproben mit wechselnder Reihenfolge und 64 bzw. 3 Durchläufen
pro Prozess. Mediane einschließlich Aufbau, Änderungen, Zusammenführen,
vollständiger Entnahme und Freigabe. Die Tabelle zeigt für 512 Pfade µs
und für 32768 Pfade ms.

| n | Fall | bisher | neu | clone und merge | Go geordnet | Go maps |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 512 | replace | 137,1 | 134,6 | 138,2 | 85,5 | 47,2 |
| 512 | one | 118,7 | 119,5 | 110,3 | 71,6 | 36,1 |
| 512 | sparse | 120,1 | 118,1 | 111,5 | 73,8 | 36,5 |
| 512 | disjoint | 241,3 | 240,5 | 282,5 | 157,7 | 119,6 |
| 32768 | replace | 12,90 | 12,88 | 13,63 | 11,44 | 4,94 |
| 32768 | one | 11,28 | 11,25 | 11,34 | 9,38 | 3,42 |
| 32768 | sparse | 11,59 | 11,51 | 11,32 | 9,65 | 3,25 |
| 32768 | disjoint | 22,71 | 22,30 | 28,06 | 19,20 | 12,54 |

Die Quartile vorher und nachher überlappen. Beim großen disjunkten Fall
lag der neue Median in der Wiederholung bei 22,30 ms (22,26–22,85),
im ersten Lauf bei 25,29 ms (23,72–34,05). Go geordnet lag bei 19,20 ms
(18,79–19,71) bzw. 26,20 ms (25,54–32,35). Kleine Zeitdifferenzen sind
hier nicht belastbar. Bei wenigen Änderungen kann clone und merge
vorteilhaft sein. Beim großen disjunkten Fall spart der kombinierte Weg
gegenüber clone und merge den schrittweisen Einbau eines zweiten Baums.

## Speicher für 32768 Ausgangspfade

| Fall | Anforderungen vorher / neu | Bytes vorher / neu | Peak-RSS KiB vorher / neu |
| --- | ---: | ---: | ---: |
| replace | 74788 / 74788 | 7141272 / 7403416 | 11872 / 12288 |
| one | 73548 / 73547 | 8766448 / 6669328 | 11840 / 11792 |
| sparse | 73723 / 73722 | 8791876 / 6702916 | 11792 / 11824 |
| disjoint | 114687 / 114686 | 13769812 / 12721236 | 18128 / 20960 |

Bei einem neuen Schlüssel entfällt die Verdopplung eines vollen Puffers.
Für 32768 Pfade sinkt die Summe der Anforderungen dadurch um 2097120 Bytes.
Bei reinen Ersetzungen bleiben dagegen 8192 Plätze zu je 32 Bytes
ungenutzt. Das sind 256 KiB zusätzlich. Die Anzahl der Anforderungen
und die kumulierten Bytes messen das Allokationsvolumen. Peak-RSS umfasst
den gesamten Prozess und kann sich auch gegenläufig entwickeln. Für
disjunkte Mengen steigt der gemessene Prozesshöchststand trotz kleinerer
Summe der Anfragen.
