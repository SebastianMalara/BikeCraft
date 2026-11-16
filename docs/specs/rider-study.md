# Studio di postura e pedalata

Apri **Ciclista** (launcher o scheda delle viste) con sella, cockpit e trasmissione già montati. Le misure iniziali sono un esempio modificabile. Regola la fase della pedivella destra e l’inclinazione del busto. La vista laterale e gli angoli di ginocchia e gomito si aggiornano insieme. **Avatar · centri articolari (non misure del fit)** raccoglie le lunghezze articolari e la posizione dell’anca rispetto alla sella. **Piedi e variazione durante il giro** raccoglie i riferimenti delle caviglie e, facoltativamente, la posa del piede in due fasi.

**Scarica studio** include pose, riferimenti, configurazione e campionamento. **Salva nel progetto** conserva le impostazioni del manichino nel JSON e registra una modifica annullabile. La fase selezionata nel dialogo è temporanea. All’apertura la posa parte dalla fase della trasmissione. **Rimuovi impostazioni** ripristina l’assenza del manichino salvato.

Per ricavare le distanze da un rilievo diretto o da formule personalizzate, usa **Ciclista → Avatar: rilievo articolare** ([misure del manichino](fit-advisor.md#misure-del-manichino)). Le misure salvate dal fit compaiono negli stessi campi del manichino.

## Riprodurre un giro

**Riproduci un giro** mostra un giro in cinque secondi dalla fase selezionata, nella direzione della pedalata in avanti. La bici resta nella stessa inquadratura. **Pausa** ferma la posa mostrata. Riprendere completa il giro e torna alla fase iniziale. Muovere il cursore o modificare le misure interrompe la riproduzione e ricalcola la posa. Il giro parte solo su comando e si ferma passando a un’altra scheda o chiudendo il dialogo.

**Scarica giro JSON** salva 72 pose a passi di 5°, ordinate a fase decrescente della pedivella destra. Include anche i riferimenti comuni della bici, le impostazioni e l’analisi campionata del giro. Il primo fotogramma corrisponde alla fase scelta prima di preparare il giro. Il comando **Scarica studio** resta disponibile per una posa singola.

**GIF della pedalata** esporta lo stesso studio laterale con una sola inquadratura. L’export parte dalla fase mostrata e usa le misure correnti del dialogo. Scegli da 2 a 48 fotogrammi, larghezza da 160 a 1.200 px, intervallo in passi di 10 ms e ripetizione. I valori iniziali sono 36 fotogrammi, 640 px e 140 ms. Se la pedalata è in riproduzione, l’export la mette in pausa sulla fase da esportare. [Contratto GIF](drawing-morph.md#gif-della-pedalata)

## Convenzioni del modello

- **Coordinate**. Origine al BB, X verso l’anteriore e Z in alto nel riferimento del telaio. Gli angoli della pedivella partono dalla posizione orizzontale in avanti e crescono verso l’alto. Le due pedivelle hanno 180° di differenza.
- **Bacino e busto**. L’anca è spostata dal riferimento della sella nella posa corrente, anche con il telescopico compresso. La spalla è a distanza anca–spalla e all’inclinazione impostata sopra l’orizzontale.
- **Braccio**. Si usa la proiezione della presa selezionata nel cockpit. Il gomito è l’intersezione più bassa delle circonferenze centrate sulla spalla e sulla presa, con raggi spalla–gomito e gomito–presa.
- **Gambe**. Le caviglie derivano dalla posizione del tallone e dagli offset lungo e sopra la suola. Il ginocchio è l’intersezione più avanzata delle circonferenze centrate sull’anca e sulla caviglia. L’angolo riportato vale 180° per un’articolazione distesa. Se i segmenti non si chiudono, la posa lascia l’articolazione senza coordinate e indica di quanto l’appoggio supera il limite geometrico.
- **Scarpe**. Dove montate, si usano lunghezza, posizione longitudinale e spessore della tacchetta, imbardata e inclinazione del modello. Senza scarpa si usa il piede nominale appoggiato sopra il pedale. Il profilo opzionale sostituisce l’inclinazione statica con una transizione periodica a mezzo coseno fra due fasi distinte, riferite alla pedivella di ogni lato.
- **Giro**. Il motore controlla 72 pose per lato ogni 5°. Gli intervalli sono gli estremi dei campioni raggiungibili. La vista della fase scelta è calcolata separatamente.

La vista mostra un manichino sagittale schematico. Restano anatomia completa, asimmetrie del corpo, modellazione laterale, contatti dinamici, interferenze, stime di carico e confronto diretto con BikeCAD Pro. [Anatomia in BikeCAD](https://www.bikecad.ca/rider_anatomy) · [Postura](https://www.bikecad.ca/rider_position) · [Pedalata](https://www.bikecad.ca/pedal_stroke)

## CLI e MCP

```sh
bikecraft rider progetto.json --phase-deg 90
bikecraft rider progetto.json --phase-deg 17.3 --cycle-frames
bikecraft rider progetto.json --configuration misure.json --save-configuration > progetto-con-rider.json
bikecraft rider progetto-con-rider.json --remove > progetto-senza-rider.json
```

`project_rider(document, configuration, phase_deg, include_frames)` restituisce lo studio. Con `include_frames=true`, `cycle.frames` include il giro e `cycle.direction` indica l’ordine. La configurazione è facoltativa e i campi omessi usano i valori di esempio. Omettere l’intero oggetto per usare la configurazione già salvata nel progetto. `assembly_rider(document, configuration)` salva il modello di studio e restituisce il documento aggiornato. Passare `null` per rimuoverlo.

Le lunghezze sono in mm, gli angoli in gradi. Il rapporto indica i campi della configurazione con i valori effettivi e distingue `mounted_shoe` da `nominal_foot`. [Prove indipendenti](../../tests/test_rider.py)

## Vista Ciclista in Studio

**Ciclista** si apre dalla barra delle viste. La posa laterale usa i punti
di contatto del progetto. Le misure di studio e i valori di esempio restano
distinti dalle impostazioni salvate. Su uno schermo ampio il disegno affianca
le misure. Su uno schermo stretto i gruppi si dispongono in una colonna.

**Scarpe e tacchette** sono gli unici editor delle scarpe: stanno nella categoria
Ciclista, non più sotto Trasmissione, e non esiste una seconda copia dei campi.
Serve una trasmissione anche se mancano altri componenti per calcolare la
postura. Ogni modifica valida si applica al progetto con un'azione annullabile,
come le altre quote; non c'è un pulsante di salvataggio separato. Passare da un
piede all'altro conserva i campi. Un valore non valido mostra il campo e offre il
ripristino delle quote valide. Alla chiusura il focus torna al
comando usato per entrare e il disegno principale resta sulla stessa vista.

Prove browser a 1440 e 390 px e in Chrome al 200% con tastiera, recupero,
annulla/ripeti e salvataggio/riapertura del progetto. Screen reader da
verificare.

## Profilo del ciclista

`rider.body_measurements` e `rider.posture_preference` sono campi facoltativi e additivi del blocco `rider`; i file salvati prima non cambiano forma e si rileggono identici.

```json
"rider": {
  "...": "lunghezze e riferimenti dell'avatar come prima",
  "avatar_basis": "example",
  "body_measurements": {"protocol": "bikecraft-body-v1", "provenance": "self_measured",
                        "inseam_mm": 842, "foot_mm": 271},
  "posture_preference": "endurance"
}
```

| Campo (mm) | Intervallo | Metodo del protocollo `bikecraft-body-v1` |
| --- | --- | --- |
| `height_mm` | 900–2300 | Scalzi contro una parete, talloni uniti: dal pavimento alla sommità del capo. |
| `inseam_mm` | 450–1100 | Scalzi, piedi a 15–20 cm: livella o libro premuto con decisione contro il cavallo; dal pavimento al bordo superiore. |
| `torso_mm` | 350–850 | In piedi eretti: dal riferimento del cavallo all'incisura giugulare. |
| `arm_mm` | 450–950 | Braccio teso di lato: dalla punta della spalla (acromion) al centro del pugno chiuso. |
| `foot_mm` | 150–350 | Scalzi, in carico: dal retro del tallone alla punta del dito più lungo. |

- **Protocollo.** I metodi sono di BikeCraft e **non ancora validati**. Non riproducono il protocollo di un servizio di fit: la pagina Fit Kit consultata non pubblica un protocollo («there is not a tightly defined methodology») e le istruzioni di Wrench Science, citate dalla comparativa di The Pro's Closet, non erano raggiungibili. `protocol` e `provenance` (`self_measured`, `assisted`, `fitter`) restano nel file per conservare metodo e origine di ogni profilo.
- **Nessuna conversione.** Le misure del corpo sono registrate come inserite. Non generano lunghezze dell'avatar, angoli, altezza sella o altre quote; non aggiungono componenti. Almeno una misura è obbligatoria; le altre restano assenti.
- **Postura dichiarata.** `posture_preference` (`aero`, `sport`, `endurance`, `upright`) è solo una preferenza: non imposta `torso_deg` né modifica la bici.
- **Origine dell'avatar.** `avatar_basis` vale `example` per i valori del manichino ed `entered` dopo un rilievo o una modifica delle lunghezze; è assente nei file precedenti, che Studio indica come «origine non registrata».
- **Studio.** In **Ciclista → Profilo del ciclista** i campi si precompilano dal progetto. Le modifiche restano locali fino a **Salva profilo**, una sola transazione annullabile; **Annulla modifiche** rilegge i valori salvati. Il salvataggio conserva ogni altro campo del ciclista. Su un progetto solo telaio il salvataggio lo trasforma in un assieme con ruote generiche (comportamento esistente di `assembly.rider`), senza sella, cockpit o trasmissione. Lo studio di postura e il rilievo articolare conservano profilo e preferenza; rimuovere l'avatar con un profilo salvato riporta l'avatar ai valori di esempio.
- **Nuovo progetto.** Il wizard parte senza profilo. **Usa profilo ciclista corrente** copia, solo su richiesta, misure, preferenza e lunghezze avatar inserite del progetto aperto nei campi del nuovo progetto.
- **Canali.** Lo stesso schema vale per core nativo, WASM, CLI (`bikecraft rider … --configuration … --save-configuration`) e MCP (`assembly_rider`, `project_rider`).
