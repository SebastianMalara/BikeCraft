# Morph geometrico in GIF

In **Laterale → Confronta**, fissa una revisione o apri un progetto JSON di riferimento. **Morph in GIF** genera una sequenza dal riferimento al progetto corrente. Ogni fotogramma risolve la geometria interpolata. L’inquadratura e la scala restano comuni all’intera sequenza.

Scegli da 2 a 48 fotogrammi, larghezza da 160 a 1.200 pixel e intervallo da 20 a 5.000 ms a passi di 10 ms. Il GIF può ripetersi e può tornare al riferimento. **Allineamento del GIF** usa il movimento centrale, il bordo della ruota posteriore o il centro orizzontale. La codifica locale condivide il convertitore degli altri formati e limita il lavoro a 60 megapixel complessivi.

Il morph richiede due telai o due assiemi con la stessa configurazione di componenti. I parametri continui del telaio, della forcella e degli ingombri ruota vengono interpolati. I profili di tubo assegnati, i foderi personalizzati e le configurazioni discrete devono corrispondere. Il motore segnala un’incompatibilità o il fotogramma fuori dai vincoli. I due progetti e le loro revisioni restano intatti.

## CLI e MCP

```sh
bikecraft morph prima.json dopo.json --frames 12 --width-px 640 --delay-ms 120 --boomerang > morph.gif
```

`--alignment` accetta `bb`, `rear_wheel` o `center`. `--no-repeat` esporta un’animazione con fine. MCP `morph_gif` accetta i due documenti e le stesse impostazioni e restituisce il GIF in Base64, le revisioni, le dimensioni e le quote campionate. Il motore nativo espone `studio.morph` per le sagome intermedie e `studio.morph_gif` per il file animato.

Il morph copre la vista laterale di due configurazioni compatibili. Restano animazione del ciclista e confronto diretto con BikeCAD Pro. [Test BikeCraft](../../tests/test_morph_animation.py) · [Morph in BikeCAD](https://www.bikecad.ca/morphing) · [GIF animati in BikeCAD](https://www.bikecad.ca/animated_gif)

## GIF dello sterzo

In **Forcella e cockpit → Studia la sterzata**, apri **GIF dello sterzo**. Scegli gli estremi e il numero di pose. Il GIF campiona l’analisi selezionata, con ruota e scarpe oppure ruota, corona e tubo obliquo. Ogni fotogramma usa una pianta ortografica comune. Le pose seguono la stessa rotazione rigida e gli stessi ingombri dello studio della sterzata.

```sh
bikecraft steering-gif progetto.json --from-deg -30 --to-deg 30 --analysis front --frames 12 > sterzo.gif
```

MCP `steering_gif` restituisce il GIF, la revisione, l’inquadratura e i campioni con angolo, asse anteriore e limiti degli ingombri. Gli estremi ammessi sono ±70° per scarpa e pneumatico e ±110° per l’avantreno. Sono limiti di studio. Le operazioni native sono `studio.steering_animation` e `studio.steering_gif`.

## GIF della pedalata

In **Sella → Studia la postura → GIF della pedalata**, scegli fotogrammi, larghezza, intervallo e ripetizione. Il GIF segue un giro in avanti dalla fase corrente, a bici e busto fermi. La camera laterale include tutte le pose. Le quote del manichino sono quelle in uso al momento dell’export, anche se sono ancora nella bozza del dialogo. Il salvataggio del progetto rimane separato.

```sh
bikecraft rider-gif progetto.json --phase-deg 90 --frames 36 --width-px 640 --delay-ms 140 > pedalata.gif
```

Con `--configuration` si può usare un file di misure del manichino e con `--no-repeat` riprodurre un solo giro. In MCP, `rider_gif` restituisce il GIF in Base64, la revisione della bici, la configurazione effettiva, la camera e i campioni con fase e posizioni degli assi dei pedali. Il motore espone `studio.rider_animation` e `studio.rider_gif`.

L’intervallo accetta da 20 a 5.000 ms in multipli di 10. La larghezza accetta da 160 a 1.200 px e il numero di fotogrammi da 2 a 48, entro il limite complessivo del codificatore. Il GIF è una sequenza di studio. Nella guida di BikeCAD Pro sono documentati anche più giri, busto in movimento e traslazione della bici. [Guida GIF di BikeCAD](https://www.bikecad.ca/animated_gif)
