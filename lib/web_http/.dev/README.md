# HTTP lokal prüfen

Starte im Repository-Stamm `phos run . --bin web_http:cmd:server`.
Rufe in einem zweiten Terminal `phos run . --bin web_http:cmd:client` auf.
Der Client soll für `/hello` den Status `200 OK` und die Nachricht
`Hallo aus Phos!` ausgeben. Beende den Server mit Strg+C.

Mit `phos bench lib/web_http/.bench/response.phos -p prod` misst du
10 000 JSON-Antworten pro Prozess einschließlich Prozessstart, ohne Netzwerk.
Die Summe der Statuscodes muss 2 000 000 ergeben.
