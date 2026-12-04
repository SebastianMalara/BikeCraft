# Schede componenti di Studio

La barra apre le 18 schede dell’inventario con un solo clic o Invio, in quattro gruppi nominati: **Telaio**, **Guida e seduta**, **Ruote e trasmissione**, **Equipaggiamento e progetto**. Dimensioni primarie illustra le quote del telaio. Manubrio adatta lo schema al tipo di piega. Forcella, Serie sterzo, Attacco, Sella, Reggisella, Ruote, Freni e Pedivelle e trasmissione hanno ciascuna un ingresso, uno schema e un editor propri. A telaio nudo le quote disponibili della forcella e delle ruote restano modificabili dalle rispettive schede.

Borracce e accessori raccoglie gli attacchi, i cavi, le borse e i relativi editor. Masse e carichi collega le quote ai risultati calcolati e all’editor del baricentro. Ciclista illustra le misure corporee e le scarpe. Progetto e libreria raccoglie le operazioni sul documento. Topologia e telai speciali mostra reach e stack oppure l’interasse di un telaio speciale. Tubi e costruzione collega sezioni e stazioni del grezzo al profilo corrente. Foderi verticali e Foderi orizzontali aprono il lato e il ponticello scelti nello stesso editor transazionale del carro.

## From catalog

Fork, Headset, Stem, Handlebar, Seatpost, Drivetrain, Brakes and Wheels offer a
collapsed **From catalog** control in the component palette. Open it, select the
component position where applicable, then choose vendor, model and variant.
**Apply measurements** fills the supported fields and retains the normal
assembly checks. The palette reports a mismatch after an edit and offers to
restore the measurements from the saved revision. The disclosure works with
the keyboard and scrolls with its palette on narrow screens.

## Come aggiungere una scheda

1. Creare un modulo in `src/bikecraft/studio_assets/panels/`. Esportare `id` stabile, chiave `copy` (titolo e relativa chiave con suffisso `Hint`), `icon` della libreria SVG, `diagrams` e, se la scheda richiede il formato orizzontale su schermo largo, `format: "wide"` (di default `"tall"`). [Telaio](../../src/bikecraft/studio_assets/panels/primary.js) · [Avantreno](../../src/bikecraft/studio_assets/panels/handlebar.js)
2. Definire in `layout` i gruppi di righe canoniche da spostare. Ogni gruppo accetta `mount` (di default il corpo della scheda) e `rows: {primary: [...], advanced: [...]}`. I selettori individuano l’intera riga con etichetta, input e blocco. Il renderer sposta i nodi già collegati al modello e costruisce il dettaglio Avanzate. Per un selettore di sottocomponenti conservare il contenitore che abilita e nasconde i campi.
3. Ogni schema usa un piano locale di 306 × 152, una lista di sagome chiuse originali `parts`, eventuali proiezioni `guides`, una chiave localizzata `description` e una lista `fields`. Ogni voce ha ID del campo, percorso della quota, coordinate del cerchio e selettore facoltativo della quota corrispondente nel disegno principale. Il selettore deve includere la proiezione. Le lunghezze sono in mm e gli angoli in gradi. Usare `diagramSelector: true` per più viste dello stesso gruppo. [Renderer](../../src/bikecraft/studio_assets/panels/diagram.js)
4. Importare il modulo nel [registro](../../src/bikecraft/studio_assets/panels/index.js) e inserirlo in ordine nel gruppo di appartenenza di `panelGroups`. Il registro ricava da questi gruppi sia i launcher sia le definizioni da montare. Conservare l’ID della scheda quando si modificano titolo o icona, così le posizioni salvate restano valide. Ogni modulo richiede una riga letterale in [ASSETS](../../src/bikecraft/studio.py), comune all’host e alla build statica.
5. Verificare gli ingressi da barra, compiti, disegno ed errore. Provare misura → campo con Invio e campo → misura con focus e puntatore. Verificare varianti, gruppi chiusi, lingua, cambio vista, quote bloccate, annulla e salvataggio/riapertura. Il runner mirato è `node scripts/studio_ux_smoke.cjs --component-panels-only`. Per lo zoom effettivo usare `--component-panels-zoom`.

## Formato delle schede (alto e orizzontale)

Ogni modulo di scheda sceglie il proprio formato con la proprietà `format` (`"tall"` predefinito oppure `"wide"`), propagata su `data-panel-format` in [studio.js](../../src/bikecraft/studio_assets/studio.js) e risolta in `data-panel-layout` da [palettes.js](../../src/bikecraft/studio_assets/palettes.js) secondo lo spazio disponibile:

- **Formato `tall`** per le cinque schede brevi. La larghezza iniziale desktop è 351 CSS px (90% di 390). Sotto 900 CSS px tutte le schede usano il formato alto.
- **Formato `wide`** da 900 CSS px per le tredici schede con più campi. La larghezza iniziale è il 90% di `min(1438px, 100vw - 32px)`. Schema e campi sono affiancati rispettando l’ordine DOM (Tab e lettere A, B, C…).
- **Compact desktop editors.** Primary dimensions, Headset and Fork open at the left edge in a 351 CSS px palette so the frame and steering geometry stay in view. Primary dimensions and Fork can still use their side-by-side layouts when resized to at least 780 CSS px on a wide viewport.
- **Narrow screens (up to 760 CSS px).** One bottom sheet is visible at a time. **Show drawing** folds away its controls, keeping the sheet open and bringing the drawing into view. **Resume editing** restores the editor scroll position and last focused control. Move, resize and pin are desktop controls.

### Finestre galleggianti

- **Piazzamento.** La prima posizione candidata è il centro della finestra visibile. Se il rettangolo si sovrappone a una scheda già aperta, le candidature successive spostano la nuova scheda di 26 CSS px a sinistra e 36 in basso per passo, rientrando a 8 px dai bordi. Vince il primo passo che lascia libere le intestazioni precedenti. Se nessun passo ci riesce, si sceglie quello con minore superficie totale di intestazioni coperta, a parità il primo. La posizione manuale o fissata ha la precedenza. L’icona nella barra, il clic e il focus portano una scheda davanti.
- **Spostamento e dimensioni.** Trascina l’intestazione verso qualsiasi parte della finestra, inclusi barre, menu, disegno e altre schede. Il margine trattiene l’intestazione in verticale e almeno 96 CSS px in orizzontale, con la chiusura raggiungibile. Alt+frecce sposta di 16 px, Maiusc aumenta il passo a 64 px. Ogni bordo e angolo è una maniglia Pointer Events raggiungibile con Tab. Le frecce muovono i lati pertinenti. I limiti dipendono dalla finestra, dal formato e dall’altezza dell’intestazione. Una scheda ridimensionata a mano passa alle colonne da 780 CSS px di larghezza, se anche il viewport raggiunge 900 CSS px. Il corpo mantiene lo scorrimento verticale quando serve.
- **Pin and reset.** The header button locks movement and resizing and exposes its state with `aria-pressed`. Its tooltip describes the action and changes to Unlock movement and resizing when pinned. Alt+Home or double-clicking the move handle resets one panel. In **Studio Preferences**, check **Reset panel layout** and choose **Save preferences** to clear all saved custom positions, sizes and pins for this site. Cancel or Escape discards the request. Panels already open in this tab stay open in their stacking order and return to automatic placement.
- **Storage.** Session storage remembers which panels are open in this tab, their stacking order and their automatic offsets across a reload. A fresh tab starts with no panels open. Local storage saves each panel's custom position, size and pin across tabs in this browser on the same Studio site. When a panel is opened in a fresh tab it uses those saved settings. Sessions from 1.0 and 1.1 recover the open list and clamp custom positions within the viewport. Automatic positions use the cascade, starting at the left edge for the compact editors. Switching to a phone-width viewport preserves the desktop settings for a wider viewport.
- **Disegno.** Le schede galleggiano sopra la pagina. Apertura, chiusura, spostamento e cambio di dimensione lasciano invariato il riquadro del disegno e la sua inquadratura. La scheda compatta aperta selezionando una parte conserva il proprio piazzamento contestuale. Trascina il suo titolo o usa Alt+frecce per spostarla e Alt+Home per tornare accanto alla parte.

| Scheda | ID | Formato | Motivazione |
|---|---|:---:|---|
| Topologia e telai speciali | `panel-topology` | `wide` | Schema, 4 preset e 8 telai speciali in griglia 4 × 2 (da 1708 px verticali a 0 scroll) |
| Dimensioni primarie | `panel-geometry` | `wide` | Schema a sinistra; 6 quote Posizione su 2 colonne + Carro e movimento a destra |
| Tubi e costruzione | `panel-tubes` | `wide` | Schema, 5 quote/selettori, Profili e curve, Sgolature e Officina affiancati |
| Foderi verticali | `panel-seat-stays` | `wide` | Schema a sinistra; 8 campi su 2 colonne e azioni a destra |
| Foderi orizzontali | `panel-chain-stays` | `wide` | Schema a sinistra; 7 campi su 2 colonne e azioni a destra |
| Forcella | `panel-fork` | `wide` | Due schemi quotati (laterale e frontale) affiancati con i rispettivi campi |
| Serie sterzo | `panel-headset` | `tall` | Contenuto breve (322 px), già 0 scroll a 1366 × 768 |
| Attacco | `panel-stem` | `tall` | Contenuto breve (323 px), già 0 scroll a 1366 × 768 |
| Manubrio | `panel-cockpit` | `wide` | Schema piatto/drop a sinistra; tipo, quote su 2 colonne e sterzata a destra |
| Sella | `panel-seating` | `wide` | Schema a sinistra; quote sella e posizione a piena estensione affiancate |
| Reggisella | `panel-seatpost` | `tall` | Contenuto breve (414 px), già 0 scroll a 1366 × 768 |
| Ruote | `panel-wheels` | `tall` | Contenuto breve (383 px), già 0 scroll a 1366 × 768 |
| Pedivelle e trasmissione | `panel-drivetrain` | Compact | Add drivetrain on bare frames. Complete sets of installed rings and cogs fit side by side or stack. |
| Freni | `panel-brakes` | `wide` | Schema disco/pattino a lato dei controlli; lato anteriore e posteriore affiancati |
| Borracce e accessori | `panel-accessories` | `wide` | Schema a sinistra; attacchi, parafanghi, pompa, portapacchi e borse su 3 colonne |
| Masse e carichi | `panel-mass` | `wide` | Schema baricentro, riepilogo masse, selettore distinta e dettagli affiancati |
| Ciclista | `panel-rider` | `wide` | Schema corporeo, misure, selettori, scarpe e massa affiancati; studio pedalata su 3 colonne sotto |
| Progetto e libreria | `panel-project` | `tall` | Elenco breve di azioni sul documento (246 px), già 0 scroll |

### Contratto per i tre thread

- Sotto `panels/`, le coppie modulo → ID da conservare sono `topology → panel-topology`, `primary → panel-geometry`, `tubes → panel-tubes`, `seat-stays → panel-seat-stays`, `chain-stays → panel-chain-stays`, `fork → panel-fork`, `headset → panel-headset`, `stem → panel-stem`, `handlebar → panel-cockpit`, `saddle → panel-seating`, `seatpost → panel-seatpost`, `wheels → panel-wheels`, `drivetrain → panel-drivetrain`, `brakes → panel-brakes`, `accessories → panel-accessories`, `loads → panel-mass`, `rider → panel-rider`, `project → panel-project`.
- Ciascun frammento (`frame-messages.js`, `mounted-messages.js`, `equipment-messages.js`) esporta un dizionario con chiavi proprie. Ogni voce ha forma `{it, en, de, es, fr, pt}` con identici segnaposto. L’integratore aggiunge il relativo import e lo spread in [panels/catalogs.js](../../src/bikecraft/studio_assets/panels/catalogs.js), poi la riga del file in ASSETS. Il frammento della barra costituisce un esempio funzionante anche offline. La prova lingue controlla traduzione e ingombro delle etichette. Lo smoke UX verifica completezza e segnaposto di tutto il catalogo.

## Stile degli schemi e ordine di lettura

- Usare viste laterali, frontali o in pianta su un piano di 306 × 152 unità. Ogni pezzo in `parts` è un percorso chiuso con `Z`. Disegnare entrambi i bordi dei tubi, i raccordi e i morsetti. Per asole e fori usare un secondo contorno e il riempimento pari-dispari. Sovrapporre i pezzi dal più lontano al più vicino.
- Applicare il riempimento chiaro del tema `--accent-soft` e un contorno `--ink` di 1,6 unità. Dare ai tubi maggiori 8–14 unità di spessore nominale. Includere le parti che permettono di riconoscere il componente o individuare i riferimenti della quota. Omettere loghi, texture, ombre e bulloneria decorativa.
- Tracciare le quote in `--accent-strong` a 1,3 unità con tacche terminali. Usare guide tratteggiate in `--field-border` a 0,9 unità. Collocare la lettera da 12 unità in un cerchio di raggio 9 su `--surface`. Lasciare almeno 10 unità fra il centro del richiamo e il bordo. Separare i richiami dai profili e verificare la leggibilità a 390 CSS px.
- Il registro assegna le lettere dall’alto in basso secondo l’ordine dei campi e ricomincia da A per ogni variante attiva. Le quote primarie precedono i dettagli. Le righe disponibili in Avanzate mantengono la lettera anche a dettaglio chiuso. Cambiare componente o modalità pilotante può riassegnare le lettere. L’ID del campo è il riferimento stabile. Il renderer aggiorna insieme badge, lettera SVG e nome accessibile. La prova `assertDimensionAlphabet` confronta l’ordine dei campi con tutti i richiami associati.
- La vista iniziale presenta schema, selettori e campi. Collocare spiegazioni, coordinate e ipotesi in Avanzate. Lasciare visibili gli errori e il percorso di recupero.

## Inventario dei controlli

Ogni sottosezione indica la scheda di destinazione. La prima colonna identifica la palette o il dialogo di partenza, la seconda usa ID, nome del campo o chiave del controllo. I controlli ripetuti per ruota, lato o istanza condividono il modello di riga. Le opzioni di uno stesso selettore sono un solo controllo. I dialoghi aperti dalle schede conservano applicazione, annullamento e convalida locali.

**P** indica il percorso primario e **A** il dettaglio avanzato o lo studio su richiesta. Per Dimensioni primarie si assume la modalità iniziale reach/stack, carro diretto e abbassamento BB. Ogni modalità promuove le proprie quote pilotanti e sposta le derivate in Avanzate. Le lettere indicate presuppongono tutte le quote disponibili, incluse sella e trasmissione. Quando una manca la sequenza si compatta. Più lettere separate da una barra indicano varianti diverse. Per la piega si leggono nell’ordine piatta / da corsa. Per i componenti montati sono riportate le lettere osservate a telaio nudo e su assiemi equipaggiati. «Variabile» indica una quota dipendente dalla configurazione selezionata (per esempio la minuteria del freno a pattino). La numerazione dei freni riparte da A per ciascun lato. Per il manubrio la priorità è riferita alla parte e alla variante selezionate. Un trattino indica l’assenza di lettera in questo incremento. Per accessori, masse e ciclista la tabella indica la sequenza con tutti i campi disponibili. Ogni dialogo ricomincia da A. La variante di attacco, la presenza di tacchette e i dati disponibili determinano le lettere visibili. Le colonne lettera e schema descrivono ciò che è implementato; la priorità segue il percorso di apertura della scheda o del dialogo.

Le lettere delle quattro schede Telaio corrispondono a un assieme mixte con carro configurato. Per i foderi orizzontali il limite della corona compare quando il calcolo lo restituisce e segue quello della gomma, se presente. In Topologia l’interasse del telaio speciale sostituisce reach e stack e prende A. Negli editor ogni sezione riparte da A. Il profilo del tubo, la presenza di una stazione e il tipo di attacco del ponticello determinano le quote disponibili e la loro lettera.

### Dimensioni primarie

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-geometry` | `diagram.selector` | Schema | P | — | — |
| `panel-geometry` | `field-reach` | Reach (mm) | P | A | Sì |
| `panel-geometry` | `[data-lock-field="reach"]` | Blocca Reach | P | — | — |
| `panel-geometry` | `field-stack` | Stack (mm) | P | B | Sì |
| `panel-geometry` | `[data-lock-field="stack"]` | Blocca Stack | P | — | — |
| `panel-geometry` | `field-head_angle` | Angolo sterzo (°) | P | C | Sì |
| `panel-geometry` | `[data-lock-field="head_angle"]` | Blocca Angolo sterzo | P | — | — |
| `panel-geometry` | `field-head_length` | Tubo sterzo (mm) | P | D | Sì |
| `panel-geometry` | `[data-lock-field="head_length"]` | Blocca Tubo sterzo | P | — | — |
| `panel-geometry` | `field-seat_angle` | Angolo sella (corda) (°) | P | E | Sì |
| `panel-geometry` | `[data-lock-field="seat_angle"]` | Blocca Angolo sella (corda) | P | — | — |
| `panel-geometry` | `field-seat_length` | Lunghezza piantone (mm) | P | F | Sì |
| `panel-geometry` | `[data-lock-field="seat_length"]` | Blocca Lunghezza piantone | P | — | — |
| `panel-geometry` | `geometry.review.handContact` | Modifica il punto di presa | P | — | — |
| `panel-geometry` | `diagram.advanced` | Avanzate | A | — | — |
| `panel-geometry` | `control-mode` | Quote di riferimento anteriori | A | — | — |
| `panel-geometry` | `field-handlebar_x` | Manubrio dal BB | A | I | Sì |
| `panel-geometry` | `field-handlebar_z` | Manubrio dal BB | A | J | Sì |
| `panel-geometry` | `field-bb_to_handlebar` | Distanza BB–manubrio (mm) | A | K | Sì |
| `panel-geometry` | `field-saddle_to_handlebar` | Distanza sella–manubrio (mm) | A | L | Sì |
| `panel-geometry` | `field-bb_to_hands` | Distanza BB–mani (mm) | A | M | Sì |
| `panel-geometry` | `field-bb_to_hands_angle` | Angolo BB–mani (°) | A | N | Sì |
| `panel-geometry` | `field-effective_top_tube` | Orizzontale effettivo (mm) | A | O | Sì |
| `panel-geometry` | `field-top_tube_angle` | Inclinazione orizzontale (°) | A | P | Sì |
| `panel-geometry` | `field-front_center` | Avancentro orizzontale (mm) | A | Q | Sì |
| `panel-geometry` | `field-chainstay` | Carro diretto (mm) | P | G | Sì |
| `panel-geometry` | `[data-lock-field="chainstay"]` | Blocca Carro diretto | P | — | — |
| `panel-geometry` | `field-bb_drop` | BB drop (mm) | P | H | Sì |
| `panel-geometry` | `[data-lock-field="bb_drop"]` | Blocca BB drop | P | — | — |
| `panel-geometry` | `rear-mode` | Quota di riferimento del carro | A | — | — |
| `panel-geometry` | `bb-mode` | Quota di riferimento del BB | A | — | — |
| `panel-geometry` | `field-rear_horizontal` | Carro orizzontale (mm) | A | R | Sì |
| `panel-geometry` | `field-rear_wheel_gap` | Distanza ruota–piantone (mm) | A | S | Sì |
| `panel-geometry` | `field-rear_axle_to_seat_tube` | Asse posteriore–piantone (mm) | A | T | Sì |
| `panel-geometry` | `field-bb_height` | Altezza BB da terra (mm) | A | U | Sì |
| `panel-geometry` | `field-pedal_axle_height` | Altezza minima asse pedale (mm) | A | V | Sì |

### Manubrio

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-cockpit` | `attach-front-end` | Aggiungi forcella e cockpit | P | — | — |
| Barra | `#panel-cockpit > summary` | Manubrio | P | — | — |
| `panel-cockpit` | `front-end-handlebar_kind` | Tipo di manubrio | P | — | — |
| `panel-cockpit` | `front-end-handlebar_width_mm` | Larghezza (mm) | P | A | Sì |
| `panel-cockpit` | `front-end-handlebar_sweep_deg` | Inclinazione all’indietro (°) | P | B | Sì |
| `panel-cockpit` | `front-end-handlebar_rise_mm` | Rialzo (mm) | P | C | Sì |
| `panel-cockpit` | `front-end-drop_width_mm` | Larghezza superiore (mm) | P | A | Sì |
| `panel-cockpit` | `front-end-drop_reach_mm` | Reach dal morsetto (mm) | P | B | Sì |
| `panel-cockpit` | `front-end-drop_depth_mm` | Drop dal morsetto (mm) | P | C | Sì |
| `panel-cockpit` | `front-end-drop_flare_deg` | Flare delle prese basse (°) | P | D | Sì |
| `panel-cockpit` | `front-end-drop_tail_mm` | Estensione posteriore (mm) | P | E | Sì |
| `panel-cockpit` | `front.handContact` | Punto di presa delle mani | A | — | — |
| `panel-cockpit` | `front-end-drop_hand_position` | Presa sul manubrio | A | — | — |
| `panel-cockpit` | `front-end-hand_offset_x_mm` | Correzione in avanti (mm) | A | E / G | Sì |
| `panel-cockpit` | `front-end-hand_offset_z_mm` | Correzione in alto (mm) | A | F / H | Sì |
| `panel-cockpit` | `diagram.advanced` | Avanzate | A | — | — |
| `panel-cockpit` | `front-end-handlebar_clamp_diameter_mm` | Ø zona di serraggio (mm) | A | D / F | Sì |
| `panel-cockpit` | `open-steering` | Studia la sterzata | P | — | — |
| `steering-dialog` | `steering-analysis` | Ingombri da controllare | A | — | — |
| `steering-dialog` | `steering.mountedInputs` | Quote di mani e leve | A | — | — |
| `steering-dialog` | `steering-hand-left` | Raggio mano (mm) | A | — | — |
| `steering-dialog` | `[data-lever=""]` | Includi la leva | A | — | — |
| `steering-dialog` | `[data-lever-radius=""]` | Raggio leva (mm) | A | — | — |
| `steering-dialog` | `[data-start="x"]` | Inizio X (mm) | A | — | — |
| `steering-dialog` | `[data-start="y"]` | Inizio Y (mm) | A | — | — |
| `steering-dialog` | `[data-start="z"]` | Inizio Z (mm) | A | — | — |
| `steering-dialog` | `[data-end="x"]` | Fine X (mm) | A | — | — |
| `steering-dialog` | `[data-end="y"]` | Fine Y (mm) | A | — | — |
| `steering-dialog` | `[data-end="z"]` | Fine Z (mm) | A | — | — |
| `steering-dialog` | `steering-hand-right` | Raggio mano (mm) | A | — | — |
| `steering-dialog` | `steering-angle` | Angolo di sterzo (°) | A | — | — |
| `steering-dialog` | `steering-step` | Passo massimo della scansione (°) | A | — | — |
| `steering-dialog` | `steering-slider` | Ruota l’avantreno | A | — | — |
| `steering-dialog` | `steering-shoes` | Configura scarpe | A | — | — |
| `steering-dialog` | `steering.gif` | GIF dello sterzo | A | — | — |
| `steering-dialog` | `steering-gif-from` | Da (°) | A | — | — |
| `steering-dialog` | `steering-gif-to` | A (°) | A | — | — |
| `steering-dialog` | `steering-gif-frames` | Fotogrammi | A | — | — |
| `steering-dialog` | `steering-gif-width` | Larghezza (px) | A | — | — |
| `steering-dialog` | `steering-gif-delay` | Intervallo (ms) | A | — | — |
| `steering-dialog` | `steering-gif-repeat` | Ripeti in ciclo | A | — | — |
| `steering-dialog` | `steering-gif-boomerang` | Torna all’angolo iniziale | A | — | — |
| `steering-dialog` | `steering-gif-download` | Scarica GIF dello sterzo | A | — | — |
| `steering-dialog` | `steering-retry` | Riprova il calcolo | A | — | — |
| `steering-dialog` | `steering-close` | Chiudi | A | — | — |
| `steering-dialog` | `steering-sweep` | Analizza intervallo | A | — | — |

### Attacco

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| Barra | `#panel-stem > summary` | Attacco | P | — | — |
| `panel-cockpit` | `front-end-stem_length_mm` | Lunghezza centro-centro (mm) | P | A | Sì |
| `panel-cockpit` | `front-end-stem_angle_deg` | Angolo (°) | P | B | Sì |
| `panel-cockpit` | `front-end-stem_clamp_height_mm` | Altezza morsetto cannotto (mm) | P | C | Sì |
| `panel-cockpit` | `front-end-stem_steerer_clamp_diameter_mm` | Ø morsetto cannotto (mm) | A | D | Sì |
| `panel-cockpit` | `front-end-stem_bar_clamp_diameter_mm` | Ø morsetto manubrio (mm) | A | E | Sì |

### Serie sterzo

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| Barra | `#panel-headset > summary` | Serie sterzo | P | — | — |
| `panel-cockpit` | `front-end-upper_headset_stack_mm` | Stack superiore (mm) | P | A | Sì |
| `panel-cockpit` | `front-end-spacer_stack_mm` | Distanziali (mm) | P | B | Sì |
| `panel-cockpit` | `field-lower_headset_stack` | Stack serie sterzo inferiore (mm) | P | A / C | Sì |
| `panel-cockpit` | `[data-lock-field="lower_headset_stack"]` | Blocca Stack serie sterzo inferiore | P | — | — |

### Forcella

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| Barra | `#panel-fork > summary` | Forcella | P | — | — |
| `panel-cockpit` | `front-end-steerer_diameter_mm` | Ø cannotto (mm) | P | C | Sì |
| `panel-cockpit` | `front-end-fork_blade_diameter_mm` | Ø steli (mm) | P | D | Sì |
| `panel-cockpit` | `front-end-fork_hub_old_mm` | Battuta mozzo (mm) | P | E | Sì |
| `panel-cockpit` | `front.axleFit` | Accoppiamento asse e mozzo | A | — | — |
| `panel-cockpit` | `front-end-fork_axle_diameter_mm` | Ø asse forcella (mm) | A | F | Sì |
| `panel-cockpit` | `front.suspensionSummary` | Tipo e sospensione | A | — | — |
| `panel-cockpit` | `front-end-fork-type` | Tipo di forcella | A | — | — |
| `panel-cockpit` | `front-end-fork-travel_mm` | Corsa totale (mm) | A | G | Sì |
| `panel-cockpit` | `front-end-fork-compression_mm` | Compressione / sag (mm) | A | H | Sì |
| `panel-cockpit` | `open-fork-travel` | Analizza tutta la corsa | A | — | — |
| `panel-cockpit` | `field-fork_length` | Asse-corona (mm) | P | A | Sì |
| `panel-cockpit` | `[data-lock-field="fork_length"]` | Blocca Asse-corona | P | — | — |
| `panel-cockpit` | `field-fork_offset` | Offset forcella (mm) | P | B | Sì |
| `panel-cockpit` | `[data-lock-field="fork_offset"]` | Blocca Offset forcella | P | — | — |
| `fork-travel-dialog` | `fork-travel-slider` | Posizione lungo la corsa | A | — | — |
| `fork-travel-dialog` | `fork-travel-play` | Riproduci la corsa | A | — | — |
| `fork-travel-dialog` | `fork-travel.precision` | Precisione del calcolo | A | — | — |
| `fork-travel-dialog` | `fork-travel-angle` | Angolo di sterzo (°) | A | — | — |
| `fork-travel-dialog` | `fork-travel-step` | Passo massimo (mm) | A | — | — |
| `fork-travel-dialog` | `fork-travel-tolerance` | Tolleranza richiesta (mm) | A | — | — |
| `fork-travel-dialog` | `fork-travel-run` | Ricalcola | A | — | — |
| `fork-travel-dialog` | `forkDomain.heading` | Intervallo di sterzo e compressione | A | — | — |
| `fork-travel-dialog` | `fork-domain-from` | Da (°) | A | — | — |
| `fork-travel-dialog` | `fork-domain-to` | A (°) | A | — | — |
| `fork-travel-dialog` | `fork-domain-angle-step` | Passo angolare massimo (°) | A | — | — |
| `fork-travel-dialog` | `fork-domain-travel-step` | Passo massimo di compressione (mm) | A | — | — |
| `fork-travel-dialog` | `fork-domain-tolerance` | Tolleranza richiesta (mm) | A | — | — |
| `fork-travel-dialog` | `fork-domain-run` | Analizza intervallo | A | — | — |
| `fork-travel-dialog` | `fork-travel-retry` | Riprova il calcolo | A | — | — |
| `fork-travel-dialog` | `fork-travel-close` | Chiudi | A | — | — |

### Topologia e telai speciali

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-topology` | `topology-reach` | Reach | P | A | Sì |
| `panel-topology` | `topology-stack` | Stack | P | B | Sì |
| `panel-topology` | `topology-wheelbase` | Interasse a terra (mm) | P | A | Sì |
| `panel-topology` | `[data-topology-preset="diamond"]` | Applica il preset Diamante | P | — | — |
| `panel-topology` | `[data-topology-info="diamond"]` | Informazioni sul preset Diamante | A | — | — |
| `panel-topology` | `[data-topology-preset="step-through"]` | Applica il preset Step-through | P | — | — |
| `panel-topology` | `[data-topology-info="step-through"]` | Informazioni sul preset Step-through | A | — | — |
| `panel-topology` | `[data-topology-preset="mixte"]` | Applica il preset Mixte | P | — | — |
| `panel-topology` | `[data-topology-info="mixte"]` | Informazioni sul preset Mixte | A | — | — |
| `panel-topology` | `[data-topology-preset="branched"]` | Applica il preset Ramificato | P | — | — |
| `panel-topology` | `[data-topology-info="branched"]` | Informazioni sul preset Ramificato | A | — | — |
| `panel-topology` | `[data-special-variant="tandem"]` | Tandem | A | — | — |
| `panel-topology` | `[data-special-apply="tandem"]` | Applica al progetto | A | — | — |
| `panel-topology` | `special.catalog.edit` | Apri controlli della famiglia | A | — | — |
| `panel-topology` | `[data-special-variant="long_john"]` | Cargo long john | A | — | — |
| `panel-topology` | `[data-special-apply="long_john"]` | Applica al progetto | A | — | — |
| `panel-topology` | `[data-special-variant="longtail"]` | Longtail | A | — | — |
| `panel-topology` | `[data-special-apply="longtail"]` | Applica al progetto | A | — | — |
| `panel-topology` | `[data-special-variant="beam"]` | Trave (studio) | A | — | — |
| `panel-topology` | `[data-special-apply="beam"]` | Applica al progetto | A | — | — |
| `panel-topology` | `[data-special-variant="power_unit"]` | Unità motrice (studio) | A | — | — |
| `panel-topology` | `[data-special-apply="power_unit"]` | Applica al progetto | A | — | — |
| `panel-topology` | `open-topology` | Configura topologia | P | — | — |
| `panel-topology` | `topology-study-tandem` | Tandem | A | — | — |
| `panel-topology` | `topology-study-longjohn` | Long John · cargo anteriore | A | — | — |
| `panel-topology` | `topology-study-longtail` | Longtail · cargo posteriore | A | — | — |
| `panel-topology` | `open-beam-study` | Apri studio beam | A | — | — |
| `panel-topology` | `connectivity.title` | Collegamenti nominali | A | — | — |
| `panel-topology` | `connectivity-run` | Mostra rapporto | A | — | — |
| `panel-cockpit` | `special.bakfiets.entry` | Cargo a passo lungo | A | — | — |
| `panel-cockpit` | `open-bakfiets` | Studia lo sterzo remoto | A | — | — |
| `panel-cockpit` | `special.tandem.entry` | Tandem | A | — | — |
| `panel-cockpit` | `open-tandem` | Studia due postazioni | A | — | — |
| `beam-study-dialog` | `beam-study-file` | Documento beam JSON | A | — | — |
| `beam-study-dialog` | `beam-study-build` | Genera CAD dello studio | A | — | — |
| `beam-study-dialog` | `beam-study-close` | Chiudi | A | — | — |
| `tandem-dialog` | `special.tandem.boom_x_mm` | Distanza orizzontale movimenti (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.stoker_bb_z_mm` | Dislivello movimento posteriore (mm) | A | — | — |
| `tandem-dialog` | `tandem.fit` | Selle e manubrio posteriore | A | — | — |
| `tandem-dialog` | `special.tandem.stoker_seat_length_mm` | Lunghezza piantone posteriore (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.stoker_seat_angle_deg` | Angolo piantone posteriore (°) | A | — | — |
| `tandem-dialog` | `special.tandem.captain_saddle_rise_mm` | Sella anteriore dal piantone (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.stoker_saddle_rise_mm` | Sella posteriore dal piantone (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.stoker_bar_back_mm` | Arretramento manubrio posteriore (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.stoker_bar_rise_mm` | Dislivello manubrio posteriore (mm) | A | — | — |
| `tandem-dialog` | `tandem.chains` | Sincronizzazione e trasmissione finale | A | — | — |
| `tandem-dialog` | `special.tandem.timing_captain_teeth` | Denti sincronizzazione anteriore | A | — | — |
| `tandem-dialog` | `special.tandem.timing_stoker_teeth` | Denti sincronizzazione posteriore | A | — | — |
| `tandem-dialog` | `special.tandem.drive_ring_teeth` | Denti corona finale | A | — | — |
| `tandem-dialog` | `special.tandem.rear_cog_teeth` | Denti pignone ruota | A | — | — |
| `tandem-dialog` | `special.tandem.timing_captain_line_mm` | Linea sincronizzazione anteriore (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.timing_stoker_line_mm` | Linea sincronizzazione posteriore (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.drive_ring_line_mm` | Linea corona finale (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.rear_cog_line_mm` | Linea pignone ruota (mm) | A | — | — |
| `tandem-dialog` | `special.tandem.chain_pitch_mm` | Passo catene (mm) | A | — | — |
| `tandem-dialog` | `tandem-calculate` | Calcola tandem | A | — | — |
| `tandem-dialog` | `tandem-apply-project` | Applica configurazione al progetto | A | — | — |
| `tandem-dialog` | `tandem.study.title` | Documento dello studio | A | — | — |
| `tandem-dialog` | `tandem-study-file` | Apri documento tandem | A | — | — |
| `tandem-dialog` | `tandem-study-save` | Salva documento tandem | A | — | — |
| `tandem-dialog` | `special.connectivity.title` | Collegamenti nominali | A | — | — |
| `tandem-dialog` | `tandem-close` | Chiudi | A | — | — |
| `tandem-dialog` | `tandem-export` | Scarica parametri JSON | A | — | — |
| `tandem-dialog` | `tandem-build` | Genera CAD di studio | A | — | — |
| `tandem-dialog` | `freecad.title` | Esporta FreeCAD | A | — | — |
| `tandem-dialog` | `tandem-freecad-format` | Formato | A | — | — |
| `tandem-dialog` | `tandem-freecad-build` | Genera file FreeCAD | A | — | — |
| `longtail-dialog` | `longtail-use-preset` | Preset 26″ / 20″ | A | — | — |
| `longtail-dialog` | `longtail-use-project` | Parti dal telaio aperto | A | — | — |
| `longtail-dialog` | `longtail-field-front_bsd` | Cerchio anteriore | A | — | — |
| `longtail-dialog` | `longtail-field-rear_bsd` | Cerchio posteriore | A | — | — |
| `longtail-dialog` | `longtail-field-front_tire_height` | Altezza gomma anteriore (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-rear_tire_height` | Altezza gomma posteriore (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-deck_front_from_axle_mm` | Inizio piano dall’asse (mm, + avanti) | A | — | — |
| `longtail-dialog` | `longtail-field-deck_length_mm` | Lunghezza piano (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-deck_width_mm` | Larghezza piano (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-deck_thickness_mm` | Spessore piano (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-deck_top_from_axle_mm` | Piano sopra l’asse (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-min_tire_clearance_mm` | Distanza minima ruota–piano (mm) | A | — | — |
| `longtail-dialog` | `longtail.geometry` | Geometria del telaio di studio | A | — | — |
| `longtail-dialog` | `longtail-field-reach` | Reach (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-stack` | Stack (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-head_angle` | Angolo sterzo (°) | A | — | — |
| `longtail-dialog` | `longtail-field-chainstay` | Carro (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-bb_drop` | Abbassamento BB (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-fork_length` | Lunghezza forcella (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-fork_offset` | Rake forcella (mm) | A | — | — |
| `longtail-dialog` | `longtail.load` | Inviluppo di carico (facoltativo) | A | — | — |
| `longtail-dialog` | `longtail-field-load_height_mm` | Altezza carico (mm) | A | — | — |
| `longtail-dialog` | `longtail-field-load_width_mm` | Larghezza carico (mm) | A | — | — |
| `longtail-dialog` | `longtail-calculate` | Calcola longtail | A | — | — |
| `longtail-dialog` | `longtail.document` | Documento dello studio | A | — | — |
| `longtail-dialog` | `longtail-file` | Apri studio longtail | A | — | — |
| `longtail-dialog` | `longtail-save` | Salva studio longtail | A | — | — |
| `longtail-dialog` | `longtail-export-svg` | Scarica vista SVG | A | — | — |
| `longtail-dialog` | `longtail-close` | Chiudi | A | — | — |
| `bakfiets-dialog` | `bakfiets-angle` | Angolo manubrio (°) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.front_offset_x_mm` | Distanza tra basi sterzo (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.front_offset_z_mm` | Dislivello basi sterzo (mm) | A | — | — |
| `bakfiets-dialog` | `bakfiets.details` | Forcella, tirante e cassone | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.front_head_angle_deg` | Angolo sterzo anteriore (°) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.front_head_length_mm` | Lunghezza sterzo anteriore (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.fork_length_mm` | Lunghezza forcella (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.fork_offset_mm` | Offset forcella (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.front_tire_radius_mm` | Raggio ruota anteriore (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.handlebar_arm_mm` | Leva manubrio (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.fork_arm_mm` | Leva forcella (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.bucket_offset_x_mm` | Distanza cassone dalla base centrale (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.bucket_offset_z_mm` | Dislivello cassone (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.bucket_length_mm` | Lunghezza cassone (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.bucket_width_mm` | Larghezza cassone (mm) | A | — | — |
| `bakfiets-dialog` | `special.bakfiets.bucket_height_mm` | Altezza cassone (mm) | A | — | — |
| `bakfiets-dialog` | `bakfiets-calculate` | Calcola posa | A | — | — |
| `bakfiets-dialog` | `bakfiets-apply-project` | Applica configurazione al progetto | A | — | — |
| `bakfiets-dialog` | `bakfiets.study.title` | Documento dello studio | A | — | — |
| `bakfiets-dialog` | `bakfiets-study-file` | Apri documento cargo | A | — | — |
| `bakfiets-dialog` | `bakfiets-study-save` | Salva documento cargo | A | — | — |
| `bakfiets-dialog` | `bakfiets-view` | Vista dello studio | A | — | — |
| `bakfiets-dialog` | `special.connectivity.title` | Collegamenti nominali | A | — | — |
| `bakfiets-dialog` | `bakfiets-close` | Chiudi | A | — | — |
| `bakfiets-dialog` | `bakfiets-export` | Scarica parametri JSON | A | — | — |
| `bakfiets-dialog` | `bakfiets-build` | Genera CAD di studio | A | — | — |
| `bakfiets-dialog` | `freecad.title` | Esporta FreeCAD | A | — | — |
| `bakfiets-dialog` | `bakfiets-freecad-format` | Formato | A | — | — |
| `bakfiets-dialog` | `bakfiets-freecad-build` | Genera file FreeCAD | A | — | — |
| `topology-dialog` | `omit` | Rimuovi il tubo orizzontale standard | A | — | — |
| `topology-dialog` | `omit_down` | Rimuovi il tubo obliquo standard | A | — | — |
| `topology-dialog` | `topology.joints` | Nodi nominali XYZ | A | — | — |
| `topology-dialog` | `add-topology-joint` | Aggiungi nodo | A | — | — |
| `topology-dialog` | `add-extra-tube` | Aggiungi tubo | A | — | — |
| `topology-dialog` | `topology.origin` | Da dove parte la misura? | A | — | — |
| `topology-dialog` | `cancel-topology` | Annulla | A | — | — |
| `topology-dialog` | `apply-topology` | Applica topologia | A | — | — |
| `topology-dialog` | `reference` | Riferimento del nodo | A | — | — |
| `topology-dialog` | `X` | X dal riferimento (mm) | A | — | — |
| `topology-dialog` | `Y` | Y dal riferimento (mm) | A | — | — |
| `topology-dialog` | `Z` | Z dal riferimento (mm) | A | — | — |
| `topology-dialog` | `joint_fraction` | Posizione sul membro (%) | A | — | — |
| `topology-dialog` | `topology.removeJoint` | Rimuovi il nodo | A | — | — |
| `topology-dialog` | `start_tube` | Attacco iniziale | A | — | — |
| `topology-dialog` | `start_fraction` | Posizione iniziale (%) | A | — | — |
| `topology-dialog` | `end_tube` | Attacco finale | A | — | — |
| `topology-dialog` | `end_fraction` | Posizione finale (%) | A | — | — |
| `topology-dialog` | `diameter_mm` | Diametro (mm) | A | — | — |
| `topology-dialog` | `wall_mm` | Parete (mm) | A | — | — |
| `topology-dialog` | `topology.remove` | Rimuovi il tubo | A | — | — |

### Tubi e costruzione

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-tubes` | `cables.routing.title` | Apri Passaggio cavi e tubi in Borracce e accessori | P | — | — |
| `panel-tubes` | `tool_radius_mm` | Raggio utensile (mm) | A | — | — |
| `panel-tubes` | `approach_length_mm` | Lunghezza di approccio (mm) | A | — | — |
| `panel-tubes` | `include_frame_tubes` | Includi orizzontale, obliquo e sterzo | A | — | — |
| `panel-tubes` | `include_seat_tube` | Includi il piantone | A | — | — |
| `panel-tubes` | `tube-member` | Tubo del telaio | P | — | — |
| `panel-tubes` | `edit-tube` | Modifica profilo | P | — | — |
| `panel-tubes` | `sleeve.group` | Manicotti del piantone | A | — | — |
| `panel-tubes` | `seat-sleeve-edit` | Aggiungi manicotto superiore | A | — | — |
| `panel-tubes` | `seat-sleeve-edit-lower` | Aggiungi manicotto inferiore | A | — | — |
| `panel-tubes` | `tube.section` | Sezione del tubo | A | — | — |
| `panel-tubes` | `tube-section-station` | Posizione lungo il tubo | A | — | — |
| `panel-tubes` | `open-miter` | Studia una giunzione | A | — | — |
| `panel-tubes` | `open-miter-cnc` | Simula percorso CNC | A | — | — |
| `panel-tubes` | `open-workshop` | Quote e distinta | A | — | — |
| `panel-tubes` | `field-seat_bend_height` | Altezza piega (mm) | A | D | Sì |
| `panel-tubes` | `[data-lock-field="seat_bend_height"]` | Blocca Altezza piega | A | — | — |
| `panel-tubes` | `field-seat_bend_offset` | Offset piega (mm) | A | E | Sì |
| `panel-tubes` | `[data-lock-field="seat_bend_offset"]` | Blocca Offset piega | A | — | — |
| `panel-tubes` | `field-seat_od` | Ø esterno (mm) | P | A | Sì |
| `panel-tubes` | `[data-lock-field="seat_od"]` | Blocca Ø esterno | A | — | — |
| `panel-tubes` | `field-seat_wall` | Parete (mm) | P | B | Sì |
| `panel-tubes` | `[data-lock-field="seat_wall"]` | Blocca Parete | A | — | — |
| `panel-tubes` | `field-head_od` | Ø esterno alla base (mm) | A | F | Sì |
| `panel-tubes` | `[data-lock-field="head_od"]` | Blocca Ø esterno alla base | A | — | — |
| `panel-tubes` | `field-head_id` | Ø foro interno (mm) | A | G | Sì |
| `panel-tubes` | `[data-lock-field="head_id"]` | Blocca Ø foro interno | A | — | — |
| `panel-tubes` | `field-top_joint_inset` | Arretramento giunzione alta (mm) | A | H | Sì |
| `panel-tubes` | `[data-lock-field="top_joint_inset"]` | Blocca Arretramento giunzione alta | A | — | — |
| `panel-tubes` | `field-down_joint_inset` | Arretramento giunzione bassa (mm) | A | I | Sì |
| `panel-tubes` | `[data-lock-field="down_joint_inset"]` | Blocca Arretramento giunzione bassa | A | — | — |
| `panel-tubes` | `field-seat_joint_inset` | Risalto del piantone (mm) | P | C | Sì |
| `panel-tubes` | `[data-lock-field="seat_joint_inset"]` | Blocca Risalto del piantone | A | — | — |
| `panel-tubes` | `geometry.review.headTaper` | Conicità dello sterzo | A | — | — |
| `panel-tubes` | `field-head_upper_od` | Ø esterno in sommità (mm) | A | J | Sì |
| `panel-tubes` | `[data-lock-field="head_upper_od"]` | Blocca Ø esterno in sommità | A | — | — |
| `panel-tubes` | `field-top_tube` | Orizzontale | P | — | — |
| `panel-tubes` | `field-down_tube` | Obliquo | P | — | — |
| `panel-tubes` | `field-bb_width` | Larghezza BB (mm) | A | K | Sì |
| `panel-tubes` | `[data-lock-field="bb_width"]` | Blocca Larghezza BB | A | — | — |
| `panel-tubes` | `field-bb_bore` | Foro BB (mm) | A | L | Sì |
| `panel-tubes` | `[data-lock-field="bb_bore"]` | Blocca Foro BB | A | — | — |
| `panel-tubes` | `field-bb_od` | Ø esterno BB (mm) | A | M | Sì |
| `panel-tubes` | `[data-lock-field="bb_od"]` | Blocca Ø esterno BB | A | — | — |
| `seat-sleeve-dialog` | `length_mm` | Lunghezza del manicotto (mm) | A | A | Sì |
| `seat-sleeve-dialog` | `wall_mm` | Parete radiale (mm) | A | B | Sì |
| `seat-sleeve-dialog` | `sleeve.position` | Posizione e gioco | A | — | — |
| `seat-sleeve-dialog` | `setback_mm` | Distanza dalla sommità (mm) | A | C | Sì |
| `seat-sleeve-dialog` | `radial_gap_mm` | Gioco radiale (mm) | A | D | Sì |
| `seat-sleeve-dialog` | `seat-sleeve-remove` | Rimuovi manicotto | A | — | — |
| `seat-sleeve-dialog` | `seat-sleeve-cancel` | Annulla | A | — | — |
| `seat-sleeve-dialog` | `seat-sleeve-apply` | Applica manicotto | A | — | — |
| `workshop-dialog` | `workshop-show-fixture` | Attrezzaggio | A | — | — |
| `workshop-dialog` | `workshop-show-cutlist` | Distinta di taglio | A | — | — |
| `workshop-dialog` | `shop.setup` | Impostazioni della dima | A | — | — |
| `workshop-dialog` | `workshop-origin` | Origine | A | — | — |
| `workshop-dialog` | `workshop-tilt` | Inclinazione dima (°) | A | — | — |
| `workshop-dialog` | `workshop-lower` | Prolunga inferiore (mm) | A | — | — |
| `workshop-dialog` | `workshop-upper` | Prolunga superiore (mm) | A | — | — |
| `workshop-dialog` | `workshop-reset` | Ripristina | A | — | — |
| `workshop-dialog` | `workshop-apply` | Ricalcola quote | A | — | — |
| `workshop-dialog` | `shop.angles` | Angoli e altre quote | A | — | — |
| `workshop-dialog` | `shop.detail` | Grezzo e sgolature per tubo | A | — | — |
| `workshop-dialog` | `workshop-member` | Tubo da esaminare | A | — | — |
| `workshop-dialog` | `workshop-close` | Chiudi | A | — | — |
| `workshop-dialog` | `workshop-download` | Scarica quote CSV | A | — | — |
| `miter-cnc-dialog` | `cnc-joint` | Giunzione | A | — | — |
| `miter-cnc-dialog` | `cnc.pair` | Entrambe le estremità | A | — | — |
| `miter-cnc-dialog` | `cnc-end-joint` | Seconda estremità | A | — | — |
| `miter-cnc-dialog` | `cnc.drillExample` | Scarica un profilo con foratura per il backplot | A | — | — |
| `miter-cnc-dialog` | `cnc-profile` | Profilo macchina JSON | A | — | — |
| `miter-cnc-dialog` | `cnc.example` | Scarica un profilo di esempio | A | — | — |
| `miter-cnc-dialog` | `cnc-calculate` | Calcola percorso | A | — | — |
| `miter-cnc-dialog` | `cnc-program` | Estremità visualizzata | A | — | — |
| `miter-cnc-dialog` | `cnc.drill` | Coordinate di foratura | A | — | — |
| `miter-cnc-dialog` | `cnc-close` | Chiudi | A | — | — |
| `miter-cnc-dialog` | `cnc-gcode` | Scarica G-code di simulazione | A | — | — |
| `miter-cnc-dialog` | `cnc-drill-gcode` | Scarica G-code di foratura (simulazione) | A | — | — |
| `miter-cnc-dialog` | `cnc-report` | Scarica rapporto JSON | A | — | — |
| `miter-dialog` | `miter-joint` | Giunzione | A | — | — |
| `miter-dialog` | `compute-miter` | Calcola dima | A | — | — |
| `miter-dialog` | `miter.head.options` | Diametri dello sterzo per la dima | A | — | — |
| `miter-dialog` | `miter-head-override` | Usa diametri di studio | A | — | — |
| `miter-dialog` | `miter-head-lower` | Diametro inferiore (mm) | A | — | — |
| `miter-dialog` | `miter-head-upper` | Diametro superiore (mm) | A | — | — |
| `miter-dialog` | `miter.head.precut` | Quote per il pretaglio allo sterzo | A | — | — |
| `miter-dialog` | `miter-format` | Formato dima | A | — | — |
| `miter-dialog` | `miter-paper` | Formato carta | A | — | — |
| `miter-dialog` | `miter.build.options` | Applica sgolature al modello 3D | A | — | — |
| `miter-dialog` | `miter.joint.top_head` | Orizzontale → sterzo | A | — | — |
| `miter-dialog` | `miter.joint.top_seat` | Orizzontale → piantone | A | — | — |
| `miter-dialog` | `miter.joint.down_head` | Obliquo → sterzo | A | — | — |
| `miter-dialog` | `miter.joint.down_bb` | Obliquo → solo movimento centrale | A | — | — |
| `miter-dialog` | `miter.joint.down_bb_seat` | Obliquo → movimento e piantone | A | — | — |
| `miter-dialog` | `miter.joint.seat_left_seat` | Fodero alto sinistro → piantone | A | — | — |
| `miter-dialog` | `miter.joint.seat_drive_seat` | Fodero alto destro → piantone | A | — | — |
| `miter-dialog` | `miter.joint.chain_left_bb` | Fodero basso sinistro → movimento | A | — | — |
| `miter-dialog` | `miter.joint.chain_drive_bb` | Fodero basso destro → movimento | A | — | — |
| `miter-dialog` | `miter.joint.seat_left_dropout` | Fodero alto sinistro → forcellino | A | — | — |
| `miter-dialog` | `miter.joint.seat_drive_dropout` | Fodero alto destro → forcellino | A | — | — |
| `miter-dialog` | `miter.joint.chain_left_dropout` | Fodero basso sinistro → forcellino | A | — | — |
| `miter-dialog` | `miter.joint.chain_drive_dropout` | Fodero basso destro → forcellino | A | — | — |
| `miter-dialog` | `[data-bridge="chain_bridge"]` | Ponticello basso → fodero lato trasmissione | A | — | — |
| `miter-dialog` | `[data-bridge="chain_bridge"]` | Ponticello basso → fodero sinistro | A | — | — |
| `miter-dialog` | `[data-bridge="seat_bridge"]` | Ponticello alto → fodero lato trasmissione | A | — | — |
| `miter-dialog` | `[data-bridge="seat_bridge"]` | Ponticello alto → fodero sinistro | A | — | — |
| `miter-dialog` | `start-miter-build` | Genera 3D con sgolature | A | — | — |
| `miter-dialog` | `close-miter` | Chiudi | A | — | — |
| `miter-dialog` | `download-miter` | Scarica SVG 1:1 | A | — | — |
| `tube-editor` | `tube-kind` | Forma della sezione | A | — | — |
| `tube-editor` | `tube.stock` | Grezzo, stazioni e taglio | A | — | — |
| `tube-editor` | `tube-stock-length` | Lunghezza del grezzo (mm) | A | A | Sì |
| `tube-editor` | `tube-trim-start` | Taglio dal lato di partenza (mm) | A | B | Sì |
| `tube-editor` | `tube-roll` | Rotazione della sezione (°) | A | C | Sì |
| `tube-editor` | `tube-source` | Fonte delle quote | A | — | — |
| `tube-editor` | `tube-reverse` | Inverti il grezzo | A | — | — |
| `tube-editor` | `tube-uniform` | Sezione e parete costanti | A | — | — |
| `tube-editor` | `add-tube-station` | Aggiungi stazione | A | — | — |
| `tube-editor` | `tube.bends` | Percorso e pieghe | A | — | — |
| `tube-editor` | `add-tube-bend` | Aggiungi piega | A | — | — |
| `tube-editor` | `reset-tube-profile` | Usa profilo standard | A | — | — |
| `tube-editor` | `cancel-tube-edit` | Annulla | A | — | — |
| `tube-editor` | `apply-tube-edit` | Applica profilo | A | — | — |
| `tube-editor` | `[data-tube-value="width_mm"]` | Diametro (mm) | A | A / B | Sì |
| `tube-editor` | `[data-tube-value="height_mm"]` | Altezza (mm) | A | B / C | Sì |
| `tube-editor` | `[data-tube-value="wall_mm"]` | Parete (mm) | A | B–D | Sì |
| `tube-editor` | `[data-tube-value="corner_radius_mm"]` | Raggio angoli (mm) | A | D / E | Sì |
| `tube-editor` | `[data-tube-value="s_mm"]` | Posizione sul grezzo (mm) | A | A | Sì |
| `tube-editor` | `tube.remove` | Rimuovi stazione 2 | A | — | — |
| `tube-editor` | `[data-tube-value="fraction"]` | Posizione sulla corda (%) | A | — | — |
| `tube-editor` | `[data-tube-value="offset_mm"]` | Scostamento (mm) | A | — | — |
| `tube-editor` | `[data-tube-value="radius_mm"]` | Raggio (mm) | A | — | — |
| `tube-editor` | `tube.remove` | Rimuovi piega 1 | A | — | — |
| `tube-editor` | `reset-tube-profile` | Usa profilo di catalogo | A | — | — |

### Foderi verticali

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-seat-stays` | `seat-stay-run` | Distanza longitudinale fra gli innesti | P | A | Sì |
| `panel-seat-stays` | `seat-stay-rise` | Dislivello fra gli innesti | P | B | Sì |
| `panel-seat-stays` | `seat-stay-spread` | Scostamento laterale fra gli innesti | P | C | Sì |
| `panel-seat-stays` | `seat-stay-diameter` | Diametro (mm) | P | D | Sì |
| `panel-seat-stays` | `seat-stay-wall` | Parete (mm) | P | E | Sì |
| `panel-seat-stays` | `seat-stay-drop` | BB drop | P | F | Sì |
| `panel-seat-stays` | `seat-stay-spacing` | Battuta mozzo (OLD) | P | G | Sì |
| `panel-seat-stays` | `field-seat_stay_drop` | Ribassamento foderi verticali (mm) | P | H / C con foderi impliciti | Sì |
| `panel-seat-stays` | `seat-stay-side` | Fodero e lato attivo | P | — | — |
| `panel-seat-stays` | `seat-stay-edit` | Configura carro posteriore | P | — | — |
| `panel-seat-stays` | `seat-stay-bridge` | Modifica il ponticello | P | — | — |
| `panel-seat-stays` | `frame.sectionEdit` | Applica la sezione | P | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.details` | Foderi e percorso | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-stay-member` | Fodero da modificare | P | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.flange` | Flangia al forcellino | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.offsets` | Offset degli attacchi | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-stay-dropout-link` | Collega il fodero alla piastra nel grafo | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.bends` | Posizioni e raggi delle pieghe | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-add-bend` | Aggiungi piega | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear-seat_bridge` | Ponticello foderi alti | P | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.field.bridgeReference` | Riferimento della distanza | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="from_dropout_mm"]` | Distanza lungo il fodero sinistro (mm) | A | A | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="axle_to_center_xz_mm"]` | Asse–centro in laterale (mm) | A | B | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="axle_to_hole_face_xz_mm"]` | Asse–faccia del foro in laterale (mm) | A | C | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="diameter_mm"]` | Diametro del ponticello (mm) | A | D | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="wall_mm"]` | Parete del ponticello (mm) | A | E | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `summary 76` | Sezione del ponticello | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.useOval` | Usa sezione ovale | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="normal_diameter_mm"]` | Diametro perpendicolare (mm) | A | F | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.drilling` | Foro del ponticello | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.addHole` | Aggiungi foro passante | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="brake_hole_diameter_mm"]` | Diametro del foro (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.nutSeat` | Sede per il dado | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.addNutSeat` | Aggiungi sede per il dado | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.nutFace` | Faccia della sede | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="diameter_mm"]` | Diametro sede (mm) | A | D | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="depth_mm"]` | Profondità sede (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.curvature` | Curvatura e asimmetria | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="rise_mm"]` | Freccia al centro (mm) | A | G | Sì |
| `rear-triangle-editor · rear-editor-seat_bridge` | `[data-rear-value="drive_offset_mm"]` | Correzione lato trasmissione (mm) | A | H | Sì |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.remove` | Rimuovi piega 1 | A | — | — |
| `rear-triangle-editor · rear-editor-seat_bridge` | `rear.bridge.round` | Sezione tonda | A | — | — |

### Foderi orizzontali

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-chain-stays` | `chain-stay-run` | Distanza longitudinale fra gli innesti | P | B | Sì |
| `panel-chain-stays` | `chain-stay-rise` | Dislivello fra gli innesti | P | C | Sì |
| `panel-chain-stays` | `chain-stay-spread` | Scostamento laterale fra gli innesti | P | D | Sì |
| `panel-chain-stays` | `chain-stay-diameter` | Diametro (mm) | P | E | Sì |
| `panel-chain-stays` | `chain-stay-wall` | Parete (mm) | P | F | Sì |
| `panel-chain-stays` | `chain-stay-drop` | BB drop | P | G | Sì |
| `panel-chain-stays` | `chain-stay-tire` | Passaggio gomma · limite inferiore | A | H | Sì |
| `panel-chain-stays` | `chain-stay-ring` | Passaggio corone al diametro esterno · limite inferiore | A | H / I | Sì |
| `panel-chain-stays` | `chain-stay-side` | Fodero e lato attivo | P | — | — |
| `panel-chain-stays` | `chain-stay-edit` | Configura carro posteriore | P | — | — |
| `panel-chain-stays` | `chain-stay-bridge` | Modifica il ponticello | P | — | — |
| `panel-chain-stays` | `frame.sectionEdit` | Applica la sezione | P | — | — |
| `panel-tubes` | `field-rear_old` | Battuta mozzo (OLD) (mm) | P | A | Sì |
| `panel-tubes` | `[data-lock-field="rear_old"]` | Blocca Battuta mozzo (OLD) | A | — | — |
| `panel-tubes` | `field-chainstay_layout` | Tipo di carro | P | — | — |
| `panel-tubes` | `rear-member` | Parte del carro | P | — | — |
| `panel-tubes` | `configure-rear-triangle` | Configura carro | P | — | — |
| `panel-tubes` | `rear-plan-overlay` | Mostra sella e trasmissione in pianta | A | — | — |
| `panel-tubes` | `rear.clearance.title` | Ingombri di studio | A | — | — |
| `panel-tubes` | `include_rear_rack` | Includi il portapacchi come ostacolo | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-dropout-mode` | Tipo di forcellino | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-slider-position` | Posizione slider (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.dropout.details` | Forcellini e riferimenti | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="left_reference_y_mm"]` | Riferimento sinistro Y (mm) | A | A | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="drive_reference_y_mm"]` | Riferimento trasmissione Y (mm) | A | B | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="plate_length_mm"]` | Lunghezza piastra (mm) | A | C | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="plate_height_mm"]` | Altezza piastra (mm) | A | D | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="plate_thickness_mm"]` | Spessore piastra (mm) | A | E | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="axle_diameter_mm"]` | Diametro foro asse (mm) | A | F | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="hub_seat_diameter_mm"]` | Diametro sede mozzo (mm, se noto) | A | G | Sì |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="slider_min_mm"]` | Limite anteriore (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="slider_max_mm"]` | Limite posteriore (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.dropout.hood` | Superfici d’innesto per le dime | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="diameter_mm"]` | Diametro d’innesto (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="center_x_mm"]` | Centro X (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="center_z_mm"]` | Centro Z (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="inward_limit_mm"]` | Limite verso l’interno (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="outward_limit_mm"]` | Limite verso l’esterno (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.details` | Foderi e percorso | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-stay-member` | Fodero da modificare | P | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="diameter_mm"]` | Diametro (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="wall_mm"]` | Parete (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.flange` | Flangia al forcellino | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="center_angle_deg"]` | Angolo centrale (°) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="sweep_deg"]` | Ampiezza totale (°) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="wall_mm"]` | Spessore radiale 3D (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.offsets` | Offset degli attacchi | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="X"]` | Attacco al forcellino X (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="Y"]` | Attacco al forcellino Y (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="Z"]` | Attacco al forcellino Z (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-stay-dropout-link` | Collega il fodero alla piastra nel grafo | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.bends` | Posizioni e raggi delle pieghe | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear-add-bend` | Aggiungi piega | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.bridge.details` | Ponticelli del carro | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear-chain_bridge` | Ponticello foderi bassi | P | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.field.bridgeReference` | Riferimento della distanza | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="from_dropout_mm"]` | Distanza lungo il fodero sinistro (mm) | A | A | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="axle_to_center_xz_mm"]` | Asse–centro in laterale (mm) | A | B | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="axle_to_hole_face_xz_mm"]` | Asse–faccia del foro in laterale (mm) | A | C | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="diameter_mm"]` | Diametro del ponticello (mm) | A | D | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="wall_mm"]` | Parete del ponticello (mm) | A | E | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `summary 55` | Sezione del ponticello | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.useOval` | Usa sezione ovale | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="normal_diameter_mm"]` | Diametro perpendicolare (mm) | A | F | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.drilling` | Foro del ponticello | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.addHole` | Aggiungi foro passante | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="brake_hole_diameter_mm"]` | Diametro del foro (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.nutSeat` | Sede per il dado | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.addNutSeat` | Aggiungi sede per il dado | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.nutFace` | Faccia della sede | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="diameter_mm"]` | Diametro sede (mm) | A | D | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="depth_mm"]` | Profondità sede (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.curvature` | Curvatura e asimmetria | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="rise_mm"]` | Freccia al centro (mm) | A | G | Sì |
| `rear-triangle-editor · rear-editor-chain_bridge` | `[data-rear-value="drive_offset_mm"]` | Correzione lato trasmissione (mm) | A | H | Sì |
| `rear-triangle-editor` | `rear-cancel` | Annulla | A | — | — |
| `rear-triangle-editor` | `rear-apply` | Applica al progetto | A | — | — |
| `panel-tubes` | `configure-rear-triangle` | Modifica carro | P | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="fraction"]` | Posizione sulla corda (%) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="offset_y_mm"]` | Scostamento Y (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="offset_z_mm"]` | Scostamento Z (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `[data-rear-value="radius_mm"]` | Raggio (mm) | A | — | — |
| `rear-triangle-editor · rear-editor-controls` | `rear.stay.remove` | Rimuovi piega 1 | A | — | — |
| `rear-triangle-editor · rear-editor-chain_bridge` | `rear.bridge.round` | Sezione tonda | A | — | — |

### Ruote

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-wheels` | `field-front_bsd` | BSD anteriore (mm) · ruota | P | A | Sì |
| `panel-wheels` | `[data-lock-field="front_bsd"]` | Blocca BSD anteriore | A | — | — |
| `panel-wheels` | `field-rear_bsd` | BSD posteriore (mm) · ruota | P | A | Sì |
| `panel-wheels` | `[data-lock-field="rear_bsd"]` | Blocca BSD posteriore | A | — | — |
| `panel-wheels` | `field-front_tire_height` | Gomma ant. (h) (mm) · ruota | P | B | Sì |
| `panel-wheels` | `[data-lock-field="front_tire_height"]` | Blocca Gomma ant. (h) | A | — | — |
| `panel-wheels` | `field-rear_tire_height` | Gomma post. (h) (mm) · ruota | P | B | Sì |
| `panel-wheels` | `[data-lock-field="rear_tire_height"]` | Blocca Gomma post. (h) | A | — | — |
| `panel-wheels` | `field-rear_tire_width` | Larghezza gomma (mm) · ruota | P | C | Sì |
| `panel-wheels` | `[data-lock-field="rear_tire_width"]` | Blocca Larghezza gomma | A | — | — |
| `panel-wheels` | `[data-select-wheel="front"]` | Ruota anteriore | P | — | — |
| `panel-wheels` | `[data-select-wheel="rear"]` | Ruota posteriore | P | — | — |
| `panel-wheels · front` | `wheel.visibility` | Mostra nel disegno | A | — | — |
| `panel-wheels · front` | `wheel-front-tire_bsd_mm` | BSD gomma | A | D | Sì |
| `panel-wheels · front` | `wheel-front-rim_bsd_mm` | BSD cerchio | P | A | Sì |
| `panel-wheels · front` | `wheel-front-tire_height_mm` | Altezza gomma | P | B | Sì |
| `panel-wheels · front` | `wheel-front-tire_width_mm` | Larghezza gomma | P | C | Sì |
| `panel-wheels · front` | `wheel-front-rim_internal_width_mm` | Canale cerchio | A | E | Sì |
| `panel-wheels · front` | `wheel-front-rim_width_mm` | Larghezza cerchio | A | F | Sì |
| `panel-wheels · front` | `wheel-front-rim_depth_mm` | Altezza profilo cerchio | A | G | Sì |
| `panel-wheels · front` | `wheel-front-hub_old_mm` | OLD mozzo | A | H | Sì |
| `panel-wheels · front` | `wheel-front-hub_diameter_mm` | Diametro mozzo | A | I | Sì |
| `panel-wheels · front` | `wheel-front-axle_diameter_mm` | Diametro asse | A | J | Sì |
| `panel-wheels · rear` | `wheel.visibility` | Mostra nel disegno | A | — | — |
| `panel-wheels · rear` | `wheel-rear-tire_bsd_mm` | BSD gomma | A | D | Sì |
| `panel-wheels · rear` | `wheel-rear-rim_bsd_mm` | BSD cerchio | P | A | Sì |
| `panel-wheels · rear` | `wheel-rear-tire_height_mm` | Altezza gomma | P | B | Sì |
| `panel-wheels · rear` | `wheel-rear-tire_width_mm` | Larghezza gomma | P | C | Sì |
| `panel-wheels · rear` | `wheel-rear-rim_internal_width_mm` | Canale cerchio | A | E | Sì |
| `panel-wheels · rear` | `wheel-rear-rim_width_mm` | Larghezza cerchio | A | F | Sì |
| `panel-wheels · rear` | `wheel-rear-rim_depth_mm` | Altezza profilo cerchio | A | G | Sì |
| `panel-wheels · rear` | `wheel-rear-hub_old_mm` | OLD mozzo | A | H | Sì |
| `panel-wheels · rear` | `wheel-rear-hub_diameter_mm` | Diametro mozzo | A | I | Sì |
| `panel-wheels · rear` | `wheel-rear-axle_diameter_mm` | Diametro asse | A | J | Sì |

### Freni

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-brakes` | `cables.routing.title` | Apri Passaggio cavi e tubi in Borracce e accessori | P | — | — |
| `panel-wheels` | `brake.panel` | Freni | A | — | — |
| `panel-wheels` | `brake.front` | Anteriore | A | — | — |
| `panel-wheels` | `brake-front-kind` | Tipo freno | P | — | — |
| `panel-wheels` | `brake-front-automatic` | Segui attacco su forcella o fodero | A | — | — |
| `panel-wheels` | `brake-front-rotor_diameter_mm` | Diametro disco (mm) | P | A | Sì |
| `panel-wheels` | `brake-front-caliper_angle_deg` | Angolo pinza (°) | A | B | Sì |
| `panel-wheels` | `brake-front-mount_family` | Tipo attacco | P | — | — |
| `panel-wheels` | `brake-front-adapter` | Adattatore | A | — | — |
| `panel-wheels` | `brake.discDimensions` | Quote disco e attacco | A | — | — |
| `panel-wheels` | `brake-front-rotor_thickness_mm` | Spessore disco (mm) | A | C | Sì |
| `panel-wheels` | `brake-front-track_width_mm` | Larghezza pista (mm) | A | D | Sì |
| `panel-wheels` | `brake-front-rotor_inset_mm` | Disco dal lato sinistro mozzo (mm) | A | E | Sì |
| `panel-wheels` | `brake-front-mount_inset_mm` | Attacco dal lato sinistro mozzo (mm) | A | F | Sì |
| `panel-wheels` | `brake-front-mount_radius_mm` | Distanza asse–attacco (mm) | A | G | Sì |
| `panel-wheels` | `brake.caliperEnvelope` | Inviluppo pinza generico | A | — | — |
| `panel-wheels` | `brake-front-radial_length_mm` | Estensione radiale | A | H | Sì |
| `panel-wheels` | `brake-front-cheek_thickness_mm` | Spessore laterale guancia | A | I | Sì |
| `panel-wheels` | `brake-front-tangential_width_mm` | Larghezza tangenziale | A | J | Sì |
| `panel-wheels` | `brake-front-rim-mount_family` | Fissaggio del freno a pattino | A | — | — |
| `panel-wheels` | `brake-front-rim-mount_radius_mm` | Distanza radiale asse–attacco (mm) | P | Variabile | Sì |
| `panel-wheels` | `brake-front-rim-pad_drop_mm` | Pattino sotto la sede tallone (mm) | P | Variabile | Sì |
| `panel-wheels` | `brake-front-rim-boss_spacing_mm` | Interasse perni (mm) | P | Variabile | Sì |
| `panel-wheels` | `brake.padDimensions` | Quote pattini e orientamento | A | — | — |
| `panel-wheels` | `brake-front-rim-angle_deg` | Angolo sul cerchio (°) | A | Variabile | Sì |
| `panel-wheels` | `brake-front-rim-mount_setback_mm` | Offset tangenziale attacco (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-front-rim-pad_gap_mm` | Distanza laterale pattino–cerchio (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-front-rim-pad_height_mm` | Altezza pattino (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-front-rim-pad_length_mm` | Lunghezza pattino (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-toggle-front` | Aggiungi freno anteriore | P | — | — |
| `panel-wheels` | `brake.rear` | Posteriore | A | — | — |
| `panel-wheels` | `brake-rear-kind` | Tipo freno | P | — | — |
| `panel-wheels` | `brake-rear-automatic` | Segui attacco su forcella o fodero | A | — | — |
| `panel-wheels` | `brake-rear-rotor_diameter_mm` | Diametro disco (mm) | P | A | Sì |
| `panel-wheels` | `brake-rear-caliper_angle_deg` | Angolo pinza (°) | A | B | Sì |
| `panel-wheels` | `brake-rear-mount_family` | Tipo attacco | P | — | — |
| `panel-wheels` | `brake-rear-adapter` | Adattatore | A | — | — |
| `panel-wheels` | `brake-rear-rotor_thickness_mm` | Spessore disco (mm) | A | C | Sì |
| `panel-wheels` | `brake-rear-track_width_mm` | Larghezza pista (mm) | A | D | Sì |
| `panel-wheels` | `brake-rear-rotor_inset_mm` | Disco dal lato sinistro mozzo (mm) | A | E | Sì |
| `panel-wheels` | `brake-rear-mount_inset_mm` | Attacco dal lato sinistro mozzo (mm) | A | F | Sì |
| `panel-wheels` | `brake-rear-mount_radius_mm` | Distanza asse–attacco (mm) | A | G | Sì |
| `panel-wheels` | `brake-rear-radial_length_mm` | Estensione radiale | A | H | Sì |
| `panel-wheels` | `brake-rear-cheek_thickness_mm` | Spessore laterale guancia | A | I | Sì |
| `panel-wheels` | `brake-rear-tangential_width_mm` | Larghezza tangenziale | A | J | Sì |
| `panel-wheels` | `brake-rear-rim-mount_family` | Fissaggio del freno a pattino | A | — | — |
| `panel-wheels` | `brake-rear-rim-mount_radius_mm` | Distanza radiale asse–attacco (mm) | P | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-pad_drop_mm` | Pattino sotto la sede tallone (mm) | P | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-boss_spacing_mm` | Interasse perni (mm) | P | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-angle_deg` | Angolo sul cerchio (°) | A | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-mount_setback_mm` | Offset tangenziale attacco (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-pad_gap_mm` | Distanza laterale pattino–cerchio (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-pad_height_mm` | Altezza pattino (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-rear-rim-pad_length_mm` | Lunghezza pattino (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake.bridge` | Montaggio sul ponticello | A | — | — |
| `panel-wheels` | `brake.rearReference` | Riferimento del freno posteriore | A | — | — |
| `panel-wheels` | `brake.face` | Faccia del freno | A | — | — |
| `panel-wheels` | `brake.hardware` | Quote misurate di perno e dado | A | — | — |
| `panel-wheels` | `brake-stud_diameter_mm` | Diametro perno (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-stud_length_mm` | Perno dalla faccia del freno (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-stud_threaded_length_mm` | Filetto dal capo del perno (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-nut_head_diameter_mm` | Diametro testa del dado (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-nut_barrel_diameter_mm` | Diametro corpo del dado (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-nut_barrel_length_mm` | Corpo del dado dal piano di appoggio (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-nut_thread_depth_mm` | Filetto utile dall’imbocco del dado (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-min_engagement_mm` | Presa minima richiesta (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake.blindDepth` | Profondità fino al fondo cieco (mm, se noto) | A | — | — |
| `panel-wheels` | `brake.nutShape` | Forma 3D del dado | A | — | — |
| `panel-wheels` | `brake.boreType` | Tipo di foro nel dado | A | — | — |
| `panel-wheels` | `brake-head_height_mm` | Altezza testa (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake-bore_diameter_mm` | Diametro interno del dado (mm) | A | Variabile | Sì |
| `panel-wheels` | `brake.applyHardware` | Applica quote perno e dado | A | — | — |
| `panel-wheels` | `brake.clearHardware` | Rimuovi quote | A | — | — |
| `panel-wheels` | `brake-toggle-rear` | Aggiungi freno posteriore | P | — | — |
| `panel-wheels` | `brake-toggle-front` | Rimuovi freno anteriore | P | — | — |
| `panel-wheels` | `brake-toggle-rear` | Rimuovi freno posteriore | P | — | — |
| `panel-brakes` | `brake-nut_bore_depth_mm` | Profondità fino al fondo cieco (mm, se noto) | A | Variabile | Sì |

### Sella

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-seating` | `attach-seating` | Aggiungi sella e reggisella | P | — | — |
| Barra | `#panel-seating > summary` | Sella | P | — | — |
| `panel-seating · seating-saddle` | `seating-saddle_fore_aft_mm` | Posizione longitudinale (mm) | P | A | Sì |
| `panel-seating · seating-saddle` | `seating-saddle_tilt_deg` | Inclinazione (°) | P | B | Sì |
| `panel-seating · seating-saddle` | `seat.saddleAdvanced` | Dimensioni e rotaie della sella | A | — | — |
| `panel-seating · seating-saddle` | `seating-saddle_length_mm` | Lunghezza sella (mm) | A | C | Sì |
| `panel-seating · seating-saddle` | `seating-saddle_width_mm` | Larghezza sella (mm) | A | D | Sì |
| `panel-seating · seating-saddle` | `seating-saddle_thickness_mm` | Spessore sella (mm) | A | E | Sì |
| `panel-seating · seating-saddle` | `seating-rail_to_top_mm` | Distanza rotaie–sommità (mm) | A | F | Sì |
| `panel-seating` | `seat.independentTitle` | Riferimento sella indipendente | A | — | — |
| `panel-seating` | `seating-fit-x` | Origine X (mm) | A | Variabile | Sì |
| `panel-seating` | `seating-fit-y` | Origine Y (mm) | A | Variabile | Sì |
| `panel-seating` | `seating-fit-z` | Origine Z (mm) | A | Variabile | Sì |
| `panel-seating` | `seating-fit-ax` | Direzione X | A | — | — |
| `panel-seating` | `seating-fit-az` | Direzione Z | A | — | — |
| `panel-seating` | `seating-fit-apply` | Usa riferimento indipendente | A | — | — |
| `panel-seating` | `seating-fit-restore` | Ripristina riferimento del piantone | A | — | — |
| `panel-seating` | `seating-position-height` | Altezza radiale da BB (mm) | P | Variabile | Sì |
| `panel-seating` | `seating-position-x` | X (mm) | P | Variabile | Sì |
| `panel-seating` | `seating-position-z` | Z (mm) | P | Variabile | Sì |
| `panel-seating` | `equipment.saddleControls` | Quote pilotanti e riferimento | A | — | — |
| `panel-seating` | `seating-position-mode` | Imposta la posizione tramite | A | — | — |
| `panel-seating` | `equipment.saddleReference` | Riferimento sulla sella | A | — | — |
| `panel-seating` | `seating-saddle_reference_offset_x_mm` | Offset X locale (mm) | A | G | Sì |
| `panel-seating` | `seating-saddle_reference_offset_z_mm` | Offset Z locale (mm) | A | H | Sì |

### Reggisella

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| Barra | `#panel-seatpost > summary` | Reggisella | P | — | — |
| `panel-seating · seating-post` | `seating-post_kind` | Tipo di reggisella | P | — | — |
| `panel-seating · seating-post` | `seating-exposed_length_mm` | Lunghezza esposta (mm) | P | A | Sì |
| `panel-seating · seating-post` | `seating-post_setback_mm` | Arretramento morsetto (mm) | P | B | Sì |
| `panel-seating · seating-post` | `seating-dropper_compression_mm` | Compressione (mm) | P | Variabile | Sì |
| `panel-seating · seating-post` | `seat.postAdvanced` | Inserimento e dimensioni del reggisella | A | — | — |
| `panel-seating · seating-post` | `seating-post_diameter_mm` | Ø reggisella (mm) | P | C | Sì |
| `panel-seating · seating-post` | `seating-dropper_travel_mm` | Corsa (mm) | A | Variabile | Sì |
| `panel-seating · seating-post` | `seating-insertion_mm` | Inserimento (mm) | A | D | Sì |
| `panel-seating · seating-post` | `seating-minimum_insertion_mm` | Inserimento minimo (mm) | A | E | Sì |
| `panel-seating · seating-post` | `seating-free_insertion_depth_mm` | Profondità libera (mm) | A | F | Sì |

### Pedivelle e trasmissione

**Corone e pacco pignoni** apre l’editor nella stessa scheda mobile. Il telaio nudo offre **Aggiungi trasmissione**. Nell’assieme montato, A e B collegano lo schema alle linee catena degli elementi attivi. Le griglie scorrono orizzontalmente al loro interno. Preset e rimozione sono in **Avanzate** della singola griglia. La scheda usa la stessa larghezza delle altre e si richiude con Esc o dall’intestazione.

Sotto il disegno restano la didascalia, le quote principali e le quote a terra. Il selettore del riferimento della linea catena e la relativa sovrapposizione sono in questa scheda, in vista **Pianta carro**. La tabella rapporti rimane accanto alla marcia attiva. I richiami a UCI e inclinazione sono in **Altro** nella barra delle viste e aprono i rispettivi dialoghi. I risultati 3D con i file scaricabili seguono la tavola quando disponibili.

**Passaggio cavi e tubi** si apre in **Borracce e accessori** anche dai richiami in Tubi, Freni e Trasmissione. Guide e percorsi mantengono i dialoghi con le proprie bozze. Masse, carichi, distinta e lavorazioni conservano gli ingressi nelle rispettive schede.

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-drivetrain` | `drive-grid` | Corone e pacco pignoni | P | — | — |
| `panel-drivetrain` | `attach-drivetrain` | Add drivetrain | P | — | — |
| `panel-drivetrain` | `change-drivetrain` | Change configuration | P | — | — |
| `panel-drivetrain` | `restore-drivetrain` | Restore previous configuration | P | — | — |
| `drive-grid` | `.drive-edit-teeth` | Selected chainring or sprocket teeth | P | — | — |
| `drive-grid` | `drivetrain-line-chainrings` | Linea catena corona attiva (mm) | A | A | Sì |
| `drive-grid` | `drivetrain-line-cassette` | Linea catena pignone attivo (mm) | A | B | Sì |
| `drivetrain-advanced` | `cables.routing.title` | Apri Passaggio cavi e tubi in Borracce e accessori | A | — | — |
| `panel-drivetrain` | `[data-select-drivetrain="pedals"]` | Pedali | P | — | — |
| `panel-drivetrain` | `[data-select-drivetrain="rear-derailleur"]` | Cambio posteriore | P | — | — |
| `panel-drivetrain` | `[data-select-drivetrain="front-derailleur"]` | Cambio anteriore | P | — | — |
| `panel-drivetrain` | `drivetrain-crank_length_mm` | Lunghezza pedivella (mm) | P | C | Sì |
| `panel-drivetrain` | `drivetrain-q_factor_mm` | Fattore Q (mm) | P | D | Sì |
| `panel-drivetrain` | `drivetrain-cadence_rpm` | Cadenza (giri/min) | P | — | — |
| `panel-drivetrain` | `drive.rearDerailleurTitle` | Deragliatore posteriore | A | — | — |
| `panel-drivetrain` | `rear-derailleur-type` | Deragliatore nel progetto | A | — | — |
| `panel-drivetrain` | `rear-derailleur-pitch_gap_mm` | Distanza fra cerchi primitivi (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `rear-derailleur-cage_length_mm` | Interasse pulegge (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `rear-derailleur-cage_angle_deg` | Inclinazione gabbia (°) | A | Variabile | Sì |
| `panel-drivetrain` | `drive.pulleys` | Posizione e denti delle pulegge | A | — | — |
| `panel-drivetrain` | `rear-derailleur-guide_angle_deg` | Inclinazione puleggia superiore (°) | A | Variabile | Sì |
| `panel-drivetrain` | `rear-derailleur-guide_teeth` | Denti puleggia superiore | A | — | — |
| `panel-drivetrain` | `rear-derailleur-tension_teeth` | Denti puleggia inferiore | A | — | — |
| `panel-drivetrain` | `drive.frontDerailleurTitle` | Deragliatore anteriore | A | — | — |
| `panel-drivetrain` | `front-derailleur-family` | Tipo di attacco anteriore | A | — | — |
| `panel-drivetrain` | `front-derailleur-mount_height_mm` | Altezza attacco dal BB (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `front-derailleur-direct_spacing_mm` | Interasse verticale degli appoggi (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `front-derailleur-cage` | Gabbia anteriore | A | — | — |
| `panel-drivetrain` | `front-derailleur-pitch_gap_mm` | Distanza radiale dal cerchio primitivo (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `drive.cageDimensions` | Posa e dimensioni della gabbia | A | — | — |
| `panel-drivetrain` | `front-derailleur-swing` | Movimento fra corone | A | — | — |
| `panel-drivetrain` | `front-derailleur-cage_length_mm` | Lunghezza gabbia (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `front-derailleur-cage_width_mm` | Larghezza interna gabbia (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `front-derailleur-cage_angle_deg` | Angolo radiale verso il retro (°) | A | Variabile | Sì |
| `panel-drivetrain` | `front-derailleur-cage_yaw_deg` | Rotazione laterale gabbia (°) | A | Variabile | Sì |
| `panel-drivetrain` | `drive.pedals` | Pedali | A | — | — |
| `panel-drivetrain` | `drive.pedalDimensions` | Dimensioni dei pedali | A | — | — |
| `panel-drivetrain` | `drivetrain-pedal_length_mm` | Lunghezza pedale (mm) | A | F | Sì |
| `panel-drivetrain` | `drivetrain-pedal_width_mm` | Larghezza pedale (mm) | A | G | Sì |
| `panel-drivetrain` | `drivetrain-pedal_thickness_mm` | Spessore pedale (mm) | A | H | Sì |
| `panel-drivetrain` | `sizing.title` | Catena e cinghia | A | — | — |
| `panel-drivetrain` | `drive-sizing-mode` | Tipo di trasmissione per il calcolo | A | — | — |
| `panel-drivetrain` | `drive-sizing-extra` | Coppie di maglie aggiuntive | A | — | — |
| `panel-drivetrain` | `drive-sizing-pitch` | Passo cinghia (mm) | A | Variabile | Sì |
| `panel-drivetrain` | `drive-sizing-teeth` | Lunghezze disponibili (denti, separate da virgole) | A | — | — |
| `panel-drivetrain` | `drive.advanced` | Dimensioni e linea catena | A | — | — |
| `panel-drivetrain` | `drivetrain-crank_phase_deg` | Fase pedivella destra (°) | P | E | Sì |
| `panel-drivetrain` | `drivetrain-crank_arm_width_mm` | Larghezza braccio (mm) | A | I | Sì |
| `panel-drivetrain` | `drivetrain-crank_arm_thickness_mm` | Spessore braccio (mm) | A | J | Sì |
| `panel-drivetrain` | `drivetrain-spindle_diameter_mm` | Ø perno (mm) | A | K | Sì |
| `panel-drivetrain` | `drivetrain-chain_pitch_mm` | Passo catena (mm) | A | L | Sì |
| `panel-drivetrain` | `drive.table` | Tabella rapporti e sviluppo | A | — | — |
| `panel-drivetrain` | `special.power.entry` | Motore e gearbox | A | — | — |
| `panel-topology` | `open-power-unit` | Studia gruppo e batteria | A | — | — |
| `power-unit-dialog` | `[data-power-field="kind"]` | Tipo di gruppo | A | — | — |
| `power-unit-dialog` | `[data-power-field="rotation_deg"]` | Rotazione gruppo (°) | A | — | — |
| `power-unit-dialog` | `power.housing` | Corpo e uscita | A | — | — |
| `power-unit-dialog` | `special.power-unit.housing_length_mm` | Lunghezza corpo (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.housing_width_mm` | Larghezza corpo (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.housing_height_mm` | Altezza corpo (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.housing_center_x_mm` | Centro corpo dal perno · X (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.housing_center_z_mm` | Centro corpo dal perno · Z (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.output_x_mm` | Uscita locale · X (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.output_z_mm` | Uscita locale · Z (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.output_chainline_mm` | Linea catena lato trasmissione (mm) | A | — | — |
| `power-unit-dialog` | `power.housingPreset.title` | Preset involucro | A | — | — |
| `power-unit-dialog` | `power-unit-housing-preset` | Involucro dalla libreria | A | — | — |
| `power-unit-dialog` | `power-unit-housing-preset-apply` | Applica involucro | A | — | — |
| `power-unit-dialog` | `power.battery` | Posizione e ingombro della batteria | A | — | — |
| `power-unit-dialog` | `[data-power-field="battery_mount"]` | Supporto batteria | A | — | — |
| `power-unit-dialog` | `special.power-unit.battery_length_mm` | Lunghezza batteria (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.battery_width_mm` | Larghezza batteria (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.battery_height_mm` | Altezza batteria (mm) | A | — | — |
| `power-unit-dialog` | `special.power-unit.battery_station_pct` | Posizione lungo il supporto (%) | A | — | — |
| `power-unit-dialog` | `special.power-unit.battery_gap_mm` | Distanza dalla superficie (mm) | A | — | — |
| `power-unit-dialog` | `power.batteryPreset.title` | Preset batteria | A | — | — |
| `power-unit-dialog` | `power-unit-preset` | Batteria dalla libreria | A | — | — |
| `power-unit-dialog` | `power-unit-preset-apply` | Applica preset batteria | A | — | — |
| `power-unit-dialog` | `power.importGroup` | Carica parametri e punti di attacco | A | — | — |
| `power-unit-dialog` | `power-unit-import` | Configurazione JSON | A | — | — |
| `power-unit-dialog` | `power.study.title` | Documento dello studio | A | — | — |
| `power-unit-dialog` | `power-unit-study-file` | Apri studio motore e batteria | A | — | — |
| `power-unit-dialog` | `power-unit-study-save` | Salva studio motore e batteria | A | — | — |
| `power-unit-dialog` | `power-unit-calculate` | Calcola ingombri | A | — | — |
| `power-unit-dialog` | `power.mountOffsets` | Scostamenti dei punti | A | — | — |
| `power-unit-dialog` | `power.placement.title` | Riferimenti di posa nominale | A | — | — |
| `power-unit-dialog` | `power.clearances` | Intervalli di distanza | A | — | — |
| `power-unit-dialog` | `power-unit-close` | Chiudi | A | — | — |
| `power-unit-dialog` | `power-unit-export` | Scarica parametri JSON | A | — | — |

### Borracce e accessori

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-tubes` | `attachment.heading` | Attacchi e accessori | A | — | — |
| `panel-tubes` | `accessory-new` | Aggiungi attacco | P | — | — |
| `panel-tubes` | `bossAccess.title` | Accesso ai boss | A | — | — |
| `panel-tubes` | `boss-access-mount` | Attacco | A | — | — |
| `panel-tubes` | `bossAccess.tool` | Orientamento utensile | A | — | — |
| `panel-tubes` | `boss-access-tool-enabled` | Usa un verso utensile dichiarato | A | — | — |
| `panel-tubes` | `boss-access-tool-boss` | Boss da orientare | A | — | — |
| `panel-tubes` | `boss-access-tool-x` | X | A | — | — |
| `panel-tubes` | `boss-access-tool-y` | Y | A | — | — |
| `panel-tubes` | `boss-access-tool-z` | Z | A | — | — |
| `panel-tubes` | `boss-access-run` | Calcola accesso | A | — | — |
| `panel-accessories` | `cable-routing-heading` | Passaggio cavi e tubi | A | — | — |
| `panel-tubes` | `cable-guide-new` | Aggiungi guida | P | — | — |
| `panel-tubes` | `cable-route-new` | Aggiungi percorso | P | — | — |
| `panel-tubes` | `cable-steering-open` | Studia sterzata guaine | A | — | — |
| `panel-tubes` | `fender-front` | Parafango anteriore | P | — | — |
| `panel-tubes` | `fender-rear` | Parafango posteriore | P | — | — |
| `panel-tubes` | `pump-open` | Configura pompa | P | — | — |
| `panel-tubes` | `rack-open` | Configura portapacchi | P | — | — |
| `rack-dialog` | `deck_height_mm` | Altezza dall’asse (mm) | A | A | Sì |
| `rack-dialog` | `deck_offset_mm` | Posizione avanti dall’asse (mm) | A | B | Sì |
| `rack-dialog` | `deck_length_mm` | Lunghezza piattaforma (mm) | A | C | Sì |
| `rack-dialog` | `deck_width_mm` | Larghezza piattaforma (mm) | A | D | Sì |
| `rack-dialog` | `rack.details` | Attacchi, aste e inclinazione | A | — | — |
| `rack-dialog` | `lower_reference` | Riferimento attacchi inferiori | A | — | — |
| `rack-dialog` | `lower_radius_mm` | Raggio attacco inferiore (mm) | A | E | Sì |
| `rack-dialog` | `lower_angle_deg` | Angolo attacco inferiore (°) | A | F | Sì |
| `rack-dialog` | `lower_outboard_mm` | Offset esterno inferiore (mm) | A | G | Sì |
| `rack-dialog` | `upper_fraction` | Posizione attacchi sui foderi (%) | A | H | Sì |
| `rack-dialog` | `upper_outboard_mm` | Offset esterno superiore (mm) | A | I | Sì |
| `rack-dialog` | `rod_diameter_mm` | Diametro aste (mm) | A | J | Sì |
| `rack-dialog` | `deck_thickness_mm` | Spessore piattaforma (mm) | A | K | Sì |
| `rack-dialog` | `deck_pitch_deg` | Inclinazione dal suolo (°) | A | L | Sì |
| `rack-dialog` | `rack-remove` | Rimuovi portapacchi | A | — | — |
| `rack-dialog` | `rack-close` | Annulla | A | — | — |
| `rack-dialog` | `rack-save` | Salva portapacchi | A | — | — |
| `pump-dialog` | `tube` | Tubo | A | — | — |
| `pump-dialog` | `reference` | Misura da | A | — | — |
| `pump-dialog` | `distance_mm` | Distanza dall’estremità (mm) | A | A | Sì |
| `pump-dialog` | `offset_mm` | Offset dalla superficie (mm) | A | B | Sì |
| `pump-dialog` | `extended_length_mm` | Lunghezza estesa (mm) | A | C | Sì |
| `pump-dialog` | `compression_mm` | Compressione montata (mm) | A | D | Sì |
| `pump-dialog` | `pump.details` | Corsa, diametro e orientamento | A | — | — |
| `pump-dialog` | `travel_mm` | Corsa disponibile (mm) | A | E | Sì |
| `pump-dialog` | `barrel_diameter_mm` | Diametro corpo (mm) | A | F | Sì |
| `pump-dialog` | `clock_deg` | Rotazione attorno al tubo (°) | A | G | Sì |
| `pump-dialog` | `tilt_deg` | Inclinazione rispetto al tubo (°) | A | H | Sì |
| `pump-dialog` | `head_roll_deg` | Rotazione della testa (°) | A | I | Sì |
| `pump-dialog` | `head_at_anchor` | Testa all’estremità di riferimento | A | — | — |
| `pump-dialog` | `pump-remove` | Rimuovi pompa | A | — | — |
| `pump-dialog` | `pump-close` | Annulla | A | — | — |
| `pump-dialog` | `pump-save` | Salva pompa | A | — | — |
| `fender-dialog` | `gap_mm` | Luce sopra il battistrada (mm) | A | A | Sì |
| `fender-dialog` | `inner_width_mm` | Larghezza interna (mm) | A | B | Sì |
| `fender-dialog` | `start_deg` | Inizio arco (°) | A | C | Sì |
| `fender-dialog` | `sweep_deg` | Ampiezza arco (°) | A | D | Sì |
| `fender-dialog` | `fender.details` | Profilo e aste | A | — | — |
| `fender-dialog` | `lip_depth_mm` | Profondità bordi (mm) | A | E | Sì |
| `fender-dialog` | `fixed_inner_radius_mm` | Raggio interno fisso (mm, facoltativo) | A | F | Sì |
| `fender-dialog` | `thickness_mm` | Spessore (mm) | A | G | Sì |
| `fender-dialog` | `with_stays` | Aggiungi due aste di studio | A | — | — |
| `fender-dialog` | `angle_deg` | Angolo di contatto (°) | A | H | Sì |
| `fender-dialog` | `diameter_mm` | Diametro asta (mm) | A | I | Sì |
| `fender-dialog` | `eyelet_x_mm` | Occhiello avanti dall’asse (mm) | A | J | Sì |
| `fender-dialog` | `eyelet_z_mm` | Occhiello sopra l’asse (mm) | A | K | Sì |
| `fender-dialog` | `eyelet_outboard_mm` | Occhiello oltre il mozzo (mm) | A | L | Sì |
| `fender-dialog` | `fender-remove` | Rimuovi parafango | A | — | — |
| `fender-dialog` | `fender-close` | Annulla | A | — | — |
| `fender-dialog` | `fender-save` | Salva parafango | A | — | — |
| `accessory-dialog` | `tube` | Tubo | A | — | — |
| `accessory-dialog` | `equipment` | Equipaggiamento | A | — | — |
| `accessory-dialog` | `count` | Boss | A | — | — |
| `accessory-dialog` | `reference` | Misura da | A | — | — |
| `accessory-dialog` | `distance_mm` | Distanza al primo boss (mm) | A | A | Sì |
| `accessory-dialog` | `clock_deg` | Rotazione sul tubo (°) | A | B | Sì |
| `accessory-dialog` | `attachment.details` | Interasse, boss e dimensioni della gabbia | A | — | — |
| `accessory-dialog` | `spacing_mm` | Interasse fra boss (mm) | A | C | Sì |
| `accessory-dialog` | `boss_diameter_mm` | Diametro esterno boss (mm) | A | D | Sì |
| `accessory-dialog` | `boss_height_mm` | Altezza boss (mm) | A | E | Sì |
| `accessory-dialog` | `bottle_diameter_mm` | Diametro borraccia (mm) | A | F | Sì |
| `accessory-dialog` | `bottle_height_mm` | Altezza borraccia (mm) | A | G | Sì |
| `accessory-dialog` | `bottle_offset_mm` | Base dal primo boss (mm) | A | H | Sì |
| `accessory-dialog` | `accessory-remove` | Rimuovi attacco | A | — | — |
| `accessory-dialog` | `accessory-close` | Annulla | A | — | — |
| `accessory-dialog` | `accessory-save` | Salva attacco | A | — | — |
| `cable-guide-dialog` | `kind` | Tipo | A | — | — |
| `cable-guide-dialog` | `tube` | Tubo | A | — | — |
| `cable-guide-dialog` | `distance_mm` | Distanza lungo il tubo (mm) | A | A | Sì |
| `cable-guide-dialog` | `reference` | Misura da | A | — | — |
| `cable-guide-dialog` | `cables.guide.dimensions` | Orientamento e dimensioni | A | — | — |
| `cable-guide-dialog` | `clock_deg` | Angolo sul tubo (°) | A | B | Sì |
| `cable-guide-dialog` | `length_mm` | Lunghezza (mm) | A | C | Sì |
| `cable-guide-dialog` | `width_mm` | Larghezza utile (mm) | A | D | Sì |
| `cable-guide-dialog` | `channels` | Canali | A | — | — |
| `cable-guide-dialog` | `stand_off_mm` | Distanza dal tubo (mm) | A | E | Sì |
| `cable-guide-dialog` | `[data-cable-remove=""]` | Rimuovi guida | A | — | — |
| `cable-guide-dialog` | `[data-cable-close=""]` | Annulla | A | — | — |
| `cable-guide-dialog` | `cables.guide.save` | Salva guida | A | — | — |
| `cable-guide-dialog` | `opening_mm` | Apertura della clip (mm) | A | — | — |
| `cable-route-dialog` | `routing` | Posa della linea | A | — | — |
| `cable-route-dialog` | `entry`, `exit` | Asole di ingresso e uscita di ciascun tratto interno | A | — | — |
| `cable-route-dialog` | `cables.routing.addSpan`, `cables.routing.removeSpan` | Aggiungi o rimuovi un tratto interno | A | — | — |
| `cable-route-dialog` | `purpose` | Funzione | A | — | — |
| `cable-route-dialog` | `cables.route.dimensions` | Diametro e raggio di curva | A | — | — |
| `cable-route-dialog` | `diameter_mm` | Diametro (mm) | A | A | Sì |
| `cable-route-dialog` | `bend_radius_mm` | Raggio richiesto (mm) | A | B | Sì |
| `cable-route-dialog` | `cable-point-add` | Aggiungi punto | A | — | — |
| `cable-route-dialog` | `[data-cable-remove=""]` | Rimuovi percorso | A | — | — |
| `cable-route-dialog` | `[data-cable-close=""]` | Annulla | A | — | — |
| `cable-route-dialog` | `cables.route.save` | Salva percorso | A | — | — |
| `cable-steering-dialog` | `cable-steering-from` | Da (°) | A | — | — |
| `cable-steering-dialog` | `cable-steering-to` | A (°) | A | — | — |
| `cable-steering-dialog` | `cable-steering-step` | Passo massimo (°) | A | — | — |
| `cable-steering-dialog` | `cableStudy.clearance` | Controllo borracce | A | — | — |
| `cable-steering-dialog` | `cable-steering-bottles` | Verifica le borracce fissate al telaio | A | — | — |
| `cable-steering-dialog` | `cable-steering-run` | Analizza intervallo | A | — | — |
| `cable-steering-dialog` | `cable-steering-close` | Chiudi | A | — | — |
| `cable-route-dialog` | `[data-type=""]` | Riferimento | A | — | — |
| `cable-route-dialog` | `X avanti (mm)` | X avanti (mm) | A | — | — |
| `cable-route-dialog` | `Y a sinistra (mm)` | Y a sinistra (mm) | A | — | — |
| `cable-route-dialog` | `Z in alto (mm)` | Z in alto (mm) | A | — | — |
| `cable-route-dialog` | `[data-host=""]` | Guida | A | — | — |
| `cable-route-dialog` | `[data-channel=""]` | Canale | A | — | — |
| `cable-route-dialog` | `[data-move-up=""]` | Sposta su | A | — | — |
| `cable-route-dialog` | `[data-move-down=""]` | Sposta giù | A | — | — |
| `cable-route-dialog` | `cables.point.remove` | Rimuovi punto | A | — | — |
| `panel-tubes` | `cargo.heading` | Borse e carichi | A | — | — |
| `panel-tubes` | `frame-bag-open` | Configura borsa | P | — | — |
| `panel-tubes` | `rack-load-open` | Configura carico | P | — | — |
| `panel-tubes` | `frame-bag-pdf-paper` | Formato PDF | A | — | — |
| `panel-tubes` | `frame-bag-pdf-export` | Scarica sagoma PDF 1:1 | A | — | — |
| `panel-tubes` | `frame-bag-template-export` | Scarica sagoma SVG 1:1 | A | — | — |
| `panel-tubes` | `cargo.pannier.heading` | Borse laterali | A | — | — |
| `panel-tubes` | `pannier-left-open` | Borsa sinistra | A | — | — |
| `panel-tubes` | `pannier-right-open` | Borsa destra | A | — | — |
| `frame-bag-dialog` | `width_mm` | Larghezza (mm) | A | A | Sì |
| `frame-bag-dialog` | `gap_mm` | Margine dalla sagoma del telaio (mm) | A | B | Sì |
| `frame-bag-dialog` | `cargo.bag.position` | Posizione e sagoma | A | — | — |
| `frame-bag-dialog` | `offset_x_mm` | Spostamento avanti (mm) | A | C | Sì |
| `frame-bag-dialog` | `offset_z_mm` | Spostamento in alto (mm) | A | D | Sì |
| `frame-bag-dialog` | `area_percent` | Area della sagoma utile (%) | A | — | — |
| `frame-bag-dialog` | `bag-custom` | Usa una sagoma personalizzata | A | — | — |
| `frame-bag-dialog` | `bag-add-point` | Aggiungi vertice | A | — | — |
| `frame-bag-dialog` | `[data-cargo-remove=""]` | Rimuovi borsa | A | — | — |
| `frame-bag-dialog` | `[data-cargo-close=""]` | Annulla | A | — | — |
| `frame-bag-dialog` | `cargo.bag.save` | Salva borsa | A | — | — |
| `rack-load-dialog` | `length_mm` | Lunghezza (mm) | A | A | Sì |
| `rack-load-dialog` | `width_mm` | Larghezza (mm) | A | B | Sì |
| `rack-load-dialog` | `height_mm` | Altezza (mm) | A | C | Sì |
| `rack-load-dialog` | `cargo.load.position` | Spostamento sulla piattaforma | A | — | — |
| `rack-load-dialog` | `offset_mm` | Spostamento avanti (mm) | A | D | Sì |
| `rack-load-dialog` | `lateral_mm` | Spostamento a sinistra (mm) | A | E | Sì |
| `rack-load-dialog` | `[data-cargo-remove=""]` | Rimuovi carico | A | — | — |
| `rack-load-dialog` | `[data-cargo-close=""]` | Annulla | A | — | — |
| `rack-load-dialog` | `cargo.load.save` | Salva carico | A | — | — |
| `pannier-left-dialog` | `length_mm` | Lunghezza (mm) | A | A | Sì |
| `pannier-left-dialog` | `width_mm` | Profondità laterale (mm) | A | B | Sì |
| `pannier-left-dialog` | `height_mm` | Altezza (mm) | A | C | Sì |
| `pannier-left-dialog` | `cargo.pannier.position` | Posizione rispetto alla piattaforma | A | — | — |
| `pannier-left-dialog` | `offset_mm` | Spostamento avanti (mm) | A | D | Sì |
| `pannier-left-dialog` | `drop_mm` | Abbassamento dal piano (mm) | A | E | Sì |
| `pannier-left-dialog` | `rail_gap_mm` | Distanza dal bordo (mm) | A | F | Sì |
| `pannier-left-dialog` | `[data-cargo-copy=""]` | Copia misure dall’altro lato | A | — | — |
| `pannier-left-dialog` | `[data-cargo-remove=""]` | Rimuovi borsa laterale | A | — | — |
| `pannier-left-dialog` | `[data-cargo-close=""]` | Annulla | A | — | — |
| `pannier-left-dialog` | `cargo.pannier.save` | Salva borsa laterale | A | — | — |
| `pannier-right-dialog` | `length_mm` | Lunghezza (mm) | A | A | Sì |
| `pannier-right-dialog` | `width_mm` | Profondità laterale (mm) | A | B | Sì |
| `pannier-right-dialog` | `height_mm` | Altezza (mm) | A | C | Sì |
| `pannier-right-dialog` | `cargo.pannier.position` | Posizione rispetto alla piattaforma | A | — | — |
| `pannier-right-dialog` | `offset_mm` | Spostamento avanti (mm) | A | D | Sì |
| `pannier-right-dialog` | `drop_mm` | Abbassamento dal piano (mm) | A | E | Sì |
| `pannier-right-dialog` | `rail_gap_mm` | Distanza dal bordo (mm) | A | F | Sì |
| `pannier-right-dialog` | `[data-cargo-copy=""]` | Copia misure dall’altro lato | A | — | — |
| `pannier-right-dialog` | `[data-cargo-remove=""]` | Rimuovi borsa laterale | A | — | — |
| `pannier-right-dialog` | `[data-cargo-close=""]` | Annulla | A | — | — |
| `pannier-right-dialog` | `cargo.pannier.save` | Salva borsa laterale | A | — | — |

### Masse e carichi

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-mass` | `attach-mass` | Attiva analisi masse | P | — | — |
| `panel-mass` | `mass-item` | Elemento della distinta | P | — | — |
| `panel-mass` | `edit-mass` | Modifica dati | P | — | — |
| `panel-mass` | `reconfirm-mass` | Riconferma per questa revisione | A | — | — |
| `panel-mass` | `remove-mass-item` | Rimuovi elemento | A | — | — |
| `panel-mass` | `mass.ground` | Baricentro e reazioni a terra | A | — | — |
| `panel-mass` | `load-combined` | Insieme (risultato) | P | A | Sì |
| `panel-mass` | `load-frontReaction` | Reazione anteriore (risultato) | P | B | Sì |
| `panel-mass` | `load-rearReaction` | Reazione posteriore (risultato) | P | C | Sì |
| `panel-mass` | `open-mass-support` | Tolleranze degli appoggi | P | — | — |
| `panel-mass` | `mass.extra` | Componenti extra e carichi | A | — | — |
| `panel-mass` | `add-mass-item` | Aggiungi elemento | P | — | — |
| `panel-mass` | `mass.reports` | Rapporti della distinta | A | — | — |
| `panel-mass` | `mass-report-csv` | Scarica CSV | A | — | — |
| `panel-mass` | `mass-report-json` | Scarica rapporto JSON | A | — | — |
| `mass-support-editor` | `front_x` | Asse anteriore X (mm) | A | — | — |
| `mass-support-editor` | `front_z` | Asse anteriore Z (mm) | A | — | — |
| `mass-support-editor` | `rear_x` | Asse posteriore X (mm) | A | — | — |
| `mass-support-editor` | `rear_z` | Asse posteriore Z (mm) | A | — | — |
| `mass-support-editor` | `front_radius` | Raggio gomma anteriore (mm) | A | — | — |
| `mass-support-editor` | `rear_radius` | Raggio gomma posteriore (mm) | A | — | — |
| `mass-support-editor` | `source` | Fonte delle tolleranze | A | — | — |
| `mass-support-editor` | `[data-cancel=""]` | Annulla | A | — | — |
| `mass-support-editor` | `[data-remove=""]` | Rimuovi tolleranze | A | — | — |
| `mass-support-editor` | `massSupport.apply` | Applica tolleranze | A | — | — |
| `mass-editor` | `mass-label` | Nome elemento | A | — | — |
| `mass-editor` | `mass-category` | Categoria | A | — | — |
| `mass-editor` | `mass-basis` | Base della massa | A | — | — |
| `mass-editor` | `mass-value` | Massa unitaria (g) | A | — | — |
| `mass-editor` | `mass-source` | Fonte della massa | A | — | — |
| `mass-editor` | `mass.details` | Quantità, variante e incertezza | A | — | — |
| `mass-editor` | `mass-quantity` | Quantità | A | — | — |
| `mass-editor` | `mass-variant` | Variante | A | — | — |
| `mass-editor` | `mass-uncertainty` | Incertezza della massa unitaria (g) | A | — | — |
| `mass-editor` | `mass.center` | Baricentro dell’elemento | A | — | — |
| `mass-editor` | `mass-center-basis` | Base del baricentro | A | — | — |
| `mass-editor` | `mass-center-x` | X baricentro (mm) | A | A | Sì |
| `mass-editor` | `mass-center-y` | Y baricentro (mm) | A | B | Sì |
| `mass-editor` | `mass-center-z` | Z baricentro (mm) | A | C | Sì |
| `mass-editor` | `mass-center-uncertainty-x` | Incertezza X (mm) | A | D | Sì |
| `mass-editor` | `mass-center-uncertainty-y` | Incertezza Y (mm) | A | E | Sì |
| `mass-editor` | `mass-center-uncertainty-z` | Incertezza Z (mm) | A | F | Sì |
| `mass-editor` | `mass-center-source` | Fonte del baricentro | A | — | — |
| `mass-editor` | `mass.materialDetails` | Materiale e volume fisico | A | — | — |
| `mass-editor` | `mass-material` | Materiale | A | — | — |
| `mass-editor` | `mass-density` | Densità (g/cm³) | A | — | — |
| `mass-editor` | `mass-density-uncertainty` | Incertezza densità (g/cm³) | A | — | — |
| `mass-editor` | `mass-material-source` | Fonte della densità | A | — | — |
| `mass-editor` | `mass-volume` | Volume fisico (mm³) | A | — | — |
| `mass-editor` | `mass-volume-uncertainty` | Incertezza volume (mm³) | A | — | — |
| `mass-editor` | `mass-volume-source` | Fonte del volume fisico | A | — | — |
| `mass-editor` | `mass-physical-volume` | Il volume è un dato fisico qualificato | A | — | — |
| `mass-editor` | `cancel-mass-edit` | Annulla | A | — | — |
| `mass-editor` | `apply-mass-edit` | Applica dati | A | — | — |

### Ciclista

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-rider` | `rider-profile-height_mm` | Altezza | P | A | Sì |
| `panel-rider` | `rider-profile-inseam_mm` | Cavallo | P | B | Sì |
| `panel-rider` | `rider-profile-torso_mm` | Tronco | P | C | Sì |
| `panel-rider` | `rider-profile-arm_mm` | Braccio | P | D | Sì |
| `panel-rider` | `rider-profile-foot_mm` | Piede | P | E | Sì |
| `panel-rider` | `rider-profile-provenance` | Chi ha preso le misure | A | — | — |
| `panel-rider` | `rider-profile-posture` | Preferenza di postura dichiarata | A | — | — |
| `panel-rider` | `rider-profile-revert` | Annulla modifiche | A | — | — |
| `panel-rider` | `rider-profile-save` | Salva profilo | A | — | — |
| `panel-rider` | `fit-rider-direct` | Avatar: rilievo articolare | A | — | — |
| `panel-rider` | `open-fit` | Fit assistito | P | — | — |
| `panel-rider` | `drive.leftFoot` | Piede sinistro | A | — | — |
| `panel-rider` | `shoe-left-mounting` | Contatto scarpa sinistra | A | — | — |
| `panel-rider` | `shoe-left-length_mm` | Lunghezza scarpa (mm) | A | F | Sì |
| `panel-rider` | `shoe-left-width_mm` | Larghezza scarpa (mm) | A | G | Sì |
| `panel-rider` | `shoe-left-reference` | Riferimento misura | A | — | — |
| `panel-rider` | `shoe-left-fore_aft_mm` | Distanza asse–punta (mm) | A | H | Sì |
| `panel-rider` | `drive.shoeEnvelope` | Posa e ingombro | A | — | — |
| `panel-rider` | `shoe-left-height_mm` | Altezza ingombro scarpa (mm) | A | I | Sì |
| `panel-rider` | `shoe-left-lateral_offset_mm` | Offset verso l’esterno (mm) | A | J | Sì |
| `panel-rider` | `shoe-left-pitch_deg` | Inclinazione punta verso l’alto (°) | A | K | Sì |
| `panel-rider` | `shoe-left-yaw_deg` | Rotazione punta verso l’esterno (°) | A | L | Sì |
| `panel-rider` | `shoe-left-cleat_length_mm` | Lunghezza tacchetta (mm) | A | M | Sì |
| `panel-rider` | `shoe-left-cleat_width_mm` | Larghezza tacchetta (mm) | A | N | Sì |
| `panel-rider` | `shoe-left-cleat_stack_mm` | Spessore tacchetta (mm) | A | O | Sì |
| `panel-rider` | `drive.rightFoot` | Piede destro | A | — | — |
| `panel-rider` | `shoe-right-mounting` | Contatto scarpa destra | A | — | — |
| `panel-rider` | `shoe-right-length_mm` | Lunghezza scarpa (mm) | A | P | Sì |
| `panel-rider` | `shoe-right-width_mm` | Larghezza scarpa (mm) | A | Q | Sì |
| `panel-rider` | `shoe-right-reference` | Riferimento misura | A | — | — |
| `panel-rider` | `shoe-right-fore_aft_mm` | Distanza asse–punta (mm) | A | R | Sì |
| `panel-rider` | `shoe-right-height_mm` | Altezza ingombro scarpa (mm) | A | S | Sì |
| `panel-rider` | `shoe-right-lateral_offset_mm` | Offset verso l’esterno (mm) | A | T | Sì |
| `panel-rider` | `shoe-right-pitch_deg` | Inclinazione punta verso l’alto (°) | A | U | Sì |
| `panel-rider` | `shoe-right-yaw_deg` | Rotazione punta verso l’esterno (°) | A | V | Sì |
| `panel-rider` | `shoe-right-cleat_length_mm` | Lunghezza tacchetta (mm) | A | W | Sì |
| `panel-rider` | `shoe-right-cleat_width_mm` | Larghezza tacchetta (mm) | A | X | Sì |
| `panel-rider` | `shoe-right-cleat_stack_mm` | Spessore tacchetta (mm) | A | Y | Sì |
| `panel-rider` | `rider-mass-enable` | Attiva analisi masse | A | — | — |
| `panel-rider` | `rider-mass-item` | Voce del ciclista | A | — | — |
| `panel-rider` | `rider-mass-add` | Aggiungi massa del ciclista | A | — | — |
| `panel-rider` | `rider-mass-edit` | Modifica dati | A | — | — |
| `panel-rider` | `rider-mass-remove` | Rimuovi elemento | A | — | — |
| `rider-dialog` | `rider-phase` | Fase pedivella destra | P | — | — |
| `rider-dialog` | `rider-torso` | Inclinazione busto | P | — | — |
| `rider-dialog` | `rider.body` | Avatar · centri articolari (non misure del fit) | A | — | — |
| `rider-dialog` | `rider.input` | Anca–ginocchio (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Ginocchio–caviglia (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Anca–spalla (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Spalla–gomito (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Gomito–presa (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Anca X dalla sella (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Anca Z dalla sella (mm) | A | — | — |
| `rider-dialog` | `rider.foot` | Piedi e variazione durante il giro | A | — | — |
| `rider-dialog` | `rider.input` | Caviglia dal tallone (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Caviglia dalla suola (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Lunghezza senza scarpa montata (mm) | A | — | — |
| `rider-dialog` | `rider.input` | Tallone–pedale senza scarpa (mm) | A | — | — |
| `rider-dialog` | `rider-variable-pitch` | Varia l’inclinazione del piede | A | — | — |
| `rider-dialog` | `rider.input` | Fase A (°) | A | — | — |
| `rider-dialog` | `rider.input` | Inclinazione A (°) | A | — | — |
| `rider-dialog` | `rider.input` | Fase B (°) | A | — | — |
| `rider-dialog` | `rider.input` | Inclinazione B (°) | A | — | — |
| `rider-dialog` | `rider-play` | Riproduci un giro | P | — | — |
| `rider-dialog` | `rider-cycle-export` | Scarica giro JSON | A | — | — |
| `rider-dialog` | `rider.gif` | GIF della pedalata | A | — | — |
| `rider-dialog` | `rider-gif-frames` | Fotogrammi | A | — | — |
| `rider-dialog` | `rider-gif-width` | Larghezza (px) | A | — | — |
| `rider-dialog` | `rider-gif-delay` | Intervallo (ms) | A | — | — |
| `rider-dialog` | `rider-gif-repeat` | Ripeti il giro | A | — | — |
| `rider-dialog` | `rider-gif-download` | Scarica GIF | A | — | — |
| `rider-dialog` | `rider-close` | Chiudi | A | — | — |
| `rider-dialog` | `rider-remove` | Rimuovi impostazioni | A | — | — |
| `rider-dialog` | `rider-download` | Scarica studio | A | — | — |
| `rider-dialog` | `rider-save` | Salva nel progetto | P | — | — |
| `fit-dialog` | `fit-target` | Quota da confrontare | A | — | — |
| `fit-dialog` | `fit-calculate` | Confronta quota | A | — | — |
| `fit-dialog` | `fit.custom` | Schema e formule personalizzate | A | — | — |
| `fit-dialog` | `fit-file` | Apri schema JSON | A | — | — |
| `fit-dialog` | `fit-export` | Scarica schema | A | — | — |
| `fit-dialog` | `fit-reset` | Usa schema iniziale | A | — | — |
| `fit-dialog` | `fit.origins` | Origine delle quote del manichino | A | — | — |
| `fit-dialog` | `fit-close` | Chiudi | A | — | — |
| `fit-dialog` | `fit-apply` | Applica quota | A | — | — |

### Progetto

| Origine | Controllo | Etichetta / funzione | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| `panel-project` | `field-name` | Nome del progetto | P | — | — |
| `panel-project` | `project-checks-title` | Controlli da rivedere | A | — | — |
| `panel-project` | `open-component-library` | Libreria parti | P | — | — |
| `panel-project` | `open-frame-appearance` | Colori e decal | A | — | — |
| `panel-project` | `open-project-templates` | Template riutilizzabili | A | — | — |
| `panel-project` | `open-project-archive` | Archivio progetti | P | — | — |
| `panel-project` | `open-encrypted-share` | Condivisione cifrata | A | — | — |
| `panel-project` | `open-frame-evidence` | Fonti delle quote | P | — | — |
| `component-library` | `vendor.title` | Riferimenti commerciali · sola lettura | A | — | — |
| `component-library` | `vendor-search` | Cerca marca o modello | A | — | — |
| `component-library` | `vendor.filters` | Filtra per interfaccia e quota | A | — | — |
| `component-library` | `vendor-interface` | Interfaccia dichiarata | A | — | — |
| `component-library` | `vendor-dimension` | Quota dichiarata | A | — | — |
| `component-library` | `vendor-min` | Minimo | A | — | — |
| `component-library` | `vendor-max` | Massimo | A | — | — |
| `component-library` | `vendor-retry` | Riprova dal servizio locale | A | — | — |
| `component-library` | `library-export-original` | Esporta copia originale | A | — | — |
| `component-library` | `library-load` | Riprova a caricare la libreria | A | — | — |
| `component-library` | `library-family` | Famiglia | A | — | — |
| `component-library` | `library-slot` | Destinazione | A | — | — |
| `component-library` | `library-search` | Cerca per nome | A | — | — |
| `component-library` | `library-preset` | Parte della libreria | A | — | — |
| `component-library` | `library-preview` | Verifica applicazione | A | — | — |
| `component-library` | `library.parameters` | Quote e dati della parte | A | — | — |
| `component-library` | `library-confirm` | Applica al progetto | A | — | — |
| `component-library` | `library.saveCurrent` | Salva parte attuale | A | — | — |
| `component-library` | `library-save-name` | Nome della parte | A | — | — |
| `component-library` | `library-save-id` | Codice parte | A | — | — |
| `component-library` | `library-save-revision` | Revisione | A | — | — |
| `component-library` | `library-save` | Salva nella libreria | A | — | — |
| `component-library` | `library.transfer` | Importa o esporta libreria | A | — | — |
| `component-library` | `library-file` | library-file | A | — | — |
| `component-library` | `library-import` | Importa libreria JSON | A | — | — |
| `component-library` | `library-export` | Esporta libreria JSON | A | — | — |
| `component-library` | `close-component-library` | Chiudi | A | — | — |
| `frame-evidence-dialog` | `frame-evidence-field` | Quota | A | — | — |
| `frame-evidence-dialog` | `frame-evidence-basis` | Provenienza | A | — | — |
| `frame-evidence-dialog` | `frame-evidence-reference` | Riferimento della fonte | A | — | — |
| `frame-evidence-dialog` | `frame-evidence-note` | Nota | A | — | — |
| `frame-evidence-dialog` | `frame-evidence-cancel` | Annulla | A | — | — |
| `frame-evidence-dialog` | `frame-evidence-save` | Salva fonti | A | — | — |
| `encrypted-share-dialog` | `share-export` | Scarica copia cifrata | A | — | — |
| `encrypted-share-dialog` | `share-export-key` | Chiave da inviare separatamente | A | — | — |
| `encrypted-share-dialog` | `sharedArchive.title` | Archivio condiviso | A | — | — |
| `encrypted-share-dialog` | `shared-archive-token` | Token dell’archivio | A | — | — |
| `encrypted-share-dialog` | `shared-archive-query` | Cerca per titolo | A | — | — |
| `encrypted-share-dialog` | `shared-archive-search` | Cerca | A | — | — |
| `encrypted-share-dialog` | `shared-archive-results` | Copie trovate | A | — | — |
| `encrypted-share-dialog` | `shared-archive-key` | Chiave ricevuta separatamente | A | — | — |
| `encrypted-share-dialog` | `shared-archive-open` | Apri copia selezionata | A | — | — |
| `encrypted-share-dialog` | `share-file` | File cifrato | A | — | — |
| `encrypted-share-dialog` | `share-import-key` | Chiave ricevuta separatamente | A | — | — |
| `encrypted-share-dialog` | `share-import` | Apri copia cifrata | A | — | — |
| `encrypted-share-dialog` | `share-close` | Chiudi | A | — | — |
| `project-archive-dialog` | `archive-save` | Archivia revisione corrente | A | — | — |
| `project-archive-dialog` | `archive-query` | Cerca per nome | A | — | — |
| `project-archive-dialog` | `archive.search` | Cerca | A | — | — |
| `project-archive-dialog` | `archive-more` | Mostra altre revisioni | A | — | — |
| `project-archive-dialog` | `publicArchive.title` | Archivio pubblico | A | — | — |
| `project-archive-dialog` | `archive-public-query` | Cerca per titolo | A | — | — |
| `project-archive-dialog` | `archive-public-search` | Cerca | A | — | — |
| `project-archive-dialog` | `archive-public-results` | Progetti trovati | A | — | — |
| `project-archive-dialog` | `archive-public-open` | Apri progetto selezionato | A | — | — |
| `project-archive-dialog` | `publicManage.title` | Gestione del proprietario | A | — | — |
| `project-archive-dialog` | `archive-public-owner` | Token proprietario | A | — | — |
| `project-archive-dialog` | `archive-public-title` | Titolo pubblico | A | — | — |
| `project-archive-dialog` | `archive-public-review` | Rivedi progetto corrente | A | — | — |
| `project-archive-dialog` | `archive-public-document` | Contenuto completo da pubblicare | A | — | — |
| `project-archive-dialog` | `archive-public-reviewed` | Ho controllato il contenuto completo | A | — | — |
| `project-archive-dialog` | `archive-public-confirm` | Digita PUBLIC per confermare la pubblicazione in chiaro | A | — | — |
| `project-archive-dialog` | `archive-public-publish` | Pubblica progetto | A | — | — |
| `project-archive-dialog` | `archive-public-url` | Indirizzo pubblico | A | — | — |
| `project-archive-dialog` | `archive-public-unpublish` | Rimuovi progetto pubblico selezionato | A | — | — |
| `project-archive-dialog` | `archive-close` | Chiudi | A | — | — |
| `project-templates-dialog` | `template-file` | Apri un template JSON | A | — | — |
| `project-templates-dialog` | `template.create` | Crea un template dal progetto | A | — | — |
| `project-templates-dialog` | `template-kind` | Che cosa vuoi salvare? | A | — | — |
| `project-templates-dialog` | `template-save` | Scarica template | A | — | — |
| `project-templates-dialog` | `template-cancel` | Chiudi | A | — | — |
| `project-templates-dialog` | `template-apply` | Applica template | A | — | — |
| `appearance-dialog` | `appearance-base-on` | Colore base telaio | A | — | — |
| `appearance-dialog` | `appearance-base` | Colore base | A | — | — |
| `appearance-dialog` | `appearance.partColours` | Colori per parte | A | — | — |
| `appearance-dialog` | `appearance.top_tube` | Orizzontale | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Orizzontale | A | — | — |
| `appearance-dialog` | `appearance.down_tube` | Obliquo | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Obliquo | A | — | — |
| `appearance-dialog` | `appearance.seat_tube` | Piantone | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Piantone | A | — | — |
| `appearance-dialog` | `appearance.head_tube` | Sterzo | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Sterzo | A | — | — |
| `appearance-dialog` | `appearance.seat_stays` | Foderi alti | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Foderi alti | A | — | — |
| `appearance-dialog` | `appearance.chain_stays` | Foderi bassi | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Foderi bassi | A | — | — |
| `appearance-dialog` | `appearance.bb_shell` | Movimento | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Movimento | A | — | — |
| `appearance-dialog` | `appearance.fork` | Forcella | A | — | — |
| `appearance-dialog` | `appearance.partColour` | Colore Forcella | A | — | — |
| `appearance-dialog` | `appearance.marks` | Scritte e loghi | A | — | — |
| `appearance-dialog` | `appearance-add-text` | Aggiungi scritta | A | — | — |
| `appearance-dialog` | `appearance-import` | Importa logo JSON | A | — | — |
| `appearance-dialog` | `appearance-cancel` | Annulla | A | — | — |
| `appearance-dialog` | `appearance-apply` | Applica livrea | A | — | — |
| `panel-project` | `data-review-check` | Vai al controllo segnalato | A | — | — |
| `appearance-dialog` | `appearance.decalText` | Testo decal | A | — | — |
| `appearance-dialog` | `appearance.tube` | Tubo | A | — | — |
| `appearance-dialog` | `appearance.decalColour` | Colore decal | A | — | — |
| `appearance-dialog` | `appearance.station_pct` | Posizione sul tubo (%) | A | — | — |
| `appearance-dialog` | `appearance.size_mm` | Dimensione (mm) | A | — | — |
| `appearance-dialog` | `appearance.rotation` | Rotazione e scostamento | A | — | — |
| `appearance-dialog` | `appearance.offset_mm` | Scostamento trasversale (mm) | A | — | — |
| `appearance-dialog` | `appearance.rotation_deg` | Rotazione aggiuntiva (°) | A | — | — |
| `appearance-dialog` | `appearance.remove` | Rimuovi decal | A | — | — |
| `comparison-dialog` | `comparison-mode` | Riferimento | A | — | — |
| `comparison-dialog` | `comparison-capture` | Fissa revisione corrente | A | — | — |
| `comparison-dialog` | `comparison-clear-reference` | Rimuovi revisione | A | — | — |
| `comparison-dialog` | `comparison.sessionHistory` | Cronologia della sessione | A | — | — |
| `comparison-dialog` | `comparison-history-index` | Modifica precedente | A | — | — |
| `comparison-dialog` | `comparison-use-history` | Usa come riferimento | A | — | — |
| `comparison-dialog` | `comparison.revisionOptions` | Apri un progetto o cambia allineamento | A | — | — |
| `comparison-dialog` | `comparison-json` | Progetto JSON di riferimento | A | — | — |
| `comparison-dialog` | `comparison-anchor` | Punto di allineamento | A | — | — |
| `comparison-dialog` | `comparison-image` | Foto locale (JPG, PNG o WebP) | A | — | — |
| `comparison-dialog` | `comparison.calibrateWith` | Allinea con due punti | A | — | — |
| `comparison-dialog` | `comparison-pick-point` | Punto da posizionare | A | — | — |
| `comparison-dialog` | `A · X (px)` | A · X (px) | A | — | — |
| `comparison-dialog` | `A · Y (px)` | A · Y (px) | A | — | — |
| `comparison-dialog` | `comparison-target-a` | Corrispondenza di A | A | — | — |
| `comparison-dialog` | `A · X (mm)` | A · X (mm) | A | — | — |
| `comparison-dialog` | `A · Z (mm)` | A · Z (mm) | A | — | — |
| `comparison-dialog` | `B · X (px)` | B · X (px) | A | — | — |
| `comparison-dialog` | `B · Y (px)` | B · Y (px) | A | — | — |
| `comparison-dialog` | `comparison-target-b` | Corrispondenza di B | A | — | — |
| `comparison-dialog` | `B · X (mm)` | B · X (mm) | A | — | — |
| `comparison-dialog` | `B · Z (mm)` | B · Z (mm) | A | — | — |
| `comparison-dialog` | `comparison-calibrate` | Applica calibrazione | A | — | — |
| `comparison-dialog` | `comparison.templates` | Template di calibrazione | A | — | — |
| `comparison-dialog` | `comparison-photo-template-file` | Apri template di calibrazione | A | — | — |
| `comparison-dialog` | `comparison-photo-template-save` | Scarica template di calibrazione | A | — | — |
| `comparison-dialog` | `comparison-clear-photo` | Rimuovi foto | A | — | — |
| `comparison-dialog` | `comparison-opacity` | Opacità riferimento | A | — | — |
| `comparison-dialog` | `comparison.deltas` | Quote a confronto | A | — | — |
| `comparison-dialog` | `comparison-delta-download` | Scarica differenze CSV | A | — | — |
| `comparison-dialog` | `comparison.evidence` | Fonti a confronto | A | — | — |
| `comparison-dialog` | `comparison.morph` | Morph in GIF | A | — | — |
| `comparison-dialog` | `morph-frames` | Fotogrammi | A | — | — |
| `comparison-dialog` | `morph-width` | Larghezza (px) | A | — | — |
| `comparison-dialog` | `morph-delay` | Intervallo (ms) | A | — | — |
| `comparison-dialog` | `morph-alignment` | Allineamento del GIF | A | — | — |
| `comparison-dialog` | `morph-repeat` | Ripeti in ciclo | A | — | — |
| `comparison-dialog` | `morph-boomerang` | Torna al riferimento | A | — | — |
| `comparison-dialog` | `morph-download` | Scarica morph GIF | A | — | — |
| `comparison-dialog` | `comparison-close` | Chiudi | A | — | — |
| `comparison-dialog` | `comparison-download` | Scarica confronto SVG | A | — | — |

### Controlli generati su richiesta e comandi condivisi

Queste famiglie si materializzano quando esiste la relativa istanza. Ogni voce in una cella eredita destinazione, priorità e presenza della sua riga.

| Scheda | Istanza | Controlli | Priorità | Lettera | Nello schema |
|---|---|---|:---:|:---:|:---:|
| Foderi verticali e orizzontali | Fodero attivo, entrambi i lati | Diametro, parete, offset X/Y/Z per ciascuna estremità, collegamento al forcellino; per piega frazione, scostamento laterale, scostamento in pianta, raggio, aggiunta e rimozione | A | — | — |
| Tubi e costruzione | Ogni stazione e piega | Posizione sul grezzo, larghezza o diametro, altezza, parete, raggio angolo; posizione sulla corda, scostamento e raggio per piega; rimuovi elemento | A | — | — |
| Borracce e accessori | Ogni attacco, guida e percorso già montato | Scegli ID, modifica, rimuovi; per ogni punto libero del percorso posizione X/Y/Z, aggiunta e rimozione | A | — | — |
| Masse e carichi | Ogni vertice della borsa personalizzata | Coordinate X/Z, aggiungi vertice, rimuovi vertice | A | — | — |
| Ciclista | Fit, secondo lo schema e il bersaglio scelti | Altezza BB–sella, sella X/Z, centro manubrio X/Z, mani X/Z, lunghezza pedivella. Il rilievo articolare espone una misura per ogni input della formula, inclusa la misura sorgente delle stime. Un protocollo importato definisce i propri campi per ID | A | — | — |
| Tubi e costruzione | Distinta lavorazioni | Selezione di ciascun elemento disponibile nell’esportazione della distinta e dei disegni costruttivi | A | — | — |
| Progetto | Confronto aperto da una revisione di archivio | Revisione di riferimento, selettore di allineamento, modalità e opacità di confronto, impostazioni di animazione e relativi download come nell’editor confronto della tavola | A | — | — |
| Progetto | Risultato di archivio, fonte o preset personale | Apri, scarica, confronta o rimuovi la revisione selezionata, seleziona il risultato di catalogo, rivedi e conferma il preset | A | — | — |
| Pedivelle e trasmissione | Corona o pignone attivo in **Corone e pacco pignoni** | Denti, marcia attiva, aggiunta/rimozione; linea catena, spessore e diametro esterno; per corona abilita teste viti, numero, BCD, diametro testa, sporgenza interna e fase | A | — | — |
| Tutte | Scheda aperta | Intestazione per chiudere/spostare, icona per richiamare, selettore delle schede aperte a larghezza stretta | P | — | — |
| Progetto | Comandi condivisi della barra | Annulla, ripeti, vai al disegno, blocca telaio, vai al campo da correggere, ripristina quote valide | P | — | — |

Il pulsante **Vai a un’attività** e gli editor di tavola, confronto, preferenze, file e generazione esterni alle dieci palette conservano il proprio ingresso. Il loro stato non appartiene a una scheda componente.

## Responsabilità dei moduli integrati

Tutti i moduli elencati hanno come radice `src/bikecraft/studio_assets/panels/`. Ogni famiglia dispone dei propri moduli, di uno smoke e di un frammento di catalogo con le sei traduzioni. La scheda Dimensioni primarie resta assegnata alle fondamenta.

| Thread | Schede e moduli esclusivi | Frammento e smoke esclusivi |
|---|---|---|
| Telaio e costruzione | Topologia e telai speciali `topology.js`, Tubi e costruzione `tubes.js`, Foderi verticali `seat-stays.js`, Foderi orizzontali `chain-stays.js` | `frame-messages.js`, `scripts/studio_frame_panels_smoke.cjs` |
| Componenti montati | Ruote `wheels.js`, Freni `brakes.js`, Pedivelle e trasmissione `drivetrain.js`, Sella `saddle.js`, Reggisella `seatpost.js`, Forcella `fork.js`, Serie sterzo `headset.js`, Attacco `stem.js`. Manubrio mantiene il modulo `handlebar.js` | `mounted-messages.js`, `scripts/studio_mounted_panels_smoke.cjs` |
| Equipaggiamento e progetto | Borracce e accessori (inclusi borse e cavi) `accessories.js`, Masse e carichi `loads.js`, Ciclista `rider.js`, Progetto e libreria `project.js` | `equipment-messages.js`, `scripts/studio_equipment_panels_smoke.cjs` |

L’integratore registra i moduli in `panels/index.js` e in `src/bikecraft/studio.py`, collega i frammenti in `panels/catalogs.js` e riallinea inventario e smoke condivisi. Le modifiche comuni a `studio.js`, `index.html`, `studio.css` o al renderer necessarie per i nuovi ingressi passano anch’esse dall’integratore.
