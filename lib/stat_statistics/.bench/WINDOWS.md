# Gleitende Mittelwerte bei wiederholtem Summenüberlauf

## Ergebnis und Grenzen

Bei n = 2048 und Breite 1024 sinkt der Median der Prod-Laufzeit für alle
1025 Fenster von 5,02 bzw. 4,84 ms auf 25,4 bzw. 24,7 µs. Dev benötigt
258 bzw. 255 µs gegenüber 47,2 bzw. 46,5 ms. Auf dieser Eingabe benötigen
beide Versionen nur die Ergebnisliste mit 8200 Bytes. Die auf diese
Zweierpotenzen zugeschnittene Go-Referenz ist schneller.

Wächst n von 256 auf 2048 bei Breite n/2, steigen die Prod-Mediane um
Faktor 7,9 bzw. 7,8 gegenüber 61,8 bzw. 61,7 beim früheren Stand.
Bei festem n = 2048 und wachsender Breite von 4 bis 1024 sinken sie
von 35,2 bzw. 33,8 µs auf 25,4 bzw. 24,7 µs. Breitere Fenster erzeugen
weniger Ergebnisse. Ohne Überlauf ist Prod bei Breite 4 etwas schneller,
bei 1024 in beiden Läufen rund 1,5 % langsamer. Die Messintervalle der
letzten beiden Varianten überlappen sich. Die Beobachtungen gelten für
diese Eingaben auf einem gemeinsam genutzten Rechner. Sie begründen
keine allgemeine Laufzeitgarantie.

## Arbeitsaufwand

Die Messreihe wechselt zwischen 2¹⁰²³ und 2¹⁰²². Jede unskalierte Summe
läuft spätestens nach drei Werten über. Bei 3bd5420 durchläuft die
Implementierung für jedes Fenster alle w Werte zur Prüfung, danach
noch einmal in `mean` und ein drittes Mal für die skalierte Summe.
Das ergibt 3w(n − w + 1) besuchte Elemente, bei n = 2048 und w = 1024
also 3.148.800. Die neue Implementierung fügt n Werte hinzu und entfernt
n − w, hier insgesamt 3072 Aktualisierungen.

Ein ganzzahliger Übertrag zählt Vielfache von 2¹⁰²³. Pro Eingang werden
höchstens zwei Einheiten abgezogen oder addiert. Die Differenzen sind
exakt, weil die Beträge jeweils höchstens um den Faktor zwei abweichen.
Die übrige Summe besteht aus einem führenden Wert und den getrennten
Rundungsresten. Nach der Aktualisierung beträgt der Betrag des führenden
Werts höchstens 2¹⁰²². Ein Übertrag braucht höchstens zwei Einheiten pro
Element und passt für jede adressierbare F64-Slice in ein vorzeichenbehaftetes
64-Bit-Wort. Für die Ergebnisdivision wird bei vorhandenem Übertrag um
2⁶⁴ skaliert. An einer Rundungsgrenze entscheiden die unskalierten Reste
über die Richtung. Der Zustand selbst behält auch subnormale Beiträge.

Der Aufwand pro Aktualisierung hängt von der Zahl nicht überlappender
Restterme ab. Sie ist durch das F64-Format begrenzt. Damit ist der
Gesamtaufwand O(n), der Zusatzspeicher ohne Ausgabe O(1). Unterschiedliche
Größenordnungen können mehr Rechenschritte und Speicher für die Liste
der Restterme erfordern als die hier gemessenen Zweierpotenzen.

## Genauigkeit

Für M = größter endlicher F64-Wert und t = 2⁻¹⁰⁷⁴ ergibt das Fenster
[M, M, −M, −M, 3t, 3t] genau t. 3bd5420 lieferte 0, weil die Skalierung
vor der Summation beide kleinen Werte auf 0 rundete. Der Regressionstest
prüft außerdem benachbarte Ergebnisse, bei denen ±t die Rundung auf der
Grenze zwischen zwei F64-Werten entscheidet.

Die [unabhängige Referenz](../.dev/legacy/references/stats/windows.py) summiert
jedes vollständige Fenster neu als Bruch aus den exakten binären Eingaben,
dividiert einmal und rundet anschließend auf F64. Sie prüft beide Vorzeichen,
konstante Extreme, Auslöschung, direkte Nachbarn der Übertragsgrenzen,
subnormale Werte und deterministisch gemischte Exponenten. Die Breiten
reichen von 1 bis zur ganzen Reihe. In Dev und Prod ergeben jeweils 10.648
von 10.693 Fenstern genau den gerundeten Wert. Die übrigen 45 liegen einen
darstellbaren Schritt entfernt. Der Test verlangt für jedes Fenster
höchstens einen Schritt Abstand und höchstens den Fehler von 3bd5420.
1.057 Ergebnisse verbessern sich. Das ist keine globale Rundungsgarantie.
Breiten jenseits der exakt als F64 darstellbaren Ganzzahlen wurden wegen
des Speicherbedarfs nicht praktisch getestet.

## Reproduktion

Aus `legacy/` mit aktuellem Compiler und lokal verfügbarem Commit
`3bd5420f88b289b618d07a806aa4b2d6ea3ad562` für die Spalten
`previous-dev` und `previous-prod`. Beide Skripte lesen die frühere
Stdlib per lokalem `git archive`. Bei privatem Build-Verzeichnis den
Pfad zum Compiler anpassen.

```sh
python3 -B tests/references/stats/windows.py "$PWD/target/debug/legacy"
python3 -B benchmarks/stats/compare.py "$PWD/target/debug/legacy" --windows
```

Messungen am 29.12.2026 auf Apple M1 Max (arm64), macOS 27.3.1,
Rust 1.100.1, Legacy 0.0.2, Go 1.27.5 und Python 3.15.3.
Beide Läufe waren mit den anderen lokalen Messungen über eine gemeinsame
Dateisperre koordiniert. Sonstige Last ist möglich. Aufbau und Zählung
wie im [ersten Messprotokoll](REVISION.md#messprotokoll). Jede Zelle
zeigt **Median [Minimum, Maximum] in ns pro vollständiger Reihe** über
sieben Durchgänge, danach **Heap-Anforderungen/Bytes pro Reihe**.
Ein Durchgang umfasst 32 Aufrufe, für die langsamen bisherigen
Überlauffälle jeweils einen. Die Zahl im Namen gibt w an.
Die Kontrollreihe wechselt zwischen 1 und 0,5. Go dividiert vor dem
Addieren durch den bekannten ersten Wert und skaliert die Ausgaben
zurück. Hier ist diese Rechnung exakt. Auf gemischten Exponenten könnte
sie kleine Beiträge verlieren. Alle Implementierungen summieren die
Ausgaben geteilt durch den ersten Wert als Prüfsumme.

### Lauf 1

| operation | n | go | dev | prod | previous-dev | previous-prod |
|---|---:|---:|---:|---:|---:|---:|
| overflow-128 | 256 | 589.8 [548.2, 968.8] 1/1152 | 32793.0 [32028.7, 34433.6] 1/1032 | 3222.7 [3199.2, 3425.8] 1/1032 | 756083.0 [747167.0, 832917.0] 1/1032 | 81167.0 [80958.0, 85541.0] 1/1032 |
| overflow-256 | 512 | 1190.1 [1164.1, 1304.7] 1/2304 | 66210.9 [64321.6, 66694.0] 1/2056 | 6389.3 [6364.6, 6442.7] 1/2056 | 2947625.0 [2919291.0, 3024084.0] 1/2056 | 319125.0 [315875.0, 330000.0] 1/2056 |
| overflow-512 | 1024 | 2432.3 [2408.9, 2455.7] 1/4864 | 131730.5 [127856.8, 135865.9] 1/4104 | 12700.5 [12434.9, 13782.6] 1/4104 | 11889209.0 [11742125.0, 12102042.0] 1/4104 | 1262166.0 [1229792.0, 1335333.0] 1/4104 |
| overflow-1024 | 2048 | 4222.7 [4165.4, 11289.1] 1/9472 | 257764.3 [250809.9, 268746.1] 1/8200 | 25408.9 [24651.0, 25980.5] 1/8200 | 47235125.0 [46828959.0, 48027458.0] 1/8200 | 5018042.0 [4979584.0, 5739167.0] 1/8200 |
| control-1024 | 2048 | 4248.7 [4151.1, 8345.0] 1/9472 | 139019.5 [134033.9, 141343.8] 1/8200 | 14119.8 [13890.6, 15437.5] 1/8200 | 191364.6 [188536.4, 193471.4] 1/8200 | 13920.6 [13858.1, 14317.7] 1/8200 |
| overflow-4 | 2048 | 6386.7 [6339.8, 13029.9] 1/16384 | 331419.3 [327212.2, 342549.5] 1/16360 | 35165.4 [33850.2, 36183.6] 1/16360 | 811917.0 [808125.0, 851875.0] 1/16360 | 68083.0 [65875.0, 72791.0] 1/16360 |
| control-4 | 2048 | 6455.7 [6338.5, 9998.7] 1.06/16437.2 | 163835.9 [159673.2, 166544.2] 1/16360 | 17809.9 [17631.5, 19212.2] 1/16360 | 295029.9 [288175.8, 298627.6] 1/16360 | 20343.8 [20282.6, 21492.2] 1/16360 |
| overflow-16 | 2048 | 6490.9 [6339.8, 11718.8] 1/16384 | 332272.1 [327652.3, 343915.4] 1/16264 | 35126.3 [34046.9, 36593.8] 1/16264 | 1963250.0 [1934000.0, 1986791.0] 1/16264 | 179208.0 [178458.0, 184208.0] 1/16264 |
| overflow-64 | 2048 | 6561.2 [6385.4, 12187.5] 1.03/16387.4 | 327666.7 [325563.8, 349165.4] 1/15880 | 34381.5 [33122.4, 35634.1] 1/15880 | 6204625.0 [6099667.0, 6275208.0] 1/15880 | 637375.0 [634541.0, 641666.0] 1/15880 |
| overflow-256 | 2048 | 6039.1 [5920.6, 14134.1] 1/16384 | 319195.3 [312545.6, 328690.1] 1/14344 | 32832.0 [32227.9, 33471.3] 1/14344 | 21871666.0 [21372500.0, 23595458.0] 1/14344 | 2241583.0 [2201875.0, 2301208.0] 1/14344 |
| overflow-512 | 2048 | 7334.6 [5260.4, 13138.0] 1.03/13571.4 | 304695.3 [296002.6, 311015.6] 1/12296 | 30688.8 [30014.3, 31994.8] 1/12296 | 36381541.0 [35639958.0, 36735708.0] 1/12296 | 3784500.0 [3677709.0, 5574167.0] 1/12296 |

### Lauf 2

| operation | n | go | dev | prod | previous-dev | previous-prod |
|---|---:|---:|---:|---:|---:|---:|
| overflow-128 | 256 | 625.0 [567.7, 1315.1] 1/1152 | 31391.9 [31322.9, 32100.2] 1/1032 | 3174.5 [3161.4, 3209.6] 1/1032 | 751166.0 [748042.0, 793709.0] 1/1032 | 78416.0 [78208.0, 82708.0] 1/1032 |
| overflow-256 | 512 | 1222.7 [1162.8, 1273.4] 1/2304 | 64088.5 [63325.5, 65440.1] 1/2056 | 6332.0 [6235.7, 6365.9] 1/2056 | 2985542.0 [2915792.0, 3043042.0] 1/2056 | 302708.0 [302625.0, 310917.0] 1/2056 |
| overflow-512 | 1024 | 2432.3 [2415.4, 2467.5] 1/4864 | 127019.5 [126148.4, 131000.0] 1/4104 | 12438.8 [12376.3, 12763.0] 1/4104 | 11865416.0 [11678125.0, 13046458.0] 1/4104 | 1221458.0 [1197959.0, 1255625.0] 1/4104 |
| overflow-1024 | 2048 | 4385.4 [4154.9, 10235.7] 1/9472 | 255376.3 [251968.8, 264569.0] 1/8200 | 24740.9 [24656.2, 25368.5] 1/8200 | 46548834.0 [46256166.0, 46902333.0] 1/8200 | 4836042.0 [4789125.0, 4944792.0] 1/8200 |
| control-1024 | 2048 | 4213.5 [4070.3, 6884.1] 1/9472 | 134566.4 [132535.2, 137179.7] 1/8200 | 13500.0 [13312.5, 14224.0] 1/8200 | 188174.5 [186006.5, 190398.4] 1/8200 | 13302.1 [13290.4, 13412.8] 1/8200 |
| overflow-4 | 2048 | 6255.2 [6192.7, 10975.3] 1/16384 | 333687.5 [328742.2, 344052.1] 1/16360 | 33832.0 [33696.6, 34776.1] 1/16360 | 774459.0 [774083.0, 840875.0] 1/16360 | 63834.0 [63833.0, 67041.0] 1/16360 |
| control-4 | 2048 | 6492.2 [6096.3, 11407.6] 1/16384 | 166496.1 [162985.7, 176013.0] 1/16360 | 17772.1 [17742.2, 17859.4] 1/16360 | 287217.4 [284970.0, 289554.7] 1/16360 | 20046.9 [19414.1, 20281.2] 1/16360 |
| overflow-16 | 2048 | 6484.4 [6286.5, 10899.7] 1.01/16384.2 | 340155.0 [332220.1, 355688.8] 1/16264 | 34388.0 [33918.0, 35011.7] 1/16264 | 1874250.0 [1869875.0, 1918750.0] 1/16264 | 173333.0 [170542.0, 173375.0] 1/16264 |
| overflow-64 | 2048 | 6395.8 [6113.3, 9317.7] 1/16384 | 328062.5 [325351.6, 333556.0] 1/15880 | 33557.3 [33472.7, 34718.8] 1/15880 | 6090084.0 [5978459.0, 6175583.0] 1/15880 | 607250.0 [604417.0, 611458.0] 1/15880 |
| overflow-256 | 2048 | 5763.0 [5614.6, 7388.0] 1/16384 | 319115.9 [316386.7, 333253.9] 1/14344 | 32057.3 [31766.9, 32591.1] 1/14344 | 20744834.0 [20660375.0, 20858333.0] 1/14344 | 2140291.0 [2108917.0, 2181250.0] 1/14344 |
| overflow-512 | 2048 | 5032.6 [4992.2, 8358.1] 1/13568 | 297821.6 [288527.3, 304990.9] 1/12296 | 29696.6 [29402.3, 30578.1] 1/12296 | 35324083.0 [34962583.0, 36085792.0] 1/12296 | 3724166.0 [3618250.0, 3785625.0] 1/12296 |
