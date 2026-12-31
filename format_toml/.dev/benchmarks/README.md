# TOML-Alpha mit Go vergleichen

Aus `legacy/` mit Python ab 3.11, Go ab 1.20, Rust und einem frischen
Compiler für diesen Checkout. Der Vergleich ist optional und läuft offline.
Ohne `--measure` erfolgen ausschließlich Ergebnisprüfungen.

```sh
cargo build --locked
python3 -B benchmarks/toml/run.py --compiler target/debug/legacy --check-large
```

Für eine Messung auf dem lokalen ARM64-Mac Docker-CI und andere
Lastläufe zuerst beenden lassen. Das Zielverzeichnis muss neu sein.
Der folgende Befehl baut die Prüftreiber, prüft alle Eingaben und misst
die fünf Dokumente nacheinander. Er startet keine parallelen Benchmarks.

```sh
export MACOSX_DEPLOYMENT_TARGET="$(sw_vers -productVersion | cut -d. -f1,2)"
cargo build --locked
python3 -B benchmarks/toml/run.py --compiler target/debug/legacy \
  --samples 9 --measure "target/toml-$(git rev-parse --short HEAD)-$(date +%Y%m%d-%H%M%S)"
```

## Ergebnis und Eingaben

[Die Eingabegenerierung](cases.py) bestimmt die Sollwerte aus den einzelnen
Bausteinen vor dem Parsen. Für jeden Treiber wird die komplette Ausgabe
bytegenau geprüft. Dazu gehören die Anzahl, alle Schlüssel und Rohwerte in
Eingabereihenfolge, beide Byteoffsets und die Zeile bzw. die Fehlerkategorie
mit ihren Argumenten. Eigene Negativfälle prüfen unter anderem die
Fehlerpriorität, Steuerzeichen, EOF, TOML-1.0-Escapes und beide Limits.
Der [separate Spezifikationsabgleich](../../../stdlib/toml/REVIEW.md)
verwendet zusätzlich externe Testvektoren.

| Fall | Eingabe |
| --- | --- |
| `empty` | 0 Bytes, keine Einträge |
| `typical` | 84 Bytes, drei Einträge mit Unicode, CRLF, Kommentaren, beiden Stringarten, Escapes und unterschiedlichen Großbuchstaben |
| `large` | 1.048.576 Bytes, ein großer Literalwert |
| `prefix` | 4096 Zeilen mit je 247 `k`, Nummer `0000` bis `4095` und `=''\n`, zusammen 1.044.480 Bytes |
| `late` | Gleiche Größe, letzte Nummer ebenfalls `4094`. Erwartet wird `DuplicateKey(1044225, 4096)` |

Legacy verwendet die vom Compiler erzeugte `toml`-Bibliothek samt
Abhängigkeiten. Die [Go-Referenz](parser.go) nutzt nur die Go-Standardbibliothek.
Beide erhalten bereits gültiges UTF-8 und geben eigene Schlüssel und
Rohlexeme zurück. Go nutzt `strings.Clone`, eine geordnete Ergebnisliste
und eine Map für die exakte, groß-/kleinschreibungsabhängige Duplikatprüfung.
Die interne Legacy-Fehlervariante `ScanFailure` für einen inkonsistenten
Cursor hat bei gültiger Eingabe und internem Cursor kein öffentlich
erzeugbares Gegenstück. Die Eintragsgrenze hat Vorrang vor Duplikaten.

Legacy vergleicht jeden neuen Schlüssel mit den bisherigen Einträgen.
4096 × 4095 / 2 ergibt 8.386.560 Schlüsselvergleiche bei `prefix`.
Das ist eine Zählung aus dem Algorithmus. Der Laufzeitunterschied zur
Go-Map und der zusätzliche Speicher für deren Index sind Messfragen.
Es gibt keine Laufzeitschwelle.

## Messprotokoll

- `environment.json` erfasst Git-Stand, Arbeitsbaum, CPU, Architektur,
  Betriebssystem, Werkzeugversionen und Profile. Die Legacy-Bibliotheken
  laufen mit Dev (O0) und Prod (O3), jeweils mit Überlaufprüfungen.
  Beide Rust-Treiber laufen mit O3. Go verwendet Standardoptimierungen,
  `GOMAXPROCS=1` und `GOGC=100`.
- `samples.csv` enthält eine Zeile pro Fall, Profil und Stichprobe.
  Die Reihenfolge rotiert. Ein neuer Prozess liest die Datei und parst sie
  einmal vor der Messung. Die kalibrierte Schleife zielt je Stichprobe
  auf etwa 100 ms mit mindestens einem Aufruf. Sie ersetzt bei jedem
  Aufruf das vorige Ergebnis. Datei-I/O und Ausgabe liegen außerhalb der
  gemessenen Schleife. Go kann während der Schleife Speicher bereinigen.
- `ns / reps` ergibt die verstrichene Zeit pro Aufruf. Die Konsole zeigt
  Median, Minimum und Maximum. `user_s`, `system_s` und `peak_rss_bytes`
  stammen aus `wait4` für den gesamten jeweiligen Zeitmessprozess,
  einschließlich Start, Dateilesen und Aufwärmen. Der RSS-Höchstwert
  enthält auch Laufzeit und Eingabepuffer.
- Für Legacy zählt ein separat gebauter Treiber Allokationen einschließlich
  Reallokationen und die angeforderten Bytes einschließlich der neuen
  Gesamtgröße bei Reallokation. Go erfasst die Differenzen von `Mallocs`
  und `TotalAlloc` per `runtime.ReadMemStats`. Beide Zählerpaare durch
  `reps` teilen. Rundung, Laufzeitallokationen und Speicherverwaltung
  unterscheiden sich. Die Zähler geben keine gleichzeitig lebende Heapgröße an.

Am 30.12.2026 bestanden die Ergebnisprüfungen einschließlich `--check-large`
auf Apple M1 Max mit Rust 1.100.1, Go 1.27.5 und Python 3.15.3.
Die wiederholte Messung und ihre Auswertung stehen aus.
