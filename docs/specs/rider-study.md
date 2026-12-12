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

La vista mostra un manichino sagittale schematico. Restano anatomia completa, asimmetrie del corpo, modellazione laterale, contatti dinamici, interferenze, stime di carico.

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
- **Height and M/F prefill (`ansur2-height-quantile-p50-v1`).** In **Rider → Rider profile** and the **Bike wizard**, enter standing height, select an ANSUR II reference group, and choose **Prefill from height and M/F**. Each lookup fits a separate straight-line median for each group and measurement. The fit minimizes the sum of absolute residuals over the public participant records and rounds the prediction to the nearest millimetre, with ties rounded up. P50 is conditional on stature within the reference group.

  Source: Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics*, December 2014, NATICK/TR-15/007. The public working database covers adult U.S. Army personnel across active duty, Reserve and National Guard. Supported statures are the observed ranges, **1491–1993 mm** (M, 4,082 records) and **1409–1829 mm** (F, 1,986 records). [Working database](https://www.openlab.psu.edu/datasets/ansur2/) · [Technical report](https://dacowits.defense.gov/LinkClick.aspx?fileticket=EbsKcm6A10U%3D&portalid=48)

  | BikeCraft field | ANSUR II report measurements and CSV columns | Landmark and protocol |
  | --- | --- | --- |
  | Height | (75) Stature, `stature` | Standing floor-to-vertex height. ANSUR II standardizes head position. |
  | Inseam | (27) Crotch Height, `crotchheight` | Standing floor-to-crotch height. BikeCraft uses a pressed book and feet 15–20 cm apart. |
  | Torso | (76) Suprasternale Height, `suprasternaleheight`, minus (27) `crotchheight` | Difference between two standing landmark heights. BikeCraft uses its own crotch reference. |
  | Arm | (3) `acromionradialelength` + (67) `radialestylionlength` + ½ of (65) `palmlength` | Shoulder-to-elbow plus elbow-to-wrist and a half-palm proxy for the grip centre. BikeCraft measures to the centre of a closed fist with the arm extended. |
  | Foot | (36) Foot Length, `footlength` | Standing heel-to-longest-toe length. ANSUR II uses a Brannock device. |

  The form labels each generated value. Changing a supported height or selecting another supported group refreshes the fields still marked as estimates. An unsupported height leaves the estimates in place and asks for a supported height before saving them. Clearing the reference group clears the estimated fields and retains manual entries. All measurements remain editable. **Replace manually entered values too** explicitly replaces manual entries. The saved `body_measurements` records `reference_group`, `prefill_method` and `estimated_fields` for the estimates that remain. Earlier manual profiles reopen unchanged. The coefficient table and per-field source details are in [rider_anthropometry.json](../../src/bikecraft/data/rider_anthropometry.json).
- **Mappatura documentata profilo → avatar (`ansur2-body-to-avatar-v1`).** Per un avatar di esempio o già basato sul profilo (`avatar_basis` pari a `example` o `profile_estimated`), il salvataggio delle misure corporee stima i segmenti dell'avatar tramite regressioni OLS condizionate calcolate dal database pubblico ANSUR II (*2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics*, Gordon et al., dicembre 2014, `NATICK/TR-15/007`, [OPEN Design Lab](https://www.openlab.psu.edu/datasets/ansur2/), [rapporto PDF](https://tools.openlab.psu.edu/publicData/ANSURII-TR15-007.pdf), `n = 4 082` uomini e `n = 1 986` donne, tabella dati `src/bikecraft/data/rider_anthropometry.json`) e marca `avatar_basis = "profile_estimated"`:
  - `inseam_mm` (tab. 27 *Crotch Height*, pp. 97–98) → `thigh_mm` (tab. 83 *Trochanterion Height* − tab. 58 *Lateral Femoral Epicondyle Height*) e `shank_mm` (tab. 58 − tab. 59 *Lateral Malleolus Height*);
  - `torso_mm` (tab. 76 *Suprasternale Height* − tab. 27) → `torso_mm` dell'avatar (tab. 2 *Acromial Height* − tab. 83);
  - `arm_mm` (tab. 3 *Acromion-Radiale* + tab. 67 *Radiale-Stylion* + 0,5 × tab. 65 *Palm Length*) → `upper_arm_mm` (tab. 3) e `forearm_mm = arm_mm − upper_arm_mm`;
  - `foot_mm` (tab. 36 *Foot Length*, pp. 115–116) → `nominal_foot_mm`, `nominal_heel_to_pedal_mm` (tab. 7 *Ball of Foot Length*, pp. 57–58) e `ankle_above_sole_mm` (tab. 59, pp. 161–162);
  - se una singola misura manca ed è presente `height_mm` (tab. 75 *Stature*, pp. 193–194) entro l'intervallo osservato del campione ANSUR II (`1491–1993 mm` M, `1409–1829 mm` F, `1409–1993 mm` non specificato), il segmento usa la stima condizionata dall'altezza; altrimenti resta sul valore di esempio ed è segnalato come tale. `hip_x_mm`, `hip_z_mm`, `ankle_from_heel_mm`, `torso_deg` e `foot_motion` non derivano da misure corporee in piedi e non modificano mai la bici.
- **Protezione delle misure esplicite.** Se l'avatar ha `avatar_basis = "entered"` o origine legacy assente, salvare il profilo corporeo conserva intatte le lunghezze articolari inserite senza sostituirle; il pulsante esplicito **Applica stime dal profilo all'avatar** permette di passare alle stime solo su richiesta.
- **Postura dichiarata.** `posture_preference` (`aero`, `sport`, `endurance`, `upright`) è solo una preferenza: non imposta `torso_deg` né modifica la bici.
- **Origine dell'avatar.** `avatar_basis` vale `example` per i valori del manichino, `profile_estimated` per le stime ANSUR II derivate dal profilo ed `entered` dopo un rilievo o una modifica diretta delle lunghezze; è assente nei file precedenti, che Studio indica come «origine non registrata».
- **Disegno laterale e stato in Studio.** Il ciclista compare solo nella proiezione laterale (`side`, mai nelle viste in pianta) quando sella, cockpit e trasmissione sono montati. In **Ciclista → Profilo del ciclista** e in **Postura e pedalata** Studio indica quali componenti mancano con collegamenti diretti alle relative schede, segnala la vista solo laterale con il ritorno alla laterale, e rileva se il filtro **Parti visibili → Ciclista** nasconde il layer offrendo **Mostra ciclista nel disegno**.
- **Studio.** In **Ciclista → Profilo del ciclista** i campi si precompilano dal progetto. Le modifiche restano locali fino a **Salva profilo**, una sola transazione annullabile; **Annulla modifiche** rilegge i valori salvati. Il salvataggio conserva ogni altro campo del ciclista e aggiorna insieme il disegno laterale e lo studio di postura. Su un progetto solo telaio il salvataggio lo trasforma in un assieme con ruote generiche (comportamento esistente di `assembly.rider`), senza sella, cockpit o trasmissione. Lo studio di postura e il rilievo articolare conservano profilo e preferenza; rimuovere l'avatar con un profilo corporeo salvato ripristina le stime dal profilo (o i valori di esempio se è salvata solo la preferenza).
- **Nuovo progetto.** Il wizard parte senza profilo. **Usa profilo ciclista corrente** copia, solo su richiesta, misure, preferenza e (solo se inserite direttamente) lunghezze avatar del progetto aperto nei campi del nuovo progetto.
- **Canali.** Lo stesso schema vale per core nativo, WASM, CLI (`bikecraft rider … --configuration … --save-configuration`) e MCP (`assembly_rider`, `project_rider`).

## Optional assisted measurements

Keep the five-field quick path and its strict `bikecraft-body-v1` schema.
Use `bikecraft-body-v2` in `configuration.body_measurements` to add either
or both groups below. Old strict readers cannot open v2. The existing mm
limits, profile provenance and prefill metadata still apply. A synthetic
configuration with measured legs and shoulders follows.

```json
{
  "avatar_basis": "example",
  "body_measurements": {
    "protocol": "bikecraft-body-v2", "provenance": "self_measured",
    "inseam_mm": 840, "thigh_mm": 426, "shank_mm": 402,
    "leg_provenance": "assisted",
    "shoulder_width_mm": 390, "shoulder_provenance": "fitter"
  }
}
```

- Enter both leg segments together (150–700 mm each). Standing barefoot
  with heels together and weight even, mark the top of the right greater
  trochanter, the outer knee prominence above the joint line and the outer
  ankle bone. Use vertical heights above a level floor. For example, 900,
  474 and 72 mm give 426 and 402 mm. Only the differences are saved.
- For shoulder width (200–600 mm), sit upright with relaxed shoulders,
  upper arms hanging and forearms forward. Measure straight between the
  outer acromion tips using a rigid rule and squares or a sliding caliper.
  Exclude soft tissue and the curve of the back.
- Repeat with the same helper and locate the marks afresh. A difference
  over 10 mm suggests checking again or leaving the fields blank. This is
  provisional guidance. Seated thigh length, joint line, knee-to-floor,
  over-skin measurements, shoe sizes and outside shoulder breadth use
  different landmarks.
- Omit absent fields. All new values must be finite JSON numbers in mm.
  Neither group is prefilled or eligible for `estimated_fields`. Optional
  `leg_provenance` and `shoulder_provenance` require their measurements and
  default to profile provenance (self_measured, assisted or fitter).
- Both legs use the right-side pair verbatim. Clear both segments to return
  to inseam, then supported height, then example links. The unspecified
  model gives 406 and 422 mm for an inseam of 840 mm. Entered and unknown
  avatars stay unchanged until explicitly applying the profile.
- Compare only against measured inseam. Absolute differences **over** 45,
  30 or 45 mm for thigh, shank or sum respectively trigger independent
  advisories. Check landmarks and units. These checks never block saving.
  The knee path and cycle range describe a model, including unreachable
  samples. Verify motion on the bicycle.
- On drop bars the shoulder hint compares hood centres with `drop_width_mm`.
  Flare widens the drops below the hoods. Check the manufacturer's width
  convention, rotation, wrists, brake reach and control. Try narrower for
  aerodynamics or wider for leverage. The suggestion never changes the bike.

### CLI and MCP

Save the configuration above as `rider.json`. Both CLI implementations
write a project to standard output and separate v2 diagnostics to standard
error. Study reads a project without updating it.

```sh
bikecraft rider road.json --configuration rider.json --save-configuration > fitted.json
bikecraft rider fitted.json --cycle-frames
```

MCP `assembly_rider` takes `document` and `configuration` and returns
`document` plus the same v2 diagnostics. Read-only `project_rider` takes
`document`, optional `configuration`, `phase_deg` and `include_frames`.
Set `avatar_basis` to `profile_estimated` to apply a saved profile explicitly.
The report includes `avatar_source.direct_fields` for direct links,
`derived_fields` for the body inputs, `example_fields` for fallbacks,
effective group provenance and `warnings` with `field`, `entered_mm` and
`expected_mm`. On drop bars with shoulder width, `hood_spacing.current_mm`
gives the modelled spacing and `try_mm` lists adjacent nominal widths.
