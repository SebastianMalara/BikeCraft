# Benchmark strutturale di un tubo a mensola

La prova indipendente riguarda un solo tubo sintetico, circolare,
diritto e a parete costante. Usa CalculiX CrunchiX come dipendenza
locale facoltativa. BikeCraft non distribuisce il solutore e il
benchmark non cambia i flussi del prodotto.
[Manuale CalculiX, formulazione C3D8I e output nodale](https://www.dhondt.de/ccx_2.21.pdf)

## Condizioni riproducibili

| Dato | Valore |
| --- | --- |
| Geometria continua | Lunghezza 600 mm, diametro esterno 28 mm, interno 25 mm |
| Materiale sintetico | Elastico lineare isotropo, E = 200.000 N/mm², ν = 0,30 |
| Vincolo | Tutte le traslazioni della faccia a Z = 0 bloccate |
| Carico | −100 N lungo X, distribuiti in parti uguali sui nodi della faccia a Z = 600 mm |
| Modello numerico | Solidi C3D8I, piccole deformazioni, nessuna gravità |
| Due discretizzazioni | 24 × 1 × 30 e 48 × 2 × 60 elementi, circonferenza × parete × asse |

```sh
python3 scripts/benchmark_tube_cantilever.py --ccx /path/to/ccx \
  --output build/tube-cantilever
```

Usare una directory di destinazione nuova. Lo script conserva
i deck, i log, gli output del solutore e `report.json` con le
impronte del solutore e dei deck. La freccia è la media delle
traslazioni X dei nodi della faccia libera. Al vincolo la prova
somma le forze nodali e calcola il momento Y come −Σ(x · Fz).

## Risultati e criteri

Per la sezione anulare, `I = π (D⁴ − d⁴) / 64`. La soluzione
Euler–Bernoulli `δ = FL³ / (3EI)` dà −3,273592 mm, mentre
l’equilibrio richiede una reazione +100 N lungo X e +60.000 N·mm
attorno a Y. [Derivazione della freccia, MIT Structural Mechanics](https://ocw.mit.edu/courses/2-080j-structural-mechanics-fall-2013/resources/mit2_080jf13_lecture8/)

Con CalculiX 2.23 su macOS arm64, il modello da 720 elementi
ha dato −3,334688 mm (errore 1,866%) e quello da 5.760 elementi
−3,290351 mm (errore 0,512%). La differenza fra le mesh è
1,354% della soluzione analitica. I due modelli hanno
restituito una reazione entro 0,001 N da +100 N e un momento
entro 0,002 N·mm da +60.000 N·mm.

La prova richiede un errore sulla mesh fine inferiore all’1%
e all’errore della mesh grossa, una variazione fra mesh
inferiore al 2% del valore analitico e accordo delle reazioni
entro 0,05 N e 30 N·mm. Queste soglie appartengono a questo
caso. La faccia caricata e l’incastro del modello 3D
approssimano il carico e il vincolo della teoria della trave.
Il benchmark non verifica tensioni locali, saldature,
fatica, instabilità, materiali commerciali o telai completi.

## Secondo caso · trazione assiale

Con la stessa geometria, materiale, faccia bloccata e due mesh,
`--load axial` applica invece +1.000 N lungo Z, in parti uguali
ai nodi della faccia libera. La prova misura l’allungamento
medio lungo Z. La sezione anulare ha area
`A = π (D² − d²) / 4 = 124,878308 mm²`. Dall’equilibrio e
dalla legge elastica unidimensionale segue
`ΔL = FL / (EA) = 0,02402339 mm`, con reazione di −1.000 N
lungo Z e componenti trasversali nulle.

```sh
python3 scripts/benchmark_tube_cantilever.py --ccx /path/to/ccx \
  --load axial --output build/tube-axial
```

Con CalculiX 2.23 la mesh grossa ha dato 0,02423726 mm
(errore 0,890%) e quella fine 0,02406151 mm (errore 0,159%).
La differenza fra le mesh è 0,732% della soluzione analitica.
Entrambe hanno restituito la reazione entro 0,001 N dal
risultato atteso. Valgono gli stessi criteri sulla convergenza
e sulle forze del caso di flessione. La prova di trazione
riguarda l’allungamento globale elastico di questo tubo.
