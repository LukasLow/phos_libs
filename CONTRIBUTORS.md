# An phos_libs mitarbeiten

Alle Module teilen sich die [phos.toml](phos.toml) und eine Git-Version.
Lege ein neues Modul unter `lib/<name>/` an. Füge seinen öffentlichen
Einstieg der [__init__.phos](__init__.phos) im Repo-Stamm hinzu und ergänze
die [Modulübersicht](README.md#module).

## Ein Modul aufteilen

Eine Datei ist ein Modul. Die `__init__.phos` bestimmt die API des Ordners.
Am Beispiel von [web_http](lib/web_http/__init__.phos) sieht das so aus.

- `include .lib:web_http` im Repo-Stamm macht das Modul als `"phos_libs":web_http` erreichbar.
- `from .response include json` in `lib/web_http/__init__.phos` stellt `web_http:json` bereit.
- `import .types` in `response.phos` bindet `types` nur dort ein.
- Für ein anderes Modul derselben Bibliothek eignet sich etwa `from "phos_libs":net_ip import IpAddr`.

Lege ausführbare Beispiele mit `def main()` unter `cmd/` ab. Verwende
`.tests/` für separate Phos-Tests und native Rust-Regressionstests,
`.bench/` für Benchmarks und `.dev/` für Referenzdaten, Generatoren und
Vergleichsprogramme. Erstelle diese Ordner erst bei Bedarf. Die gemeinsame
[.dev/](.dev/) im Stamm enthält die Runner für alle Module.

## Lokal prüfen

Führe die Tests des geänderten Moduls in beiden Profilen aus. Dieses Beispiel
startet im Repo-Stamm und prüft anschließend die HTTP-Regressionstests.

```sh
(cd lib/web_http && phos test . -p dev && phos test . -p prod)
python3 -B .dev/regression.py web_http
```

Für alle Module einschließlich eines externen Beispielprojekts nutze
`python3 -B .dev/check.py`. Mit `python3 -B .dev/test_package_selection.py`
prüfst du die CI-Auswahl offline. Änderungen an gemeinsamem Code können
einen vollständigen Lauf auslösen. Öffne den PR als Draft und stelle ihn
für die CI auf **Ready for review**.

## CI für mehrere Module

Die CI baut Phos einmal und gibt die Binary an bis zu drei Linux-Runner
weiter. Die Auswahl berücksichtigt geänderte Module und ihre abhängigen
Module. Jeder Runner führt Dev, Prod und die Rust-Regressionstests für
seine Gruppe aus. Der erste Runner prüft außerdem alle ausgewählten Module
gemeinsam in einem externen Projekt.

Für die Verteilung schätzt die CI den Aufwand anhand der Phos-Dateien und
der nativen Testfälle. Ein nativer Test zählt zunächst dreifach, weil viele
davon eigene Programme kompilieren. Reine Änderungen an der Dokumentation
im Stamm brauchen weder Compiler-Build noch Test-Runner.
