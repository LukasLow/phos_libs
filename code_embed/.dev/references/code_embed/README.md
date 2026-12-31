# Vergleich von code:embed und Go embed.FS

Messung am 29.12.2026 auf einem Apple M1 Max (arm64, macOS 27.3.1).
Legacy 0.0.2 Prod, rustc 1.100.1, Go 1.27.5 mit Standardoptimierung und
GOMAXPROCS=1. Aus `legacy/` mit dem CLI aus dem gefilterten Testlauf:

```sh
cargo soft -- code_embed
python3 tests/references/code_embed/run.py target/debug/legacy
```

Bei privatem Cargo-Target stattdessen dessen `debug/legacy` angeben.
Hier war beim Linken des Rust-Messprogramms `MACOSX_DEPLOYMENT_TARGET=14.0`
gesetzt. Das Skript baut seine Daten und Programme in einem temporären
Ordner. Es lädt keine Pakete. Go und Python werden nur für den Vergleich
benötigt.

## Was wird verglichen?

- Drei Dateien unter `data` mit 0 B, 4096 B oder 1048576 B Nutzdaten.
  Die Bytefolge 0 bis 255 wiederholt sich. Der Rust-Treiber ruft die vom
  aktuellen Legacy-CLI erzeugte Prod-rlib direkt auf. Beide Seiten starten
  mit einem fertigen Verzeichnis. Einmaliger Aufbau, Einbetten, Programmstart,
  Dateiausgabe und Ergebniskontrolle liegen außerhalb der Messung.
- Lesen sucht nach Namen und liefert eigene Bytes. Der Bereich umfasst die
  letzten 64 Bytes oder beim leeren Objekt 0 Bytes. Go verwendet
  `embed.FS.ReadFile` bzw. `Open`, `ReadAt` und `Close`. Der Direktvergleich
  bildet den bisherigen `@embed`-Ausdruck `include_bytes!(...).to_vec()`
  und in Go `bytes.Clone` ohne Namenssuche ab. Vorher gab es keine
  virtuelle Verzeichnis-API in diesem Modul.
- Verzeichnisabfrage liefert die drei direkten Namen in sortierter Reihenfolge.
  Die Metadatenabfrage liefert Pfad, Bytezahl, Verzeichnisflag und `bin`
  für die große Datei. Go rekonstruiert den Pfad aus Verzeichnis und
  `fs.Stat` und ergänzt die bekannte Beschreibung. Beide Schreiber erhalten
  bereits vorhandene Bytes und erzeugen den gesamten HEM1-Puffer mit
  Längenvorprüfung und einer Reservierung. Go kennt für HEM1 keinen
  Standardschreiber, die Vergleichsfunktion nutzt `encoding/binary`.
- Nach Aufwärmen neun Serien je Fall mit 100000 Aufrufen pro Serie, bei
  Verzeichnislisten 50000, bei 1-MiB-Kopien und Schreiben 256. Die Programme
  prüfen das letzte Ergebnis jeder Serie gegen den ersten Aufruf. Der Treiber
  vergleicht alle zwölf vollständigen Ergebnisse zwischen Go und beiden
  Legacy-Läufen byteweise. Beide Durchgänge bestanden.
- Separate Speicherzählung mit `runtime.MemStats` bzw. eigenem Zähler vor
  Rusts Systemallocator. Die Spalten zeigen Aufrufe und Bytes je Operation.
  Rust zählt angeforderte Größen, Go die vom Runtime-Allocator berechneten
  Größen einschließlich Größenklassen. Keine Messung des Spitzenverbrauchs,
  des RSS, der Binary-Größe oder der Lebensdauer einzelner Allokationen.

## Ergebnisse

Jeweils Median [Minimum–Maximum] in ns pro Aufruf aus dem zweiten Durchgang.
Kleine Unterschiede an der Timergrenze sind nicht aussagekräftig.

| Fall | Legacy | Go | Legacy Aufrufe / B | Go Aufrufe / B |
|---|---:|---:|---:|---:|
| Lesen leer | 19 [19–25] | 77 [72–80] | 0 / 0 | 1 / 16 |
| Lesen 4 KiB | 112 [106–136] | 360 [328–410] | 1 / 4096 | 2 / 4112 |
| Lesen 1 MiB | 22527 [20194–24555] | 51895 [50697–62378] | 1 / 1048576 | 2 / 1048592 |
| Bereich leer | 20 [20–24] | 76 [72–83] | 0 / 0 | 1 / 16 |
| Bereich 4 KiB | 33 [32–36] | 88 [84–106] | 1 / 64 | 2 / 80 |
| Bereich 1 MiB | 37 [36–40] | 82 [80–89] | 1 / 64 | 2 / 80 |
| Direkt leer | 1 [1–2] | 2 [2–2] | 0 / 0 | 0 / 0 |
| Direkt 4 KiB | 95 [84–112] | 344 [311–375] | 1 / 4096 | 1 / 4096 |
| Direkt 1 MiB | 25280 [23388–28532] | 55848 [52489–68461] | 1 / 1048576 | 1 / 1048576 |
| Verzeichnis | 218 [206–317] | 183 [173–204] | 9 / 122 | 3 / 144 |
| Metadaten | 56 [52–64] | 105 [99–116] | 2 / 13 | 2 / 32 |
| Schreiben | 23191 [20780–24656] | 73945 [65574–104456] | 1 / 1052794 | 1 / 1056768 |

Die Verzeichnisliste kostet in Legacy mehr Zeit. Go hat Verzeichniseinträge
im eingebetteten Index. Legacy leitet Kinder aus vollständigen Namen ab
und liefert dafür eigene Strings. Ein erster Entwurf mit doppelter
Präfixsuche und temporären Kopien brauchte 21 Speicheranforderungen und
466 ns. Die direkte Suche im sortierten Bereich braucht noch neun.

Beim ersten Durchgang am Endstand lagen die Mediane für 1 MiB Lesen bei
35464 ns [24939–48026] und 58563 ns [56500–67411], bei der direkten Kopie
34440 ns [24812–43012] und 55228 ns [48611–83862]. Die Reihenfolge zwischen
Legacy-Direktkopie und Namenssuche wechselt. Die Maschine war geteilt,
die Programme liefen nacheinander und Go berücksichtigt auch GC-Arbeit.
Die Größenordnung der Kopierkosten und die konstante Ausgabeallokation
des Bereichs sind belastbarer als ein Laufzeitverhältnis.

Mit n Dateien benötigt der Aufbau O(n log n) Namensvergleiche und
zusätzlich die lexikalische Prüfung der Namen. Die Datenlisten ziehen
in den Index um. Eine erfolgreiche Suche benötigt O(log n) Vergleiche,
die Rohansicht danach O(1). Lesen kopiert nur die angeforderte Länge.
Bei Fehltreffern kommen Pfadprüfung und Präfixsuche hinzu. Die
Verzeichnisliste durchläuft den passenden Teilbaum und sortiert k direkte
Kinder mit O(k log k) Vergleichen. Ein großer Unterbaum kann deshalb auch
bei wenigen direkten Kindern teuer sein. Schreiben kostet lineare Zeit
in der Ausgabegröße und hält Eingabe und Ausgabe gleichzeitig im Speicher.
