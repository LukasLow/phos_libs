# phos_libs

Experimentelle Pakete für Phos. Jedes Paket liegt direkt im Projektstamm,
mit dem Namen `gruppe_modul`, zum Beispiel `web_http/`. Der Einstieg ist
`__init__.phos`. Das Manifest `phos.workspace.toml` ordnet die Paketnamen den
Verzeichnissen zu.

Für Abhängigkeiten im selben Workspace steht in der jeweiligen `phos.toml`
der Paketname mit dem Wert `"current"`. Zum Beispiel verwendet
`net_iprange` diesen Eintrag.

```toml
[deps]
net_ip = "current"
```

Lokal werden Änderungen im Arbeitsverzeichnis direkt sichtbar. Bei einem
Git-Download verwendet Phos für `net_ip` den Commit von `net_iprange`.
Ein anderes Repository benötigt eine feste Version oder einen vollständigen
Commit. Der Workspace setzt einen Compiler mit Unterstützung für `current`
voraus, siehe [Phos #26](https://github.com/LukasLow/phos/pull/26).

## Lokal ausprobieren

Wenn dieses Repository neben einem Phos-Projekt liegt, führe im Projekt
`phos mod get ../phos_libs/prim_bit` aus. Die Abhängigkeit bleibt mit dem lokalen
Ordner verbunden. Änderungen sind beim nächsten Build sichtbar.

```phos
import "prim_bit" as bit

def main():
    word U64 := 13
    print(bit:count_ones(word))
```

Speichere das Beispiel als `main.phos`. `phos run main.phos` gibt `3` aus.
`phos api docs '"prim_bit":count_ones'` zeigt den Vertrag aus dem Paket.

## Bestehende Projekte umstellen

Wenn du bisher `http` lokal eingebunden hast, entferne den alten Eintrag aus
`phos.toml`. Führe dann `phos mod get ../phos_libs/web_http` aus. Mit
`import "web_http" as http` bleiben Aufrufe wie `http:ok("Phos")` gültig.
Der Unterstrich gehört zum Paketnamen. Es gibt kein separates Paket `web`.

## Pakete

| Paket | Zweck |
| --- | --- |
| [algo_sort](algo_sort/__init__.phos) | Sortierverfahren und Ordnungsprüfung |
| [archive_compression](archive_compression/__init__.phos) | DEFLATE kodieren und dekodieren |
| [cli_args](cli_args/__init__.phos) | Argumente und Fehlerausgabe |
| [code_context](code_context/__init__.phos) | Abbruch, Fristen und Werte für Aufrufe |
| [code_embed](code_embed/__init__.phos) | Dateien über relative Pfade einbetten |
| [codec_base85](codec_base85/__init__.phos) | ASCII85, Base85 und Z85 |
| [codec_encoding](codec_encoding/__init__.phos) | Kodierung von Binärdaten |
| [codec_uuencode](codec_uuencode/__init__.phos) | UUencode-Zeilen kodieren und dekodieren |
| [data_deque](data_deque/__init__.phos) | Warteschlangen mit zwei Enden |
| [data_handlemap](data_handlemap/__init__.phos) | Zugriffe über Handles |
| [data_list](data_list/__init__.phos) | Listenoperationen |
| [data_map](data_map/__init__.phos) | Maps und Hash-Tabellen |
| [data_ranges](data_ranges/__init__.phos) | Ganzzahlbereiche |
| [dev_logging](dev_logging/__init__.phos) | Strukturierte Protokolle |
| [format_csv](format_csv/__init__.phos) | CSV lesen und schreiben |
| [format_json](format_json/__init__.phos) | JSON lesen und schreiben |
| [format_toml](format_toml/__init__.phos) | TOML-Einträge mit Zeichenkettenwerten |
| [format_yaml](format_yaml/__init__.phos) | YAML verarbeiten |
| [fs_file](fs_file/__init__.phos) | Dateien lesen und Text schreiben |
| [fs_path](fs_path/__init__.phos) | Dateipfade verarbeiten |
| [hash_crc](hash_crc/__init__.phos) | CRC32 und inkrementelle Prüfsummen |
| [io_buffered](io_buffered/__init__.phos) | Zeilen mit begrenzter Länge lesen |
| [io_stream](io_stream/__init__.phos) | Fehler und Ergebnisse von Leseoperationen |
| [markup_template](markup_template/__init__.phos) | Vorlagen mit Platzhaltern |
| [math_big_numbers](math_big_numbers/__init__.phos) | Große Zahlen und Dezimalwerte |
| [math_complex](math_complex/__init__.phos) | Komplexe Zahlen und Funktionen |
| [math_numerics](math_numerics/__init__.phos) | Mathematik, Rundung und Trigonometrie |
| [math_random](math_random/__init__.phos) | Reproduzierbare Zufallsfolgen für Simulationen |
| [math_rational](math_rational/__init__.phos) | Bruchrechnung |
| [net_ip](net_ip/__init__.phos) | IPv4- und IPv6-Adressen |
| [net_iprange](net_iprange/__init__.phos) | Netzpräfixe und IP-Bereiche |
| [os_env](os_env/__init__.phos) | Prozessumgebung und Systempfade |
| [prim_bit](prim_bit/__init__.phos) | Bitoperationen |
| [prim_byte](prim_byte/__init__.phos) | Bytefolgen und Binärdaten |
| [prim_core](prim_core/__init__.phos) | Grundoperationen für Zahlen, Text und Systemzugriff |
| [serialize_uuid](serialize_uuid/__init__.phos) | UUIDs |
| [stat_statistics](stat_statistics/__init__.phos) | Statistische Auswertung von Messreihen |
| [sync_thread](sync_thread/__init__.phos) | Wartezeiten und kooperativer Abbruch |
| [text_diff](text_diff/__init__.phos) | Textdifferenzen und Ähnlichkeit |
| [text_format](text_format/__init__.phos) | Text und Zahlen formatieren und ausrichten |
| [text_helpers](text_helpers/__init__.phos) | Kurze Hilfsfunktionen für Strings |
| [text_regex](text_regex/__init__.phos) | Reguläre Ausdrücke |
| [text_scan](text_scan/__init__.phos) | Eingaben zerlegen |
| [text_string](text_string/__init__.phos) | Text und Unicode |
| [time_clock](time_clock/__init__.phos) | Zeitmessung und Rechnen mit Zeitpunkten |
| [time_datetime](time_datetime/__init__.phos) | Kalender und UTC-Zeitpunkte |
| [time_deadline](time_deadline/__init__.phos) | Fristen und verbleibende Zeit |
| [time_duration](time_duration/__init__.phos) | Zeitspannen |
| [time_zone](time_zone/__init__.phos) | IANA-Zeitzonen |
| [units_si](units_si/__init__.phos) | Physikalische Größen und Einheiten |
| [web_headers](web_headers/__init__.phos) | HTTP-Header verarbeiten |
| [web_http](web_http/__init__.phos) | Experimentelle lokale HTTP/1.1-Aufrufe und Antworten |
| [web_url](web_url/__init__.phos) | URLs lesen und zusammensetzen |

Die Pakete sind Experimente. Einige haben eigene Tests, andere werden
bisher nur als Import in einem gemeinsamen Beispiel geprüft. Gleichartige
Pakete wie `text_helpers` und `text_string` können vor einer Aufnahme zusammengeführt
werden. `web_http` dient lokalen Versuchen und unterstützt bisher nur HTTP/1.1.
Für ein öffentlich erreichbares System ist der Prototyp ungeeignet.

## Prüfen und weiterentwickeln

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
die eingebetteten Tests. Mit `python3 .dev/check.py` aus dem Repo-Stamm
prüfst du alle Pakete und die lokale Einbindung aus einem frischen Projekt.
Dafür sind Python ab 3.11 und der Phos-Compiler im PATH erforderlich.
Alternativ wählt `PHOS` eine bestimmte Compilerdatei.

Die [CI](.github/workflows/ci.yml) verwendet einen festgelegten Phos-Commit.
Sie prüft geänderte Pakete und ihre abhängigen Pakete in Dev und Prod und führt
deren reguläre Regressionstests aus. Bei gemeinsamen Änderungen, etwa an
der Paketliste, an Testhilfen oder an der CI selbst, prüft sie alle Pakete.
Der geplante Lauf prüft alle Pakete einschließlich der aufwendigen Fälle mit
Unicode 17.

### Regressionstests und Messungen

Die zusätzlichen Regressionstests liegen im jeweiligen Paket unter
`.dev/tests/`. Der gemeinsame Runner benötigt auch `rustc` mit Edition 2024.
Er erstellt temporäre Projekte und bindet die lokalen Pakete ein. Aus dem
Repo-Stamm kannst du alle Fälle auflisten oder nach Paket und Testname filtern.

```sh
python3 -B .dev/regression.py --list
python3 -B .dev/regression.py web_http
python3 -B .dev/regression.py
```

Mit `--include-ignored` laufen auch die aufwendigen Tests für Kompression,
TOML und Unicode. Setze dafür `UNICODE_TEST_DIR` auf das entpackte Verzeichnis
mit `NormalizationTest.txt` und `auxiliary/GraphemeBreakTest.txt` aus Unicode 17.

Unter `.dev/references/` liegen Vergleichsprogramme und Testdaten,
unter `.dev/verification/` die fachlichen Prüfungen und unter
`.dev/benchmarks/` die Messprogramme. Für native Rust-Messprogramme erzeugt
der folgende Aufruf in einem temporären Verzeichnis die benötigten
Phos-Bibliotheken und führt die Messung aus. Mit `--check` wird nur gebaut.

```sh
python3 -B .dev/probe.py -p prod data_list/.dev/references/list_bounds.rs
```

Historische Messwerte tragen die Kennzeichnung `legacy`. Sie beschreiben
einen früheren Compilerstand und erlauben keine Aussage zur Leistung von Phos.
Die Skripte und Vorlagen unter `.dev/legacy/` dokumentieren den damaligen
Versuchsaufbau. In diesen Vorlagen steht `legacy` auch als Platzhalter für
werkzeugspezifische Pfade, Befehle und Umgebungsvariablen. Sie erfordern
den passenden alten Quellbaum und eine Anpassung an dessen Werkzeuge.
Neue Messergebnisse gehören nach `.dev/results/` im jeweiligen Paket.

### Versionen und Stdlib

Git-Versionen gelten je Paket, beispielsweise `prim_bit@v0.1.0`. Bei einem
privaten Repository benötigt Git dafür Leserechte. Die Aufnahme in die
Phos-Stdlib wird im Compiler-Projekt über die
[Queue](https://github.com/LukasLow/phos/blob/main/QUEUE.md) entschieden.
Erst dort erhält ein Modul seinen Stdlib-Namensraum.

Für die Pakete gilt die [MPL 2.0](LICENSE).
Für die Unicode-Daten gilt zusätzlich die [Unicode-Lizenz](text_string/LICENSE).
