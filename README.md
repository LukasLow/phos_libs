# phos_libs

Eine experimentelle Phos-Bibliothek mit einer gemeinsamen Version.
Die [__init__.phos](__init__.phos) im Stamm exportiert die Module aus [lib/](lib/)
mit Einträgen wie `include .lib:net_ip`. Jedes Ordnermodul
hat einen eigenen Einstieg in `__init__.phos`. Für den neuen Aufbau
benötigst du einen Compiler mit [Phos #26](https://github.com/LukasLow/phos/pull/26).

Innerhalb der Bibliothek importiert etwa `net_iprange` den Typ `IpAddr`
mit `from "phos_libs":net_ip import IpAddr`. Beide Module stammen aus
demselben Commit. Im eigenen Modul verwenden wir relative Importe.

## Lokal ausprobieren

Wenn dieses Repository neben einem Phos-Projekt liegt, führe im Projekt
`phos mod get ../phos_libs` aus. Die Abhängigkeit bleibt mit dem lokalen
Ordner verbunden. Änderungen sind beim nächsten Build sichtbar.

```phos
import "phos_libs":prim_bit as bit

def main():
    word U64 := 13
    print(bit:count_ones(word))
```

Speichere das Beispiel als `main.phos`. `phos run main.phos` gibt `3` aus.
`phos api docs '"phos_libs":prim_bit:count_ones'` zeigt den Vertrag aus dem Modul.

## HTTP lokal ausprobieren

Starte im Repo-Stamm den [Server](lib/web_http/cmd/server.phos) mit
`phos run . --bin lib:web_http:cmd:server`. Führe in einem zweiten Terminal
im selben Ordner `phos run . --bin lib:web_http:cmd:client` aus. Der
[Client](lib/web_http/cmd/client.phos) fragt `/hello` auf `127.0.0.1:8080`
ab. Mit Strg+C beendest du den Server.

## Bestehende Projekte umstellen

Wenn du bisher `http` lokal eingebunden hast, entferne den alten Eintrag aus
`phos.toml`. Führe dann `phos mod get ../phos_libs` aus. Mit
`import "phos_libs":web_http as http` bleiben Aufrufe wie `http:ok("Phos")` gültig.
Weitere Module verwenden denselben Eintrag in `[deps]`.

## Module

| Modul | Zweck |
| --- | --- |
| [algo_sort](lib/algo_sort/__init__.phos) | Sortierverfahren und Ordnungsprüfung |
| [archive_compression](lib/archive_compression/__init__.phos) | DEFLATE kodieren und dekodieren |
| [cli_args](lib/cli_args/__init__.phos) | Argumente und Fehlerausgabe |
| [code_context](lib/code_context/__init__.phos) | Abbruch, Fristen und Werte für Aufrufe |
| [code_embed](lib/code_embed/__init__.phos) | Dateien über relative Pfade einbetten |
| [codec_base85](lib/codec_base85/__init__.phos) | ASCII85, Base85 und Z85 |
| [codec_encoding](lib/codec_encoding/__init__.phos) | Kodierung von Binärdaten |
| [codec_uuencode](lib/codec_uuencode/__init__.phos) | UUencode-Zeilen kodieren und dekodieren |
| [data_deque](lib/data_deque/__init__.phos) | Warteschlangen mit zwei Enden |
| [data_handlemap](lib/data_handlemap/__init__.phos) | Zugriffe über Handles |
| [data_list](lib/data_list/__init__.phos) | Listenoperationen |
| [data_map](lib/data_map/__init__.phos) | Maps und Hash-Tabellen |
| [data_ranges](lib/data_ranges/__init__.phos) | Ganzzahlbereiche |
| [dev_logging](lib/dev_logging/__init__.phos) | Strukturierte Protokolle |
| [format_csv](lib/format_csv/__init__.phos) | CSV lesen und schreiben |
| [format_json](lib/format_json/__init__.phos) | JSON lesen und schreiben |
| [format_toml](lib/format_toml/__init__.phos) | TOML-Einträge mit Zeichenkettenwerten |
| [format_yaml](lib/format_yaml/__init__.phos) | YAML verarbeiten |
| [fs_file](lib/fs_file/__init__.phos) | Dateien lesen und Text schreiben |
| [fs_handle](lib/fs_handle/__init__.phos) | Reguläre Dateien öffnen und besitzgebunden lesen oder schreiben |
| [fs_path](lib/fs_path/__init__.phos) | Dateipfade verarbeiten |
| [hash_crc](lib/hash_crc/__init__.phos) | CRC32 und inkrementelle Prüfsummen |
| [io_buffered](lib/io_buffered/__init__.phos) | Zeilen mit begrenzter Länge lesen |
| [io_file_stream](lib/io_file_stream/__init__.phos) | Begrenztes gepuffertes Lesen und Schreiben regulärer Dateien |
| [io_stream](lib/io_stream/__init__.phos) | Fehler und Ergebnisse von Leseoperationen |
| [markup_template](lib/markup_template/__init__.phos) | Vorlagen mit Platzhaltern |
| [math_big_numbers](lib/math_big_numbers/__init__.phos) | Große Zahlen und Dezimalwerte |
| [math_complex](lib/math_complex/__init__.phos) | Komplexe Zahlen und Funktionen |
| [math_numerics](lib/math_numerics/__init__.phos) | Mathematik, Rundung und Trigonometrie |
| [math_random](lib/math_random/__init__.phos) | Reproduzierbare Zufallsfolgen für Simulationen |
| [math_rational](lib/math_rational/__init__.phos) | Bruchrechnung |
| [net_ip](lib/net_ip/__init__.phos) | IPv4- und IPv6-Adressen |
| [net_iprange](lib/net_iprange/__init__.phos) | Netzpräfixe und IP-Bereiche |
| [os_env](lib/os_env/__init__.phos) | Prozessumgebung und Systempfade |
| [prim_bit](lib/prim_bit/__init__.phos) | Bitoperationen |
| [prim_byte](lib/prim_byte/__init__.phos) | Bytefolgen und Binärdaten |
| [prim_core](lib/prim_core/__init__.phos) | Grundoperationen für Zahlen, Text und Systemzugriff |
| [serialize_uuid](lib/serialize_uuid/__init__.phos) | UUIDs |
| [stat_statistics](lib/stat_statistics/__init__.phos) | Statistische Auswertung von Messreihen |
| [sync_thread](lib/sync_thread/__init__.phos) | Wartezeiten und kooperativer Abbruch |
| [text_diff](lib/text_diff/__init__.phos) | Textdifferenzen und Ähnlichkeit |
| [text_format](lib/text_format/__init__.phos) | Text und Zahlen formatieren und ausrichten |
| [text_helpers](lib/text_helpers/__init__.phos) | Kurze Hilfsfunktionen für Strings |
| [text_regex](lib/text_regex/__init__.phos) | Reguläre Ausdrücke |
| [text_scan](lib/text_scan/__init__.phos) | Eingaben zerlegen |
| [text_string](lib/text_string/__init__.phos) | Text und Unicode |
| [time_clock](lib/time_clock/__init__.phos) | Zeitmessung und Rechnen mit Zeitpunkten |
| [time_datetime](lib/time_datetime/__init__.phos) | Kalender und UTC-Zeitpunkte |
| [time_deadline](lib/time_deadline/__init__.phos) | Fristen und verbleibende Zeit |
| [time_duration](lib/time_duration/__init__.phos) | Zeitspannen |
| [time_zone](lib/time_zone/__init__.phos) | IANA-Zeitzonen |
| [units_si](lib/units_si/__init__.phos) | Physikalische Größen und Einheiten |
| [web_headers](lib/web_headers/__init__.phos) | HTTP-Header verarbeiten |
| [web_http](lib/web_http/__init__.phos) | Experimentelle lokale HTTP/1.1-Aufrufe und Antworten |
| [web_url](lib/web_url/__init__.phos) | URLs lesen und zusammensetzen |

Die Module sind Experimente. Einige haben eigene Tests, andere werden
bisher nur als Import in einem gemeinsamen Beispiel geprüft. Gleichartige
Module wie `text_helpers` und `text_string` können vor einer Aufnahme zusammengeführt
werden. `web_http` dient lokalen Versuchen und unterstützt bisher nur HTTP/1.1.
Für ein öffentlich erreichbares System ist der Prototyp ungeeignet.

## Prüfen und weiterentwickeln

[CONTRIBUTORS.md](CONTRIBUTORS.md) beschreibt die Modulstruktur, öffentliche
Exporte und die lokalen Prüfungen.

Öffne neue Pull Requests als **Draft** (`gh pr create --draft`). GitHub kann
bereits einen Check anzeigen. Build und Tests starten mit **Ready for review**
(`gh pr ready`). Bei Forks kann GitHub eine Freigabe durch den Maintainer
verlangen.

Neue Commits auf einem zur Review bereiten PR starten die CI erneut. Bei einem
Fehler bleibt der PR bereit zur Review und der Merge bleibt blockiert. Mit
**Convert to draft** (`gh pr ready --undo`) kannst du die Review pausieren.

Die [Review-Ansicht](https://github.com/LukasLow/phos_libs/pulls?q=is%3Apr+is%3Aopen+draft%3Afalse)
zeigt offene PRs, die zur Prüfung freigegeben sind.

Im jeweiligen Ordner prüfen `phos test . -p dev` und `phos test . -p prod`
die eingebetteten Tests und die Phos-Dateien in `.tests/`. Mit `python3 .dev/check.py` aus dem Repo-Stamm
prüfst du alle Module und die lokale Einbindung aus einem frischen Projekt.
Dafür sind Python ab 3.11 und der Phos-Compiler im PATH erforderlich.
Alternativ wählt `PHOS` eine bestimmte Compilerdatei.

Die [CI](.github/workflows/ci.yml) verwendet einen festgelegten Phos-Commit.
Sie prüft geänderte Module und ihre abhängigen Module in Dev und Prod und führt
deren reguläre Regressionstests aus. Bei gemeinsamen Änderungen, etwa an
der `phos.toml`, an Testhilfen oder an der CI selbst, prüft sie alle Module.
Der geplante Lauf prüft alle Module einschließlich der aufwendigen Fälle mit
Unicode 17.

### Regressionstests und Messungen

Die zusätzlichen Regressionstests liegen je Modul unter
`lib/<modul>/.tests/`. Der gemeinsame Runner benötigt auch `rustc` mit Edition 2024.
Er erstellt temporäre Projekte und bindet die lokalen Module ein. Aus dem
Repo-Stamm kannst du alle Fälle auflisten oder nach Modul und Testname filtern.

```sh
python3 -B .dev/regression.py --list
python3 -B .dev/regression.py web_http
python3 -B .dev/regression.py
```

Mit `--include-ignored` laufen auch die aufwendigen Tests für Kompression,
TOML und Unicode. Setze dafür `UNICODE_TEST_DIR` auf das entpackte Verzeichnis
mit `NormalizationTest.txt` und `auxiliary/GraphemeBreakTest.txt` aus Unicode 17.

Unter `lib/<modul>/.dev/references/` liegen Vergleichsprogramme und Testdaten,
unter `lib/<modul>/.dev/verification/` die fachlichen Prüfungen und unter
`lib/<modul>/.bench/` die Messprogramme. Für native Rust-Messprogramme erzeugt
der folgende Aufruf in einem temporären Verzeichnis die benötigten
Phos-Bibliotheken und führt die Messung aus. Mit `--check` wird nur gebaut.

```sh
python3 -B .dev/probe.py -p prod lib/data_list/.dev/references/list_bounds.rs
```

Historische Messwerte tragen die Kennzeichnung `legacy`. Sie beschreiben
einen früheren Compilerstand und erlauben keine Aussage zur Leistung von Phos.
Die Skripte und Vorlagen unter `lib/<modul>/.dev/legacy/` dokumentieren den damaligen
Versuchsaufbau. In diesen Vorlagen steht `legacy` auch als Platzhalter für
werkzeugspezifische Pfade, Befehle und Umgebungsvariablen. Sie erfordern
den passenden alten Quellbaum und eine Anpassung an dessen Werkzeuge.
Neue Messergebnisse gehören nach `lib/<modul>/.dev/results/` des jeweiligen Moduls.

### Versionen und Stdlib

Git-Versionen gelten für die ganze Bibliothek, beispielsweise `v0.1.0`. Bei einem
privaten Repository benötigt Git dafür Leserechte. Die Aufnahme in die
Phos-Stdlib wird im Compiler-Projekt über die
[Queue](https://github.com/LukasLow/phos/blob/main/QUEUE.md) entschieden.
Erst dort erhält ein Modul seinen Stdlib-Namensraum.

Für die Module gilt die [MPL 2.0](LICENSE).
Für die Unicode-Daten gilt zusätzlich die [Unicode-Lizenz](lib/text_string/LICENSE).
