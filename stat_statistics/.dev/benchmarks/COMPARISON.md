# Einzelmessungen für stats

Am 29.12.2026 auf Apple M1 Max (arm64), macOS 27.3.1, Rust 1.100.1,
Legacy 0.0.2 bei `db782c8`, Go 1.27.5. Im Ordner `legacy/` ausführen.
Der Compiler muss die aktuelle Stdlib enthalten. Bei privatem Cargo-Cache
den tatsächlichen Binärpfad einsetzen.

```sh
cargo soft -- stats_extended stats_port
python3 benchmarks/stats/compare.py "$PWD/target/debug/legacy"
```

Der Treiber baut echte Dev- und Prod-rlibs getrennt. Für den Vergleich
mit dem übernommenen PR-Head extrahiert er nur dessen Stdlib per
`git archive 26499daaa7700a8771f503ef39dd82e6aeb55940 stdlib`.
Der Rust-Aufrufer ist jeweils mit `rustc -O` übersetzt. Go baut mit
Standardoptionen. Kompilieren, Prozessstart, Eingabeaufbau und Ausgabe
liegen außerhalb der Messung. Jede Zeile enthält **Median [Minimum,
Maximum] in ns pro Aufruf** über sieben Durchgänge, danach
**Heap-Anforderungen/Bytes pro Aufruf**. Beide vollständigen Läufe
stehen unten. Keine Zeitschwellen.

- n = 0, 128, 32768. Für i ab 0 ist x = (73i + 19) mod 997 − 500
  und y = 1 + i mod 5. y dient auch als Gewicht. Pro Messung 10000,
  1024 bzw. 4 Aufrufe. Merge nutzt schon gefüllte Hälften, 20000 Aufrufe.
  Histogrammgrenzen −250, 0, 250. Fensterbreite 16.
- Standardnormalverteilung bei x = 1,25 (2000 Aufrufe), Inverse bei
  p = 0,9 (200 Aufrufe), fünf Ziehungen aus 0,001, 0,1, 0,25, 0,5 und
  0,95 (100 Aufrufe). Andere Wahrscheinlichkeiten können mehr Arbeit
  erfordern. Für die kurze Go-Inverse beeinflusst der Schleifenaufwand
  die Ergebnisse erheblich.
- Vorab je eine Auswertung als Prüfsumme, danach Vergleich der
  wiederholten Ergebnisse mit dieser Auswertung. Der Python-Treiber
  vergleicht pro Zeile mit Go (2e−12 relativ, 1e−15 absolut).
  Die Summen verdichten Ergebnisfelder. Beispielsweise zählt bei
  Quartilen der Median plus IQR, bei den Fenstern die Summe aller
  Durchschnitte. Fehlende Ergebnisse für leere Eingaben werden im
  Messprogramm separat markiert. Fehlerarten prüfen die Integrationstests.
- Rust zählt im globalen System-Allocator alloc, alloc_zeroed und
  realloc mit angeforderter Größe bei einem separaten Aufruf. Der
  Zähler bleibt auch im Zeitlauf aktiv. Go ermittelt Prozessdifferenzen
  von Mallocs und TotalAlloc über 100 zusätzliche Aufrufe. Das schließt
  Laufzeitaktivität und gerundete Größenklassen ein. Kleine lokale
  Go-Puffer können auf dem Stack bleiben. Die Werte sind kumulierte
  Anfragen, kein RSS oder maximal gleichzeitig belegter Speicher.

## Einordnung

Bei 32768 Werten benötigt die Rangstatistik für Median und Quartile
genau eine Kopie von 262144 Bytes. Die Prod-Sortierung ist in beiden
Läufen schneller als Go. Die Modusliste wächst bei vielen Gleichständen
zusätzlich. Das Reservieren der bekannten Fensterzahl senkte die Anfragen
im lokalen Vorversuch von 14/524256 auf 1/262024 und beim Histogramm
von 2/40 auf 1/32. Go bleibt für Fenster und Histogramm schneller.

Die Referenz nutzt die begrenzten ganzzahligen Testdaten aus. Für
Pearson und die Gerade summiert Go rohe Produkte in einem Durchgang.
Für große gemeinsame Offsets wäre diese Rechnung anfällig für
Auslöschung. Legacy bestimmt die Skalen, zentriert getrennt und summiert
kompensiert. Auch die Gewichte werden validiert und skaliert. Go
berechnet bei Merge nur die für die Prüfsumme erforderlichen Felder.
Die Abstände sind reale Kosten dieser Aufrufe, keine Vergleiche
identischer Genauigkeits- oder Fehlerverträge.

Die ursprünglichen Funktionen `summarize`, `push` und `finish` sind
unverändert. Kleine Abweichungen zwischen den beiden Bibliotheksständen
bleiben sichtbar. Insbesondere lag der Prod-Online-Median im zweiten
Lauf bei 403 statt 388 µs, die Spannen überlappen. Aus diesen Messungen
lässt sich keine generelle Beschleunigung oder Gleichheit ableiten.

Die Normalverteilung nutzt die vorhandenen Legacy-Reihen für exp und
erf. Für die Inverse ersetzte ein lokaler Vergleich die Bisektion über
erfc_inv (Prod 22384 ns bei p = 0,9) durch Halley im Zentrum und
Newton im logarithmischen Randbereich (rund 2020 ns im Zentrum).
Go nutzt die spezialisierten Funktionen aus math und bleibt deutlich
schneller. Die Referenzen zu Genauigkeit, Fehlern und Besitz stehen im
[Abnahmeprotokoll](../../../stdlib/stats/TODO.md).

## Lauf 1

| operation | n | go | dev | prod | previous-dev | previous-prod |
|---|---:|---:|---:|---:|---:|---:|
| batch | 0 | 3.6 [3.6, 5.0] 0/0 | 4.4 [4.3, 5.1] 0/0 | 4.7 [4.5, 5.0] 0/0 | 4.3 [4.3, 4.3] 0/0 | 4.6 [4.6, 5.7] 0/0 |
| online | 0 | 6.0 [6.0, 6.8] 0/0 | 4.7 [4.6, 5.0] 0/0 | 4.7 [4.7, 4.7] 0/0 | 4.7 [4.6, 5.5] 0/0 | 4.6 [4.6, 4.6] 0/0 |
| merge | 0 | 3.6 [3.6, 5.7] 0/0 | 9.7 [9.5, 9.9] 0/0 | 4.6 [4.6, 5.6] 0/0 | – | – |
| weighted | 0 | 3.6 [3.6, 3.9] 0/0 | 9.2 [8.8, 9.9] 0/0 | 4.6 [4.6, 4.7] 0/0 | – | – |
| median | 0 | 3.6 [3.6, 8.1] 0/0 | 13.3 [13.2, 14.2] 0/0 | 3.6 [3.6, 3.7] 0/0 | – | – |
| quartiles | 0 | 4.0 [3.6, 6.1] 0/0 | 7.6 [7.5, 7.6] 0/0 | 3.6 [3.6, 3.7] 0/0 | – | – |
| modes | 0 | 3.6 [3.6, 9.8] 0/0 | 7.6 [7.4, 12.5] 0/0 | 3.6 [3.6, 3.7] 0/0 | – | – |
| variance | 0 | 3.6 [3.6, 4.0] 0/0 | 7.4 [7.3, 7.6] 0/0 | 2.3 [2.2, 2.3] 0/0 | – | – |
| regression | 0 | 3.6 [3.6, 3.7] 0/0 | 11.5 [11.5, 11.8] 0/0 | 4.5 [4.5, 4.6] 0/0 | – | – |
| pearson | 0 | 3.7 [3.6, 3.7] 0/0 | 11.5 [11.5, 11.5] 0/0 | 4.5 [4.5, 4.7] 0/0 | – | – |
| histogram | 0 | 7.5 [4.6, 8.4] 0/0 | 80.7 [75.1, 86.6] 1/32 | 19.5 [19.5, 30.8] 1/32 | – | – |
| rolling | 0 | 3.6 [3.6, 4.5] 0/0 | 4.6 [4.6, 6.9] 0/0 | 4.5 [4.5, 4.7] 0/0 | – | – |
| batch | 128 | 288.3 [230.1, 396.4] 0/0 | 6471.4 [5745.3, 7032.9] 0/0 | 670.3 [668.4, 702.5] 0/0 | 5278.9 [5186.6, 5608.2] 0/0 | 689.8 [689.5, 727.3] 0/0 |
| online | 128 | 1033.7 [1015.3, 1200.1] 0/0 | 4395.8 [4152.4, 4700.8] 0/0 | 1563.4 [1511.2, 1591.6] 0/0 | 3949.3 [3871.1, 4009.5] 0/0 | 1530.7 [1509.6, 1569.1] 0/0 |
| merge | 128 | 3.6 [3.6, 3.6] 0/0 | 62.9 [54.3, 92.3] 0/0 | 20.0 [17.3, 20.6] 0/0 | – | – |
| weighted | 128 | 332.2 [286.7, 546.4] 0/0 | 22683.6 [20499.3, 26943.0] 0/0 | 2046.2 [1987.1, 2105.4] 0/0 | – | – |
| median | 128 | 1657.4 [1292.1, 2763.3] 1/1024 | 18932.3 [18534.4, 18980.0] 1/1024 | 930.3 [922.9, 972.2] 1/1024 | – | – |
| quartiles | 128 | 1551.5 [1270.3, 2378.2] 1/1024 | 19012.0 [18896.5, 19454.7] 1/1024 | 977.4 [929.6, 1020.1] 1/1024 | – | – |
| modes | 128 | 2569.3 [2263.0, 5127.8] 6/3008 | 25683.8 [25606.2, 26109.7] 7/3040 | 1908.4 [1766.0, 1937.8] 7/3040 | – | – |
| variance | 128 | 501.7 [419.6, 622.4] 0/0 | 5865.8 [5721.4, 6002.4] 0/0 | 750.4 [729.4, 753.1] 0/0 | – | – |
| regression | 128 | 266.4 [257.2, 346.3] 0/0 | 15732.5 [15658.3, 15890.4] 0/0 | 1652.6 [1624.1, 1692.2] 0/0 | – | – |
| pearson | 128 | 268.3 [258.7, 284.2] 0/0 | 16017.0 [15802.4, 16291.5] 0/0 | 1609.0 [1593.3, 1674.6] 0/0 | – | – |
| histogram | 128 | 473.7 [467.9, 482.6] 0/0 | 12397.9 [12174.4, 12468.9] 1/32 | 1243.6 [1209.7, 1260.1] 1/32 | – | – |
| rolling | 128 | 1920.5 [348.4, 2599.2] 1/1024 | 11609.3 [11515.1, 11639.0] 1/904 | 1055.0 [1046.0, 1063.5] 1/904 | – | – |
| batch | 32768 | 75666.8 [75583.2, 77666.5] 0/0 | 1314552.0 [1308698.0, 1328229.0] 0/0 | 181145.8 [176864.5, 184093.8] 0/0 | 1334958.5 [1310698.0, 1346614.8] 0/0 | 181489.5 [177906.2, 188989.8] 0/0 |
| online | 32768 | 260437.5 [259385.2, 602250.0] 0/0 | 985031.2 [983395.8, 1023031.2] 0/0 | 394666.8 [383708.5, 404562.5] 0/0 | 984989.5 [960843.8, 1012510.5] 0/0 | 399979.0 [389041.8, 400770.8] 0/0 |
| merge | 32768 | 3.6 [3.6, 44.4] 0/0 | 52.6 [52.5, 55.3] 0/0 | 20.0 [18.4, 20.7] 0/0 | – | – |
| weighted | 32768 | 87260.2 [86458.2, 87520.8] 0/0 | 4981135.5 [4970791.5, 5376166.8] 0/0 | 514656.2 [513416.8, 524073.0] 0/0 | – | – |
| median | 32768 | 1740073.0 [1560229.2, 3500541.8] 1.19/262210 | 8546843.8 [8537614.5, 8578364.5] 1/262144 | 351218.8 [338656.2, 386062.5] 1/262144 | – | – |
| quartiles | 32768 | 1742364.5 [1461177.0, 2368239.5] 1.19/262212 | 8552760.5 [8535583.2, 15311781.2] 1/262144 | 330708.2 [325302.0, 338718.8] 1/262144 | – | – |
| modes | 32768 | 2194114.5 [1740166.8, 3084625.0] 10.13/287311 | 9410948.0 [9257114.5, 9515708.2] 10/278496 | 368708.5 [364989.8, 389291.8] 10/278496 | – | – |
| variance | 32768 | 76375.0 [75687.5, 81041.8] 0/0 | 1424198.0 [1418937.5, 1457875.0] 0/0 | 199270.8 [181666.5, 203635.5] 0/0 | – | – |
| regression | 32768 | 43187.5 [43145.8, 47125.0] 0/0 | 3929687.5 [3921166.8, 3944093.8] 0/0 | 406885.5 [400073.0, 439750.0] 0/0 | – | – |
| pearson | 32768 | 43177.2 [43166.5, 43250.0] 0/0 | 3938739.5 [3921583.2, 3997656.2] 0/0 | 410948.0 [398541.8, 461250.0] 0/0 | – | – |
| histogram | 32768 | 123010.2 [118802.0, 128072.8] 0/0 | 3107031.2 [3076448.0, 3338927.2] 1/32 | 313135.5 [306333.2, 348458.5] 1/32 | – | – |
| rolling | 32768 | 106406.2 [101770.8, 158604.0] 1.08/262199 | 3416343.8 [3385968.8, 3458302.2] 1/262024 | 289343.8 [287468.8, 295781.2] 1/262024 | – | – |
| pdf | 1 | 7.3 [7.1, 7.5] 0/0 | 561.9 [542.2, 580.5] 0/0 | 174.7 [171.9, 180.2] 0/0 | – | – |
| cdf | 1 | 5.1 [5.1, 5.2] 0/0 | 1005.0 [1001.3, 1018.4] 0/0 | 250.9 [242.0, 260.1] 0/0 | – | – |
| samples | 5 | 58.8 [57.1, 60.0] 0/0 | 27473.3 [27257.5, 28742.5] 1/40 | 9421.7 [9131.7, 9907.5] 1/40 | – | – |
| inverse | 1 | 5.6 [5.2, 6.2] 0/0 | 6334.4 [6305.4, 6395.0] 0/0 | 2019.6 [1983.8, 2075.2] 0/0 | – | – |

## Lauf 2

| operation | n | go | dev | prod | previous-dev | previous-prod |
|---|---:|---:|---:|---:|---:|---:|
| batch | 0 | 3.6 [3.6, 4.9] 0/0 | 4.3 [4.2, 4.4] 0/0 | 4.7 [4.5, 4.7] 0/0 | 4.3 [4.3, 4.3] 0/0 | 4.7 [4.6, 5.2] 0/0 |
| online | 0 | 6.0 [5.9, 6.2] 0/0 | 4.7 [4.6, 4.8] 0/0 | 4.7 [4.7, 5.3] 0/0 | 5.1 [4.7, 5.4] 0/0 | 4.6 [4.6, 5.4] 0/0 |
| merge | 0 | 3.6 [3.6, 3.6] 0/0 | 9.5 [9.5, 9.7] 0/0 | 4.6 [4.6, 4.6] 0/0 | – | – |
| weighted | 0 | 3.6 [3.6, 3.8] 0/0 | 8.8 [8.8, 9.0] 0/0 | 4.7 [4.7, 4.7] 0/0 | – | – |
| median | 0 | 3.6 [3.6, 3.8] 0/0 | 12.8 [12.7, 12.9] 0/0 | 3.7 [3.6, 3.7] 0/0 | – | – |
| quartiles | 0 | 3.6 [3.6, 3.6] 0/0 | 7.3 [7.3, 7.5] 0/0 | 3.7 [3.6, 3.7] 0/0 | – | – |
| modes | 0 | 3.6 [3.6, 3.6] 0/0 | 7.3 [7.3, 7.3] 0/0 | 3.7 [3.7, 3.8] 0/0 | – | – |
| variance | 0 | 3.6 [3.6, 3.7] 0/0 | 7.3 [7.3, 7.6] 0/0 | 2.4 [2.3, 2.4] 0/0 | – | – |
| regression | 0 | 3.6 [3.6, 3.8] 0/0 | 11.5 [11.4, 11.7] 0/0 | 4.8 [4.7, 4.8] 0/0 | – | – |
| pearson | 0 | 3.6 [3.6, 3.6] 0/0 | 11.5 [11.4, 11.6] 0/0 | 4.7 [4.7, 4.7] 0/0 | – | – |
| histogram | 0 | 7.1 [7.1, 7.1] 0/0 | 76.1 [75.6, 88.0] 1/32 | 20.1 [19.7, 31.0] 1/32 | – | – |
| rolling | 0 | 3.6 [3.6, 3.8] 0/0 | 4.6 [4.5, 4.7] 0/0 | 4.6 [4.6, 4.7] 0/0 | – | – |
| batch | 128 | 228.0 [224.4, 230.1] 0/0 | 5345.3 [5204.1, 5460.2] 0/0 | 664.5 [662.2, 696.2] 0/0 | 5264.5 [5183.6, 5307.1] 0/0 | 672.7 [664.3, 697.0] 0/0 |
| online | 128 | 986.1 [982.3, 997.6] 0/0 | 4152.1 [4006.9, 4196.0] 0/0 | 1523.7 [1510.9, 1538.2] 0/0 | 4000.8 [3892.5, 4028.8] 0/0 | 1514.8 [1511.1, 1536.7] 0/0 |
| merge | 128 | 3.7 [3.6, 4.4] 0/0 | 53.6 [53.1, 57.8] 0/0 | 20.3 [20.0, 21.7] 0/0 | – | – |
| weighted | 128 | 284.7 [277.6, 287.4] 0/0 | 20118.1 [20031.6, 20778.4] 0/0 | 1993.6 [1983.4, 2041.5] 0/0 | – | – |
| median | 128 | 1319.9 [1199.5, 1602.4] 1/1024 | 18842.8 [18524.8, 19221.8] 1/1024 | 934.0 [905.1, 965.0] 1/1024 | – | – |
| quartiles | 128 | 1259.7 [1211.6, 1454.3] 1/1024 | 19267.1 [18617.7, 19464.6] 1/1024 | 964.2 [957.3, 991.5] 1/1024 | – | – |
| modes | 128 | 1817.6 [1679.5, 1867.0] 6/3008 | 25614.5 [25295.1, 26039.4] 7/3040 | 1751.5 [1725.8, 1832.5] 7/3040 | – | – |
| variance | 128 | 222.3 [220.2, 226.9] 0/0 | 5823.0 [5796.2, 5930.9] 0/0 | 729.7 [729.0, 742.1] 0/0 | – | – |
| regression | 128 | 117.1 [116.9, 124.8] 0/0 | 16004.1 [15815.2, 16277.7] 0/0 | 1618.3 [1595.7, 1670.5] 0/0 | – | – |
| pearson | 128 | 125.1 [125.0, 132.4] 0/0 | 15797.9 [15742.7, 16185.5] 0/0 | 1611.3 [1596.7, 1641.4] 0/0 | – | – |
| histogram | 128 | 479.4 [467.2, 486.7] 0/0 | 12219.8 [12157.5, 12348.4] 1/32 | 1193.5 [1193.4, 1252.4] 1/32 | – | – |
| rolling | 128 | 325.4 [317.7, 493.2] 1/1024 | 11691.4 [11493.5, 11888.1] 1/904 | 1010.3 [1002.9, 1046.5] 1/904 | – | – |
| batch | 32768 | 72552.2 [72541.5, 73291.8] 0/0 | 1336958.2 [1326510.2, 1352489.5] 0/0 | 177041.8 [176104.2, 181875.0] 0/0 | 1318385.2 [1290500.0, 1333312.5] 0/0 | 183520.8 [176083.5, 191500.0] 0/0 |
| online | 32768 | 253114.8 [251718.8, 271322.8] 0/0 | 1006198.0 [994010.2, 1013718.8] 0/0 | 402729.2 [385645.8, 405562.5] 0/0 | 980156.2 [958677.0, 987885.2] 0/0 | 387854.0 [382802.0, 392458.2] 0/0 |
| merge | 32768 | 3.6 [3.6, 3.6] 0/0 | 53.6 [53.0, 55.5] 0/0 | 19.5 [19.4, 19.8] 0/0 | – | – |
| weighted | 32768 | 84250.0 [84198.0, 88343.8] 0/0 | 5022927.0 [4972531.2, 5192604.2] 0/0 | 509739.8 [502260.2, 525896.0] 0/0 | – | – |
| median | 32768 | 1421948.0 [1409614.5, 1473218.8] 1.06/262197 | 8697812.5 [8656854.2, 8869614.5] 1/262144 | 340052.0 [333104.0, 347989.5] 1/262144 | – | – |
| quartiles | 32768 | 1433239.5 [1408771.0, 1463958.5] 1/262144 | 8684010.5 [8650718.8, 8832562.5] 1/262144 | 335916.8 [329791.8, 352416.8] 1/262144 | – | – |
| modes | 32768 | 1463302.0 [1432979.0, 1532958.2] 10.01/287297 | 9448458.5 [9347322.8, 9576927.0] 10/278496 | 377625.0 [367156.2, 403083.2] 10/278496 | – | – |
| variance | 32768 | 75604.2 [75260.2, 79437.5] 0/0 | 1442593.8 [1434635.5, 1451916.8] 0/0 | 189333.5 [184093.8, 191260.5] 0/0 | – | – |
| regression | 32768 | 42375.0 [42364.5, 43645.8] 0/0 | 3992906.2 [3974750.0, 4107708.5] 0/0 | 402260.2 [398968.8, 422270.8] 0/0 | – | – |
| pearson | 32768 | 42375.0 [42343.8, 43489.5] 0/0 | 3981083.5 [3967312.5, 4088427.0] 0/0 | 414666.8 [398416.8, 424927.0] 0/0 | – | – |
| histogram | 32768 | 119302.0 [119239.5, 120437.5] 0/0 | 3128833.2 [3082135.2, 3139864.5] 1/32 | 316135.5 [313177.0, 324437.5] 1/32 | – | – |
| rolling | 32768 | 99854.2 [98937.5, 122416.5] 1.03/262147 | 3356656.2 [3339197.8, 3383968.8] 1/262024 | 300573.0 [292437.5, 305812.5] 1/262024 | – | – |
| pdf | 1 | 7.0 [6.8, 11.3] 0/0 | 556.2 [538.1, 567.1] 0/0 | 169.5 [166.3, 186.8] 0/0 | – | – |
| cdf | 1 | 5.0 [4.9, 5.1] 0/0 | 1027.4 [995.6, 1047.3] 0/0 | 248.1 [244.2, 249.2] 0/0 | – | – |
| samples | 5 | 58.3 [55.4, 58.8] 0/0 | 27103.8 [26233.8, 27382.1] 1/40 | 9202.1 [9084.6, 9541.7] 1/40 | – | – |
| inverse | 1 | 5.2 [5.2, 5.4] 0/0 | 6043.3 [6037.5, 6315.8] 0/0 | 2022.9 [1969.0, 2081.0] 0/0 | – | – |
