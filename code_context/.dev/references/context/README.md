# code:context · Referenz und Messung

Stand 29.12.2026, Apple M1 Max, macOS arm64 (Darwin 27.3.0),
Rust 1.100.1, Go 1.27.5. Aus diesem Verzeichnis mit dem zu diesem
Checkout gehörenden Legacy-Programm im PATH ausführen oder `LEGACY` auf
dessen absoluten Pfad setzen.

```sh
go test oracle_test.go
git diff --exit-code -- oracle.txt
bash compare.sh
```

Der Go-Test erzeugt die feste Ausgabe mit `context.WithDeadline`,
`WithCancel` und `WithValue` in einer virtuellen Uhr von `testing/synctest`.
Die normale Legacy-Testsuite verwendet die eingecheckte Ausgabe offline
und benötigt kein Go. `cargo soft -- context_port` in `legacy/` führt
die Tests in beiden Profilen aus.

## Messaufbau

Das Skript prüft zuerst die Ausgabe von `oracle.hl` in Dev und Prod
bytegenau. Es verlinkt den separaten Rust-Messtreiber mit den tatsächlich
erzeugten Bibliotheken. Nur die optimierte Prod-Fassung wird zeitlich
mit dem normalen Go-Build verglichen. Ein Thread, GOMAXPROCS=1, 50
Aufwärmdurchläufe, neun Stichproben je Fall, ohne Start- oder Bauzeit.
Es gab auf der PR-Basis keine ausführbare code:context-Vorversion.

Jeder Durchlauf baut eine Wurzel mit Frist 1000 und dem Wert job=worker
auf. Die leere Ableitungskette hat Tiefe 0. Jede weitere Ebene fordert
1100 minus Ebenenindex an. Nach optionalen Prüfungen mit Stichproben
0 bis 31 liest ein gebundener Callback Frist und Wert und prüft das
Signal. Beide Treiber kontrollieren in jedem Durchlauf das exakte Minimum,
den String, die Wiederherstellung und den Abbruch am Blatt nach Abbruch
der Wurzel. Die Freigabe gehört zur Messung. Die Go-Seite verwendet
`WithCancel` je Ebene und `WithValue` für den Schlüssel. Sie ruft alle CancelFuncs auf, auch nach
dem Abbruch der Wurzel. Das dafür benötigte Slice wird vor der Messung
angelegt und wiederverwendet (8 Byte je Ebene auf arm64). Ein expliziter
Slot mit defer bildet die synchrone Bindung ab. Das Fristminimum wird
auf beiden Seiten ohne Timer berechnet. Go propagiert den Abbruch aktiv
durch die Kette, Legacy prüft ihn beim Lesen. Go kann den String teilen,
Legacy liefert eine eigene Kopie.

| Tiefe | Weitere Prüfungen | Durchläufe je Stichprobe | Prod ns Median [Min–Max] | Go ns Median [Min–Max] | Legacy Allokationen / Byte | Go Allokationen / Byte |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 100000 | 211 [210–215] | 182 [172–185] | 3 / 15 | 4 / 168 |
| 8 | 0 | 20000 | 663 [642–669] | 2424 [2360–2595] | 3 / 15 | 44 / 3880 |
| 256 | 0 | 500 | 33152 [31151–37145] | 73310 [69477–77492] | 45 / 45615 | 1284 / 118952 |
| 8 | 32 | 20000 | 1189 [1175–1232] | 2523 [2478–2682] | 3 / 15 | 44 / 3880 |

Der separate Zähllauf verwendet Rusts System-Allocator mit Zählern und
Go `runtime.MemStats` (Mallocs, TotalAlloc). Die Zahlen sind angeforderte
Heap-Bytes pro Durchlauf beziehungsweise Go-Allocator-Größen einschließlich
Rundung. Keine RSS-Messung. Nach der ersten Nutzung blieben in Legacy
1136 Byte für die leere Tabelle reserviert. Darüber lag der zusätzliche
Spitzenbedarf bei 15 bzw. 45615 Byte. Jeweils identische Werte in
Dev und Prod. Für Go wurde kein Live-Peak erhoben. Nach 10000 Paaren aus
fehlgeschlagener Ableitung und Callback-Fehler mit eigenem Kind und
Snapshot blieb in beiden Profilen die Zahl lebender Heap-Bytes konstant
und die Bindung nach jedem Aufruf leer.

Nach F1 mit dem nicht kopierbaren Signaltyp wiederholt. Zum Vergleich
lagen die Prod-Mediane auf `5c0d5b6` in Tabellenreihenfolge bei
215, 665, 34494 und 1208 ns. Die Zähler für Allokationen und Heap-Bytes
blieben gleich. Aus getrennten Läufen lässt sich kein sicherer Zeitgewinn
durch die Änderung ableiten.

Bei Tiefe 0 war Go im Median 29 ns schneller. Legacy bezahlt auch hier
für die gemeinsame Signaltabelle und die threadlokale Bindung. Ab acht
Ebenen lag der Median in den untersuchten Fällen niedriger als bei Go.
Die Ergebnisse gelten für den gesamten Ablauf im Einzelthread. Sie erlauben
keine Aussage über konkurrierende Tabellenzugriffe oder isolierte Kosten
einer einzelnen Abfrage. [Entwurf und Komplexität](../../../../stdlib/code/context/REVIEW.md).
