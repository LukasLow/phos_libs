# Numerische Nachprüfung für stats

Am 29.12.2026 auf Apple M1 Max (arm64), macOS 27.3.1, Rust 1.100.1,
Legacy 0.0.2, Go 1.27.5 und Python 3.15.3. Ausgangspunkt für
`previous-dev` und `previous-prod` ist der lokale Commit
`e8a52848b51df3943f55f21e5e7a565b92dfadf2`. Beide Skripte entnehmen
dessen Stdlib per `git archive`. Aus `legacy/` ausführen und bei
privatem Build-Verzeichnis den Pfad zum aktuellen Compiler anpassen.

```sh
python3 -B tests/references/stats/revision.py "$PWD/target/debug/legacy"
python3 -B benchmarks/stats/compare.py "$PWD/target/debug/legacy" --revision
```

## Genauigkeit

In Dev und Prod bestehen alle 951 [Vergleiche mit rationaler
Referenz](../../../stdlib/stats/TODO.md#numerische-nachprüfung-ab-e8a5284)
für gleitende Mittel, Gewichtung, Kovarianz und Regression.
Die Referenz prüft zusätzlich 2281 unterschiedliche Wahrscheinlichkeiten
für die Standardnormalverteilung. Sie umfasst das Raster i/1024,
Zweierpotenzen bis 2⁻¹⁰⁷⁴ und benachbarte F64-Werte an den Übergängen.
Auf diesem Raster ist die neue Inverse monoton. Beide Profile ergeben
dieselben Fehlermaße, jeweils in Einheiten des letzten Bits (ULP) des
gerundeten Referenzwerts.

| Referenz | Maß | e8a5284 | Neu |
|---|---|---:|---:|
| Python statistics.NormalDist | Maximum | 5 | 4 |
| Decimal, 80 Stellen | Maximum | 3 | 2 |
| Decimal, 80 Stellen | Mittel | 0,35335 | 0,19334 |

Die [Koeffizientenerzeugung](../../tests/references/stats/inverse_fit.py)
verwendet `NormalDist` als Startwert für vier Newton-Schritte in Decimal.
Dort berechnen eine integrierte Potenzreihe und ab z = 5 ein Kettenbruch
die obere Restwahrscheinlichkeit. Die Referenz wertet diese Rechnung
direkt an den Testpunkten aus. Der Legacy-Code wertet ausschließlich
die interpolierten rationalen Funktionen aus. Das Raster prüft weder alle
F64-Eingaben noch beweist es eine globale Fehlerschranke.

## Laufzeit und Speicher

Die frühere Inverse benötigte wiederholte Auswertungen von erf und exp
oder von Logarithmen und einem Kettenbruch. Jetzt verwenden Zentrum und
mittlerer Rand Polynome vom Grad 9 in Zähler und Nenner, der äußere Rand
Grad 8. FMA und die getrennten niederwertigen Koeffizienten kompensieren
die Horner-Schritte. Ohne Kompensation war die Abweichung im Versuch
größer. Am Übergang zum Zentrum begrenzt dessen Endwert den Betrag nach
unten. Das vermeidet einen Rücksprung infolge der Rundung von log und sqrt.
Am Rand bleibt der Aufwand für beide Funktionen. Insbesondere skaliert
`math:log` die Eingabe in einer vom Exponenten abhängigen Schleife.

- **Inverse.** Jede Tabellenzeile misst acht wechselnde Eingaben zusammen.
  Im Zentrum sind das 0,125, 0,25, 0,3125, 0,375, 0,4375, 0,5625, 0,625
  und 0,75. Am Rand sind es 2⁻ᵏ für k = 6, 9, 12, 16, 20, 32, 45, 52.
  Pro Wert sinkt der Prod-Median im Zentrum von 1866 bzw. 1657 ns
  auf 27,9 bzw. 28,0 ns, am Rand von 2936 bzw. 2527 ns auf 162 bzw.
  143 ns. Go braucht 4,7 bzw. 5,0 ns und jeweils rund 13,2 ns.
  Für diese Eingaben ist das Argument von `sqrt(2) * Erfinv(2*p-1)`
  exakt darstellbar. Bei noch kleineren p kann es auf −1 runden.
  Deshalb dient Go hier nur dem Zeitvergleich auf diesen Werten.
- **Gewichte und Pearson.** Für beide Größen gilt
  xᵢ = 10¹² + (73i mod 997) und yᵢ = wᵢ = 1 + (i mod 5).
  Die Go-Funktionen prüfen endliche Werte, skalieren und summieren
  kompensiert. Die Gewichtung verwendet auch FMA und den paarweisen
  Korrekturterm. Sie deckt den gemessenen positiven Gewichtsbereich ab.
  Die zusätzlichen Fehlerpfade der Bibliothek bleiben in Legacy.
  Beide Implementierungen kommen ohne Heap-Anforderung aus. Insbesondere
  der zweite Go-Lauf streut stark. Die Messungen erlauben keine belastbare
  Rangfolge zwischen den stabilisierten Varianten.
- **Fenster.** Go zieht den bekannten Offset vor der Summation ab und
  summiert für diese Daten exakt ganzzahlig. Legacy behält Rundungsreste
  für beliebige Eingaben. Das kostet Zeit. Bei n = 32768 und Breite 3
  genügt die Ausgabeliste, bei halber Breite kommen 32 Bytes hinzu.
  Die Messungen mit wachsender Breite sind mit linearem Aufwand vereinbar.
  Der hier gemessene Stand 3bd5420 brauchte bei wiederholtem Überlauf
  bis zu O(n · Breite) Zeit. Die [Folgemessung](WINDOWS.md) prüft
  die Ablösung dieser Neuberechnung durch einen Übertrag.

## Messprotokoll

Der Treiber baut alle vier Legacy-Bibliotheken mit demselben Compiler
in getrennten Caches und ruft sie aus einem mit `rustc -O` gebauten
Messprogramm auf. Go verwendet Standardoptionen. Kompilierung, Start,
Eingabeaufbau und Ausgabe liegen außerhalb der Messung. Die Prüfsummen
müssen relativ bis 2·10⁻¹² oder absolut bis 10⁻¹⁵ zu Go passen.
Jede Zelle zeigt **Median [Minimum, Maximum] in ns pro Aufruf** über
sieben Durchgänge, danach **Heap-Anforderungen/Bytes pro Aufruf**.
Pro Durchgang gibt es für die Inverse 100 Aufrufe mit je acht Werten,
sonst 131072/n Aufrufe für die ganze Reihe.

Wie im [ersten Vergleich](COMPARISON.md) zählt der Rust-Allocator
Anforderungen einschließlich Reallokationen und angeforderte Bytes
bei einem separaten Aufruf. Der Zähler bleibt in der Zeitmessung aktiv.
Go mittelt die prozessweiten Änderungen von Mallocs und TotalAlloc
über 100 Aufrufe. Laufzeitaktivität und Größenklassen beeinflussen diese
Zahlen. Sie geben keinen Spitzenverbrauch an.

### Lauf 1

| operation | n | go | dev | prod | previous-dev | previous-prod |
|---|---:|---:|---:|---:|---:|---:|
| central | 8 | 37.5 [37.1, 163.8] 0/0 | 2035.4 [2003.3, 2112.1] 0/0 | 222.9 [222.5, 223.8] 0/0 | 43502.5 [41579.6, 47374.6] 0/0 | 14930.4 [13684.2, 23154.6] 0/0 |
| tails | 8 | 105.0 [104.6, 105.8] 0/0 | 7644.2 [7590.0, 8445.8] 0/0 | 1297.1 [1140.0, 4587.1] 0/0 | 50835.0 [50581.2, 51798.3] 0/0 | 23490.4 [20257.9, 48755.4] 0/0 |
| weighted-stable | 128 | 2538.0 [2491.3, 2633.3] 0/0 | 20847.0 [20428.2, 21576.2] 0/0 | 3263.3 [2474.0, 4212.6] 0/0 | 19904.1 [19713.2, 20866.1] 0/0 | 2866.1 [2100.4, 3507.7] 0/0 |
| pearson-stable | 128 | 3178.9 [3018.5, 3750.7] 0/0 | 17163.6 [16856.9, 18043.4] 0/0 | 2870.3 [2092.5, 3397.5] 0/0 | 16731.4 [16237.5, 17144.6] 0/0 | 1790.9 [1685.7, 2440.1] 0/0 |
| width-3 | 128 | 423.0 [365.5, 676.6] 1/1024 | 18000.9 [17694.1, 19030.5] 1/1008 | 2059.8 [1313.1, 3240.4] 1/1008 | 10372.1 [10172.2, 10533.3] 1/1008 | 914.5 [900.8, 1416.1] 1/1008 |
| half-width | 128 | 292.7 [243.5, 422.0] 1/576 | 12279.8 [12181.1, 12467.9] 1/520 | 1523.0 [953.6, 2429.7] 1/520 | 6857.0 [6767.0, 7116.6] 1/520 | 681.4 [645.3, 848.8] 1/520 |
| weighted-stable | 32768 | 676052.0 [637343.8, 714052.2] 0/0 | 5359500.0 [5272364.5, 5595229.2] 0/0 | 842062.5 [661947.8, 1073281.2] 0/0 | 5030520.8 [4992437.5, 5374260.5] 0/0 | 564135.5 [523000.0, 659166.8] 0/0 |
| pearson-stable | 32768 | 832052.0 [795197.8, 896093.8] 0/0 | 4387531.2 [4347854.2, 4541562.5] 0/0 | 619375.0 [422166.8, 826281.2] 0/0 | 4151708.5 [4103000.0, 4407875.0] 0/0 | 427875.0 [416031.2, 489333.2] 0/0 |
| width-3 | 32768 | 106260.2 [96604.2, 141302.2] 1.1/262200 | 4572468.8 [4534489.5, 4786656.2] 1/262128 | 474541.8 [369177.2, 577489.5] 1/262128 | 2720812.5 [2655698.0, 2785156.2] 1/262128 | 248083.2 [225958.5, 308437.5] 1/262128 |
| half-width | 32768 | 65187.5 [64708.5, 107948.0] 1.01/139264 | 4562958.5 [4444583.2, 4930864.5] 2/131112 | 385448.0 [351489.5, 397208.5] 2/131112 | 1945093.8 [1753020.8, 2376073.0] 1/131080 | 176604.2 [163125.0, 190333.5] 1/131080 |

### Lauf 2

| operation | n | go | dev | prod | previous-dev | previous-prod |
|---|---:|---:|---:|---:|---:|---:|
| central | 8 | 39.6 [37.9, 257.5] 0/0 | 2182.5 [2116.7, 3102.5] 0/0 | 224.2 [222.9, 227.1] 0/0 | 42217.9 [41941.7, 42586.7] 0/0 | 13254.2 [13105.0, 13814.2] 0/0 |
| tails | 8 | 105.4 [105.0, 108.3] 0/0 | 8929.2 [7975.0, 14712.1] 0/0 | 1141.2 [1140.0, 1141.7] 0/0 | 51498.8 [50006.2, 52068.3] 0/0 | 20214.2 [20153.8, 20347.5] 0/0 |
| weighted-stable | 128 | 3231.9 [2595.0, 5622.2] 0/0 | 37980.8 [21032.8, 108420.5] 0/0 | 2193.6 [2118.6, 2230.3] 0/0 | 20145.1 [19976.6, 20605.1] 0/0 | 2046.5 [1984.8, 2055.0] 0/0 |
| pearson-stable | 128 | 6246.0 [3117.8, 48955.0] 0/0 | 17284.0 [17240.6, 29794.4] 0/0 | 1702.6 [1619.9, 1722.9] 0/0 | 16409.4 [16143.1, 16615.8] 0/0 | 1598.3 [1595.0, 1683.7] 0/0 |
| width-3 | 128 | 533.2 [441.3, 18060.7] 1/1024 | 24061.3 [21099.1, 63819.7] 1/1008 | 1279.5 [1270.5, 1295.3] 1/1008 | 10284.6 [10233.6, 10345.3] 1/1008 | 863.5 [862.2, 874.1] 1/1008 |
| half-width | 128 | 256.6 [246.5, 728.8] 1/576 | 13480.9 [12025.0, 116631.8] 1/520 | 873.7 [864.8, 890.8] 1/520 | 6782.6 [6738.2, 6896.7] 1/520 | 622.3 [621.5, 665.6] 1/520 |
| weighted-stable | 32768 | 1921937.5 [652937.5, 5069000.0] 0/0 | 8116114.8 [6019083.2, 21020218.8] 0/0 | 555072.8 [540656.2, 556614.5] 0/0 | 5046687.5 [5022947.8, 5078614.8] 0/0 | 522625.0 [507687.5, 532500.0] 0/0 |
| pearson-stable | 32768 | 5060104.2 [815145.8, 10251229.2] 0/0 | 4512062.5 [4424812.5, 4852010.2] 0/0 | 417323.0 [414166.5, 439125.0] 0/0 | 4221489.5 [4130291.8, 4309229.2] 0/0 | 401875.0 [398375.0, 417083.2] 0/0 |
| width-3 | 32768 | 157291.8 [126875.0, 356614.8] 1.18/262256 | 5229791.8 [4679364.8, 5666989.8] 1/262128 | 325948.0 [324916.5, 390208.5] 1/262128 | 2722927.0 [2693500.0, 2769906.2] 1/262128 | 229010.5 [223614.5, 229718.8] 1/262128 |
| half-width | 32768 | 70791.8 [67062.5, 381468.8] 1.06/139270 | 5365562.5 [4601020.8, 12134771.0] 2/131112 | 384645.8 [358010.2, 390291.8] 2/131112 | 1748677.0 [1699864.8, 1778197.8] 1/131080 | 160125.0 [155541.8, 160510.5] 1/131080 |
