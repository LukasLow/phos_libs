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
| [bit](bit/module.phos) | Bitoperationen |
| [byte](byte/module.phos) | Bytefolgen und Binärdaten |
| [deque](deque/module.phos) | Warteschlangen mit zwei Enden |
| [encoding](encoding/module.phos) | Kodierung von Binärdaten |
| [handlemap](handlemap/module.phos) | Zugriffe über Handles |
| [list](list/module.phos) | Listenoperationen |
| [ranges](ranges/module.phos) | Ganzzahlbereiche |
| [rational](rational/module.phos) | Bruchrechnung |
| [scan](scan/module.phos) | Eingaben zerlegen |
| [string](string/module.phos) | Text und Unicode |
| [uuid](uuid/module.phos) | UUIDs |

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
