# Geordnete Regex-Suche messen

Die [historischen Zahlen](README.md) gelten ausschließlich für
`319c5a3f00c9f994103b3d621ece4f2a3e5d1fbb`. Die neue Reihe ist offen.
Nur Orcha führt die Prüfungen im jeweils vorgesehenen Zeitfenster aus.

Aus `legacy/` mit einer zum sauberen Checkout passenden CLI, Python 3,
lokalem Go und Rust unter Linux oder macOS. Der Go-Build bleibt offline.
Die CLI muss die Stdlib des geprüften Stands enthalten.

```sh
export LEGACY_BIN="$(realpath target/debug/legacy)"
(cd .. && sh legacy/tests/references/regex-reference.sh)
python3 tests/references/regex_workloads/frontier.py --legacy "$LEGACY_BIN"
```

Der erste Befehl nach dem Export vergleicht 2040 einzelne Spannen pro
Profil mit Go und Python. Der zweite prüft die gepaarten Fälle in Dev,
Prod und Go einmal ohne Zeitfenster und ohne Allokatorinstrumentierung.

## Ruhiger Host ohne gleichzeitige CI

```sh
python3 tests/references/regex_workloads/frontier.py --legacy "$LEGACY_BIN" \
  --rounds 20 --repeats 7 --measure "$PWD/target/regex-$(git rev-parse HEAD).json"
```

Für den Vergleich mit `bc1e1db38d64bb5e8ce05c0744213d44d2f3a72c` denselben
Runner und Zähler in einem separaten, passenden Checkout verwenden.
Nur die CLI des jeweiligen Stands einsetzen. Vorher mit wiederholtem
`--case` eine gemeinsame Teilmenge wählen, etwa `--case star_miss_32
--case plus_miss_1024 --case long_1024 --case group_32 --case split`.
Große Fälle auf dem Vorgänger separat prüfen. `WorkLimit` als fehlendes
Ergebnis protokollieren und keine Fehlerlaufzeit mit Erfolg vergleichen.
Keine automatische Zeitschwelle.

- Kompilierung prüft sieben Legacy-Token bzw. den von Go aufbewahrten
  Mustertext für dasselbe Gruppenmuster. Alle übrigen Fälle verwenden
  ein vorab kompiliertes Muster und vorab erzeugte, identische UTF-8-Texte.
  Die Legacy-Suche validiert ihre veränderbaren Token bei jedem Aufruf.
- 32, 1024 und 65536 Wiederholungen der jeweiligen Texteingabe,
  einschließlich flacher und quantifizierter Nichttreffer, greedy/lazy
  Treffer und Gruppen. Dazu verschachtelte Zähler, leere Treffer auf
  Leertext und UTF-8, Split mit leerem Endstück und Literalersatz mit
  `$1`. Jede Iteration prüft Ergebnis, Spannen bzw. sämtliche Ausgabeteile.
  Kein Vergleich uneinheitlicher Regeln zu angrenzenden Leertreffern.
- Neues Verfahren je Probe in eigenem Prozess. Pro Fall und Messart
  rotiert die Reihenfolge. Index 0 ist ein separater Vorlauf. Die
  Auswertung enthält Minimum, Median, Maximum und Stichprobenstreuung
  der weiteren Rohwerte je Schleife. Für Kosten pro Aufruf durch die
  Rundenzahl teilen, außer bei RSS. Die Prüfung der Resultate ist in
  beiden Zeitfenstern enthalten. Start, Aufbau und Ausgabe liegen außerhalb.
- Getrennte Binärdateien für Zeit und Allokationen. Rust zählt über
  den vorhandenen System-Allocator auch Reallokationen, Go über die
  Differenz von Mallocs und TotalAlloc einschließlich Laufzeitaktivität
  bei GOMAXPROCS=1. Kompilierung ist Positivkontrolle. Anfragen und
  angeforderte Bytes sind keine identischen Allocatorverträge. Peak-RSS
  aus wait4 umfasst den ganzen Kindprozess einschließlich Vorbereitung,
  Laufzeit und Ausgabe. Betriebssystem, CPU, Versionen, Commit und
  Prüfsummen stehen im JSON. Nur vollständige erfolgreiche Läufe auswerten.
