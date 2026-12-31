# phos_libs

Experimentelle Pakete für Phos. Jedes Paket liegt direkt im Projektstamm,
zum Beispiel `bit/`. Der Einstieg ist `module.phos`. Das Manifest
`phos.mod.toml` ordnet die Paketnamen den Verzeichnissen zu.

## Lokal ausprobieren

Wenn dieses Repository neben einem Phos-Projekt liegt, führe im Projekt
`phos mod get ../phos_libs/bit` aus. Die Abhängigkeit bleibt mit dem lokalen
Ordner verbunden. Änderungen sind beim nächsten Build sichtbar.

```phos
import "bit"

def main():
    word U64 := 13
    print(bit:count_ones(word))
```

Speichere das Beispiel als `main.phos`. `phos run main.phos` gibt `3` aus.
`phos api docs '"bit":count_ones'` zeigt den Vertrag aus dem Paket.

## Pakete

| Paket | Zweck |
| --- | --- |
| [base85](base85/module.phos) | ASCII85, Base85 und Z85 |
| [bit](bit/module.phos) | Bitoperationen |
| [buffered](buffered/module.phos) | Zeilen mit begrenzter Länge lesen |
| [byte](byte/module.phos) | Bytefolgen und Binärdaten |
| [checksum](checksum/module.phos) | CRC32 und inkrementelle Prüfsummen |
| [cli](cli/module.phos) | Argumente und Fehlerausgabe |
| [complex](complex/module.phos) | Komplexe Zahlen und Funktionen |
| [context](context/module.phos) | Abbruch, Fristen und Werte für Aufrufe |
| [core](core/module.phos) | Grundoperationen für Zahlen, Text und Systemzugriff |
| [datetime](datetime/module.phos) | Kalender und UTC-Zeitpunkte |
| [deadline](deadline/module.phos) | Fristen und verbleibende Zeit |
| [deque](deque/module.phos) | Warteschlangen mit zwei Enden |
| [diff](diff/module.phos) | Textdifferenzen und Ähnlichkeit |
| [duration](duration/module.phos) | Zeitspannen |
| [encoding](encoding/module.phos) | Kodierung von Binärdaten |
| [format](format/module.phos) | Text und Zahlen formatieren und ausrichten |
| [fs](fs/module.phos) | Dateien lesen und Text schreiben |
| [handlemap](handlemap/module.phos) | Zugriffe über Handles |
| [http](http/module.phos) | Experimentelle lokale HTTP/1.1-Aufrufe und Antworten |
| [io](io/module.phos) | Fehler und Ergebnisse von Leseoperationen |
| [list](list/module.phos) | Listenoperationen |
| [math](math/module.phos) | Mathematik, Rundung und Trigonometrie |
| [num](num/module.phos) | Große Zahlen und Dezimalwerte |
| [os](os/module.phos) | Prozessumgebung und Systempfade |
| [random](random/module.phos) | Reproduzierbare Zufallsfolgen für Simulationen |
| [ranges](ranges/module.phos) | Ganzzahlbereiche |
| [rational](rational/module.phos) | Bruchrechnung |
| [scan](scan/module.phos) | Eingaben zerlegen |
| [si](si/module.phos) | Physikalische Größen und Einheiten |
| [sort](sort/module.phos) | Sortierverfahren und Ordnungsprüfung |
| [stats](stats/module.phos) | Statistische Auswertung von Messreihen |
| [str](str/module.phos) | Kurze Hilfsfunktionen für Strings |
| [string](string/module.phos) | Text und Unicode |
| [thread](thread/module.phos) | Wartezeiten und kooperativer Abbruch |
| [time](time/module.phos) | Zeitmessung und Rechnen mit Zeitpunkten |
| [toml](toml/module.phos) | TOML-Einträge mit Zeichenkettenwerten |
| [uuid](uuid/module.phos) | UUIDs |

Die Pakete sind Experimente. Einige haben eigene Tests, andere werden
bisher nur als Import in einem gemeinsamen Beispiel geprüft. Gleichartige
Pakete wie `str` und `string` können vor einer Aufnahme zusammengeführt
werden. `http` dient lokalen Versuchen und unterstützt bisher nur HTTP/1.1.
Für ein öffentlich erreichbares System ist der Prototyp ungeeignet.

## Prüfen und weiterentwickeln

Im jeweiligen Ordner prüfen `phos test . -p dev` und `phos test . -p prod`
die eingebetteten Tests. Mit `python3 .dev/check.py` aus dem Repo-Stamm
prüfst du alle Pakete und die lokale Einbindung aus einem frischen Projekt.
Dafür sind Python ab 3.11 und der Phos-Compiler im PATH erforderlich.
Alternativ wählt `PHOS` eine bestimmte Compilerdatei.

Git-Versionen gelten je Paket, beispielsweise `bit@v0.1.0`. Bei einem
privaten Repository benötigt Git dafür Leserechte. Die Aufnahme in die
Phos-Stdlib wird im Compiler-Projekt über die
[Queue](https://github.com/LukasLow/phos/blob/main/QUEUE.md) entschieden.
Erst dort erhält ein Modul seinen Stdlib-Namensraum.

Für die Pakete gilt die [MPL 2.0](LICENSE).
Für die Unicode-Daten gilt zusätzlich die [Unicode-Lizenz](string/LICENSE).
