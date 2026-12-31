# phos_libs

Experimentelle Pakete für Phos. Jedes Paket liegt direkt im Projektstamm,
zum Beispiel `bit/`. Der Einstieg ist `__init__.phos`. Das Manifest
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
| [base85](base85/__init__.phos) | ASCII85, Base85 und Z85 |
| [bit](bit/__init__.phos) | Bitoperationen |
| [buffered](buffered/__init__.phos) | Zeilen mit begrenzter Länge lesen |
| [byte](byte/__init__.phos) | Bytefolgen und Binärdaten |
| [checksum](checksum/__init__.phos) | CRC32 und inkrementelle Prüfsummen |
| [cli](cli/__init__.phos) | Argumente und Fehlerausgabe |
| [complex](complex/__init__.phos) | Komplexe Zahlen und Funktionen |
| [context](context/__init__.phos) | Abbruch, Fristen und Werte für Aufrufe |
| [core](core/__init__.phos) | Grundoperationen für Zahlen, Text und Systemzugriff |
| [datetime](datetime/__init__.phos) | Kalender und UTC-Zeitpunkte |
| [deadline](deadline/__init__.phos) | Fristen und verbleibende Zeit |
| [deque](deque/__init__.phos) | Warteschlangen mit zwei Enden |
| [diff](diff/__init__.phos) | Textdifferenzen und Ähnlichkeit |
| [duration](duration/__init__.phos) | Zeitspannen |
| [encoding](encoding/__init__.phos) | Kodierung von Binärdaten |
| [format](format/__init__.phos) | Text und Zahlen formatieren und ausrichten |
| [fs](fs/__init__.phos) | Dateien lesen und Text schreiben |
| [handlemap](handlemap/__init__.phos) | Zugriffe über Handles |
| [http](http/__init__.phos) | Experimentelle lokale HTTP/1.1-Aufrufe und Antworten |
| [io](io/__init__.phos) | Fehler und Ergebnisse von Leseoperationen |
| [list](list/__init__.phos) | Listenoperationen |
| [math](math/__init__.phos) | Mathematik, Rundung und Trigonometrie |
| [num](num/__init__.phos) | Große Zahlen und Dezimalwerte |
| [os](os/__init__.phos) | Prozessumgebung und Systempfade |
| [random](random/__init__.phos) | Reproduzierbare Zufallsfolgen für Simulationen |
| [ranges](ranges/__init__.phos) | Ganzzahlbereiche |
| [rational](rational/__init__.phos) | Bruchrechnung |
| [scan](scan/__init__.phos) | Eingaben zerlegen |
| [si](si/__init__.phos) | Physikalische Größen und Einheiten |
| [sort](sort/__init__.phos) | Sortierverfahren und Ordnungsprüfung |
| [stats](stats/__init__.phos) | Statistische Auswertung von Messreihen |
| [str](str/__init__.phos) | Kurze Hilfsfunktionen für Strings |
| [string](string/__init__.phos) | Text und Unicode |
| [thread](thread/__init__.phos) | Wartezeiten und kooperativer Abbruch |
| [time](time/__init__.phos) | Zeitmessung und Rechnen mit Zeitpunkten |
| [toml](toml/__init__.phos) | TOML-Einträge mit Zeichenkettenwerten |
| [uuid](uuid/__init__.phos) | UUIDs |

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
