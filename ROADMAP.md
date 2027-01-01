# Bibliotheks-Roadmap

Diese Liste sammelt mögliche nächste Schritte für die experimentellen
Phos-Module. Offene Punkte sind keine fertig implementierten APIs und
keine Zusage für einen Zeitplan. Der tatsächliche Paketbestand steht in
[Modulübersicht](__init__.phos). Aufnahme und Reihenfolge der Phos-Stdlib
werden separat über die [Stdlib-Queue](https://github.com/LukasLow/phos/blob/main/QUEUE.md)
entschieden. Bearbeite wenige, klar abgegrenzte Pakete gleichzeitig.

## Dateien und Datenströme

- [ ] Besitzgebundene Datei-Handles mit klaren Öffnungsmodi, kurzen
  Lese- und Schreibvorgängen, prüfbarem Schließen und automatischer
  Freigabe. Die einfache pfadbasierte API von [fs_file](lib/fs_file) bleibt
  erhalten.
- [ ] Datei-Metadaten und Identität, positionale Lese- und Schreibvorgänge
  ohne Änderung des laufenden Offsets, Kürzen, Rechte, Zeiten und
  Sperren. Pro Plattform die unterstützten Operationen und Fehler
  beschreiben.
- [ ] Verzeichnis-Cursor, Eintrags-Metadaten und begrenzte Traversierung
  mit Filtern. Symbolische Links, Ressourcenbesitz und Abbruch getrennt
  behandeln; lexikalische Pfadprüfungen allein sind kein Zugriffsschutz.
- [ ] Pfadbezogene Dateioperationen: exklusives Kopieren, Dateigleichheit,
  Link-Ziele lesen, Entfernen und atomarer Ersatz mit klaren Grenzen.
  Keine implizite Überschreibung.
- [ ] Gepufferte reguläre Datei-Streams: Lesen, Schreiben, Peek,
  logischer Offset, Flush, explizite Synchronisierung und Schließen.
  [io_stream](lib/io_stream) liefert bereits die grundlegenden Leseergebnisse,
  [io_buffered](lib/io_buffered) die generische begrenzte Zeilenlesefunktion.
  Die Datei-Anbindung soll diese APIs nutzen, ohne einen Abhängigkeitszyklus
  einzuführen. Begrenzte Datenübertragung muss Teilfortschritt und Abbruch
  klar melden.
- [ ] Temporäre Dateien und Verzeichnisse exklusiv anlegen und bereinigen.
  Test-Fixtures auf dieser Grundlage nur bei konkretem Bedarf; die
  vorhandene Test-Infrastruktur bleibt nutzbar.

## Archive und Formate

- [ ] Gzip-Rahmen auf Basis von [archive_compression](lib/archive_compression)
  und [hash_crc](lib/hash_crc): Header, Größen- und Prüfsummenvalidierung,
  begrenzte Ausgabe und eindeutige Fehlerfälle.
- [ ] Bereits dekodierte Archiv-Einträge auf Namenskonflikte,
  unterstützte Eintragsarten sowie Mengen- und Größenlimits prüfen.
- [ ] TAR- und ZIP-Einträge begrenzt lesen und validieren. Erst Metadaten
  und Formate prüfen; eine spätere tatsächliche Extraktion benötigt eine
  eigene Dateisystem- und Ressourcenstrategie. Kein Entpacken als
  Nebenwirkung der Prüfung.

## Lokale Prozesse und Netzwerk

- [ ] Die Datenstruktur und lexikalische Prüfung von Prozessspezifikationen
  in [os_env](lib/os_env) um eine kontrollierte, besitzgebundene lokale
  Kindprozess-API ergänzen: explizite Argumente und Umgebung, begrenzte
  Ein- und Ausgabe, Lebensdauer, Fehler und Abbruch.
- [ ] Terminalerkennung und interaktive Kindprozesse erst nach einem
  tragfähigen Prozess- und Lebensdauermodell; plattformspezifische
  Eigenschaften ausdrücklich behandeln.
- [ ] Lokale Namensauflösung mit klaren Fehlern und Grenzen.
  [net_ip](lib/net_ip) behandelt bereits numerische Netzwerkadressen,
  nicht die Auflösung von Hostnamen.
- [ ] Socket-Ressourcen mit Besitz und explizitem Schließen; lokale
  TCP-Bytefolgen und UDP-Datagramme mit begrenzten Operationen,
  Fristen und Abbruch. [time_deadline](lib/time_deadline) bietet bereits
  Fristberechnungen. Der Prototyp [web_http](lib/web_http) bleibt für lokale
  HTTP/1.1-Versuche bestimmt, nicht für öffentliche Systeme.

## Zurückgestellte Architekturentscheidungen

Die folgenden Themen sind keine laufenden Implementierungsaufträge.
Erst die genannten Verträge oder Freigaben klären:

| Thema | Entscheidung vor einer Implementierung |
| --- | --- |
| Geschützter gemeinsamer Zustand, Kanäle und Aufgabengruppen | Besitz, Lebensdauer, Kapazitätsgrenzen, Abbruch, Schließen und Aufgabenmodell gemeinsam entscheiden. [sync_thread](lib/sync_thread), [code_context](lib/code_context) und die Fristprimitive decken Teile davon ab, nicht die gesamte Abstraktion. |
| Sichere Zufallsbytes | Einen geprüften Betriebssystemanbieter und das Verhalten bei Nichtverfügbarkeit festlegen. [math_random](lib/math_random) ist reproduzierbarer Simulationszufall; ein Prozesszähler ist ebenfalls keine Entropiequelle. |
| Kryptografische Digests | Keine Implementierung freigegeben. Erst geprüfte Anbieter und die benötigten Hash-Verträge entscheiden. CRC32 ist kein kryptografischer Hash. |
| System-Vertrauensanker, X.509 und TLS | Vertrauensspeicher, Identitäts- und Zeitprüfung, Entropie und einen geprüften TLS-Anbieter gemeinsam festlegen. Eine Zertifikatsanalyse ist noch keine Vertrauensprüfung. Keine eigene TLS-Implementierung als Ersatz für die Anbieterentscheidung. |
| Native ABI und SQLite | Lebensdauer, Fehlerverhalten und zulässige ABI-/Bibliotheksgrenzen definieren. Erst danach eine dynamische SQLite-Anbindung mit geprüfter Version und klarer Ressourcenfreigabe erwägen. |
| Beliebig große Ganzzahlen | Keine zusätzliche Bigint-Paket-API zur Implementierung freigegeben. Die vorhandenen Pakete für Zahlen und Dezimalwerte bleiben davon unberührt. |
