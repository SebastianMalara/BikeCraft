# UX di BikeCraft Studio

This specification records the retired JavaScript Studio. For current
Studio behavior, see the [egui app guide](../../apps/bikecraft-egui/README.md)
and [Online release instructions](../deploy/online.md).

Specifica di lavoro, aggiornata il 10 novembre 2026. Lo Studio deve permettere di scegliere un componente nell'assieme, capire quali quote e riferimenti lo governano, controllare il risultato nella vista adatta e ritrovare la stessa revisione negli export. La prima prova usa le ruote generiche dell'Albarda Custom M.

## Punto di partenza

**Disponibile nella baseline:** apertura e salvataggio JSON, importazione CSV, viste laterale e pianta del carro, quote e blocchi, ruote e avantreno generico, selezione di componenti e generazione 3D di studio. Le capacità esatte dipendono dal documento aperto; ruote e avantreno generici sono assunzioni, non componenti certificati. Markup · Interazioni · [Disegno](../../src/bikecraft/drawing.py)

**Obiettivo, non stato già consegnato:** le sezioni da «Area di lavoro» in poi descrivono il comportamento desiderato e i lotti futuri; non attestano che ogni vista, layer, selezione o analisi sia già disponibile. L'aggiornamento dell'ispettore descritto nella SOP seguente è il lavoro in corso e va verificato nel PR che lo implementa.

Studio should share selection across views, adapt layers to the task, and align comparisons to declared geometry references.

## SOP obbligatoria per ogni modifica di Studio

Applicare questa procedura a ogni nuova funzione o modifica di interazione. Nel PR indicare la prova eseguita e il risultato; una voce non pertinente richiede una breve motivazione. Una funzione futura non va presentata come disponibile. Per le scelte di disclosure: [NN/g, Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/); per semantica e tastiera: [W3C Disclosure](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/) e [W3C Accordion](https://www.w3.org/WAI/ARIA/apg/patterns/accordion/).

1. **Definire il compito.** Nel PR scrivere utente, risultato, punto di ingresso, percorso principale e condizione di completamento; indicare unità, assunzioni, limiti e dipendenze quando incidono sulla decisione.
2. **Classificare i controlli.** Mettere in primo piano ciò che serve al percorso principale; raccogliere i dettagli rari sotto un'etichetta specifica e riconoscibile. Usare la barra componenti e una scheda nel formato adatto al contenuto: alto compatto (351 CSS px iniziali su desktop) per le schede brevi oppure orizzontale (viewport ≥ 900 CSS px) per le schede con griglie o gruppi paralleli. In entrambi i formati la scheda galleggia sopra il disegno. Su telefono si apre come foglio in basso. Le nuove schede abbinano etichette e quote dello schema e mostrano al massimo dieci campi primari per variante. Le altre misure si aprono in Avanzate. Non aggiungere un controllo senza decidere gruppo, priorità e stato iniziale.
3. **Collegare selezione e contesto.** Selezionare un elemento deve rivelare il gruppo pertinente e identificare il componente; prevedere un percorso equivalente da elenco o controllo accessibile. Conservare dati inseriti, selezione e contesto quando si aprono o chiudono gruppi. Per i collegamenti tra disegno e ispettore, ripristinare il focus sull’ultimo campo utilizzabile. Dopo una validazione fallita, offrire un collegamento al campo anche a gruppo chiuso.
4. **Rendere visibili stato e recupero.** Stato del progetto, calcolo, errori e azioni necessarie restano raggiungibili anche con gruppi chiusi. Se un errore riguarda un campo nascosto, mostrare il gruppo interessato, aprirlo o fornire un collegamento che lo apra e porti al campo; non bloccare salvataggio o generazione con un errore invisibile. Conservare i valori validi e offrire una correzione chiara.
5. **Usare controlli accessibili.** Per disclosure usare elementi nativi appropriati o pulsanti con nome e `aria-expanded` coerente; se si usa il pattern accordion, seguire heading e `aria-controls` del W3C. `Enter` e `Spazio` attivano il controllo; `Tab` raggiunge solo contenuti visibili e il focus resta visibile e sensato dopo apertura, chiusura e selezione. Gli stati non dipendono solo dal colore.
6. **Verificare e documentare.** Provare il percorso principale, errore e recupero, tastiera, viewport largo e stretto, zoom 200%, mantenimento dello stato e salvataggio/riapertura quando pertinenti. Allegare test, passi e risultato, più screenshot quando il layout cambia; segnalare ciò che non è stato verificato. Aggiornare questa specifica se cambia il contratto UX.

### Matrice di accettazione del lavoro in corso

| Scenario | Prova e risultato atteso |
|---|---|
| Primo accesso | Identificare le categorie per compito dai launcher; nessun pannello è aperto e il disegno è libero. I controlli principali sono reperibili aprendo una sola categoria, senza aprire dettagli avanzati. |
| Apertura e chiusura | Espandere e richiudere un gruppo con mouse e con `Enter`/`Spazio`; nome e stato accessibile concordano e i valori immessi restano invariati. |
| Selezione contestuale | Selezionare un componente dal disegno e dal controllo equivalente; il gruppo pertinente si apre e identifica la selezione senza perdere il contesto. |
| Errore in un gruppo chiuso | Causare un errore di validazione, chiudere il gruppo e riprovare: stato ed errore restano visibili e il campo è raggiungibile per la correzione. |
| Accessibilità e layout | Completare il percorso principale solo con tastiera; a 1366 × 768 e 390 × 844 CSS px e al 200% di zoom controlli, stato e recupero sono raggiungibili senza scorrimento orizzontale della pagina. |
| Persistenza e regressioni | Modificare una quota, aprire/chiudere gruppi, salvare e riaprire: le quote persistono; apertura/chiusura non modifica la geometria. Verificare che la vista usi l'ultima risposta valida. |


### Barra componenti e schede indipendenti

Il **?** nella barra del progetto apre la guida nella lingua attiva, in una nuova
scheda. Il progetto e le modifiche in corso restano nella scheda di Studio.
Il link espone il nome della guida quando riceve il focus e ha un bersaglio
di 44 × 44 CSS px sul telefono. Le due edizioni servono gli stessi file.

La barra sopra il disegno contiene 18 icone con nome accessibile suddivise in quattro famiglie. Da 1366 CSS px ogni icona ha una didascalia sotto il simbolo. Il nome completo è disponibile anche quando la didascalia è abbreviata. Alle larghezze inferiori appare al passaggio del puntatore e al focus da tastiera. Below 761 CSS px, where touch has neither hover nor captions, the strip adds a labelled native chooser, "Open a panel…", that lists the 18 panels by family and opens the chosen one with the focus on its header. La sessione conserva le schede aperte, l’ordine e le posizioni; un nuovo progetto aggiorna i controlli. Il primo accesso lascia libero il disegno. La barra conserva cronologia, blocco telaio e recupero. A 540 CSS px o meno il disegno precede i comandi della vista. Aprire Ciclista dalla barra lascia la scheda sul profilo corporeo. Il comando Ciclista nelle viste porta al controllo della fase di pedalata quando lo studio è disponibile.

**Dimensioni primarie** espone le otto quote del telaio nella modalità iniziale. **Schema** sceglie triangolo, quote di posizione, contatti o carro. Focus e puntatore su un campo richiamano lo schema pertinente ed evidenziano la lettera. **Manubrio** espone la piega piana o da strada. **Attacco**, **Serie sterzo** e **Forcella** hanno schede indipendenti. La selezione sul disegno, il menu delle attività e i collegamenti di recupero aprono la scheda della parte interessata. Ogni disegno usa sagome nominali originali con riempimento chiaro e contorno. Le lettere seguono l’ordine di lettura dei campi nella variante attiva. I testi esplicativi e le coordinate di posa sono in Avanzate. La misura ha nome, lettera e unità. Click, Spazio o Invio sulla lettera rivelano il campo e gli danno il focus anche se è in Avanzate. Quando il disegno principale riporta la stessa quota si evidenzia anche lì, ad esempio BB drop in laterale o larghezza nella pianta cockpit. [Inventario e procedura per estendere le schede](studio-panels.md)

**Topologia e telai speciali** illustra il documento attivo. **Tubi e costruzione** collega le quote di ciascuna stazione al profilo selezionato. Le due schede **Foderi** selezionano il lato prima di aprire l’editor del carro o del ponticello. Cambiare scheda conserva le modifiche in corso.

In **Tubes and construction**, each frame stock picker opens on the assigned
tube's supplier and series. The supplier, series, and filter narrow the available
tubes while keeping the current selection visible. Choosing a code or generic size
uses the existing project edit and stock-length recovery. A source link and edition
status follow the active choice. The two pickers retain independent filters during
panel disclosure and ordinary geometry edits. Native selects and the labelled
search field are reachable in order by keyboard.

**Borracce e accessori** apre gli editor dal disegno principale e dai richiami dello schema. Nella scheda **Masse e carichi** le lettere portano ai risultati di massa complessiva e reazione sulle due ruote. Il valore si aggiorna conservando il focus. **Ciclista** collega profilo corporeo e scarpe ai campi, incluso il riferimento punta o tallone scelto. **Progetto e libreria** raccoglie le operazioni sul documento. Tutte e quattro le schede si aprono anche da Vai a un’attività.

- **Indipendenza.** I launcher sono `summary` di `details` indipendenti. Aprire una scheda conserva quote, posizione e scroll delle altre. L’icona di una scheda aperta la porta davanti. ×, il toggle dell’intestazione ed Esc dalla scheda la chiudono. Le finestre sul desktop si aprono al centro e si sfalsano per esporre le intestazioni di quelle sotto. Il riquadro del disegno mantiene dimensioni e inquadratura.

- **Controlli e stato iniziale.** Il percorso principale parte dal launcher e arriva ai campi. Nell’intestazione si trovano spostamento, Fissa e chiusura. Le maniglie ai bordi raggiungibili con Tab ridimensionano la scheda. La scheda iniziale è libera e centrata. Il ripristino di tutte le schede è un comando secondario nelle Preferenze di Studio.

- **Ordine e focus.** Apertura, click, focus e trascinamento portano davanti la palette interessata. L'apertura tramite un comando contestuale la rende visibile prima di trasferire il focus. Esc chiude solo quella che contiene il focus; una vera modale, un salvataggio in corso e un drag conservano la propria priorità. Alla chiusura il focus torna al launcher o al comando che l'ha aperta. Il disegno mantiene le proprie scorciatoie.
- **Posizione e scroll.** Dimensioni, posizione e fissaggio personalizzati si conservano per scheda nel browser. Esc durante il drag ripristina la posizione precedente. La scheda mantiene una parte dell’intestazione e la chiusura raggiungibili anche se viene spostata al bordo. [Regola di disposizione e scorciatoie](studio-panels.md#finestre-galleggianti)
- **390 px e zoom.** Sotto 761 CSS px rimane visibile una palette per volta, ancorata in basso entro il 64% dell'altezza. Le altre restano aperte nel modello, conservano stato e scroll e si richiamano dal selettore **Palette aperte** o dal dock. Il selettore porta davanti la scelta prima di restituire il focus. Il corpo scorre sotto un'intestazione dimensionata sul contenuto, senza budget fisso di 54 px. Le posizioni desktop sopravvivono al passaggio stretto/largo; nessuno scorrimento orizzontale della pagina.
- **Recupero.** Selezione nel disegno, convalida e collegamenti di recupero rivelano la palette e il campo pertinenti senza chiudere le altre. Trascinare una maniglia del telaio non apre palette.

### Studi di telai speciali in Topologia

**Telai materiali nella 1.0.** Il wizard e la scheda Topologia aprono la stessa maschera per tandem, longtail e le due famiglie cargo anteriori. Quattro quote con lettere aggiornano lo schema e il passo. La conferma apre il telaio nel disegno principale. I dialoghi di studio descritti sotto servono alla cinematica, agli inviluppi e ai precedenti file salvati. [Topologie e limiti](special-frames.md)

La palette **Topologia del telaio** separa i quattro preset del telaio dal gruppo **Studi di telai speciali**: Tandem, Long John · cargo anteriore e Longtail · cargo posteriore. Le voci del gruppo Studi restano distinte dalle nuove schede di applicazione: aprono un dialogo modale che lavora su una copia o su un proprio documento, senza transazioni sul progetto, e alla chiusura restituiscono il focus alla voce di Topologia. Funzionano anche nell’edizione online, in WebAssembly; un host che non dichiara la capacità `study_documents` mostra Tandem e Long John disattivati con il motivo scritto. Un host senza catena CAD (`capabilities.cad` falso) non disegna i comandi di generazione 3D e di export CAD, invece di lasciarli fallire: [BikeCraft online](../deploy/online.md#capacità-dichiarate). [Studio longtail](cargo-longtail.md#studio)

Verifica: `node scripts/studio_longtail_smoke.cjs` (desktop, 390 px, reflow 720 px) e, sul bundle statico, la stessa prova con `--static`.

### Wizard bici

Il wizard si apre solo da **Wizard** nella barra del progetto, accanto a **Nuovo**; il dock raccoglie le 18 schede. È un'azione, non una palette: apre un dialogo modale, non cambia le palette aperte e alla chiusura restituisce il focus a **Wizard**. Passaggi: uso, topologia, misure del ciclista, postura, riepilogo; tandem e cargo long john saltano ciclista e postura. Il progetto aperto cambia solo con **Conferma e crea** dal riepilogo; **Annulla**, Esc e ogni passaggio intermedio non chiamano il motore di calcolo e lasciano documento, cronologia e stato di salvataggio invariati. Contratto, valori e limiti: [Wizard bici](project-wizard.md#wizard-bici-versione-2).

Verifica: `node scripts/studio_bike_wizard_smoke.cjs` con le variabili dello smoke Studio, su 1366 × 768, 390 × 844 e 720 × 500.

For Road, choose a bare frame or the generic starter equipment on the first step.
The header shows the selected use and current step. The content scrolls inside
the dialog and leaves navigation visible. Tab from the selected Road option
reaches the setup choice. Back preserves it and Escape returns focus to Wizard
with the open project intact. The review identifies the equipment and profile
before confirmation. Run `scripts/studio_road_wizard_smoke.cjs` on both editions,
including `--zoom` for real Chrome 200%.

The first Wizard step and Project and library offer **Create a Gravel or touring
variant** for ordinary frames. Tyres and the three touring parts are independent
choices. The preview names the equipment kept or added, shows before and after
dimensions and clears when an option changes. The footer stays visible while
the review scrolls. A successful apply archives the original before recording a
single undoable edit. Escape before apply returns focus to the entry point.

Run `scripts/studio_use_variant_smoke.cjs` on both editions with
`BIKECRAFT_STUDIO_URL`, including `--zoom` for real Chrome 200%.

### Minivelo: valori iniziali e pedali

Nel wizard bici la scelta 406/451 usa geometrie dedicate, disponibili anche in
**Nuovo** e nella procedura guidata v1. La nota accanto alle ruote dichiara le
pedivelle da 170 mm, i pedali da 90 × 90 × 18 mm e il margine iniziale di 50 mm.
Il riepilogo mostra altezza BB e luce minima del giro completo di pedivelle e
pedali; la rotazione libera del pedale attorno al perno è compresa. Non aggiunge
una trasmissione al progetto: **Aggiungi trasmissione** rimane esplicito.
Un default che non supera il controllo non è restituito. Un edit incompatibile
nel wizard v1 conserva progetto e valori validi e permette di correggere le quote.
Le descrizioni e le nuove righe di riepilogo sono nelle sei lingue di Studio.

Prova mirata: `scripts/studio_minivelo_smoke.cjs`, con `--zoom` per Chrome reale
al 200%, oltre allo smoke esistente `scripts/studio_bike_wizard_smoke.cjs`.
[Contratto e quote](project-wizard.md) · [Evidenza](../verification/minivelo-defaults-2026-11-16.md).

### Longtail dal wizard

Nel passo Uso, Longtail espone ruote e piano posteriore; geometria e carico sono
in dettagli chiusi. Indietro conserva le quote; un nuovo wizard riparte dalla
fixture 559/406. Una configurazione che non rispetta la luce ruota-piano lascia
il progetto invariato e riporta al campo interessato. La conferma crea il telaio
con coda, nodi e supporti dichiarati nella vista attiva, senza aprire uno studio
separato. Salva JSON e Apri JSON conservano la stessa configurazione e gli
stessi membri. Le etichette sono disponibili nelle sei lingue di Studio.

Le quote generali e le ruote del progetto ricontrollano la posizione del piano
e la luce minima dopo ogni modifica, anche per le ruote montate di un assieme.
Un errore conserva il progetto e il disegno validi, identifica il campo e offre
**Vai al campo da correggere** e **Ripristina quote valide** anche quando il
pannello viene chiuso. Il messaggio, nelle sei lingue, propone una ruota o uno
pneumatico più piccolo oppure la rigenerazione del longtail con piano più alto.
Una modifica valida allo pneumatico si salva e si riapre con la stessa coda.

Prova mirata: `scripts/studio_longtail_wizard_smoke.cjs` (desktop, 390 px,
720 px; `--zoom` per Chrome reale al 200%), oltre allo smoke dello studio
`scripts/studio_longtail_smoke.cjs`. Il disegno e i membri sono nominali e non
costituiscono una verifica strutturale.

### Cargo anteriori a pianale basso e sopra la ruota

Il wizard e Topologia offrono due famiglie indipendenti, ciascuna con due configurazioni iniziali. Quattro campi con lettere aggiornano lo schema e il passo di lettura. La conferma apre il telaio materiale in laterale. Lo studio storico long-john rimane disponibile per i documenti che lo dichiarano. [Quote e topologie](front-cargo.md)

### Famiglie speciali in Topologia

La stessa definizione del wizard alimenta le schede **Tandem**, **Cargo long john**
e **Longtail**, ciascuna con le quattro varianti. **Applica al progetto** sostituisce
nome e geometria con il preset completo della famiglia; il testo lo dichiara prima
dell'azione e Annulla ripristina il documento precedente. Assiemi e quote bloccate
impediscono la sostituzione. Beam e power unit sono indicati come studi, con il
comando di applicazione disattivato e una spiegazione.

Tandem e i progetti long-john storici mostrano il grafo completo nella vista laterale e conservano
variante e configurazione al salvataggio. I controlli ordinari del telaio di
riferimento sono bloccati; **Apri controlli della famiglia** consente le modifiche,
poi **Applica configurazione al progetto** le riporta nel documento attivo.
[Contratto e limiti](special-frames.md).

### Preset di Topologia

La palette **Topologia del telaio** presenta **Diamante**, **Step-through**, **Mixte** e **Ramificato**, oltre all'editor esistente **Configura topologia** e al rapporto dei collegamenti nominali. Ogni preset applica una sola transazione `project.geometry` contenente soltanto `changes.topology`. Un singolo Annulla ripristina l'intero documento precedente e Ripeti riapplica il risultato; quote, altri riferimenti e componenti restano invariati. Il core registra la provenienza del campo topologia aggiornato.

Un preset identico al progetto mostra **Già applicato**, stato premuto e azione disabilitata, senza chiamare il core né aggiungere una voce alla cronologia. Il confronto riconosce i valori predefiniti normalizzati (flag falsi e liste vuote), ma conserva differenze di diametri, riferimenti e quote. I preset non introducono un piantone materiale nei telai che ne sono privi e non sostituiscono gli studi tandem/cargo/beam/grafo.

I preset non disponibili restano elencati con un motivo visibile: telaio bloccato, topologia senza piantone, ospiti dei foderi dichiarati, accessori/grafiche/pompa/guide su tubi rimossi, borsa con contorno automatico o sezioni personalizzate. Non viene riassegnato implicitamente un ospite. Il pulsante informativo resta consultabile anche se l'azione è disabilitata. Descrizioni e motivi sono nelle sei lingue di Studio; il nome del tubo usa la traduzione di Studio.

Hover sulla scheda e focus tastiera rivelano la descrizione. Il pulsante **Informazioni sul preset…** la mantiene aperta anche con touch; un secondo tocco o Esc la richiude. Il primo Esc sulla descrizione non chiude la palette. Consultare un'informazione non applica nulla. Dopo l'applicazione il focus rimane sul controllo informativo quando l'azione diventa disabilitata.

Verifica mirata: `node scripts/test_topology_presets.cjs`, `pytest tests/test_topology_presets.py` e `node scripts/studio_topology_presets_smoke.cjs` con le stesse variabili URL/browser/artefatti dello smoke Studio. La prova browser usa click e tastiera reali, un edit sentinella prima del preset, un Annulla per il preset e un secondo Annulla per la sentinella; controlla anche zero transazioni sul preset già applicato, blocchi, sei lingue e descrizioni hover/focus/touch. La prova 720 px del runner ampio resta un proxy di reflow: il report distingue questa prova dallo zoom Chrome effettivo al 200%.

### Direzione visiva

Studio usa un aspetto da strumento CAD: il disegno domina e il resto è cornice.

- **Superfici.** Canvas carta fredda `#f5f7fb`, pagina `#eef1f6`, pannelli e campi bianchi, intestazioni dei pannelli in ardesia chiara `#f3f6fb`, cornice dell'app in grafite `#111b2b`. Niente grigi caldi, beige o verde oliva nell'interfaccia; i colori del disegno e dei materiali non cambiano.
- **Accento.** Un solo cobalto (`#2855d9`, hover `#1d41b0`) riservato a selezione, azioni principali e focus. Gli stati attivi hanno anche una forma (barra interna, grassetto), gli avvisi hanno testo e icona oltre al colore: errore in rosso `#a3261b`, cautela in ambra scura `#7a4f00`.
- **Contrasto.** Testo e controlli verificati con rapporti di contrasto calcolati: testo su bianco 17,5:1, testo secondario 7,1:1, testo bianco su accento 6,2:1, accento su bianco 6,2:1, bordo dei campi 3,4:1; il focus è un contorno cobalto di 2 px.
- **Struttura.** Barra superiore compatta, intestazione di progetto con titolo di 20–26 px, barra delle viste a segmenti, barra orizzontale di icone per componente e pannelli con un'unica ombra discreta. I bordi decorativi sono assenti; restano le linee sottili che separano le regioni.
- **Movimento.** Le transizioni dei pulsanti (100 ms) compaiono solo senza `prefers-reduced-motion`.

### Verifica ripetibile

La CI esegue `scripts/studio_ux_smoke.cjs` con Playwright 1.62.1 e Chromium e conserva screenshot e log come artefatti `studio-ux`. Per eseguirlo localmente, avviare `bikecraft studio --port 8773` e, con Playwright disponibile a Node, usare `node scripts/studio_ux_smoke.cjs`. `BIKECRAFT_STUDIO_URL`, `BIKECRAFT_BROWSER_CHANNEL` e `BIKECRAFT_UX_ARTIFACTS` configurano server, browser e cartella di output.

Il runner verifica disclosure da tastiera, selezione contestuale, quote alternative, errori tra sezioni, recupero e JSON. Il viewport da 720 × 500 CSS px è una prova di reflow equivalente allo spazio disponibile a zoom 200% su una finestra 1440 × 1000; non sostituisce una verifica manuale dello zoom browser o con screen reader.

Per includere anche il manicotto Leptos sperimentale nel controllo locale,
usare `scripts/verify-local.sh --with-leptos` (combinabile con
`--browser-first`). Il gate ordinario resta invariato: l'opzione compila il
pilot, completa prima le prove Studio standard, quindi avvia separatamente il
server pilota e verifica tastiera e albero accessibile, lingue, percorso Studio
e ripiego. I log e le schermate sono nella cartella di verifica della revisione;
un build, server o test pilota fallito impedisce il marker `PASSED`. Il confronto
usa colori forzati e testo grande emulati, non dimostra annunci di uno screen
reader né sostituisce la verifica di zoom reale. La funzione rimane opt-in.

### Manicotti del piantone nel pilot Leptos

Nello Studio opt-in Leptos, i due pulsanti esistenti aprono lo stesso editor per
il manicotto scelto; titolo, aiuto e riferimento distinguono sommità del
piantone e centro del movimento. Restano disponibili errore e recupero, lock,
annullamento, cronologia e salvataggio dello Studio. Senza opt-in, o se il
pilot non è disponibile, entrambi usano l'editor standard. Il confronto mirato
verifica tastiera, stato, riapertura e documenti equivalenti a 1366 e 390 CSS px
e con zoom Chrome reale 200%; non è una prova con screen reader.

### Sterzo conico

Nel gruppo **Tubi e costruzione**, le quote base e foro restano in **Sterzo e giunzioni**. Il diametro esterno in sommità è in **Conicità dello sterzo**, inizialmente chiuso. Il campo vuoto ripristina il cilindro e il testo del controllo esplicita il foro costante. La modifica aggiorna il contorno laterale. Un valore incompatibile riapre il dettaglio, evidenzia il campo e conserva il progetto precedente fino alla correzione. La dima distingue i diametri del progetto da quelli di prova. Il percorso di verifica copre tastiera, reflow, errore, recupero, salvataggio e riapertura.

### Quote sui bordi e pretaglio

Nel dialogo **Studio di sgolatura**, la dima rimane l’azione principale. Per le giunzioni allo sterzo, il dettaglio chiuso **Quote per il pretaglio allo sterzo** mostra i diametri locali e l’eventuale riferimento geometrico. Il testo distingue la faccia terminale e spiega quando il riferimento non è disponibile. In **Quote d’officina → Distinta di taglio**, il dettaglio del tubo mostra le distanze sui bordi alto e basso se entrambi i tagli sono utilizzabili.

### Dima con sorgente rastremata

Nel dialogo **Studio di sgolatura** la procedura resta scegliere la giunzione, calcolare la dima e scaricare il formato desiderato. Quando il tubo è rastremato, il risultato mostra diametri e settore conico. I riferimenti di orientamento e la scala sono nel disegno. Le sezioni fuori perimetro mostrano le forme supportate e permettono di scegliere un’altra giunzione.

### Dime del carro

Il selettore delle giunzioni di **Studio di sgolatura** mostra le quattro opzioni del carro in un gruppo dedicato quando il progetto ha un carro dichiarato. Nei progetti senza carro il testo indica come accedere alle dime dei foderi. Il risultato mostra la lunghezza del tratto iniziale studiato. Una dima incompleta rimanda all’attacco e alla prima curva. Dopo il calcolo, **Applica sgolature al modello 3D** mostra anche le quattro selezioni del carro. I progetti senza carro dichiarato non mostrano queste selezioni. **Distinta di taglio** mostra la sgolatura anteriore nel dettaglio del fodero.

Le misure lato forcellino sono un dettaglio secondario di **Modifica carro → Forcellini e riferimenti**. **Superfici d’innesto per le dime** parte chiuso. Lasciare vuoto il diametro disattiva i campi del lato. Se l’ordine dei limiti è invalido, il gruppo si riapre con il messaggio e conserva i valori inseriti. **Studio di sgolatura** offre le estremità lato forcellino con cilindro dichiarato e mostra l’avviso sulla flangia reale. La generazione con tagli rimane disponibile per le giunzioni anteriori supportate. Verificati tastiera, recupero da un errore con gruppo chiuso, salvataggio e riapertura, download, desktop, 390 px e zoom reale al 200%. [Contratto](miter-templates.md#dime-lato-forcellino)

### Variazioni delle quote calcolate

In **Dimensioni primarie**, il dettaglio **Avanzate** mostra le differenze con segno dell’ultima variazione geometrica, nelle sezioni Posizione e Carro e movimento. Mostra soltanto le quote calcolate nella modalità attiva. L’apertura di un progetto azzera le differenze. La lista resta nel dettaglio richiudibile e segue anche Annulla e Ripeti.

In **Carro e forcellini**, il selettore **Parte del carro** mostra l'esito del controllo continuo per il fodero selezionato. Un esito inconcludente indica le due zone del percorso da ispezionare. La selezione di un altro fodero aggiorna l'esito e i relativi intervalli. Il messaggio riguarda il singolo fodero. [Contratto](rear-triangle.md#controllo-continuo-del-singolo-fodero)

Scegliendo un fodero basso, **Ingombri di studio** mostra **Posizione attuale** e **Giro completo** per ogni pedivella. Il dettaglio resta chiuso all'apertura del pannello. Le righe mantengono intervalli e stati distinti per le due analisi. [Contratto](rear-triangle.md#distanze-di-studio)

Nel dettaglio **Quote di studio degli elementi attivi** sotto le griglie, **Ingombro esterno** parte chiuso per la corona e il pignone attivi. Il diametro facoltativo può essere cancellato. Una quota minore del diametro primitivo mantiene il valore modificabile e mostra un errore. **Ingombri di studio** nel carro distingue le righe **diametro esterno** da **circonferenza primitiva**. [Contratto](drivetrain-assembly.md#diametro-esterno-per-la-luce-dal-carro)

**Teste dei bulloni** parte chiuso per la corona attiva. L’interruttore attiva il modello e mostra le quote. Studio spiega da quale faccia parte la sporgenza. Se due teste si toccano, il messaggio mantiene il campo editabile. Il carro mostra il giro completo nel dettaglio **Ingombri di studio**. [Contratto](drivetrain-assembly.md#teste-dei-bulloni-della-corona)

In **Foderi e percorso**, il dettaglio **Flangia al forcellino** parte chiuso e riguarda solo il fodero selezionato. L’angolo si legge con 0° in avanti e +90° in alto. Il diametro vuoto usa l’eventuale cilindro comune. Un errore riapre il dettaglio sul fodero interessato. Nel dialogo di studio il profilo fuori settore mantiene visibile la causa e sospende il download. La distinta espone il motivo nel dettaglio del fodero. [Contratto](miter-templates.md#dime-lato-forcellino)

Il dialogo distingue il superamento dell’angolo dal contatto con un limite laterale. Nel secondo caso indica i limiti Y e l’attacco del fodero da ricontrollare. Il download si riattiva dopo un nuovo calcolo valido. [Contratto](miter-templates.md#dime-lato-forcellino)

Nello stesso dettaglio, **Spessore radiale 3D (mm)** è facoltativo. Se compilato aggiunge il solido di quel settore a **Genera 3D**. Un valore uguale o superiore al raggio riapre il gruppo sul fodero interessato. Lo spessore salvato resta associato a quel fodero. [Contratto](miter-templates.md#dime-lato-forcellino)

Dopo un calcolo valido, **Applica sgolature al modello 3D** propone il taglio lato forcellino se il fodero ha una flangia 3D. Il gruppo parte chiuso. Si possono selezionare entrambi i tagli dello stesso fodero. Per una flangia senza spessore, il dialogo indica dove aggiungere la quota e lascia disponibile l’export della dima. [Contratto](miter-templates.md#dime-lato-forcellino)

### Icone di orientamento

Chi modifica il telaio trova nella testata le azioni sul progetto e sopra il disegno le proiezioni e l’export. Le icone accompagnano le etichette visibili. Il nome accessibile di ciascun pulsante coincide con la sua etichetta. La barra componenti raggruppa le 18 icone in quattro gruppi con nomi accessibili. Alla prima apertura della sessione nessuna categoria è aperta; un pannello aperto mostra nell’intestazione il simbolo × che lo chiude. Le quote avanzate si aprono all’interno della rispettiva categoria. Le azioni di recupero compaiono accanto allo stato o all’ispettore quando servono.

Il runner verifica che le icone siano visibili e i pulsanti si trovino con le loro etichette. Registra schermate dei controlli a 1366 × 768 e 390 × 844 CSS px. Le prove di tastiera, stato, recupero e persistenza seguono la matrice sopra.

### Contratto R1B · Manubrio e pianta cockpit

Nel gruppo **Manubrio**, selezionare **Manubrio** e scegliere Flat o Drop. Le quote inattive sono nascoste e conservate, con unità e convenzioni di misura esplicite per le attive. Il cambio di tipo modifica la rappresentazione e mantiene la selezione. La pianta cockpit è disponibile con un avantreno montato, anche per il flat; aprire un progetto senza avantreno ripristina la vista laterale. Selezionare un elemento nella pianta rivela il relativo ispettore. La nuova funzione usa gli stessi stati di errore, recupero e salvataggio delle quote esistenti.

### Contratto R2 · Sella e reggisella

Le schede **Reggisella** e **Sella** consentono di aggiungere l’assieme generico e sono raggiungibili anche selezionando la parte nel disegno. Esposizione, arretramento e posizione/inclinazione sono primari; dimensioni e inserimento sono in dettagli chiusi. Corsa e compressione sono visibili solo per il telescopico. La scocca sagomata e i rail schematici rendono riconoscibile la sella senza introdurre altri controlli. Le quote derivate dichiarano il riferimento superiore della sezione centrale, nelle coordinate del telaio. Profondità non fornita significa **sconosciuta**.

Il cambio a rigido salva corsa/compressione nulle; tornando al telescopico nella stessa sessione si recuperano gli ultimi valori validi. La spiegazione è visibile accanto al tipo. Questa memoria temporanea si azzera quando si apre un altro documento; non viene salvata nel JSON del rigido. Un errore in un dettaglio nascosto riapre il percorso per correggerlo e il comando di ripristino conserva l’ultima geometria valida.

Prove eseguite: inserimento, inclinazione negativa, compressione completa, cache del cambio tipo, JSON e riapertura, tastiera, desktop/390 px/reflow, errore e recupero, modifica offline senza richieste HTTP. Zoom reale al 200% e screen reader restano non verificati.

### Contratto CORE-03 · Calcolo locale e recupero

Il cambio di motore conserva gruppi, campi e viste. Il caricamento del motore è annunciato nello stato del progetto; in caso di errore l’azione **Riprova** resta raggiungibile con tastiera e in una finestra stretta. L’ultima geometria valida e le modifiche inserite sono conservate. Il riavvio ripete la richiesta interrotta, mentre le risposte superate non cambiano il disegno. I file JSON non validi sono rifiutati senza sostituire il progetto aperto. Non c’è un ripiego silenzioso sul motore server.

Oltre al runner UX, `scripts/studio_worker_recovery.cjs` verifica assenza del modulo, versione o catalogo non coerenti, risposte obsolete, interruzione del Worker, recupero durante il trascinamento e modifiche con rete bloccata dopo il bootstrap. Gli import CSV e `.bcad` e la generazione CAD richiedono il servizio locale. La suite standard automatizzata copre desktop, 390 CSS px, tastiera e reflow a 720 × 500.

Con Studio in esecuzione, una prova automatizzata separata usa Chrome
con interfaccia grafica e un profilo temporaneo. Richiede Chrome
installato e le stesse impostazioni del runner standard:

```sh
node scripts/studio_worker_recovery.cjs --real-chrome-zoom
```

Su `893e7b7` Chrome 156.0.8078.81 ha confermato lo zoom del browser
dal 100% al 200%. Nella finestra di prova il viewport è passato da
1440 × 857 a 720 × 428 CSS px e il DPR da 2 a 4. Dopo un 404 del
modulo WASM, Tab e Invio hanno raggiunto **Riprova** e ripristinato
l’anteprima. Offline, Tab e Invio hanno aperto un JSON precedente,
modificato il reach da 385 a 389 mm, salvato e riaperto il progetto.
Il runner fornisce il file al selettore aperto da tastiera. Documento,
anteprima e disegno sono rimasti uguali al salvataggio. Nessuna
richiesta offline, nessun errore della pagina e nessuno scorrimento
orizzontale negli stati verificati. Il runner salva il rapporto
`studio-worker-zoom200.json` e due schermate. Questa esecuzione è
automatizzata. La prova manuale e la verifica con screen reader
restano distinte e non sono state eseguite in questo incremento.

### Contratto 1.3.2 · Download non confermato e ricaricamento sicuro

Una pagina non sa se il browser ha salvato un download. Quando il browser accetta il download, **Salva JSON** segna il progetto come salvato, come prima, e sostituisce la copia di sicurezza nel browser con la revisione scaricata. La copia resta fino al salvataggio successivo o finché l’utente la scarta. Studio propone **Ripristina la copia** o **Scarta la copia** al primo avvio dopo il salvataggio (per esempio dopo un crash) e quando si apre un progetto esistente meno recente della copia. Non la propone dopo aver riaperto la stessa revisione o un file più recente, né dopo un progetto nuovo o importato, e smette di proporla alla prima modifica. Se il browser non avvia il download, o non concede spazio per la copia, le modifiche restano da salvare, lo stato è un errore e compaiono **Scarica di nuovo** e **Copia JSON**; riaprire il file scaricato segna il progetto come salvato (#138).

Quando un modulo caricato al primo uso non arriva (rete assente o cache vecchia dopo un rilascio), il progetto aperto non cambia. Nel dialogo **Importa** l’errore spiega la causa con le parole di Studio e riporta il motivo dato dal browser. **Riprova** usa gli stessi file e chiede di nuovo il modulo. **Conserva il progetto e ricarica** salva una copia nel browser, ricarica la pagina e riapre il disegno con lo stesso stato di salvataggio. La stessa azione compare accanto a **Riprova** quando il motore locale non riparte, in entrambe le edizioni (#142).

`scripts/studio_project_safety_smoke.cjs` verifica download annullato dal browser, copia offerta all’avvio e dopo un progetto meno recente, riapertura senza proposta, download non avviato, spazio locale negato, modulo e motore non disponibili e ricaricamento sicuro, a 1366 × 768 e 390 × 844. Online aggiunge i guasti del modulo di importazione e del motore nel thread principale.

### Contratto BC-012 · Distanza ruota–piantone

Nel gruppo **Dimensioni primarie → Carro e movimento**, la scelta avanzata **Quota di riferimento del carro** aggiunge **Distanza ruota–piantone**. Se attiva, la quota compare nel gruppo principale e le lunghezze del carro diventano calcolate. Il cambio di modalità conserva la geometria. La spiegazione indica vista laterale, gomma di studio e profilo limitante; un valore negativo significa sovrapposizione. Il profilo può essere tondo, ovale, rettangolare o aero. Quando la sezione variabile richiede un’approssimazione, lo stesso testo mostra il limite di 0,01 mm del contorno. Un risultato non disponibile conserva il motivo e consente di passare a una quota diretta. La distanza si combina con tutti i riferimenti BB. Per altezza da terra o altezza minima dell’asse pedale, i due target restano visibili e carro diretto e BB drop sono calcolati. L’opzione pedale è disponibile con la trasmissione montata. Una coppia di quote senza soluzione mantiene l’ultima vista valida e mostra il recupero nell’ispettore. L’editor del profilo e quello delle ruote mantengono la distanza già impostata, anche con BB drop. Per trascinare l’asse o regolare uno slider che muove l’asse a telaio bloccato, si passa prima a Carro diretto. L’errore nello slider indica il selettore da cambiare.

Verificati edit, mantenimento del target variando il drop, errore e recupero, blocchi, cambio modalità, annullamento/ripetizione, salvataggio e riapertura, profilo non supportato, desktop/390 px/reflow. Zoom browser reale al 200% e percorso con tastiera verificati; screen reader non verificato. [Contratto e limiti](rear-wheel-gap.md) · [Desktop](../images/rear-gap-editor.png) · [Mobile](../images/rear-gap-mobile.png).

**Asse–piantone + carro diretto** e **Asse–piantone + carro orizzontale** compaiono nel selettore esistente. Le due quote pilotanti sono visibili anche con i dettagli chiusi. L’offset della piega è calcolato in **Tubi e costruzione**. In **Sella** possono restare attive l’altezza radiale o le coordinate XY della sella o del morsetto. Con XY e asse–piantone attivi, anche l’angolo del piantone diventa calcolato. Per una richiesta irraggiungibile, l’ispettore mantiene il disegno valido e offre **Ripristina quote valide**. [Convenzione e limiti](rear-wheel-gap.md#asse-posteriorepiantone)

### Contratto BC-012 · Posizione sella pilotante

Il gruppo **Sella** conserva selezione e controlli per componente. In **Quote pilotanti e riferimento** si sceglie fra esposizione, altezza radiale, coordinate sella e coordinate morsetto. Il target attivo è visibile anche a dettagli chiusi; gli offset locali restano in un secondo dettaglio. Il cambio modalità parte dai riferimenti estesi non arrotondati. Quote derivate di esposizione e angolo corda sono riconoscibili e non modificabili quando pilotate; i blocchi esistenti restano raggiungibili. Le metriche della posa corrente sono separate dal target a piena estensione. Errori e recupero usano lo stato dell’ispettore.

Smoke desktop, 390 px e reflow 720 px passati: altezza persistente, X/Z, offset, compressione, modi senza spostamento, blocchi, valori impossibili, undo/redo e riapertura. Tastiera e zoom reale 200% verificati in Chrome (1440×913/DPR 1 → 720×456/DPR 2), inclusi focus e modifica target. Screen reader non provato. [Desktop](../images/saddle-position-desktop.png) · [Mobile](../images/saddle-position-mobile.png).

### Contratto BC-012 · Coordinate manubrio dal BB

In **Dimensioni primarie → Posizione**, il menu **Quote di riferimento anteriori** resta sotto **Avanzate**. Con un cockpit montato, **Manubrio dal BB** rende X e Z visibili fra le quote primarie e sposta reach e stack tra i risultati. Il selettore spiega il riferimento; in assenza di cockpit indica come attivarlo. La lunghezza dell’attacco resta in **Manubrio**. Un blocco impedisce la modifica che richiederebbe di spostare lo sterzo e mostra l’errore con il recupero esistente. [Contratto](parametric-components.md#coordinate-pilotanti-del-manubrio).

Il percorso dedicato a 390 px verifica modifica target, cambio attacco, blocco, recupero e JSON. Lo smoke generale passa anche su desktop e nel reflow a 720 px. A zoom reale 200% in Chrome, il menu e la modifica sono stati verificati da tastiera con focus visibile e senza scorrimento orizzontale. Screen reader non provato. [Schermata al 200%](../images/handlebar-position-zoom200.png).

### Contratto BC-012 · Distanze sella e BB

La scelta **Distanze sella e BB** usa il menu anteriore già presente in **Posizione**. Richiede cockpit e sella montati, con spiegazione quando mancano. Le due distanze diventano le quote primarie e restano visibili a dettagli chiusi. Il dettaglio dichiara il riferimento sella a piena estensione e il centro del morsetto. Coppie impossibili usano lo stato di errore e il ripristino esistenti. [Contratto](parametric-components.md#distanze-pilotanti-sellamanubrio-e-bbmanubrio).

Verificati a 390 px cambio modo, campi, errore e recupero, modifica dell’attacco, salvataggio e riapertura. Lo smoke generale passa su desktop e nel reflow a 720 px. A zoom reale 200% in Chrome, selezione e modifica da tastiera con focus visibile e senza overflow orizzontale. Screen reader non provato. [Schermata al 200%](../images/bar-distances-zoom200.png).

### Contratto BC-012 · Posizione mani dal BB

Il menu anteriore di **Posizione** offre **Posizione mani dal BB** con un cockpit montato. Distanza e angolo diventano primari. Il dettaglio spiega il piano e l’origine dell’angolo. **Modifica il punto di presa** apre **Manubrio → Manubrio → Punto di presa delle mani** e porta il focus al primo campo pertinente. Sul piatto restano visibili solo le correzioni. Sul drop si può scegliere la presa. Gli errori usano lo stato e il ripristino esistenti. [Contratto](parametric-components.md#distanza-e-angolo-bbmani).

Verificati a 390 px modalità, modifica, errore e recupero, focus sulla correzione, cambio presa e riapertura. Lo smoke generale passa su desktop e nel reflow a 720 px. A zoom reale 200% in Chrome, selezione e modifica da tastiera con focus visibile e assenza di scorrimento orizzontale. Screen reader non provato. [Schermata al 200%](../images/hand-polar-zoom200.png).

### Contratto BC-014 · Freni a disco

In **Freni**, con **Disco** selezionato, anteriore e posteriore si aprono separatamente. L’aggiunta mostra diametro, angolo, tipo attacco, adattatore e interasse nominale. Gli offset e le quote della pista stanno sotto **Quote disco e attacco**. La selezione nel disegno apre lo stesso pannello. La rimozione è annullabile e gli errori usano il recupero esistente. [Contratto](disc-brake-assembly.md).

Verificati a 390 px i due lati indipendenti, il cambio diametro e attacco, il recupero, la selezione dal disegno e la riapertura. Lo smoke generale passa su desktop e nel reflow a 720 px. In Chrome, prova da tastiera a zoom reale 200% con focus visibile e senza scorrimento orizzontale. Screen reader non provato. [Schermata al 200%](../images/disc-brakes-zoom200.png).

### Contratto BC-014 · Catena e cinghia

Il dettaglio **Catena e cinghia** sta in **Trasmissione** e parte chiuso. Il selettore mostra solo i campi del calcolo attivo. Le dentature effettivamente usate, l’interasse e lo scarto della coppia sono visibili nel risultato. Il pannello distingue lunghezze cinghia inserite e conteggi teorici, con un messaggio esplicito per linee disallineate e interassi fuori corsa. Errori e recupero seguono il percorso dell’ispettore. [Contratto](drivetrain-assembly.md#dimensionamento-di-catena-e-cinghia).

Verificati il cambio modalità, l’allineamento, l’inserimento delle lunghezze, l’errore e recupero e la riapertura su desktop e mobile 390 px. Smoke generale a reflow 720 px e tastiera a zoom reale 200% passati. Screen reader non provato. [Catena al 200%](../images/drive-sizing-zoom200.png) · [Cinghia con lunghezze inserite](../images/drive-sizing-belt.png).

### Contratto BC-012 · Altezza minima asse pedale

Il progettista con trasmissione montata sceglie la quota nel selettore del BB in **Carro e movimento**. La quota attiva compare nel gruppo principale e il drop passa tra i risultati. Il selettore spiega il punto di misura, la necessità della trasmissione e la combinazione con la distanza ruota–piantone. La modifica della lunghezza pedivella resta nel gruppo **Trasmissione**. Le modifiche sono annullabili e le quote bloccate usano il recupero dell’ispettore. [Contratto e accesso MCP](ground-metrics.md#altezza-minima-asse-pedale).

Smoke desktop, mobile a 390 px e reflow a 720 px passati. In Chrome a zoom reale 200% sono stati verificati scelta da tastiera, modifica della quota, focus e assenza di scorrimento orizzontale. Lo screen reader resta da provare. [Schermata a zoom 200%](../images/pedal-axle-height-zoom200.png).

## Area di lavoro

La testata conserva nome, revisione, stato delle modifiche e le azioni Apri, Salva ed Esporta. La vista principale occupa lo spazio disponibile. L'ispettore mostra le quote del telaio quando la selezione è vuota e i dati dell'istanza quando è selezionato un componente. L'elenco dell'assieme raggruppa telaio, ruote e, con i rilasci successivi, cockpit, sella e trasmissione. In una finestra stretta la vista e l'ispettore rimangono raggiungibili senza scorrimento orizzontale della pagina. I dettagli secondari si aprono su richiesta.

- **Selezione.** Il clic su una sagoma, il tocco o l'attivazione di una riga nell'elenco seleziona l'ID stabile dell'istanza. La selezione evidenzia tutte le rappresentazioni visibili della stessa istanza e apre l'ispettore con nome, preset, quote, fonte e stato. Elementi sovrapposti restano accessibili dall'elenco. Un componente selezionato fuori dall'inquadratura rimane selezionato, con un'indicazione nella riga e un'azione per mostrarlo in una vista pertinente. Una forma ausiliaria può selezionare un datum o un ingombro come sottoelemento dell'istanza.
- **Visibilità.** Si possono mostrare, attenuare o nascondere gruppi e istanze. La regola di base vale in tutte le viste e ciascuna vista può aggiungere una propria eccezione visibile nell'elenco. «Isola» è reversibile e ripristina la configurazione precedente. L'ispettore indica se l'istanza è montata, visibile e inclusa nell'export. Nascondere è un'operazione della vista. Rimuovere dall'assieme è una modifica di progetto, con annullamento distinto.
- **Inquadratura.** Ogni vista conserva zoom e pan durante selezione e modifica. «Inquadra tutto» e «Inquadra selezione» sono comandi espliciti. Una barra di scala e un'indicazione degli assi accompagnano la vista. L'utente può bloccare la scala in un confronto. Un ingrandimento centrato sul cursore è disponibile sul disegno, insieme a pulsanti di zoom e ripristino. Su touch il gesto della pagina resta disponibile al di fuori del disegno.
- **Presentazione.** I solidi modellati, le sagome nominali, gli inviluppi di movimento e i datum hanno contorni e legenda distinti anche in scala di grigi. L'ispettore espone la qualità per parte. Per esempio, «Cerchio parametrico» e «Ingombro gomma di studio» hanno evidenza diversa nello stesso assieme.

## Viste da consegnare

| Lotto | Vista e azione | Informazione utile |
|---|---|---|
| R1A | **Laterale e pianta del carro.** Tab coordinate con la stessa selezione. In laterale selezionare entrambe le ruote. In pianta ritrovare la posteriore e accendere cerchio, gomma, mozzo e riferimenti. | Contorno ruote, centri asse, BSD, diametro esterno e larghezza dove disponibile. La vista dichiara se usa le coordinate del telaio o il riferimento a terra. |
| R1B | **Avantreno** come inquadratura dedicata della laterale, con pianta cockpit quando il manubrio ha un profilo risolto. | Asse sterzo, sede corona, stack headset, centro clamp, stem e punti presa. Le quote cambiano quando si sostituisce il preset o si modifica l'attacco. |
| R2 | **Sezione carro** a una stazione X esplicita e **dettagli trasmissione e freni** in pianta o dal lato pertinente. | Sezioni di foderi e gomma, ingombri pedivelle, piani di corona, cassetta, rotore e pinza. Le quote indicano lato e riferimento. La sezione separa geometria realmente tagliata da sagome di contesto proiettate. |
| R2 | **Dettaglio piantone** e vista posizione sella. | Linea di inserimento, profondità disponibile, lunghezza inserita, morsetto e riferimento fit. Un dato di profondità assente appare come sconosciuto. |
| R3 | **Ispettore delle fonti** per le varianti vendor, accessibile dalle stesse viste. | Variante e revisione, quote con fonte, assunzioni e conflitti. L'utente vede le differenze prima di sostituire il preset di un'istanza esistente. |
| R4 | **Confronto A/B**, misure per datum, **sezioni libere** e vista 3D navigabile se c'è una mesh con ID, proiezioni e posa coerenti. Analisi di sterzo e altri movimenti quando le famiglie interessate hanno dati e vincoli sufficienti. | Delta di quote, testimoni della distanza, angolo o posa campionata. Nel viewer 3D l'ortografica è la modalità di misura e la prospettiva serve all'ispezione. STEP e SolidCraft restano le rappresentazioni CAD di riferimento. |

In R1A le due viste possono essere alternative. Devono condividere il documento risolto, l'ID selezionato e lo stato base dei layer. L'affiancamento è un'estensione per schermi larghi. Con scala sincronizzata ogni vista può mantenere il proprio centro e il medesimo rapporto pixel/mm. Quando un datum cade fuori vista, il cambio di tab conserva lo zoom indipendente e offre un comando di centratura.

## Flussi di modifica e analisi

**Configurare una ruota.** Aprire Albarda Custom M e scegliere «Ruota anteriore» o «Ruota posteriore» nell'elenco. Applicare un preset o inserire i parametri supportati. L'ispettore separa gomma, cerchio e mozzo ed espone l'origine della quota. Il BSD di ciascuna parte è leggibile insieme al relativo accoppiamento. Una modifica dell'altezza gomma aggiorna diametro esterno e assetto a terra. Per le quote condivise l'istanza montata governa i valori effettivi e il risolutore telaio governa la posizione degli assi. L'utente salva un documento di assieme e ritrova istanze, quote e provenienza quando lo riapre. [Parametri e posa](parametric-components.md) · [Piano di copertura](README.md)

**Modificare quote.** Le quote mostrano etichetta, unità, origine e modalità. Una quota impostata è editabile. Una derivata rimanda alle quote che la determinano. Quando arriveranno i modi alternativi, il selettore mostra l'effetto del cambio di modalità, per esempio «Imposta altezza BB, calcola BB drop», usando il risultato corrente come punto di partenza. Una maniglia e i campi equivalenti condividono la stessa operazione di modifica, con passo, valori di precisione ed Esc per annullare il trascinamento. Il rilascio della maniglia crea una sola azione annullabile. Le quote di disegno possono essere spostate o nascoste senza cambiare la geometria.

**Ispezionare un ingombro.** Selezionare la gomma, passare alla pianta, attenuare gli altri elementi e mostrare assi e sezioni. Nelle viste avanzate si seleziona la coppia, per esempio gomma e fodero sinistro. Il risultato mostra i riferimenti della misura, unità, proiezione o distanza 3D, posa e geometria utilizzata. I punti di misura legati a datum si aggiornano con la revisione. I punti liberi appartengono alla vista e sono indicati come annotazioni. Il testimone di una distanza 3D può essere proiettato in laterale con la sua metrica 3D esplicita. L'assenza di dati o di una verifica è leggibile anche se due contorni appaiono vicini nel disegno.

**Confrontare due revisioni.** Fissare A come revisione di riferimento e usare B come progetto attivo. In sovrapposizione dichiarare lo stesso BB e gli stessi assi come allineamento predefinito. Offrire un allineamento alternativo solo con una coppia di riferimenti esplicita, per esempio entrambi i progetti nel rispettivo assetto a terra con centro asse posteriore come origine orizzontale. Scala comune e legenda A/B sono sempre visibili. La tabella mostra A, B, delta firmato, unità e differenze di provenienza. Il confronto è ripetibile da due documenti salvati e A rimane associata alla revisione fissata anche durante le modifiche a B.

**Esportare e revisionare.** «Esporta vista» restituisce SVG con proiezione, unità, nome progetto e revisione visibili. «Genera 3D» apre un dialogo con tre formati su percorsi già esistenti: SolidCraft avvia la build dell'assieme risolto e associa i link all'impronta della revisione, FCStd e STEP usano FreeCAD locale e il dialogo dichiara che lo STEP dipende oggi da FreeCAD. Il dialogo non duplica i controlli: stato, errore e download FreeCAD vi compaiono una sola volta. Se il progetto cambia dopo l'ultima build, mostrare «Generato da revisione precedente» accanto agli artefatti. Il generatore può produrre una nuova build della revisione attiva quando i parametri sono validi. Un errore di export conserva il documento, la vista e i risultati precedenti correttamente identificati. Mostrare un riepilogo del risultato e l'accesso al rapporto. Lo stato visivo dei layer influenza l'SVG della vista e rimane separato dalla composizione dell'assieme esportato.

## Stati dell'editor

| Stato | Cosa vede e può fare l'utente |
|---|---|
| Caricamento / progetto vuoto | Nome del progetto quando disponibile, attesa esplicita e, in caso di errore, azione Riprova. |
| Valido / modifiche da salvare | Geometria dell'ultima revisione risolta, valori e origine delle quote. Il salvataggio congela una revisione riproducibile. |
| Calcolo in corso | I campi restano utilizzabili. La revisione in vista è indicata finché la nuova risoluzione è pronta. Un risultato vecchio che arriva in ritardo viene scartato. |
| Input non valido | Il campo problematico resta editabile, con messaggio in linea e descrizione testuale dell'errore. La vista conserva l'ultima geometria valida con etichetta. Gli export della modifica in errore sono sospesi. |
| Dato sconosciuto / accoppiamento da verificare | L'ispettore indica il campo mancante, la provenienza e le operazioni possibili. Una sagoma di studio appare con la propria legenda. Gli stati seguono il rapporto delle verifiche dell'assieme. |
| Build in corso / riuscita / fallita | Progresso relativo alla revisione selezionata, artefatti scaricabili dopo esito positivo e dettaglio dell'errore in caso di fallimento. Vista, selezione e lettura delle quote restano utilizzabili durante la build. |

Separare lo stato di lavoro del documento da stato di vista, selezione e ultima build. Persistenza locale delle preferenze di vista per progetto quando il formato la supporta. I template di revisione «Geometria», «Carro» e «Fit» possono essere introdotti in R4 come insiemi di vista, layer e quote, con ripristino esplicito della vista precedente.

## Accessibilità e prestazioni

Il flusso di configurazione deve essere eseguibile con tastiera o tocco tramite elenco, campi e pulsanti. Le maniglie hanno sempre campi equivalenti. Tab, selezioni, pulsanti e quote hanno nomi e stati accessibili. Indicare il focus, restituirlo al controllo corretto dopo un cambio vista e rendere annullabili gli stati temporanei. Usare icona, testo e stile del tratto oltre al colore. Gli stati del calcolo e della build vanno annunciati a chi usa uno screen reader, raggruppando le notifiche durante l'inserimento di quote. Dimensione minima dei target essenziali di 24 CSS px o spaziatura equivalente secondo il criterio WCAG. Campi e controlli principali possono essere più grandi su touch. [WCAG Dragging Movements](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements.html) · [WCAG Target Size](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)

Obiettivi iniziali da misurare sul Mac di riferimento con fixture Albarda R1A e browser annotato. Feedback locale di selezione, pan e zoom entro 100 ms al 95º percentile su 20 interazioni a caldo. Aggiornamento stabile della vista entro 250 ms al 95º percentile dalla conferma di una quota, includendo eventuale debounce e risoluzione locale. L'export 3D resta una richiesta separata. Una serie di modifiche rapide applica in vista soltanto la risposta relativa all'ultima richiesta valida. Riutilizzare forme risolte per istanza e limitare i dati delle viste a quelli necessari. Verificare lo Studio a 1366 × 768 e 390 × 844 CSS px, con zoom browser al 200% per il percorso testuale.

## Criteri di accettazione

| ID | Prova osservabile |
|---|---|
| UX-01 / R1A | Aprire Albarda, selezionare la ruota posteriore dalla laterale, passare alla pianta del carro e ritrovarla selezionata. Il percorso inverso dalla riga dell'assieme funziona con tastiera. La ruota anteriore selezionata in pianta resta identificata come fuori vista. |
| UX-02 / R1A | Nascondere il mozzo posteriore solo nella pianta. La laterale conserva lo stato base, mentre l'ispettore distingue eccezione di vista e presenza nell'assieme. Dopo «Isola» e ripristino si ritrovano le preferenze di partenza. |
| UX-03 / R1A | Cambiare l'altezza di una gomma, salvare e riaprire. Il disegno, le quote derivate e l'export 3D appartengono alla stessa revisione. Il riferimento a terra usa i raggi risolti. L'output precedente resta etichettato con la sua revisione dopo una nuova modifica. |
| UX-04 / R1A | Inviare due modifiche ravvicinate con risposte in ordine invertito. La vista finale mostra la revisione attesa e conserva la selezione. Inserire una quota invalida, leggere il relativo errore e correggerla senza perdere l'inquadratura. |
| UX-05 / R1A | Completare apertura, selezione ruota, modifica e salvataggio con sola tastiera. Con zoom al 200% e sul viewport stretto restano raggiungibili elenco, azioni e messaggi. Una build fallita mostra il proprio esito e consente di riprovare. |
| UX-06 / R1B | Cambiare lunghezza stem e verificare che il centro clamp cambi nella laterale, nel dettaglio e nel rapporto. Tornare alla vista precedente mantiene il proprio zoom. |
| UX-07 / R2 | In una fixture con quota mancante, il dettaglio mostra «Sconosciuto» per la misura interessata. Una fixture con sezione risolta mostra la stazione, il lato e una distanza verificabile. Un controllo 3D non eseguito resta distinguibile da uno riuscito. |
| UX-08 / R4 | Confrontare due fixture con BB comune e un delta noto. La sovrapposizione ha scala uguale e la tabella riporta il delta atteso. Modificare B mantiene invariata la revisione A scelta. |

## Incremento quote a terra, cronologia e generazione persistente

- **Quote a terra:** gruppo inizialmente chiuso sotto il disegno, unità esplicite e convenzione standover raggiungibile. I centri nel riferimento telaio restano distinti dai centri proiettati sul terreno.
- **Asse forcella:** diametro opzionale nei dettagli «Accoppiamento asse e mozzo». Vuoto significa sconosciuto; la compatibilità esposta riguarda solo battuta e diametro dichiarati. Un valore incompatibile conserva l’ultima revisione valida e mostra il recupero.
- **Annulla/ripristina:** azioni nella barra con etichetta e scorciatoie; massimo 50 modifiche confermate. Nei campi di testo le scorciatoie restano native. Nuovo/apri/importa iniziano una cronologia distinta. Le modifiche di vista non sono modifiche del documento. Tornare alla copia salvata rimuove lo stato «da salvare».
- **Genera 3D:** invia una copia della revisione corrente e lascia proseguire il lavoro. Stato, annullamento e ripetizione sono separati dalla validità dell’editor; i link indicano quando appartengono a una revisione precedente. La ricarica recupera ID e impronta del job mediante un nuovo token di sessione; non salva automaticamente il documento né la cronologia. Il salvataggio JSON resta esplicito.

La prova browser verifica stati e recupero dei job con trasporto simulato; i test HTTP/CAD separati usano il backend reale. Desktop, 390 px, reflow a 720 × 500 e tastiera fanno parte della prova automatica; zoom reale 200% e screen reader restano non verificati. [Job](build-jobs.md) · [Quote a terra](ground-metrics.md).


## Trasmissione · Griglie di corone e pignoni

Nella scheda **Pedivelle e trasmissione**, **Corone e pacco pignoni** mostra due barre orizzontali, **Corone** e **Pignoni**, su griglie fisse: una cella per ogni dente da 8 a 100. La scala non cambia con i pezzi e la barra scorre dentro se stessa, anche a 390 px e a zoom 200%. Per raggiungere un pezzo fuori dal tratto visibile, sotto la barra ci sono ‹ › (scorrono di circa tre quarti di larghezza), un indicatore per lato con il pezzo fuori vista più vicino (per esempio «40 ▶», che lo porta al centro), le frecce della tastiera sulla barra e lo scorrimento automatico trascinando un pezzo verso il bordo. L’intestazione riporta il conteggio derivato (`1× 50`, `2× 50/42`, «Pignoni: 11 · 11–42 denti») e la riga di stato il rapporto attivo.

Da una configurazione svuotata con **Svuota corone** (o **Svuota cassetta**) si trascina la corona «Corona» (il punto di partenza tratteggiato) sulla cella 50: **1× 50**; poi sulla 42: **2× 50/42**. Un pezzo si sposta trascinandolo con aggancio alla cella; fuori dalla barra compare «Rilascia per rimuovere». Cella occupata, limite di 3 corone o 14 pignoni, ultimo elemento e mancanza di spazio per la linea catena producono un messaggio senza cambiare il progetto. Ogni gesto è un solo passo di annulla/ripristina. Toccare un pezzo lo rende attivo (rapporto e disegno seguono).

Percorsi equivalenti senza trascinamento: premere il punto di partenza (Invio, spazio o tocco) apre «Denti della nuova corona», un campo numerico con anteprima sulla griglia e **Posiziona**; con il campo aperto un tocco sulla cella posiziona il pezzo. Sul pezzo attivo, **−** e **+** lo spostano di un dente e **Rimuovi** lo toglie; dal pezzo, le frecce spostano di un dente (Maiusc: cinque), Canc rimuove, Invio lo rende attivo. Il focus segue il pezzo. I nomi accessibili e i messaggi sono localizzati in italiano, inglese, tedesco, spagnolo, francese e portoghese.

I **preset** sono in **Avanzate** sotto ciascuna barra e separati: corone (1× 40 gravel, 1× 32 MTB, 2× 50/34, 2× 46/30, 3× 48/36/26) e cassette (11–32, 11–42, 11–50, 10–52). Si applicano in un solo passo e i pezzi restano modificabili. Le quote di studio dell’elemento attivo (linea catena, spessore, ingombro esterno, bulloni) stanno in un dettaglio chiuso sotto le griglie; **Pedivelle, deragliatori, pedali e altre regolazioni** richiude le griglie e porta il focus alla lunghezza della pedivella. [Contratto](drivetrain-assembly.md#griglie-di-corone-e-pignoni)

The drivetrain card opens on **Add drivetrain** for a bare frame. Setup uses a
dialog with type, front and rear gearing, and applicable catalog and frame
interface steps. The review resolves the draft through the same engine as the
drawing and prevents applying known incompatible choices. Cancel and Back
preserve the open project. Apply creates one undoable edit. The installed card
opens the gear editor with direct tooth count fields. **Change configuration**
starts from the installed setup. **Restore previous configuration** swaps the two
drivetrain setups from the project JSON and leaves unrelated edits in place.
Cable routing is in the installed drivetrain's advanced settings, and the
independent motor and battery study opens from Topology.

The installed card shows every ring and sprocket with its tooth count and
selection state. The sets stack unless both complete rows fit at the size of
their touch targets. Select a part from either the drawing or the card, then
edit its tooth count by typing it or using the arrow keys. Open **Tooth-count
ruler and presets** for the fixed drag ruler, reset and presets.

Lo smoke `scripts/studio_drivetrain_grid_smoke.cjs` verifica su desktop, 390 px con tocco reale e Chrome a zoom 200% l’aggiunta per trascinamento 50 poi 42, la scala fissa, modifica, rimozione, rifiuti, tastiera, pignoni, preset, annulla/ripristina, salvataggio/riapertura e un progetto con linee catena e bulloni personalizzati. Screen reader e dispositivi touch fisici restano non verificati. [Desktop](../images/drivetrain-grid-desktop.png) · [390 px](../images/drivetrain-grid-mobile.png) · [Preset a 390 px](../images/drivetrain-grid-presets-mobile.png) · [Zoom 200%](../images/drivetrain-grid-zoom200.png) · [Cassetta a 200%](../images/drivetrain-grid-cassette-zoom200.png).

### Drivetrain lab

Open **Drivetrain lab** from the drivetrain card or Go to a task. The
Alfine 11 review in the setup wizard can suspend its draft, open the lab
and return focus to **Explore in lab** on close. The lab accepts study
edits before installation and saves them separately from installed parts.
On desktop the inputs sit beside the cable plot and results. Below
900 CSS px, Inputs, Cable travel and Results switch the same study body.
Equal travel and indexing each have a visible result. A short pulley
travel fails and a sufficient pulley travel passes independently of
missing detent or engagement data.
Sources, individual positions and overrides remain reachable in
disclosures. Closing with Escape returns focus to the launcher. Saving
to an assembly creates one undoable edit. A bare frame or wizard draft
can download the study for later reopening.

## Incremento trasmissione

Il punto di ingresso è **Pedivelle e trasmissione → Corone e pacco pignoni**. La scheda contiene l’aggiunta, le griglie, le quote e le regolazioni di pedivelle, cadenza, pedali e deragliatori. Il risultato è una revisione con rapporti e primitive coerenti in SVG/CAD. Le quote di studio degli elementi attivi e la tabella completa partono chiuse. La selezione dal disegno di una corona o di un pignone porta il focus sulla relativa barra.

Campi, stato e recupero seguono la SOP; input non validi non sostituiscono il documento valido. Il modello dichiara raggio primitivo, denti e interfacce non modellati. Il loop ideale è separato dalla lunghezza di una catena reale. Lo smoke verifica desktop, 390 px, reflow 720×500, tastiera, cadenza/rapporti, salvataggio/riapertura e annulla/ripristina. [Contratto](drivetrain-assembly.md).


## Incremento distinta e masse

Il gruppo «Distinta e masse» parte chiuso. Mostra completezza e subtotali; la selezione di una riga apre un dialogo con massa e fonte in primo piano. Quantità, variante, incertezza, baricentro e volume/materiale si aprono quando servono. L’utente può aggiungere ciclista, carico e altri componenti; un record reso obsoleto da una modifica richiede una riconferma esplicita per quella riga. Non viene ricalcolata silenziosamente una massa da un ingombro di studio.

La massa del ciclista è un dato del ciclista: si aggiunge, modifica e rimuove solo in **Ciclista → Massa del ciclista**, con lo stesso dialogo e le stesse voci della distinta (categoria Ciclista). **Masse e carichi** ne mostra il riepilogo e i baricentri, non modificabili, e la voce non compare nell'elenco degli elementi modificabili né tra le categorie del dialogo di aggiunta. Il CSV e il rapporto JSON la includono come prima. Il riepilogo di Ciclista si aggiorna dopo ogni modifica e i testi seguono la lingua scelta.

Gli errori conservano la bozza del dialogo e il focus; annulla/ripristina e JSON conservano i dati. Il report distingue totale completo, subtotale noto e incertezza sconosciuta. Il CSV protegge i testi che un foglio di calcolo potrebbe interpretare come formule. I download diretti conservano documento e analisi della stessa preview; quelli CAD appartengono alla revisione del job. La prova automatica include dati misurati/dichiarati/calcolati, volume qualificato, invalidazione, riconferma, carichi e quantità, riapertura, tastiera e mobile. Screen reader e zoom browser reale al 200% restano non verificati. [Contratto](mass-bom.md).


## Aggiornamenti del modello 3D

Il primo job usa «Genera 3D»; una generazione verificata associata al progetto abilita «Aggiorna 3D». Il dialogo riporta la sorgente e offre aggiornamento o generazione da zero. Escape chiude e restituisce il focus. Nuovo/apri di un progetto diverso cancella l’associazione automatica anche se il nome coincide. Una sorgente non valida richiede una scelta esplicita per ripartire da zero; un retry di trasporto riusa documento, chiave e sorgente.

La revisione completata mostra il conteggio delle parti conservate, aggiunte, rimosse e sostituite, con rapporto scaricabile e accesso agli artefatti precedenti. Lo stato della vista e le modifiche in corso restano separati dal documento del job. I vecchi job senza mappa continuano ad avere download ma richiedono una prima generazione aggiornata per entrare nel nuovo flusso. [Contratto](cad-revision-updates.md).

Verifica di questo flusso: smoke desktop/390 px/reflow e quattro scenari di recupero Worker; prova browser→HTTP→CAD reale con 87 parti conservate e sorgente invariata. Zoom browser effettivo 200% verificato per apertura del dialogo, tastiera ed Escape in Chrome for Testing 149.0.7827.55 (viewport CSS 1440×913→720×456, DPR 1→2), senza overflow orizzontale. Non è una verifica a 200% di ogni funzione del prodotto; screen reader non verificato.

## Profili e curve dei tubi

Nel gruppo «Tubi e costruzione», «Profili e curve» seleziona orizzontale, obliquo o piantone. «Modifica profilo» apre una bozza separata: famiglia e dimensioni sono primarie, stazioni/taglio e curve sono dettagli richiudibili. La sezione ispezionabile mostra posizione sul tubo, riferimento nel grezzo, sagoma interna/esterna e scarti. I campi standard e i relativi blocchi spariscono quando sono sostituiti dal profilo personalizzato; ripristinare lo standard li rende nuovamente disponibili con i valori conservati.

Applicare è una transazione annullabile; un errore conserva la bozza e apre il controllo interessato. Escape chiude senza applicare e restituisce il focus. Il cambio di famiglia non ridimensiona silenziosamente i dati: il profilo a goccia richiede una corda maggiore del diametro posteriore e spiega come correggerla. La selezione nel disegno ha un equivalente testuale.

La prova del flusso comprende validazione, ripristino, annulla/ripeti, riapertura JSON, desktop, 390 px, reflow e tastiera. Zoom effettivo 200% verificato con Chrome for Testing 149.0.7827.55 (1440×913/DPR 1 → 720×456/DPR 2), senza overflow della pagina o del dialogo. Screen reader non verificato. [Contratto di dominio e limiti](advanced-tubing.md).

Schermate dell’incremento: [Studio e sezione del tubo](../images/advanced-tubing-studio.png) · [Editor aero su mobile](../images/advanced-tubing-mobile.png).

## Libreria parti

«Libreria parti» distingue parti incluse e personali, ricerca per famiglia, destinazione e revisione. L’utente verifica parametri, evidenze, avvisi e differenze prima di applicare; la revisione salvata nel progetto resta distinta dalla libreria e dalle quote di installazione. La raccolta personale si importa/esporta in JSON; se il salvataggio locale fallisce, l’avviso invita a esportare i dati ancora presenti nella scheda. Un conflitto di revisione non sovrascrive dati silenziosamente. [Contratto](component-library.md).

La prova di questo flusso copre desktop, 390 px, reflow, tastiera ed effettivo zoom browser 200% nel dialogo; screen reader non verificato.

![Libreria parti nello Studio](../images/component-library-studio.png)

![Libreria parti su schermo stretto](../images/component-library-mobile.png)

## Carro e forcellini

Chi configura il carro entra da «Tubi e costruzione» → «Carro e forcellini». «Configura carro» apre una bozza con valori generici ricavati dal progetto. Dopo la prima applicazione, «Modifica carro» riapre i valori salvati. La scelta tra forcellino fisso e scorrevole e la posizione dello slider sono in primo piano. I dettagli richiudibili raccolgono le dimensioni delle piastre, i riferimenti e, per ciascuno dei quattro foderi, diametro, parete, offset degli attacchi e fino a tre pieghe. Le quote sono in millimetri. La posizione di ciascuna piega è riferita alla corda dall’attacco anteriore al forcellino. Selezionare una parte nel disegno apre il gruppo pertinente. «Parte del carro» offre la stessa selezione da tastiera.

«Applica al progetto» conferma l’intera bozza con un’unica azione annullabile. Se una quota è invalida, l’editor indica il problema e conserva la bozza e il disegno valido. Escape chiude la bozza e restituisce il focus. Nel JSON si salvano le quote confermate. La quota «Carro diretto» misura sempre la distanza dal movimento centrale all’asse effettivo. Un valore positivo dello slider arretra l’asse rispetto ai forcellini. A telaio libero l’asse resta fermo e si spostano forcellini e foderi. A telaio bloccato il dialogo consente la sola posizione dello slider, mantiene fermi i forcellini e i foderi e sposta l’asse con la ruota e l’eventuale cassetta. Il blocco esplicito di «Carro diretto» impedisce quest’ultima regolazione.

In pianta, OLD indica la battuta del mozzo e DS la distanza tra i piani di riferimento dei forcellini. L’ispettore segnala il distacco per lato e una profondità di sede da verificare quando occorrerebbe un incavo e manca il suo diametro. Il confronto del diametro asse e foro riguarda la sola quota dichiarata. L’accoppiamento della sede e dell’asse, il passaggio effettivo di denti e componenti e la resistenza restano da verificare. «Ingombri di studio» mostra per il fodero selezionato gli intervalli degli inviluppi modellati nella posa corrente, distingue dati assenti e risultati non conclusivi e indica il campione sul fodero quando disponibile. Una sovrapposizione di inviluppi richiede un controllo sulla parte reale. [Geometria, convenzioni e limiti](rear-triangle.md).

La pianta del carro configurato mantiene visibile la ruota posteriore. Quando sella o trasmissione sono presenti, «Mostra sella e trasmissione in pianta» permette di includere i loro contorni, inizialmente nascosti per leggere i foderi. L’export SVG segue lo stato del controllo in pianta. La scelta riguarda la presentazione di Studio. Composizione del progetto, ingombri di studio e generazione 3D seguono il documento risolto.

Verifica del flusso con Playwright e Chrome su desktop, mobile a 390 CSS px e reflow a 720 CSS px. Provati selezione, errore di piega e correzione, distacco di 4 mm per lato, annulla/ripeti, regolazione a telaio libero e bloccato, riapertura JSON, visibilità ed export SVG. La matrice nel browser ha confrontato 110 casi WASM e 58 anteprime con i riferimenti Python e nativi. Zoom browser effettivo al 200% in Chrome for Testing 149.0.7827.55, da 1440 × 913 CSS px a 720 × 456 CSS px e da DPR 1 a 2. Verificati apertura da tastiera, Tab fino al campo di posizione dello slider ed Escape con ritorno del focus, senza overflow orizzontale della pagina o del dialogo. La prova con screen reader resta aperta.

Schermate dell'incremento: [editor del carro](../images/rear-triangle-editor.png), [pianta](../images/rear-triangle-studio.png), [viewport mobile](../images/rear-triangle-mobile.png).


## Deragliatore posteriore di studio

In **Trasmissione**, aprire **Cambio posteriore** da tastiera o selezionare una puleggia nel disegno. Il focus arriva all’intestazione del dettaglio. Il dettaglio è chiuso all’apertura del progetto. **Modello di studio** rende disponibili distanza fra cerchi primitivi, interasse e inclinazione della gabbia. Angolo superiore e dentature si aprono separatamente. Il pignone attivo resta fra i comandi della trasmissione. La linea tratteggiata mostra il percorso teorico. Quando il modello non risolve il percorso, il messaggio accanto alle quote ne indica la ragione e la posa resta modificabile.

Il flusso verifica tastiera, selezione nel disegno, passaggio fra dettagli, correzione di una posa sovrapposta, recupero da una dentatura frazionaria, cambio del pignone, salvataggio, riapertura e rimozione. [Contratto e limiti](drivetrain-assembly.md#deragliatore-posteriore-di-studio).

Verificati desktop, mobile a 390 px, reflow e zoom reale 200% in Chrome. La verifica con screen reader resta aperta. [Vista laterale](../images/rear-derailleur-side-view.png) · [Controlli al 200%](../images/rear-derailleur-zoom200.png).


## Deragliatore anteriore di studio

In **Trasmissione**, il pulsante **Cambio anteriore** o la selezione nel disegno aprono il dettaglio, chiuso all’apertura del progetto, e portano il focus all’intestazione. I primi controlli scelgono l’attacco, la sua altezza e la visibilità della gabbia. L’interasse si vede solo per l’attacco diretto. **Posa e dimensioni della gabbia** contiene i controlli avanzati. Le quote valide restano nel progetto quando si cambia attacco o si mostra il solo attacco. La corona attiva rimane nei controlli della trasmissione.

Lo stato vicino all’attacco spiega se il piantone non offre una posa risolvibile per il collarino. Il percorso di recupero da una quota invalida riapre il campo interessato. Provati selezione da tastiera e dal disegno, modifica, cambio corona, attacco senza gabbia, salvataggio e riapertura. [Contratto](drivetrain-assembly.md#deragliatore-anteriore-di-studio).

Verificati desktop, mobile a 390 px, reflow e zoom reale 200% in Chrome. A zoom 200% sono stati provati l’apertura da tastiera e il mantenimento del focus dopo la modifica dell’altezza. Screen reader da verificare. [Vista laterale](../images/front-derailleur-side-view.png) · [Controlli al 200%](../images/front-derailleur-zoom200.png).


## Freni a pattino

In **Freni**, scegliere **Pattino** per ciascuna ruota interessata. Il gruppo resta chiuso all’apertura del progetto. La portata radiale e la sporgenza si leggono accanto a distanza dell’attacco e quota del pattino. L’interasse compare solo con **Due perni (cantilever)**. Le quote secondarie stanno in **Quote pattini e orientamento**. Cambiare fissaggio carica la distanza radiale iniziale indicata nel pannello. Cambiare tipo carica il nuovo modello. Si può annullare il passaggio con il comando generale.

La selezione di un pattino nel disegno apre il lato pertinente. Il flusso verificato comprende apertura da tastiera, avviso di sporgenza, errore in un campo avanzato e ripristino, cambio tipo, salvataggio e riapertura. [Contratto](disc-brake-assembly.md#freni-a-pattino).

Verificati desktop, mobile a 390 px, reflow e zoom reale 200% in Chrome. A zoom 200% sono stati provati l’apertura da tastiera, il mantenimento del focus e l’avviso di sporgenza. Screen reader da verificare. [Vista laterale](../images/rim-brake-side-view.png) · [Controlli al 200%](../images/rim-brake-zoom200.png).


## Pedali, scarpe e tacchette

In **Trasmissione**, il pulsante **Pedali** apre le dimensioni dei corpi pedale. Le scarpe e le tacchette sono dati del ciclista e stanno in **Ciclista → Scarpe e tacchette**, con gli stessi editor e la stessa pipeline di modifica. Dal disegno, la selezione di una scarpa o di una tacchetta apre Ciclista sul lato e porta il focus all’intestazione; il corpo pedale apre Trasmissione. I due lati conservano le quote al cambio di selezione. Si sceglie il tipo di contatto e si impostano lunghezza, larghezza e riferimento alla punta o al tallone. Cambiare riferimento mantiene la posizione della scarpa. **Posa e ingombro** contiene le quote secondarie. I campi della tacchetta si vedono solo con l’aggancio e conservano i valori quando si passa alla piattaforma. Le dimensioni dei corpi pedale restano disponibili anche senza scarpe.

La prova include inserimento, conversione del riferimento, recupero da una distanza oltre il profilo, cambio piattaforma/aggancio, selezione contestuale e riapertura JSON. [Contratto](drivetrain-assembly.md#pedali-scarpe-e-tacchette).

Verificati desktop, mobile a 390 px, reflow e zoom reale al 200% in Chrome, con focus mantenuto durante la modifica. Screen reader da verificare. [Vista in pianta](../images/pedal-fit-top-view.png) · [Controlli al 200%](../images/pedal-fit-zoom200.png).


## Sterzo e distanza scarpa–pneumatico

In **Manubrio**, **Studia la sterzata** apre una finestra di sola analisi. Angolo numerico e cursore condividono la posa. Il passo e **Analizza intervallo** danno una scansione su richiesta. La vista in pianta e lo stato distinguono posa, distanza e indeterminazione. **Vai alla posa peggiore di studio** apre l’angolo osservato. Senza scarpe, il collegamento **Configura scarpe** porta alla trasmissione. La chiusura con Escape restituisce il focus al comando di apertura e lascia intatto il documento. [Contratto](steering-study.md).

Verificati desktop, mobile a 390 px, reflow, focus e zoom reale al 200%. La prova copre input non valido, recupero, scansione, vista visibile, posa peggiore e chiusura senza modifiche. Screen reader da verificare. [Vista dello studio](../images/steering-study.png) · [Controlli al 200%](../images/steering-zoom200.png).

## Sterzata · Corona, pneumatico e tubo obliquo

Chi controlla lo spazio attorno alla corona apre **Manubrio → Studia la sterzata** e sceglie **Forcella, pneumatico e tubo obliquo**. La stessa finestra conserva angolo, cursore e scansione. Mostra la pianta, gli intervalli per coppia e una nota quando il profilo dell’obliquo richiede limiti più ampi. Con la sola geometria del telaio rimane disponibile pneumatico–obliquo e un messaggio indica come aggiungere la corona. Il cambio modalità azzera i risultati precedenti e riporta a zero un angolo fuori dal nuovo intervallo. La chiusura ripristina il focus e lascia intatto il documento. [Contratto](steering-study.md).

Smoke generale su desktop, 390 px e reflow 720 px. Il percorso mobile verifica corona mancante, montaggio, posa a 110°, scansione, cambio modalità, Escape e documento invariato. A zoom reale 200% in Chrome sono stati verificati modifica da tastiera, focus e assenza di scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/front-clearance-mobile.png) · [Zoom 200%](../images/front-clearance-zoom200.png).

## Inclinazione e luce a terra

Chi controlla la luce a terra apre **Quote a terra → Studia l’inclinazione**. Lato, posa delle pedivelle e angolo sono primari. Il risultato indica il primo contatto e il pulsante porta il focus al campo angolo dopo il salto alla posa. Le distanze per componente sono in un dettaglio richiudibile. Se manca la trasmissione, la vista continua a mostrare le gomme e **Configura trasmissione** porta il focus al comando di montaggio. Escape ripristina il focus al punto di ingresso. La posa di studio è temporanea e la chiusura lascia intatto il documento. [Contratto](lean-study.md)

Smoke su desktop, 390 px e reflow a 720 px. Il percorso mobile copre apertura da tastiera, trasmissione mancante, focus sul montaggio, angolo fuori intervallo e recupero, cambio lato e fase, salto al contatto e documento invariato. A zoom reale 200% in Chrome sono verificati input da tastiera, stato di sovrapposizione, focus e assenza di scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/lean-mobile.png) · [Zoom 200%](../images/lean-zoom200.png).

## Attacchi e accessori

In **Tubi e costruzione → Attacchi e accessori**, scegli un attacco dall’elenco o dal disegno, oppure aggiungine uno. La finestra tiene in primo piano tubo, equipaggiamento, numero di boss, riferimento, distanza e rotazione. Interasse e dimensioni sono richiudibili. La forcella va montata prima di selezionarne i foderi. Il salvataggio applica una sola modifica annullabile e restituisce il focus all’elenco. Una posizione non valida mantiene la bozza aperta e indica come correggerla. Le gabbie incompatibili lasciano visibili i boss e mostrano lo scarto nell’elenco. [Contratto](accessory-mounts.md)

Smoke su desktop, mobile a 390 px e reflow a 720 px. Verificati l’errore di posizione e il recupero, la selezione dal disegno, le dimensioni avanzate, rimozione, annullamento, JSON e riapertura. A zoom reale 200% in Chrome, modifica da tastiera, salvataggio, focus e assenza di scorrimento orizzontale verificati. Screen reader da verificare. [Mobile](../images/accessories-mobile.png) · [Zoom 200%](../images/accessories-zoom200.png).

## Parafanghi e luce dalla gomma

In **Tubi e costruzione → Attacchi e accessori**, chi controlla un parafango sceglie anteriore o posteriore oppure lo seleziona nel disegno. Le quote principali riguardano luce, larghezza e arco. Il raggio fisso, il profilo e le aste si aprono in un dettaglio. Il raggio fisso sostituisce la luce pilotante, che resta memorizzata. Se un’asta manca il guscio, l’editor conserva i valori, apre il dettaglio e porta il focus all’angolo. Il pannello mostra luce, contatto o sovrapposizione per lato. Il salvataggio restituisce il focus al comando e si può annullare. [Contratto](fenders.md)

Smoke su desktop, mobile a 390 px e reflow a 720 px. Verificati tastiera, recupero dell’asta fuori arco, raggio fisso, avviso di sovrapposizione, selezione dal disegno, annullamento e riapertura JSON. A zoom reale 200% in Chrome sono verificati modifica e salvataggio senza scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/fenders-mobile.png) · [Zoom 200%](../images/fenders-zoom200.png).

## Pompa da telaio

In **Tubi e costruzione → Attacchi e accessori**, **Configura pompa** apre tubo, riferimento, distanza, offset, lunghezza e compressione. Corsa, diametro e orientamento si aprono a richiesta. Un errore di corsa conserva la bozza e rende visibili le quote che lo spiegano. Il risultato distingue la posa montata, quella estesa e l’intera corsa. Il comando nell’elenco e la selezione nel disegno aprono lo stesso editor. Il salvataggio è annullabile e, come Escape, restituisce il focus al comando. [Contratto](frame-pump.md)

Smoke su desktop, mobile a 390 px e reflow a 720 px. Verificati errore e recupero, selezione, caso montato libero con sovrapposizione durante la corsa, rimozione, annullamento e riapertura JSON. A zoom reale 200% in Chrome, modifica e salvataggio da tastiera senza scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/pump-mobile.png) · [Zoom 200%](../images/pump-zoom200.png).

## Portapacchi posteriore

In **Tubi e costruzione → Attacchi e accessori**, **Configura portapacchi** apre le quattro quote principali della piattaforma. Attacchi, aste e inclinazione sono in un dettaglio che si apre anche quando un campo nascosto impedisce il salvataggio. La selezione della piattaforma nel disegno apre lo stesso editor. L’ispettore distingue luce garantita, sovrapposizione e luce indeterminata per gomma e guscio. Salvataggio ed Escape restituiscono il focus al comando. [Contratto](rear-rack.md)

Prove a 390 px per correzione di un campo, selezione nel disegno, avvisi indipendenti, rimozione, annullamento e riapertura JSON. A zoom reale 200% in Chrome, modifica e salvataggio da tastiera senza scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/rack-mobile.png) · [Zoom 200%](../images/rack-zoom200.png).

## Passaggio cavi e tubi

Il comando **Passaggio cavi e tubi** nelle schede **Tubi e costruzione**, **Freni** e **Pedivelle e trasmissione** apre **Borracce e accessori**, espande il dettaglio e porta il focus al titolo. Qui Studio separa la posa di una guida dalla definizione del percorso. Tipo, tubo, distanza e riferimento sono visibili subito. Angolo, dimensioni e canali si aprono a richiesta. Nel percorso, ogni punto usa un canale oppure coordinate libere. I campi cambiano con il riferimento e i punti si possono riordinare. L’ispettore indica lunghezza, spigolo irrisolto o raggio disponibile. Il disegno distingue i tracciati irrisolti con un tratteggio.

A 390 px, verificate la correzione di un campo avanzato, l’apertura dal disegno, la scelta del canale, l’avviso per una guida referenziata, l’annullamento e la riapertura JSON. A zoom reale 200% in Chrome, verificati campi e salvataggio della guida da tastiera senza scorrimento orizzontale. Screen reader da verificare. [Percorso su mobile](../images/cables-mobile.png) · [Guida al 200%](../images/cables-zoom200.png) · [Contratto](cable-routing.md)

## Borse e carichi

In **Tubi e costruzione → Attacchi e accessori → Borse e carichi**, chi progetta sceglie borsa o carico. Larghezza e margine sono in primo piano per la borsa, le tre dimensioni per il carico. Posizione e vertici si aprono a richiesta. La sagoma personalizzata parte da quella salvata, con i vertici generati arrotondati a 0,001 mm per la modifica. L’editor conserva la bozza se i vertici non formano un contorno convesso. L’azione del carico spiega il prerequisito del portapacchi e la rimozione del portapacchi segnala se è ancora in uso.

Verificati a 390 px la selezione dal disegno, il recupero di una sagoma non valida, la sovrapposizione con l’obliquo, lo sbalzo, la dipendenza dal portapacchi, l’annullamento e la riapertura JSON. In Chrome a zoom reale 200% sono verificati modifica e salvataggio della borsa da tastiera, senza scorrimento orizzontale. Screen reader da verificare. [Vista Studio](../images/cargo-studio.png) · [Editor mobile](../images/cargo-mobile.png) · [Zoom 200%](../images/cargo-zoom200.png) · [Contratto](cargo-envelopes.md)

## Borse laterali e scarpa

In **Borse e carichi → Borse laterali**, ogni lato ha un editor con tre dimensioni principali e un dettaglio per la posizione. Se l’altro lato è già configurato, se ne possono copiare le misure nella bozza. La pianta permette di selezionare le due borse separatamente. Il riepilogo distingue luce dalla gomma, dal parafango e dal carico sulla piattaforma. La riga della scarpa spiega il prerequisito e, se è stata provata un’interferenza, indica la fase della pedivella che la mostra.

A 390 px sono stati verificati correzione di un campo avanzato, copia fra lati, selezione in pianta, esito della scarpa prima e dopo la configurazione, annullamento e riapertura JSON. A zoom reale 200% in Chrome sono stati verificati apertura, modifica e salvataggio da tastiera senza scorrimento orizzontale. Screen reader da verificare. [Pianta](../images/panniers-studio.png) · [Editor mobile](../images/pannier-mobile.png) · [Zoom 200%](../images/pannier-zoom200.png) · [Contratto](cargo-envelopes.md)

## Importazione `.bcad`

In **Importa → File .bcad**, si sceglie il file e il preset per le quote mancanti. L’anteprima mostra il disegno e le quote riconosciute. Le quote ereditate o ricalcolate sono in un dettaglio richiudibile. Un file rifiutato può essere sostituito nella stessa finestra. Il progetto corrente resta aperto durante la verifica e viene sostituito solo dopo conferma.

Le prove nel browser a 390 px coprono errore e recupero, apertura del dettaglio, cambio di preset, conferma e riapertura del progetto JSON. In Chrome a zoom reale 200% sono stati verificati selezione del formato, verifica del file e conferma da tastiera senza scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/bcad-mobile.png) · [Zoom 200%](../images/bcad-zoom200.png) · [Contratto](bcad-import.md)

## Geometry calculator import

**Import geometry**, next to **Open JSON**, opens a project import dialog. The primary controls choose a file or link, check the source, and confirm the candidate. The file input is initially active. Read, derived and default dimensions can be expanded during the review. A failed check leaves the source available for correction. Closing the review preserves the current project. See the [import contract](geometry-calculator-import.md).

## Studio di sgolatura

In **Tubi e costruzione → Sgolature**, il comando **Studia una giunzione** apre il selettore. Il calcolo mostra profondità, contorni e istruzioni di scala. Il download si abilita quando il profilo è completo. Cambiando giunzione si azzera l’anteprima precedente. L’avviso di contatto sul bordo compare accanto al risultato. L’operazione non modifica il progetto.

Verificati a 390 px tastiera, cambio giunzione, avviso di bordo, download, gestione di un profilo ovale fuori perimetro e recupero scegliendo un’altra giunzione. In Chrome al 200% reale, verifica, download ed Escape da tastiera senza scorrimento orizzontale. Screen reader e stampa fisica da verificare. [Mobile](../images/miter-mobile.png) · [Zoom 200%](../images/miter-zoom200.png) · [Contratto](miter-templates.md)

## Generazione 3D con sgolature

Nel dialogo di sgolatura, la sezione **Applica sgolature al modello 3D** è chiusa all’apertura. Dopo una dima valida, la giunzione esaminata è preselezionata. Si possono scegliere gli altri tagli e il comando rimane disabilitato senza selezione. Il job mostra il numero di sgolature e il progetto resta modificabile. L’aggiornamento da un modello precedente indica le sgolature conservate. La generazione da zero senza sgolature rimane un’azione distinta.

A 390 px sono stati verificati selezione e deselezione da tastiera, recupero dopo un tubo fuori perimetro e richiesta con le sole giunzioni selezionate. A zoom reale 200% in Chrome sono stati completati selezione da tastiera, job SolidCraft effettivo con tre sgolature e download STEP, senza scorrimento orizzontale. Screen reader da verificare. [Mobile](../images/cad-miter-mobile.png) · [Zoom 200%](../images/cad-miter-zoom200.png)

## Export delle dime

Il selettore **Formato dima** è vicino all’anteprima. Il PDF mostra **Formato carta**; passando a SVG o DXF, il controllo si richiude e conserva l’ultima scelta. Il comando di download indica il formato scelto. Il PDF a più pagine annuncia il numero di fogli e la sovrapposizione. Le istruzioni distinguono stampa a dimensioni effettive e layer CAD. Un risultato in preparazione viene scartato se si cambia formato, carta o giunzione.

Verificati a 390 px cambio formato, scelta del foglio e download SVG, PDF e DXF. In Chrome a zoom reale 200% sono stati scaricati da tastiera un PDF di due fogli e un DXF con le richieste al servizio locale bloccate dopo il caricamento. Nessuno scorrimento orizzontale. Screen reader e stampa fisica da verificare. [Mobile](../images/miter-export-mobile.png) · [Zoom 200%](../images/miter-export-zoom200.png)

## Quote d’officina

In **Tubi e costruzione → Officina**, il comando **Quote e distinta** apre le viste **Attrezzaggio** e **Distinta di taglio**. L’attrezzaggio parte dalle coordinate. Origine, inclinazione e prolunghe sono nel dettaglio delle impostazioni. I campi conservano i valori nel passaggio fra le viste. Una modifica disabilita il download delle coordinate finché non viene ricalcolata. Una configurazione incompatibile mostra l’errore vicino ai campi. La distinta rimane accessibile con l’ultima geometria calcolata.

La distinta mette in tabella centro-centro, sviluppato e grezzo. Fonte, rifili, profondità e intervalli dei tagli si aprono per il tubo scelto. Una quota non disponibile è indicata con un trattino o con il motivo nel dettaglio. Il download segue la vista attiva.

A 390 px sono stati verificati tastiera, recupero dopo prolunghe incompatibili, cambio vista, coordinate senza spezzare i valori ed entrambi i CSV. In Chrome al 200% reale, verifica e download dei due CSV a richieste locali bloccate dopo il caricamento, senza scorrimento orizzontale. Screen reader e attrezzatura fisica da verificare. [Attrezzaggio mobile](../images/workshop-fixture-mobile.png) · [Dettaglio distinta](../images/workshop-cutlist-mobile.png) · [Zoom 200%](../images/workshop-zoom200.png) · [Specifica](workshop-report.md)

### Contratto BC-010 · Mani e leve rispetto a telaio e borracce

In **Manubrio → Studia la sterzata**, scegli **Mani e leve rispetto a telaio e borracce**. Angolo, cursore e scansione sono i controlli principali. Il dettaglio chiuso **Quote di mani e leve** raccoglie i raggi facoltativi e mostra le coordinate della leva del lato scelto. Il testo indica riferimento, unità e perimetro delle coppie. Una scansione con quote invalide riapre il dettaglio, sposta il focus sul campo e conserva gli altri valori. Posa e intervallo hanno righe separate per orizzontale, obliquo e borracce fisse risolte. Il cambio modalità conserva le quote di studio e la chiusura ripristina il focus. Il JSON conserva il progetto. [Contratto](steering-study.md#mani-leve-e-borracce-sul-telaio)

La prova in Chrome copre tastiera, riapertura del dettaglio e recupero da raggi o estremi non validi, cambio modalità, salvataggio e riapertura JSON. Verificati italiano a 390 px, inglese a 1366 px e 720 px, e zoom browser reale al 200%. Lo screen reader resta da verificare.

### Contratto BC-013 · Giunto dell’orizzontale sul piantone

Il **Risalto del piantone** sta in **Tubi e costruzione → Sterzo e giunzioni** e segue i blocchi delle altre quote. L’aiuto accanto al campo definisce la misura in asse. In **Studia una giunzione**, **Orizzontale → piantone** mostra la dima quando il contatto è completo. Se il contatto è incompleto, lo stato invita a verificare diametri e posizione e lo scaricamento rimane disattivato. Il dettaglio dei tagli 3D parte chiuso. La vista Officina distingue la sommità del piantone e i due centri di giunzione. [Specifica](miter-templates.md#risalto-del-piantone)

A 390 px sono stati verificati errore, recupero, salvataggio, riapertura e dima. Smoke generale passato su desktop e nel reflow a 720 px. In Chromium al 200% reale, prova di modifica da tastiera, focus, dima e scaricamento offline senza scorrimento orizzontale. Screen reader e stampa fisica da verificare. [Dima a 390 px](../images/miter-top-seat-mobile.png) · [Zoom 200%](../images/miter-top-seat-zoom200.png)

### Contratto BC-013 · Sgolatura composta dell’obliquo

In **Studia una giunzione**, scegliere **Obliquo → movimento e piantone** per un unico contorno e una sola dima. **Solo movimento centrale** resta disponibile. Il dettaglio CAD parte chiuso e le due opzioni per la stessa estremità si escludono a vicenda, mentre il taglio allo sterzo può restare selezionato. Nella distinta il profilo composto è quello dell’estremità inferiore. Un piantone fuori perimetro o un contatto discontinuo mantiene visibile lo stato e impedisce il download della dima composta. [Specifica](miter-templates.md#sgolatura-composta-al-movimento-e-al-piantone)

Verificati scelta, calcolo, download e passaggio fra opzioni da tastiera a 390 px. In Chromium al 200% reale, ingresso, calcolo e scaricamento offline senza scorrimento orizzontale. Screen reader e stampa fisica da verificare. [Dima a 390 px](../images/miter-compound-mobile.png) · [Zoom 200%](../images/miter-compound-zoom200.png)

### Contratto BC-017 · Quote e note

Il comando **Quote e note** sta vicino a **Esporta disegno** nella vista laterale. L’editor apre il menu delle annotazioni su **Nuova annotazione**. Si può anche riaprire una quota dal disegno. Tipo, riferimenti e scostamento sono visibili. La scelta sul disegno è un dettaglio che parte chiuso. Chi usa la tastiera può scegliere gli stessi riferimenti o digitare le coordinate. Se un riferimento manca o la misura è degenere, lo stato compare nel dialogo e l’annotazione rimane modificabile. Il salvataggio JSON e l’export SVG usano la revisione corrente. [Contratto](drawing-annotations.md)

Verificati a 390 px nome e focus, recupero da riferimenti duplicati, scelta da elenco e sul disegno, rimozione, cambio vista, download e riapertura JSON. Smoke generale passato su desktop e nel reflow a 720 px. In Chromium al 200% reale, ingresso, modifica e SVG offline da tastiera, senza scorrimento orizzontale. Screen reader e stampa fisica da verificare. [Editor a 390 px](../images/drawing-annotations-mobile.png) · [Vista al 200%](../images/drawing-annotations-zoom200.png)

### Contratto BC-017 · Tavola in scala

In **Esporta disegno**, **DXF per CAD** parte chiuso e distingue la vista completa 1:1 dalla stampa su foglio. Il download annuncia lo stato e resta ripetibile in caso di errore. [Contratto](drawing-sheet.md#dxf-11-per-cad)

**Tavola in scala** prepara la vista corrente. Formato, orientamento, scala e unità sono in primo piano. Titolo, sottotitolo e griglia stanno in **Cartiglio e griglia**, chiuso all’apertura. La scala vuota usa l’adattamento automatico, la scala esplicita resta quella scelta. Se la tavola supera il foglio, lo stato mostra i due ingombri e disattiva il download. Una modifica delle impostazioni richiede una nuova anteprima. Il file di progetto conserva la stessa revisione. [Contratto](drawing-sheet.md)

Verificati a 390 px focus, scala fuori formato e recupero, cartiglio conservato dopo la chiusura del dettaglio, nuovo calcolo e SVG fisico. In Chromium al 200% reale, ingresso, modifica, anteprima e download offline da tastiera, senza scorrimento orizzontale. Screen reader e stampa fisica da verificare. [Tavola a 390 px](../images/drawing-sheet-mobile.png) · [Tavola al 200%](../images/drawing-sheet-zoom200.png)

### Contratto 1.3.2 · Quote scelte negli export d’officina

**Esporta disegno** e **Tavola in scala** mostrano **Includi le quote standard scelte**, attiva quando le quote standard sono visibili. Il riepilogo elenca le sigle che entrano nel file e quelle escluse (nascoste dall’utente o senza spazio nel disegno). L’SVG e le immagini portano le letture disegnate da Studio, con stile proprio; il DXF e la tavola le stesse quote come annotazioni del documento, in scala e nelle unità del foglio. Con le quote standard la tavola non ripete la lettura BB del disegno, come a schermo. L’SVG esportato non contiene maniglie, focus, selezione né ruoli `button` o `tabindex`; conserva titolo, gruppi con nome e una descrizione con unità e scala (1 unità SVG = 1 mm). `scripts/studio_workshop_export_smoke.cjs` confronta l’export con lo schermo a 1366 × 768 e 390 × 844 e legge il testo del PDF (#139).

### Contratto BC-017 · PDF multiprogetto

**Scarica PDF** usa la tavola preparata. Il dettaglio **Raccolta di tavole** parte chiuso e raccoglie le azioni di aggiunta, riordino e rimozione. Ogni riga mostra progetto, vista, formato e scala. Formati diversi possono convivere nello stesso documento. Un JSON non valido lascia intatte le pagine già pronte. Chiudere il dialogo riporta il focus al comando di ingresso e conserva la raccolta nella scheda. [Contratto](drawing-sheet.md#pdf-vettoriale)

Verificati a 390 px aggiunta della tavola corrente e di un JSON locale, errore recuperabile, riordino, pagine A4/Letter e download offline dopo il primo PDF. In Chromium al 200% reale sono stati verificati ingresso, calcolo e download da tastiera senza scorrimento orizzontale. Restano screen reader e stampa fisica. [Raccolta a 390 px](../images/drawing-pdf-mobile.png) · [Zoom al 200%](../images/drawing-pdf-zoom200.png)

### Contratto BC-017 · Immagini del disegno e della tavola

**Esporta disegno** apre il comando SVG e un dettaglio chiuso per le immagini. L’inquadratura intera usa le proporzioni della vista, quella di Studio propone la larghezza visibile. Il dialogo mostra le dimensioni risultanti prima del download. Sulla tavola preparata, **Immagine della tavola** raccoglie formato, risoluzione e dimensioni in pixel. Un errore del convertitore rimane nel dialogo e conserva le impostazioni per riprovare. [Contratto](drawing-sheet.md#png-jpg-e-bmp)

Le prove coprono formati PNG, JPG e BMP, recupero dopo un caricamento fallito, scelta della risoluzione, focus e download locale. Verificati 390 px e zoom reale al 200% con tastiera. Restano screen reader e stampa fisica. [Dialogo a 390 px](../images/drawing-image-mobile.png) · [Zoom al 200%](../images/drawing-image-zoom200.png)

### Contratto BC-017 · Tavole separate in ZIP

La raccolta esistente accetta una cartella di progetti JSON oltre alla selezione di file. Gli elementi importati mantengono vista, formato, scala e revisione. **File separati in ZIP** apre le sole opzioni di formato e download. Il PDF unico resta accessibile dallo stesso gruppo. Un file invalido conserva le tavole già presenti. Il focus torna al comando dopo il download o la chiusura. [Contratto](drawing-sheet.md#esportazione-in-blocco)

A 390 px sono stati verificati import di cartella, ordine, esclusione dei file estranei e delle sottocartelle e download del ZIP. L’archivio scaricato si apre con un lettore indipendente. A zoom reale del 200% sono stati verificati tastiera e download offline dopo il primo caricamento. La prova con screen reader resta aperta. [Raccolta a 390 px](../images/drawing-batch-mobile.png) · [Zoom al 200%](../images/drawing-batch-zoom200.png)

### Contratto BC-017 · Tabella di costruzione CSV

**Esporta disegno** raggruppa il CSV con gli altri formati. **Tabella di costruzione CSV** parte chiusa e permette di esportare il progetto corrente appena caricate le quote. **Scegli colonne** e **Altri progetti** aprono le opzioni quando servono. I gruppi di quote sono richiudibili. Il riepilogo indica progetti e colonne prima dell’export. Le colonne si conservano nel browser e i file di confronto si svuotano alla chiusura. Le quote che dipendono dal riferimento aggiungono in coda una colonna `<id>_reference` con `frame` o `ground` (#140). [Contratto](construction-table.md)

A 390 px sono stati verificati selezione da tastiera, recupero da JSON invalido, cartella locale, download con due revisioni, ripristino del focus e persistenza delle colonne dopo il riavvio della pagina. A zoom reale del 200% sono stati verificati selezione e download offline dopo l’avvio di Studio. La prova con screen reader resta aperta. [Dialogo a 390 px](../images/construction-mobile.png) · [Zoom al 200%](../images/construction-zoom200.png)

### Contratto BC-017 · Confronta revisioni e foto

**Confronta** sta nella vista laterale. Il primo percorso fissa la revisione corrente. Import e allineamento stanno in un dettaglio richiudibile, come le differenze numeriche. Il riferimento ha colore, opacità e revisione identificabili. Il dialogo ripristina il focus alla chiusura. [Contratto](drawing-comparison.md)

La modalità fotografica apre un file locale e propone due punti sulla foto con un percorso equivalente da tastiera nei campi pixel. Il punto di destinazione usa un riferimento del progetto o coordinate note. Le correzioni mantengono l’ultimo allineamento valido. In caso di file invalido resta disponibile il riferimento precedente.

Verificati a 390 px salvataggio della revisione nella scheda, cambio progetto, allineamento, SVG, JSON e foto invalidi, selezione sulla foto e da tastiera, recupero da punti coincidenti e riapertura. A zoom reale del 200% sono stati verificati tastiera, opacità, focus e SVG offline. Restano screen reader e validazione con una fotografia misurata. [Revisioni a 390 px](../images/comparison-mobile.png) · [Foto a 390 px](../images/comparison-photo-mobile.png) · [Zoom al 200%](../images/comparison-zoom200.png)

### Contratto BC-017 · Morph in GIF

**Morph in GIF** si apre dal confronto fra due revisioni. Il dettaglio parte chiuso e mostra direzione, fotogrammi, larghezza, intervallo, allineamento e ciclo. Il GIF parte con il comando esplicito di download. Lo stato indica calcolo e codifica e resta visibile se il dettaglio viene chiuso. In caso di errore il confronto e le impostazioni restano disponibili. [Contratto](drawing-morph.md)

Verificati download a 390 px, ritorno, dimensioni del file, tastiera e layout con zoom reale al 200%. Il motore risolve i fotogrammi con le stesse quote su nativo e WebAssembly. Restano screen reader e animazione di sterzo e rider. [Morph a 390 px](../images/morph-mobile.png) · [Zoom al 200%](../images/morph-zoom200.png)

### Contratto BC-020 · Topologia del telaio

Nel dock, **Topologia del telaio** ha il proprio launcher e una palette indipendente. Il dialogo riunisce rimozione dell’orizzontale, attacchi e sezione dei tubi aggiunti. Si apre anche selezionando un tubo aggiunto nel disegno. Mostra gli errori senza perdere i valori. **Applica topologia** crea una modifica annullabile e riporta il focus al comando. [Contratto](frame-topology.md)

A 390 px sono stati verificati aggiunta, errore e correzione, rimozione, annulla e ripeti, salvataggio e riapertura. Al 200% reale sono stati verificati ordine del focus, ripristino dell’orizzontale e ritorno al comando. Resta la prova con screen reader. [Dialogo a 390 px](../images/frame-topology-mobile.png) · [Zoom al 200%](../images/frame-topology-zoom200.png)

### Contratto BC-020 · Sterzo remoto cargo

**Manubrio** contiene il dettaglio chiuso **Cargo a passo lungo**. Nel dialogo si parte da una posa neutra. Angolo e distanza fra le basi sono in primo piano. Forcella, leve e cassone si aprono su richiesta. Il risultato precedente viene etichettato se i valori cambiano. Il progetto resta disponibile dopo la chiusura e il focus torna al comando. [Contratto](bakfiets-study.md)

Le prove coprono cambio di proiezione, posa irraggiungibile e recupero, dati invalidi, download dei parametri, 390 px e zoom effettivo al 200%. Resta la prova con screen reader. [Dialogo a 390 px](../images/bakfiets-mobile.png) · [Zoom al 200%](../images/bakfiets-zoom200.png)

### Contratto BC-020 · Studio tandem

**Manubrio** contiene il dettaglio chiuso **Tandem**. Distanza e dislivello dei movimenti sono subito disponibili. Le regolazioni delle due postazioni e dei due circuiti si aprono su richiesta. Il risultato precedente viene identificato quando cambiano i parametri e il dialogo riporta il focus al comando. [Contratto](tandem-study.md)

Verificati a 390 px modifica della geometria, segnalazione fuori piano, ripristino, download e ritorno del focus. Al 200% reale sono stati verificati modifica da tastiera, lettura del risultato e chiusura. Resta la prova con screen reader. [Dialogo a 390 px](../images/tandem-mobile.png) · [Zoom al 200%](../images/tandem-zoom200.png)

### Contratto BC-020 · Gruppo motore e batteria

**Trasmissione** contiene il dettaglio chiuso **Motore e gearbox**. Tipo e rotazione sono in primo piano. Corpo, uscita, batteria e import si aprono su richiesta. Gli scostamenti sono disponibili dopo il caricamento di punti corrispondenti. Un errore conserva il risultato precedente e i parametri da correggere. [Contratto](power-unit-study.md)

A 390 px sono stati verificati rotazione, portapacchi assente, recupero, import e download. Al 200% reale sono stati verificati modifica, lettura del risultato e ritorno del focus. Resta la prova con screen reader. [Dialogo a 390 px](../images/power-unit-mobile.png) · [Zoom al 200%](../images/power-unit-zoom200.png)

**Documento dello studio** parte chiuso. Il salvataggio si abilita dopo
un calcolo aggiornato. La riapertura mostra il nome della bici incorporata
e un file incompatibile lascia visibile lo studio valido. La prova Chrome
apre il dettaglio da tastiera, salva e riapre un assieme con batteria sul
portapacchi inclinato e recupera da un file privo del supporto richiesto.
La bici corrente e la posa riaperta restano verificabili separatamente.
Prove passate su desktop, 390 px, reflow a 720 px e Chrome 156 con zoom
reale al 200%. Screen reader non verificato.
[Formato portatile](power-unit-study.md#documento-portatile-dello-studio)

**Preset batteria** parte chiuso nel dettaglio della batteria. L’azione
si abilita con uno studio aggiornato e una batteria montata. La scelta
attinge alla stessa libreria personale e inclusa. Dopo l’applicazione,
nome e revisione identificano la copia salvabile. Ricalcolare dopo una
modifica manuale delle dimensioni rimuove il legame con il preset. La
prova verifica import nella libreria, applicazione da tastiera, riapertura
e disattivazione senza batteria su desktop, a 390 e 720 px e a zoom
Chrome reale al 200%. Screen reader non verificato.
[Contratto](power-unit-study.md#preset-batteria-della-libreria)

### Contratto BC-017 · GIF dello sterzo

Il dettaglio **GIF dello sterzo** parte chiuso nello studio della sterzata. Usa l’analisi selezionata e conserva gli angoli, la posa e il rapporto già calcolati. Mostra avanzamento ed errori anche a dettaglio chiuso. L’animazione viene scaricata con un comando esplicito. [Contratto](drawing-morph.md#gif-dello-sterzo)

Verificati a 390 px impostazioni, errore per estremi coincidenti, recupero, file animato e ritorno alla posa. A zoom reale del 200% sono stati verificati tastiera, download e ripristino del focus. La prova con screen reader resta aperta. [Dialogo a 390 px](../images/steering-gif-mobile.png) · [Zoom al 200%](../images/steering-gif-zoom200.png)

### Contratto BC-018 · Inquadratura e scala

A schede chiuse, lo SVG visibile occupa almeno il 60% dell’altezza a 1366 × 768 e un terzo a 390 × 844. L’avviso dell’edizione Online segue il disegno. **Inquadratura** parte chiusa nella barra delle viste. Nell’angolo superiore del disegno resta visibile un promemoria con Alt + rotella per lo zoom sul puntatore e Alt + trascinamento per spostare la vista anche sopra un nodo. Con un puntatore tattile la riga spiega il pizzico e lo spostamento a due dita. I pulsanti −, + e Adatta restano nel dettaglio per lasciare spazio al disegno e alla guida dei nodi. Lo stato del blocco e dello spostamento resta leggibile anche a dettaglio chiuso. Lo spostamento ha un percorso equivalente con frecce e il focus sul disegno. [Contratto](drawing-view.md)

Verificati a 390 px scala SVG effettiva, zoom sul puntatore, spostamento da mouse e tastiera, modifica di quota, cambio vista e progetto, resize, salvataggio e distinzione fra export intero e inquadrato. Al 200% reale sono stati verificati tastiera, scala bloccata e adattamento. Screen reader testing remains open. [Controlli a 390 px](../images/view-scale-mobile.png) · [Vista al 200%](../images/view-scale-zoom200.png)

### Contratto BC-018 · Parti visibili

**Parti visibili** parte chiuso accanto a **Inquadratura**. Le spunte sono raggruppate per famiglia e appaiono quando la proiezione include il componente. Le ruote condividono lo stato con l’ispettore. Il ripristino è esplicito. In pianta la precedenza del filtro del carro è spiegata dove si trovano le spunte di sella e trasmissione. [Contratto](drawing-view.md#parti-visibili)

Le prove coprono tastiera, conservazione dell’inquadratura, sincronizzazione dell’ispettore, cambio vista e progetto, salvataggio e differenze fra export e tavola. Il pannello è stato verificato a 390 px e con zoom effettivo al 200%. Resta da provare con uno screen reader. [Pannello a 390 px](../images/drawing-parts-mobile.png) · [Vista al 200%](../images/drawing-parts-zoom200.png)

### Contratto BC-018 · Vista ausiliaria del carro

In **Pianta carro**, **Parti visibili** offre la separazione opzionale dei filtri. Le spunte e l’ispettore Ruote descrivono la proiezione corrente. Tornando alla laterale si ritrovano le impostazioni comuni. Con una trasmissione montata, **Linea catena in pianta** parte chiuso nella scheda Pedivelle e trasmissione e mostra le tre quote della combinazione attiva. Nessun campo di progetto è richiesto. [Contratto](drawing-view.md#vista-ausiliaria-del-carro)

Verificati da tastiera cambio vista, separazione, ritorno ai filtri comuni, ripristino, ricalcolo dello scarto e riapertura del progetto. Al 200% reale sono stati verificati il cambio vista, la spunta indipendente e la lettura delle quote. Resta la prova con screen reader. [Filtri a 390 px](../images/rear-view-filters-mobile.png) · [Quote a 390 px](../images/rear-view-chainline-mobile.png) · [Zoom al 200%](../images/rear-view-zoom200.png)

### Livrea del telaio

**Progetto → Colori e decal** apre un editor con il colore base in primo piano. Le eccezioni per parte e le decal sono in gruppi richiudibili. Per ogni decal, tubo, colore, posizione e dimensione sono visibili. Rotazione e scostamento si aprono quando servono. L’importazione non valida lascia intatta la bozza. Applica registra una sola modifica annullabile e riporta il focus al comando.

Verificati apertura e applicazione da tastiera, importazione e correzione di un logo, annulla/ripeti, riapertura JSON, desktop, 390 px e zoom browser effettivo al 200%. La prova con screen reader resta aperta. [Contratto](frame-appearance.md) · [Dialogo a 390 px](../images/frame-appearance-mobile.png) · [Disegno su desktop](../images/frame-appearance-desktop.png)

### Template riutilizzabili

**Progetto → Template riutilizzabili** apre il selettore del file. Dopo la lettura, il nome del file rimane visibile e il riepilogo chiarisce quale gruppo verrà sostituito. La creazione di un template dal documento corrente è in un gruppo richiudibile. Un file errato lascia il progetto intatto e porta il focus al messaggio. Una singola azione annullabile applica il template. Se il nuovo progetto non ha un cockpit, Studio torna alla laterale.

Verificati download, apertura, errore di versione, rifiuto di quote incomplete, correzione, annullamento, ritorno del focus ed eliminazione del cockpit da tastiera. Provati desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](project-templates.md) · [Dialogo a 390 px](../images/project-templates-mobile.png)

### Preferenze di Studio

**Preferenze** si trova nella testata perché riguarda il browser. Vista iniziale, griglia del disegno e testo dell’editor sono in primo piano. I valori delle tavole e il trasferimento JSON sono in gruppi richiudibili. L’importazione prepara una bozza. Salva rende attive le modifiche e riporta il focus alla testata. Un file non valido lascia la bozza intatta e il messaggio raggiungibile.

Verificati tastiera, ricarica, import non valido e recupero, annullamento, esportazione JSON, griglia del disegno separata da quella della tavola, desktop, 390 px e zoom browser reale al 200%. Screen reader da verificare. [Contratto](studio-preferences.md) · [Dialogo a 390 px](../images/studio-preferences-mobile.png)

### Archivio locale

**Progetto → Archivio progetti** apre le revisioni locali. **Archivia revisione corrente** è l’azione principale. Ricerca e paginazione mostrano le voci senza aprire un progetto. Ogni riga distingue revisione, data e tipo e offre **Apri**, **Confronta** e **Scarica JSON**. **Confronta** legge la revisione selezionata come riferimento nel dialogo esistente, mostra il suo identificatore di archivio e conserva progetto corrente e cronologia di annullamento. Chiudendo il confronto si torna alla stessa riga; se la lettura fallisce, l’archivio mostra l’errore e consente di riprovare. Apri rispetta la conferma sulle modifiche non salvate. Dopo l’apertura il focus va a Dimensioni primarie. Un errore di ricerca lascia disponibili le voci già lette e permette di riprovare. Il nuovo confronto è verificato da tastiera a 390 px e in reflow a 720 px, con recupero da errore, identità della revisione e annulla/ripeti; zoom browser reale e screen reader per questo percorso restano da verificare.

Verificati tastiera, recupero dopo un errore del servizio, persistenza dopo ricarica, doppio salvataggio, riapertura di una revisione precedente, riapertura del JSON scaricato, desktop, 390 px e zoom reale al 200%. Screen reader da verificare. [Contratto](project-archive.md) · [Dialogo a 390 px](../images/project-archive-mobile.png)

### Controlli geometrici UCI

**Quote a terra → Controlli UCI** apre un rapporto dimensionale con l’edizione della regola, il collegamento alla fonte e l’origine di ciascuna misura. Le misure mancanti e l’inserimento manuale sono in gruppi richiudibili. Dopo una modifica, il risultato precedente resta visibile e il download riprende dopo il ricalcolo. Un errore indica la misura da correggere. Il confronto resta in lettura e conserva il progetto corrente.

Verificati tastiera, errore e recupero, limite della larghezza manubrio, download JSON, ritorno del focus, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](uci-checks.md) · [Dialogo a 390 px](../images/uci-checks-mobile.png)

### Simulazione CNC della sgolatura

**Tubi e costruzione → Sgolature → Simula percorso CNC** apre un dialogo separato. La giunzione e il profilo macchina sono in primo piano, con un esempio scaricabile. Il calcolo porta il focus al grafico e mostra contorno, centro utensile, corse e tempo di avanzamento stimato. I download compaiono disponibili dopo un calcolo riuscito e si disabilitano al cambio di giunzione o profilo. Un errore di corsa permette di ricaricare il profilo nello stesso dialogo. Chiudi riporta il focus al comando.

**Entrambe le estremità** parte chiuso e propone solo il capo opposto compatibile con un tubo diritto. Per i foderi curvi resta la simulazione locale del capo selezionato. Dopo un calcolo in coppia, **Estremità visualizzata** cambia grafico e programma da scaricare. Il rapporto JSON conserva entrambi. Il percorso è verificato da tastiera, con corsa insufficiente e recupero, su desktop, a 390 px e al 200% di zoom reale. [Contratto](miter-cnc.md)

Il profilo di esempio per la foratura è dentro **Entrambe le estremità**. **Coordinate di foratura** parte chiuso e mostra X/A per attacco e le tre quote Z dopo un calcolo valido. Il pulsante per il terzo programma compare solo quando disponibile. Cambiare giunzione o profilo invalida il risultato e nasconde il download. [Contratto](miter-cnc.md#foratura-degli-attacchi)

Verificati tastiera, errore e recupero, download, invalidazione dell’anteprima, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](miter-cnc.md) · [Dialogo a 390 px](../images/miter-cnc-mobile.png)

### Fit assistito

**Ciclista → Fit assistito** apre il confronto tra le quote della bici e le misure inserite; non contiene editor antropometrici. La quota scelta mostra solo le misure pertinenti e conserva i valori quando si cambia quota nello stesso dialogo. Lo schema JSON è in una sezione richiudibile. Un file errato lascia attivo lo schema precedente con i suoi valori. Il risultato distingue attuale, obiettivo, scarto, input mancanti o stimati e motivo di un eventuale blocco. Il focus va al risultato e **Applica quota** resta disponibile solo per il confronto corrente. Dopo l’applicazione, le quote si rileggono dal progetto aggiornato. Chiudi riporta il focus al comando.

Verificati apertura e azioni da tastiera, confronto prima dell’applicazione, importazione non valida e recupero, stima, applicazione, annulla/ripeti, salvataggio e riapertura, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](fit-advisor.md) · [Dialogo a 390 px](../images/fit-advisor-mobile.png)

### Postura e pedalata

**Ciclista** apre lo studio di postura nel pannello stesso: mostra la fase e l’inclinazione del busto per prime. Le misure anatomiche e il profilo del piede sono in sezioni richiudibili. Il dialogo indica i componenti da aggiungere quando mancano gli appoggi. Il grafico distingue i lati anche dal tratteggio e le quote leggibili riportano angoli e appoggi fuori portata. Un errore mantiene le misure modificabili e disabilita salvataggio e download. Le impostazioni si salvano nel progetto con un’azione annullabile. La fase resta temporanea.

Verificati tastiera, ritorno del focus, componenti mancanti e recupero, profilo con fasi duplicate e correzione, download, annulla/ripeti, riapertura e rimozione, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](rider-study.md) · [Dialogo a 390 px](../images/rider-study-mobile.png)

### Dal fit al manichino

**Ciclista → Avatar: rilievo articolare** apre il rilievo, l’unico editor delle lunghezze dell’avatar (non misure del fit; le misure del corpo stanno in **Profilo del ciclista**); non è raggiungibile da Sella né dal Fit assistito. Gli schemi personalizzati possono usare misure stimate e mostrare risultati parziali. **Origine delle quote del manichino** raccoglie le formule e la provenienza dei dati in una sezione richiudibile. L’azione di salvataggio richiede un risultato completo e valido. I valori applicati sono lo stesso dato dello studio di postura, che si rilegge subito: c’è un solo stato salvato.

Verificati tastiera, misura mancante, schema personalizzato con stima, visualizzazione dell’origine, applicazione, lettura in Postura, annullamento, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](fit-advisor.md#misure-del-manichino) · [Dialogo a 390 px](../images/fit-anatomy-mobile.png)

### Riproduzione della pedalata

Sopra il grafico di **Postura e pedalata**, **Riproduci un giro** avvia una singola rotazione dalla fase corrente. Il comando diventa **Pausa**, mantiene il focus e lascia la posa leggibile. Il cursore e le misure interrompono la riproduzione quando vengono modificati. L’annuncio di stato cambia all’avvio e alla pausa. Il grafico mantiene la stessa inquadratura durante tutto il giro. **Scarica giro JSON** riusa la sequenza già calcolata, oppure la prepara senza avviare la riproduzione.

Verificati tastiera, pausa e ripresa, fine del giro, modifica durante la riproduzione, chiusura, export, riuso di una singola richiesta, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](rider-study.md#riprodurre-un-giro) · [Dialogo a 390 px](../images/rider-playback-mobile.png)

### GIF della pedalata

**GIF della pedalata** è una sezione richiudibile sotto il grafico. I controlli esplicitano fotogrammi, pixel, millisecondi e ripetizione. L’export usa la posa corrente, mette in pausa la riproduzione e indica calcolo, codifica ed esito accanto al comando. Le misure del progetto e la bozza restano disponibili. Il focus torna a **Scarica GIF** quando la codifica lo ha spostato.

Verificati tastiera, valori fuori intervallo e correzione, fase e busto della bozza, download con nome e larghezza corretti, ripetizione disattivata, ritorno del focus, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](drawing-morph.md#gif-della-pedalata) · [Controlli a 390 px](../images/rider-gif-mobile.png)

### Dima ovale e sterzo conico

**Tubi e costruzione → Sgolature → Studia una giunzione** mostra le dimensioni della sezione ovale nel risultato. **Diametri dello sterzo per la dima** compare solo per le giunzioni allo sterzo e resta chiuso all’apertura. Il comando di studio attiva i due diametri in millimetri. Modificarli invalida l’anteprima precedente. Anteprima e file usano gli stessi valori. L’applicazione al modello 3D è disponibile con le quote del progetto.

Verificati tastiera, limite del diametro, correzione, riuso dei diametri nel PDF, cambio giunzione, ritorno del focus, desktop, 390 px e zoom Chrome reale al 200%. Screen reader da verificare. [Contratto](miter-templates.md) · [Dialogo a 390 px](../images/miter-oval-mobile.png)


### Preset e dettaglio della visibilità

**Parti visibili** parte chiuso. Chi ispeziona il telaio può applicare **Telaio e forcella** e ritrovare le spunte aggiornate. **Ripristina visibilità** riporta tutte le proiezioni ai valori iniziali. I due comandi annunciano l’esito. I dettagli delle ruote appaiono accanto alle spunte pertinenti e mantengono il valore quando la ruota è nascosta. Le piante possono usare filtri distinti. La pianta cockpit espone **Quote geometriche** per larghezza e avancentro dell’attacco. Le scelte cambiano lo SVG esportato e restano nella sessione di Studio. [Contratto](drawing-view.md#parti-visibili)

La prova browser copre preset e recupero, selezione da tastiera dei livelli ruota, cambio e ripristino dei profili, riapertura del JSON, SVG filtrato e tavola con geometria intera. Il layout è verificato a 1366 e 390 px, a 720 px di reflow e a zoom reale 200% in Chromium. Lo screen reader resta da verificare. [Prova browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)


### Linea catena in pianta

Il riepilogo **Linea catena in pianta** parte chiuso e compare con una trasmissione montata. **Riferimento** parte dalla marcia attiva e permette di leggere le medie. **Mostra quote nel disegno** parte spento. La scelta e le quote restano disponibili quando si cambia proiezione o si chiude il dettaglio. Le impostazioni si azzerano all’apertura di un progetto. Le prove verificano tastiera, 390 px, reflow, zoom reale 200%, cambio di pignone, stabilità delle medie, rimozione delle quote dall’export e riapertura. Screen reader da verificare. [Contratto](drawing-view.md#vista-ausiliaria-del-carro)


### Template di visibilità

In **Progetto → Template riutilizzabili**, **Visibilità del disegno** è una scelta del dettaglio **Crea un template dal progetto**, inizialmente chiuso. Il riepilogo di import spiega che il template sostituisce i filtri della vista. Un profilo non valido porta il focus al messaggio di errore e conserva le impostazioni correnti. Il successo restituisce il focus al comando di apertura. Il ripristino si trova in **Parti visibili**. [Contratto](project-templates.md#visibilità-del-disegno)

Verificati passaggio fra due assiemi, recupero da un profilo invalido, ripristino di filtri attivi e disattivati, JSON invariato ed export SVG filtrato. Le prove in Chromium coprono tastiera, desktop, 390 px, reflow e zoom reale 200%. Lo screen reader resta da verificare. [Prova browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)


### Template del ciclista

**Misure e posa del ciclista** è disponibile in **Progetto → Template riutilizzabili** per gli assiemi. Il riepilogo distingue una sostituzione delle impostazioni dalla loro rimozione. Il recupero da un template invalido restituisce il focus all’errore, conserva l’assieme e permette di scegliere un altro file. L’applicazione si può annullare e ripetere. [Contratto](project-templates.md#misure-e-posa-del-ciclista)

Verificati trasferimento tra due assiemi, recupero da misure fuori intervallo, annullamento, ripetizione e riapertura. Le prove Chromium coprono tastiera, 390 px, reflow e zoom reale 200%. Lo screen reader resta da verificare. [Prova browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)


### Template di tavola e cartiglio

Il dettaglio **Crea un template dal progetto** include **Tavola e cartiglio**. Il riepilogo d’importazione indica dove trovare i campi aggiornati. Un template invalido restituisce il focus all’errore e conserva la configurazione precedente. Un titolo vuoto mantiene il nome del progetto aperto. Verificati trasferimento tra due progetti, scala invalida, anteprima, tastiera, desktop, 390 px, reflow e zoom reale 200%. Lo screen reader resta da verificare. [Contratto](project-templates.md#tavola-e-cartiglio)


### Template della foto calibrata

In **Confronta → Foto calibrata**, **Template di calibrazione** parte chiuso e compare dopo l’apertura della foto. Il download si attiva dopo una calibrazione applicata. Il recupero indica se riaprire la foto originale o correggere il file. Un errore conserva l’allineamento precedente e permette di riprovare. [Contratto](drawing-comparison.md#template-della-foto-calibrata)

Verificati riuso su una seconda bici, foto diversa a parità di risoluzione, foto originale rinominata, rifiuto di punti coincidenti e conservazione dell’ultima calibrazione. Le prove Chromium coprono tastiera, desktop, 390 px, reflow e zoom reale al 200%. Lo screen reader resta da verificare. [Prova browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)


### CSV delle differenze tra revisioni

**Fonti a confronto** compare come dettaglio chiuso quando le evidenze del telaio differiscono. Ogni riga distingue riferimento e corrente, compresa l’assenza di evidenza; fonti e note restano testo. Non è un editor delle assunzioni. [Contratto](drawing-comparison.md#fonti-a-confronto)

**Scarica differenze CSV** è in **Confronta → Quote a confronto**, inizialmente chiuso. Il comando è disponibile quando ci sono due revisioni valide e il confronto è pronto. Il CSV contiene le righe della vista e identifica entrambe le revisioni con l’impronta completa. Se il file di riferimento è invalido, Studio conserva il confronto precedente. [Contratto](drawing-comparison.md#esportare-le-differenze)

Verificati recupero da riferimento invalido e download da tastiera su desktop, 390 px, reflow e zoom reale al 200%. Il CSV è stato letto con un parser indipendente e confrontato con CLI e MCP. Lo screen reader resta da verificare. [Prova browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)


### Controlli continui dei tubi

In **Profili e curve**, l’ispettore distingue un inviluppo analitico verificato da un esito inconcludente. Il limite inferiore della parete compare nel dettaglio **Sezione del tubo** e si riferisce all’intero taglio. Il messaggio non modifica il progetto. [Contratto](advanced-tubing.md#controlli-continui-sul-profilo)

Verificati profilo rastremato, sezione e messaggio nel pannello, mantenimento del disegno dopo input invalido e riapertura. Il percorso browser copre tastiera, desktop, 390 px, reflow e zoom reale al 200%. Lo screen reader resta da verificare. [Prova browser](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs)

## Tolleranze degli appoggi

In **Distinta e masse → Baricentro e reazioni a terra**, le tolleranze si aprono in un dialogo. Le quote nominali restano visibili nel rapporto. Il dialogo distingue asse e raggio anteriore e posteriore, richiede la fonte e consente di rimuovere le tolleranze in un’unica azione. Se la geometria è indeterminata, il rapporto spiega quale condizione impedisce di calcolare i limiti. [Contratto](mass-bom.md)

## Lingua dell’interfaccia

In **Preferenze**, **Lingua dell’interfaccia** si applica quando si salvano le preferenze. Il focus torna al pulsante di ingresso. Il cambio conserva progetto, sezione aperta, quote inserite e cronologia. La preferenza è locale al browser e viaggia nel JSON delle preferenze come `ui_language`. I file di preferenze precedenti partono in italiano. La lingua del cartiglio si controlla separatamente.

Studio offre italiano, inglese, tedesco, spagnolo, francese e portoghese europeo. Le quote di riepilogo usano la virgola in italiano, tedesco, spagnolo, francese e portoghese europeo e il punto in inglese. Date e conteggi seguono le convenzioni della lingua selezionata. Il documento e i nomi scelti dall’utente restano identici. Il controllo offline riguarda la sessione già avviata.

Per estendere la copertura, aggiungi una chiave che descriva il significato del messaggio in `messages.js` e inserisci i testi in `messages-de.js`, `messages-es.js`, `messages-fr.js` e `messages-pt.js`. Conserva gli stessi segnaposto in ogni lingua. Nel markup associa il nodo con `data-l10n`, oppure usa `data-l10n-aria-label` o `data-l10n-title` per gli attributi. Per messaggi dinamici usa `bindMessage` quando il testo deve aggiornarsi anche al cambio di lingua. Mantieni fuori dal catalogo nomi di progetti, parti, note e dati importati. Il runner Studio verifica la copertura delle chiavi, i segnaposto e i flussi di cambio lingua in inglese, tedesco, spagnolo, francese e portoghese europeo. Per aggiungere una lingua, registrane il catalogo in `i18n.js`, la risorsa nel server Studio e le opzioni nelle preferenze. Aggiungi la lingua ai render che generano le etichette delle viste, delle tavole e delle animazioni.

Le etichette generate nelle viste laterale, pianta del carro e pianta cockpit cambiano sul disegno corrente, anche offline. Inquadratura e selezione rimangono disponibili. SVG, immagini e DXF della vista corrente usano la lingua dell’interfaccia. Il DXF conserva la grafia come contorni sul livello delle etichette e mantiene la geometria a scala reale. Il dialogo **Tavola in scala** usa la lingua dell’interfaccia per i propri comandi e stati. Per la tavola generata, l’opzione **Lingua del cartiglio** governa anche le etichette della vista sulla tavola.

Le schede **Ruote**, **Freni**, **Forcella**, **Serie sterzo**, **Attacco**, **Manubrio**, **Reggisella** e **Sella** localizzano controlli, opzioni e risultati principali. Il cambio lingua conserva componente selezionato e posizione corrente. Il percorso verificato comprende modifica dell’attacco, sospensione, selezione della ruota e reggisella telescopico. Le analisi specialistiche raggiungibili da questi pannelli hanno una localizzazione separata.

In **Trasmissione** sono localizzati anche i rapporti, i dettagli di corona e pignone, i deragliatori, le scarpe e il dimensionamento di catena e cinghia. In **Freni** sono tradotti le opzioni disco e pattino, le quote e il controllo del montaggio sul ponticello. Il cambio lingua aggiorna testi, unità di presentazione e nomi accessibili delle azioni sulle righe mantenendo il rapporto scelto e il pannello aperto. Il runner verifica aggiunta di una corona sulla griglia, selezione di un pignone, deragliatore, risultato della catena e modifica del diametro disco.

In **Progetto**, archivio, template riutilizzabili e livrea usano la lingua dell’interfaccia. L’archivio adatta formato di data e ora e singolare o plurale del conteggio. Nomi, identificativi e contenuto delle revisioni sono conservati. L’anteprima del template spiega quali dati sostituisce. La livrea conserva le scritte e i loghi inseriti. I dettagli diagnostici restituiti dal motore o dal servizio possono ancora essere in italiano.

## Navigazione per attività e recupero

**Vai a un’attività** parte chiuso nella testata. Chi cerca un risultato può raggiungere quote telaio, ruote, verifica della sterzata ed export usando il nome dell’attività. Chi conosce l’ispettore continua a usare i pannelli e la selezione dal disegno. Apertura e salvataggio JSON rimangono azioni dirette. I dettagli tecnici si aprono nel pannello di destinazione. La scelta di una scorciatoia mantiene progetto e inquadratura.

Nell’ispettore **Vai al disegno** porta il focus alla vista. Accanto al disegno **Torna all’editor** riapre, quando serve, il pannello dell’ultimo campo utilizzato e restituisce il focus. Con una quota non valida, l’ispettore mostra il motivo anche dopo la chiusura del gruppo interessato. **Vai al campo da correggere** riapre il gruppo. **Ripristina quote valide** recupera la geometria e rimette il focus sul campo quando è disponibile. Sterzata ed export riprendono dopo la correzione.

### Confronto con la baseline

Con la fixture `assembly_flat.json`, apri il file dal selettore, chiudi Geometria aprendo Progetto, porta il reach a 403 mm, seleziona la ruota anteriore e porta l’altezza della gomma a 43 mm. Apri lo studio della sterzata e attendi la posa a 0°. Chiudi lo studio e salva il JSON. Per misurare il ritorno al campo, riparti con il focus sul reach. Nella baseline `c0bdbfb` raggiungi il disegno con Maiusc+Tab e torna al reach con Tab. Nella revisione raggiungi allo stesso modo **Vai al disegno** e **Torna all’editor**, contando anche i due Invio.

| Compito | Azioni nella baseline | Azioni con la nuova navigazione |
| --- | ---: | ---: |
| Aprire il progetto | 2 | 2 |
| Modificare il reach da un altro pannello | 2 | 3 |
| Selezionare e regolare la ruota anteriore | 3 | 4 |
| Aprire la verifica della sterzata | 2 | 2 |
| Salvare il JSON | 1 | 1 |
| Tornare al reach dopo aver raggiunto il disegno, solo tastiera | 12 | 7 |

Le prime cinque righe contano le azioni sui controlli, senza il Tab necessario per raggiungerli. La sesta conta tutte le pressioni. I conteggi coincidono a 1366, 390 e 720 px. Il percorso esperto dai pannelli conserva le azioni della baseline. Nell’esecuzione automatica il ritorno disegno–campo passa da 57–70 a 35–36 ms. Gli altri tempi sono dominati dal selettore del file e dalle risposte del motore. La misura riguarda l’esecuzione automatica. Restano da misurare i tempi di orientamento delle persone e il percorso con lettore di schermo.

Nella baseline la verifica si trova nel gruppo Forcella e cockpit e un errore chiuso richiede di ritrovare il gruppo. Le prove della revisione controllano la selezione della ruota da disegno e da elenco, il campo invalido con il gruppo chiuso, il focus, annulla e ripeti, export SVG e salvataggio con riapertura. Verificati mouse su desktop, tastiera a 390 e 720 px e Chrome a zoom reale 200%. La prova ripetibile è `exerciseStudioTaskNavigation` nel [runner Studio](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_ux_smoke.cjs).

## Identità visiva di Studio

La revisione #69 confronta due prototipi sulla stessa bici. La direzione scelta usa una testata blu notte, superfici chiare da tavola e riferimenti ambrati. Il prototipo alternativo applicava una tavolozza più calda e titoli con grazie. La scelta conserva una gerarchia compatta nel workspace e distingue i comandi dalle linee della bici. Il nuovo marchio riprende la forma del telaio.

I token all’inizio di `studio.css` governano superfici, testo, focus, selezione, errori e raggi dei controlli. Usare questi token e i componenti già disponibili per i nuovi pannelli. La navigazione per attività resta nella testata. Le quote principali hanno cifre tabulari e la quota BB del disegno laterale aumenta nei layout stretti. La vista attiva ha una sottolineatura e le selezioni di ruote e componenti hanno un segno di spunta. Nello studio dello sterzo i contorni continuo, tratteggiato e puntinato distinguono gli ingombri anche senza colore. Gli stati di errore mantengono testo e collegamenti di recupero.

| Flusso e viewport | Prima | Dopo |
| --- | --- | --- |
| Disegno e ruota selezionata, 1440 px | [Baseline](../images/studio-identity-baseline-drawing-1440.png) | [Revisione](../images/studio-identity-candidate-drawing-1440.png) |
| Disegno e quota BB, 390 px | [Baseline](../images/studio-identity-baseline-drawing-390.png) | [Revisione](../images/studio-identity-candidate-drawing-390.png) |
| Sterzata a 28°, 390 px | [Baseline](../images/studio-identity-baseline-analysis-390.png) | [Revisione](../images/studio-identity-candidate-analysis-390.png) |

La baseline è il commit `8933bbb`. Le schermate usano `tests/fixtures/core_contract/v1/assembly_flat.json`. La prova `exerciseStudioVisualIdentity` verifica la dimensione resa della quota BB, il focus e gli stati con colori forzati, le tre trame dello sterzo, la modifica della ruota e l’assenza di scorrimento orizzontale. Passata a 1366, 390 e 720 px e con Chrome a zoom reale 200%. La preferenza per movimento ridotto annulla le transizioni dei comandi. Le riproduzioni di studio partono su richiesta.

Alternando l’altezza della gomma fra 42 e 43 mm, su dodici modifiche dopo il riscaldamento la mediana tra immissione e anteprima è rimasta 125 ms su desktop. A 390 px è passata da 125 a 124 ms. La misura locale include il ritardo di aggiornamento già presente e riguarda questo solo flusso. Restano le prove con lettori di schermo e con progetti più estesi. L’aggiornamento è di presentazione e mantiene i contratti di progetto e di esportazione.

## Aggiungere una lingua di Studio

1. Aggiungi il codice lingua e il nome nel selettore `#preferences-ui-language`. Aggiungi lo stesso codice alle scelte di `ui_language` in `preferences.js` e alla selezione in `i18n.js`. Il valore iniziale resta italiano per i file precedenti.
2. Aggiungi una traduzione con gli stessi segnaposto a ogni voce in `messages.js`. Verifica regole del plurale, decimali, date e nomi accessibili. Mantieni nomi di progetto, dati di catalogo e valori numerici nei formati originali.
3. Aggiorna i generatori di presentazione per le etichette delle viste e degli export che seguono la lingua dell’interfaccia. La lingua del cartiglio è una preferenza separata. Conserva i valori già accettati dai file e dai comandi.
4. Esegui `exerciseStudioEnglish` con il runner di Studio. Il controllo del catalogo legge tutte le lingue del selettore e segnala chiave e lingua se una stringa manca o cambia segnaposto. Aggiungi una prova del nuovo flusso, compresi persistenza, recupero dagli errori e lavoro offline dopo l’avvio.

## Lingua degli studi di ingombro

Sterzata, corsa della forcella e inclinazione seguono la lingua di Studio per comandi, legenda, risultati e nomi accessibili. Le quote visualizzate seguono la convenzione decimale della lingua. Il GIF dello sterzo usa la stessa lingua per le scritte dei fotogrammi. L’operazione `studio.steering_animation` accetta `language: "it"` o `"en"`; senza il campo restituisce le scritte storiche. Pose, camera, ingombri e documento sono identici tra le lingue. I messaggi generici del motore possono ancora usare la propria lingua.

Nella corsa della forcella, l’angolo facoltativo sta in **Precisione del calcolo** e il risultato mostra l’angolo effettivamente calcolato. Un valore fuori intervallo riapre le impostazioni.

Le prove includono ripresa da un angolo non valido, scansione e posa critica, GIF con due angoli distinti, inclinazione e fine corsa. Verificati tastiera, assenza di scorrimento orizzontale e ritorno al controllo a 1366, 390 e 720 px e con zoom reale al 200%. La prova nativa confronta pose e camera nelle due lingue.

## Lingua dei profili e della costruzione

**Profili e curve**, **Sezione del tubo**, **Manicotti del piantone** e **Topologia del telaio** usano la lingua di Studio per controlli, riepiloghi, messaggi di convalida dell’editor e nomi accessibili. Il cambio lingua aggiorna il rapporto della sezione corrente, compresi decimali e posizione sul grezzo. Il tubo selezionato e la stazione rimangono aperti. Fonti inserite dall’utente, codici di catalogo, identificativi dei tubi aggiuntivi e valori salvati sono dati del progetto.

La prova inglese aggiunge un profilo ovale con una piega, verifica la parete nominale nelle due lingue sulla stessa stazione, recupera da una sezione aero non valida, applica un manicotto e corregge gli attacchi di un tubo aggiuntivo. Verificati tastiera, assenza di scorrimento orizzontale e zoom reale al 200%. Carro, accessori e lavorazioni hanno dialoghi separati. Alcuni messaggi generici del motore possono ancora apparire nella propria lingua.

## Lingua del fit e della postura

**Fit assistito** traduce i due rilievi integrati, le quote, le ragioni di indisponibilità note e il rapporto delle formule. Gli schemi personalizzati mantengono il nome, le etichette e il contenuto JSON. I valori mostrati usano la convenzione decimale di Studio. L’applicazione scrive gli stessi dati del progetto nelle due lingue.

**Postura e pedalata** localizza controlli, misure, ciclo, legenda e stati del GIF. L’operazione `studio.rider_animation` accetta una lingua facoltativa `it`, `en`, `de` o `es` per le scritte dei fotogrammi. Senza il campo conserva il testo storico. Pose, camera e dati del progetto restano identici. I messaggi generici del motore possono ancora usare la propria lingua.

Le prove coprono misure mancanti, decimali nelle formule, riapertura ed export di uno schema personalizzato, applicazione al manichino, riproduzione e GIF. Verificati tastiera, 390 px, reflow e zoom reale al 200%. La prova nativa controlla anche le scritte dei fotogrammi, la geometria e l’equivalenza CLI/MCP del flusso già disponibile.

## Lingua delle quote di costruzione e dei controlli UCI

La tabella conserva i gruppi di quote, le colonne scelte e l’ordine dei progetti. Le etichette, i conteggi e gli errori più comuni seguono la lingua di Studio. Un errore di schema indica il file da correggere e, se disponibile, il percorso nel documento. Il CSV conserva intestazioni stabili, valori decimali, revisioni e nomi dei progetti per l’uso con gli strumenti di officina.

I controlli geometrici UCI localizzano i comandi, le misure, i risultati, le fonti e i limiti. Il rapporto JSON resta quello del motore, comprese le sue etichette. Una misura non valida mantiene i dati inseriti e il rapporto precedente, con un messaggio che identifica la misura. La localizzazione non cambia il profilo del regolamento né la verifica delle quote.

## Lingua del confronto tra revisioni

Comandi, allineamento, quote a confronto, calibrazione e messaggi del morph seguono la lingua di Studio. Il cambio lingua conserva la revisione fissata, la foto e le coordinate già inserite. Lo SVG localizza le etichette accessibili e il CSV traduce le descrizioni delle quote. Intestazioni, identificativi, valori, nomi di progetto e allineamento geometrico restano dati stabili. Il GIF mostra le stesse geometrie. CLI e MCP usano l’italiano quando la lingua è omessa e accettano inglese, tedesco, spagnolo, francese e portoghese europeo su richiesta.

## Lingua delle quote e note

L’editor delle annotazioni e il selettore sul disegno localizzano tipi, riferimenti, suggerimenti, misure e messaggi di correzione. Le etichette scritte dall’utente, i riferimenti geometrici e gli identificativi restano dati del progetto. La prova verifica il recupero da punti coincidenti, l’applicazione da tastiera e la riapertura dell’annotazione.

## Lingua della libreria parti

La libreria localizza famiglie, destinazioni, parametri e unità di presentazione, evidenze, anteprima di applicazione, stati ed errori noti. Nomi, riferimenti, identificativi, revisioni e dati dei preset restano quelli della fonte o della libreria personale. L’utente può verificare una parte prima di applicarla e recuperare da un file non valido senza perdere la raccolta.

## Lingua di attacchi e accessori

Il pannello localizza l’editor dei boss, la configurazione di parafanghi, pompa e portapacchi, i limiti dei controlli e i messaggi di recupero. Il cambio lingua aggiorna le quote e i risultati del pannello, senza modificare identificativi o valori salvati. I flussi di guide cavo e bagagli hanno editor separati.

## Lingua dell’officina e del carro

Distinta e riferimenti di officina, studio CNC ed editor del carro localizzano controlli, quote visualizzate e messaggi di recupero. Il CSV conserva le intestazioni del contratto e la simulazione conserva i programmi macchina canonici. L’editor del carro mantiene il componente selezionato, le quote e il documento mentre aggiorna le etichette. La prova usa una configurazione non valida, la correzione da tastiera e il salvataggio e la riapertura.

## Lingua della distinta e delle masse

Distinta, editor delle masse, baricentri e reazioni a terra localizzano controlli, stati, riepiloghi numerici e correzioni. Il cambio lingua mantiene la voce selezionata e conserva fonti, identificativi e valori nel progetto. I rapporti JSON e CSV conservano il contratto del motore.

Anche l’editor delle tolleranze degli appoggi e i relativi esiti seguono la lingua di Studio. La prova applica, corregge e rimuove le tolleranze preservando la fonte dichiarata e le reazioni nominali.

## Lingua di borse e carichi

Borsa nel triangolo, carico sul portapacchi e borse laterali localizzano quote, avvisi, percentuali e controlli di interferenza. La prova riapre i campi avanzati dopo un errore, conserva le coordinate salvate e riapre il JSON con gli stessi ingombri.

## Lingua dei filtri di disegno e della tavola

I filtri delle parti, i dettagli delle ruote e i preset di visibilità aggiornano le etichette senza cambiare l’inquadratura o le parti selezionate. Il messaggio di errore della scala segue la lingua di Studio. Cartiglio e quote stampate continuano a seguire la lingua scelta per la tavola. La prova verifica il recupero da una scala che eccede il foglio e l’export con cartiglio italiano mentre Studio è in inglese.

### Lingua delle quote di geometria e della linea catena in pianta

I messaggi di recupero delle quote di geometria, la descrizione della distanza ruota–piantone e gli aiuti per costruzione e ruote seguono la lingua di Studio. La linea catena in pianta mantiene riferimento, visibilità e marcia durante il cambio di lingua. Le misure nel pannello usano la convenzione decimale locale. Le quote del progetto e i valori dei controlli rimangono numerici.

La prova browser apre la linea catena da tastiera, cambia la lingua con quote visibili e verifica la stessa modalità e lo stesso progetto. Imposta quindi distanza e altezza del carro come quote pilotanti, verifica il messaggio per un’altezza irraggiungibile e ripristina la geometria valida.

### Lingua del recupero del motore

Gli errori di avvio e comunicazione del processo di calcolo e le istruzioni per
riprovare seguono la lingua di Studio. Studio mostra i messaggi inattesi e i dettagli del motore in originale. Anche
l'indisponibilità del modulo di esportazione ha un messaggio bilingue.

Il runner di recupero verifica italiano e inglese, risorsa WASM assente,
versione e catalogo non coerenti, servizio locale non raggiungibile, interruzione,
ripresa da tastiera e lavoro offline dopo l'avvio. Sono stati verificati 390 px,
desktop e reflow a 720 px. La prova inglese è passata anche in Chrome a
zoom reale del 200%. La verifica con screen reader resta da fare.

### Lingua di importazione, generazione 3D e dime

La revisione CSV e `.bcad` localizza le quote associate, gli avvisi riconosciuti e le indicazioni di recupero. I titoli della revisione preservano i nomi del file e del progetto. La generazione 3D localizza avanzamento, ripresa e risultati precedenti. La prova dei job simula le risposte del server e controlla identificativi, contenuto inviato e download.

Studio genera l’anteprima e le istruzioni di stampa delle dime SVG e PDF nella lingua dell’interfaccia. Il core accetta il campo facoltativo `template_language` in `frame.miter` e usa l’italiano quando il campo manca. Le prove verificano tracciati, riferimento da 100 mm, allineamento delle pagine e DXF identico. Resta da misurare una stampa fisica.

### Verifica del tedesco

La prova tedesca cambia lingua offline, controlla il focus, il formato di quote, date e plurali e scarica il disegno nella lingua selezionata. Verifica la riapertura dopo un JSON invalido, la lingua separata del cartiglio e le istruzioni di stampa delle dime. Le prove nativo e WASM confrontano SVG, PDF e DXF localizzati. Quote, progetti e tracciati di lavorazione conservano i dati originali.

## Anteprima di una generazione CAD

Apri **Esplora il modello 3D** nei risultati di una generazione. Studio chiede a SolidCraft la mesh del file nativo verificato per quella revisione. Il dialogo indica revisione e stato, conserva il progetto e mostra il modello con colori assegnati alla categoria dei corpi. La vista usa proiezione ortografica. Trascina o usa le frecce per ruotare, usa i pulsanti o + e − per lo zoom e premi 0 per ripristinare la vista.

Il caricamento parte all’apertura del pannello. Se fallisce, **Riprova** riavvia la richiesta e i file CAD restano scaricabili. La chiusura torna al controllo di partenza. La mesh è una rappresentazione per l’ispezione.

**Piano di sezione** parte chiuso. Attiva **Mostra sezione**, scegli l’asse normale X, Y o Z e sposta il piano fra gli estremi del modello. Puoi invertire il lato visibile. Il valore indica la posizione nel sistema CAD in millimetri. La vista mostra la superficie trattenuta e i segmenti d’intersezione fra piano e triangoli. Le sezioni inclinate, il riempimento dei contorni e la selezione libera di punti restano da implementare.

La prova browser verifica rendering, rotazione, zoom, ripristino, ripresa dopo risposta 503, indicazione della revisione precedente e attivazione, spostamento e inversione del piano. Una prova separata apre e seziona la mesh di una generazione SolidCraft già verificata.

## Verifica dello spagnolo

La prova usa **Español** nelle preferenze, controlla date, virgola decimale e plurali, scarica lo SVG dopo l’avvio offline e riapre il progetto dopo un JSON invalido. Lo Studio traduce le etichette delle viste, le tavole, i confronti e le animazioni. Le istruzioni delle dime mantengono la scala e i tracciati del modello. La lingua del cartiglio si sceglie separatamente. I riferimenti, le note e le revisioni del progetto conservano i dati salvati.

## Verifica del francese

La prova seleziona **Français** nelle preferenze e controlla il cambio di lingua a sessione già avviata offline, il ritorno del focus, quote con virgola decimale, date e plurali. Verifica la riapertura dopo un JSON invalido, il download del disegno, la scelta separata della lingua del cartiglio e le istruzioni di stampa delle dime. Il motore genera le etichette francesi anche per tavole, confronti, calibrazione e animazioni. Nomi, annotazioni e valori di progetto conservano i dati originali.

## Verifica del portoghese europeo

Studio mostra **Português (Portugal)** nelle preferenze. I formati del browser usano `pt-PT`, mentre i comandi e il contratto degli export accettano `pt`. La prova copre cambio lingua offline dopo il bootstrap, focus da tastiera, persistenza, ricarica, riapertura dopo un JSON invalido, virgola decimale, date e plurali. Controlla anche le etichette SVG, il cartiglio scelto separatamente e le istruzioni di stampa delle dime. I testi inseriti dall’utente e le quote restano invariati.

## Borsa nello studio della sterzata

In **Manubrio → Studia la sterzata**, scegli **Mani e leve rispetto al telaio e agli accessori**. Una borsa già configurata nel triangolo compare tra le coppie controllate nella posa corrente e nell’analisi dell’intervallo. Lo studio usa l’inviluppo della borsa risolto nel progetto. Le quote delle mani e delle leve restano nel dialogo, anche se cambi modalità, e il progetto resta invariato. Le cinghie, le dita e la deformazione della borsa richiedono verifiche separate.

## Preset della pompa da telaio

Apri **Progetto → Libreria parti** e scegli **Pompa da telaio**. La verifica mostra lunghezza estesa, corsa e diametro, poi chiede conferma. Se la pompa è già montata, le quote di installazione e la compressione restano quelle del progetto. Se la corsa del preset è troppo corta, l’anteprima spiega il motivo e si può scegliere un altro preset. I nuovi montaggi usano quote generiche da verificare.

## Modifica delle fonti delle quote

In **Progetto → Fonti delle quote**, il dialogo mostra solo quote numeriche presenti nel telaio e conserva le bozze quando cambi quota. Per una fonte misurata, importata o di catalogo, un riferimento mancante riporta il focus al campo da completare. **Salva fonti** applica tutte le bozze come singola modifica. Il confronto delle revisioni può mostrare il cambiamento di provenienza anche a geometria invariata.

### Sterzata delle guaine

In **Passaggio cavi e tubi**, **Studia sterzata guaine** apre uno studio temporaneo. I punti liberi da ruotare si scelgono per percorso; le guide sono indicate come fisse. Intervallo e passo sono modificabili. I risultati distinguono pose fattibili e non fattibili e mostrano limiti solo per le pose fattibili campionate. Modifica dei dati e cambio progetto invalidano il rapporto; la chiusura restituisce il focus. Non sono verificati pose intermedie, lunghezza costante, gioco, attrito o collisioni. Verificati tastiera, errori e recupero, risultato obsoleto, cinque guaine, pose tutte non fattibili, progetto invariato, 390 px e reflow a 720 px. Lo stesso flusso è passato con zoom reale al 200% in Chrome (720 px CSS, DPR 2). Screen reader da verificare. [Contratto](cable-routing.md#studio-di-sterzata-campionata)

### Controlli da rivedere

Accanto allo stato del progetto, **Controlli da rivedere** appare solo se l’ultima anteprima valida ha voci aperte. Attivarlo apre **Progetto**, espande il dettaglio e porta il focus al riepilogo. Le righe rimandano al diametro asse forcella mancante, alle sovrapposizioni nel modello di parafango o portapacchi e alle sovrapposizioni laterali tra ruota posteriore e piantone o scatola movimento. La riga della ruota si attiva se il valore negativo supera l’eventuale scostamento del contorno dichiarato dal motore. Ogni comando porta il focus alla quota o al pulsante pertinente. Il conteggio segue le correzioni e sparisce quando le voci sono risolte. La lista si ricava dall’anteprima e rimane separata dal JSON di progetto. I controlli riguardano le geometrie nominali elencate. [Distanza ruota–piantone](rear-wheel-gap.md)

Una voce per fodero segnala anche le sovrapposizioni accertate tra il suo inviluppo di studio e quelli della trasmissione, comprese le pedivelle nel giro completo e gli ingombri dichiarati di corone e pignoni. Il comando seleziona il fodero e apre la tabella degli ingombri. Una sovrapposizione degli inviluppi conservativi richiede verifica delle parti reali: non prova una collisione fisica. I risultati incerti o non disponibili non vengono presentati come sovrapposizioni.

Il test browser apre il dettaglio dal comando con Spazio, raggiunge le quote con Invio e verifica che il conteggio si aggiorni dopo le correzioni. Verifica anche il focus, il salvataggio e la riapertura del progetto. Provato a 390, 720 e 1366 px e in Chrome al 200%. La verifica con screen reader rimane aperta.

La prova in browser parte da tre voci, naviga da tastiera ai tre controlli, corregge asse e parafango, poi salva e riapre il progetto. Verificati 390, 720 e 1366 px e Chrome con zoom reale al 200% (720 px CSS, DPR 2). Lo screen reader resta da verificare.

### Corsa e intervallo di sterzo

Nel dialogo **Corsa della forcella**, **Intervallo di sterzo e compressione** parte chiuso. Il risultato a sterzo fisso resta il primo percorso; la verifica congiunta ha campi, stato e risultato distinti. Modificare un input segnala il risultato a sterzo fisso come da ricalcolare e nasconde quello congiunto precedente; la griglia oltre 256 pose invita ad aumentare un passo. Il rapporto indica le parti modellate e mostra la peggiore posa campionata senza presentarla come minimo esatto. Verificati da tastiera intervallo invalido e recupero, griglia troppo grande, risultato obsoleto e chiusura senza modificare il progetto, a 390 px, in reflow a 720 px e con zoom Chrome reale al 200% (1440 px → 720 px, DPR raddoppiato). Lo screen reader resta da verificare. [Contratto](steering-study.md#sterzo-e-compressione-congiunti)

### Testimone sulla parete del fodero

Nel riepilogo del fodero selezionato, una sovrapposizione dimostrata delle sezioni di parete analitiche mostra le due stazioni dal suo inizio. La riga è separata dall’esito dell’inviluppo continuo e dichiara che il loft CAD non è verificato. Senza testimone non compare una dichiarazione di separazione. La selezione non modifica il progetto. Verificati apertura da tastiera e focus sul selettore, stati positivo e senza testimone, 390 px, reflow 720 px e zoom Chrome reale al 200%; il cambio selezione nella prova automatica usa il selettore programmaticamente. Screen reader non verificato. [Contratto](rear-triangle.md#testimone-di-auto-intersezione-della-parete)

### Generazione CAD negli studi tandem e cargo

In **Manubrio**, la generazione appare accanto allo scaricamento dei parametri. Calcolare resta il percorso principale. Il comando CAD si abilita per un risultato aggiornato da un documento telaio. Per il cargo serve una posa risolta. L’azione riporta il focus sullo stato generale dei job, dove restano cancellazione, recupero e accesso ai risultati. Il tipo di studio e l’angolo cargo identificano i risultati. Le prove coprono tastiera, 390/720/1366 px, Chrome al 200%, disabilitazione dopo un cambio di posa e ritorno del focus allo stato. Le prove HTTP separate verificano i file CAD reali e la revoca dei download dopo la manomissione delle opzioni. [Contratto](build-jobs.md#job-per-tandem-e-cargo)

### Borracce nel controllo della sterzata delle guaine

Nel dialogo delle guaine, **Controllo borracce** parte chiuso e la spunta parte disattivata. La selezione resta disponibile durante il calcolo e chiudere il dettaglio conserva il valore. Cambiare la spunta invalida i risultati come una modifica degli angoli. Le caselle dei punti liberi e della verifica sono allineate alla prima riga della rispettiva etichetta anche a larghezza mobile. Il riepilogo per guaina mette in primo piano i conteggi delle coppie sovrapposte e indeterminate. Il dettaglio mostra esito e intervallo per posa e indica l’assenza di borracce fisse. Gli esiti di fattibilità e il controllo borracce riguardano le pose campionate. Lo stesso dettaglio distingue l’inviluppo campionato dal limite continuo che contiene tutte le pose fattibili. Verificati tastiera, caso senza borracce, riapertura del JSON, 390/720/1366 px e Chrome al 200%. [Contratto](cable-routing.md#borracce-fisse-nelle-pose-campionate)

### Misura approssimata sulla mesh CAD

Nell'anteprima CAD, **Distanza tra vertici** parte chiuso. Due selettori da
tastiera scelgono fra i sei vertici della mesh con coordinate X/Y/Z minime
e massime; in caso di parità è usato il primo vertice effettivamente presente
nei triangoli. Il risultato mostra le due coordinate, le differenze e la distanza
3D, tutte in millimetri. Le coordinate appartengono alla mesh approssimata
della revisione CAD indicata. La selezione è temporanea e si azzera alla
chiusura o al ricaricamento dell’anteprima.

Verificati riprova dopo errore di caricamento, apertura e ritorno del focus da
tastiera, risultato e azzeramento alla riapertura anche con progetto modificato,
desktop e 390 px. La prova porta il focus al selettore da tastiera e cambia
l’opzione via automazione del browser. Restano la selezione da tastiera nel
menu nativo e la prova con screen reader. Verificato Chrome con zoom effettivo
al 200% e viewport CSS di 720 px. Una prova separata su un job SolidCraft reale
confronta la distanza visualizzata con le coordinate dei vertici nell’OBJ.

### Distanze fra singoli corpi nella mesh

Quando la mesh contiene più corpi, **Limita ai singoli corpi** parte chiuso
dentro il dettaglio delle misure. Ogni estremo può riferirsi all’intera mesh
o a uno dei corpi effettivamente triangolati. Chiudere il dettaglio conserva
la scelta, mentre riaprire l’anteprima ripristina la mesh intera. I nomi
provengono dall’OBJ della revisione mostrata. Una prova separata in Chrome
confronta la distanza fra due corpi di un job SolidCraft reale con le coordinate
dei vertici referenziati dall’OBJ. Verificati focus, mobile, desktop e zoom
reale 200%. La misura resta approssimata e vale per la mesh della revisione
mostrata.

### Risultato accessibile nel visore CAD

I selettori dei vertici hanno come descrizione le istruzioni della misura. La
distanza è uno stato autonomo nell’albero di accessibilità. Coordinate e
differenze rimangono testo navigabile senza quattro annunci per ogni cambio.
La preferenza **Testo dell’editor più grande** include istruzioni e risultati
del visore. Il test verifica nome dei selettori, descrizione associata, ruolo
del risultato, aggiornamento e dimensione del testo. Provati Chromium a
390, 720 e 1366 CSS px e zoom browser effettivo al 200% (1440 → 720 CSS px,
DPR 1 → 2). L’annuncio vocale e il menu nativo con screen reader restano da provare.

### Attacchi gabbia da rivedere

In **Progetto → Controlli da rivedere**, l’ultima anteprima valida distingue
una gabbia con meno di due boss da boss disallineati sul modello. Un attacco
configurato come solo boss non genera questi avvisi. Ogni voce porta da
tastiera all’attacco esatto in **Attacchi e accessori**. Da lì si può aprire
l’editor esistente e il focus torna all’attacco dopo la correzione. Il riepilogo
si aggiorna dopo il calcolo e conserva lo stato corretto alla riapertura del
progetto. Verificati i due casi a 390, 720 e 1366 CSS px e in Chrome con zoom
effettivo al 200%. Screen reader e accoppiamento fisico restano da verificare.

### Icone con il testo grande

**Testo dell’editor più grande** aumenta anche le icone dei comandi e delle
sezioni dell’ispettore. La colonna dell’icona si allarga con essa. Il comando
dei controlli da rivedere mantiene testo e icona proporzionati. I pulsanti
mantengono i nomi accessibili e le icone decorative restano nascoste
all’albero di accessibilità. Il test verifica scala, persistenza, focus e
reflow a 390, 720 e 1366 CSS px e con zoom Chrome effettivo al 200%.

### Controlli di Studio da CLI e MCP

`bikecraft project-review progetto.json` e il tool MCP `project_review`
restituiscono lo stesso rapporto dell’anteprima di Studio. Il rapporto è
di sola lettura. Ogni voce ha un codice `kind` e, quando serve, un
`subject` che identifica il lato, il fodero o l’attacco. Studio traduce
i codici e mantiene le azioni per raggiungere il controllo.

Il rapporto copre il diametro dell’asse forcella mancante, i boss della
gabbia, le sovrapposizioni nominali già mostrate per parafanghi,
portapacchi, foderi, trasmissione, borse e carichi e la sovrapposizione in
vista laterale con la ruota posteriore. Un elenco vuoto indica l’assenza di rilievi in questo
insieme di controlli. La parità del rapporto viene verificata fra nativo e
WebAssembly. Il riferimento Python storico resta fuori da questo nuovo
contratto di presentazione.

### Sovrapposizioni di borse e carichi

Il rilievo `cargo_overlap` compare una volta per parte quando almeno una
verifica di ingombro indica una sovrapposizione. Il campo `subject` identifica
borsa nel triangolo, carico sulla piattaforma o singola borsa laterale. La
voce apre **Tubi e costruzione → Attacchi e accessori → Borse e carichi**
e porta il focus al pulsante dell’editor pertinente. Gli esiti indeterminati
restano nel dettaglio della parte. Il movimento della scarpa ha un’analisi
separata. Il rilievo riguarda gli ingombri del modello di studio.

Verificati da tastiera la correzione di una borsa a pannello chiuso, la
scomparsa del rilievo, annullamento e riapertura a 390, 720 e 1366 CSS px
e in Chrome con zoom reale al 200%. La verifica CLI e MCP comprende una
borsa nel triangolo, un carico sul portapacchi e una borsa laterale.
La prova con screen reader e l’accoppiamento fisico restano aperti.

### Gruppo delle viste e bersagli delle preferenze

Le viste del progetto formano un gruppo con nome accessibile. Le tre caselle
delle preferenze occupano ciascuna 24 × 24 pixel CSS, anche quando il testo
grande è attivo. Il test di Studio verifica il gruppo, le tre aree e il
percorso da tastiera. Verificati 390, 720 e 1366 CSS px e zoom reale Chrome
al 200%. [Dimensioni minime dei bersagli](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)

Per ripetere l’audit automatico, avviare Studio, rendere Playwright
disponibile a Node e passare il file locale `axe.min.js` di axe-core.
La prova ha usato la versione 4.14.0.

```sh
BIKECRAFT_AXE_PATH=/percorso/axe.min.js node scripts/studio_accessibility_audit.cjs
```

Il rapporto `studio-accessibility.json` va nella cartella
`BIKECRAFT_UX_ARTIFACTS` o in `/tmp`. L’audit ha trovato zero violazioni
automatiche nei 22 stati a 390 e 1366 CSS px. Include editor, preferenze,
export, riepilogo, tavola, libreria, archivio, officina e visore CAD.
Archivio e trasporto della mesh usano risposte di prova. Le verifiche manuali di contrasto
segnalate dal motore e le prove con screen reader restano distinte.
[Motore di audit](https://github.com/dequelabs/axe-core)

Con **Annulla** e **Ripeti** da tastiera, il riepilogo conserva il focus sulla
stessa voce quando è ancora presente. Se la voce sparisce, il focus torna
al riepilogo o allo stato del progetto quando non restano avvisi. La prova
riproduce la perdita del focus prima della correzione e verifica i tre
esiti a 390, 720 e 1366 CSS px e con zoom Chrome effettivo al 200%.

### Sovrapposizioni nominali tra gomma e carro

Quando il rapporto del carro indica una sovrapposizione con il profilo
nominale della gomma posteriore, il riepilogo mostra una voce per fodero o
ponticello. Il comando porta da tastiera alla tabella degli ingombri della
parte selezionata. Gli esiti inconcludenti restano distinti nella tabella.
CLI e MCP restituiscono `rear_member_tire_overlap` con l’identificativo della
parte. Il profilo nominale riguarda il modello di studio, senza carichi o
deformazioni della gomma.

### Riscontro Orca sui collegamenti del telaio

Il 9 novembre 2026, su Debian 12 arm64, Orca 43.1 e Chromium 156 hanno
presentato con sola navigazione da tastiera i nomi e gli stati delle
sezioni fino a **Mostra rapporto**. La prova ha usato il progetto
predefinito della wheel Linux con SHA-256
`a493c6af331e3274a28ea51b52ac406cb241186b6297cb77a2398471f87fe021`.
All’arrivo del risultato, Orca ha inviato il titolo **Gruppi nominali**
a Speech Dispatcher e 32 ms dopo il messaggio **Calcolo del rapporto…**.
L’ordine può interrompere l’annuncio utile. Il monitor audio ha registrato
segnale durante la richiesta. Restano da verificare l’intelligibilità,
gli errori, la lettura completa del risultato e gli altri flussi.

### Riscontro dopo la correzione degli annunci

Il rapporto dei collegamenti mostra lo stato di attesa senza accodare
l’annuncio transitorio. Il risultato riceve il focus se l’utente è rimasto
sul pulsante. In caso di errore la regione di stato annuncia l’esito e il
pulsante resta disponibile per riprovare. Chrome ha verificato risposta
rapida, risposta trattenuta, focus spostato e tornato, errore e nuova
richiesta, risposta obsoleta, desktop e reflow. Sul candidato `cd16d586`,
axe-core 4.14.0 ha rilevato zero violazioni automatiche nei 22 stati
documentati a 390 e 1366 CSS px. Sul candidato `acb8cb2`, Chrome
156.0.8078.81 al 200% ha ridotto la larghezza CSS da 1440 a 720 px,
con DPR da 1 a 2 e nessuno scorrimento orizzontale. Il testo del pulsante
**Nuovo** è passato da 13 a 26 pixel dispositivo e la sua icona da 16 a 32.
Il percorso del rapporto si è aperto da tastiera e il focus è arrivato al titolo.

Nella prova post-correzione, Orca 43.1 su Debian 12 arm64 ha usato la
wheel Linux citata sopra con tre asset Studio sovrapposti da `cd16d586`
(`frame-connectivity.js`, `index.html` e `studio.js`). Con Chromium 156
e tasti reali Tab e Invio, Orca ha inviato il titolo del risultato dopo
la risposta rapida, senza accodare «Calcolo del rapporto…». Con risposta
trattenuta il focus è rimasto sul controllo raggiunto dall’utente. Con
errore sintetico del Worker, Orca ha inviato una sola volta il messaggio
di errore e il focus è rimasto sul pulsante. Il monitor audio ha
registrato segnale. La prova riguarda il progetto predefinito e il
rapporto dei collegamenti. Restano aperte l’intelligibilità, la lettura
integrale, gli altri browser e lettori e la prova sulla wheel esatta.

### Contrasto dei campioni segnalati dall’audit

Controllati i colori calcolati dal browser per i campioni segnalati da
axe-core nei 22 stati a 390 e 1366 CSS px. I testi di aiuto su fondo
dialogo hanno un rapporto di circa 7,0:1. Testo scuro e sfondo di bottoni,
tabella e alone della quota BB sono tra 14,2:1 e 15,0:1. Il punto
decorativo in testata ha un rapporto di 10,9:1 e il testo di stato
adiacente di 14,4:1. La prova riguarda gli stati e i colori predefiniti
del campione. [Metodo di calcolo W3C](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)

### Parete minima nel dettaglio della sezione

In **Tubi e costruzione → Profili e curve → Sezione del tubo**, il riepilogo
conserva la parete nominale e aggiunge il minimo analitico della sezione
selezionata quando è disponibile. Per un tratto piano a sezione costante
un’unica riga espone il minimo valido in ciascuna sezione. Se il valore
sull’intero tratto manca, resta disponibile l’eventuale limite inferiore.
Le misure sono arrotondate. Per un tubo tondo diritto, la stessa riga mostra
la distanza minima nella geometria teorica 3D, distinta dalla misura nella
sezione selezionata. Il dato compare solo aprendo il dettaglio. Cambiare
stazione o lingua conserva la geometria del progetto. Verificati tastiera,
390 e 720 px, desktop e zoom Chrome reale al 200%. Screen reader da verificare.
[Calcolo e perimetro](advanced-tubing.md)

### Accesso nominale ai boss

In **Tubi e costruzione → Attacchi e accessori**, **Accesso ai boss** parte
chiuso. Si seleziona un attacco, si inseriscono raggio e lunghezza della
capsula e si può includere il telaio. Il risultato mostra per ogni boss
la direzione d’inserimento e gli esiti per ostacolo, con intervalli in mm
se disponibili. La configurazione temporanea resta separata dal progetto.
Se cambiano quote, attacco o progetto, occorre ricalcolare. Le risposte
superate non sostituiscono il nuovo stato. Il pannello indica quando il
motore non ha valutato ostacoli o quando un tubo resta fuori dal calcolo.

**Includi il portapacchi come ostacolo** parte disattivato. Lo studio
distingue piattaforma e quattro aste e segnala quando il portapacchi è
assente. L’opzione riguarda l’utensile dei boss dell’attacco selezionato,
mentre i fissaggi propri del portapacchi richiedono una verifica separata.
La spunta si conserva cambiando attacco e chiudendo il dettaglio. La prova
Chrome verifica apertura, spunta e calcolo da tastiera, recupero da raggio
invalido, stato da ricalcolare, salvataggio e riapertura senza modifiche al
progetto. Verificati desktop, telefono a 390 px, reflow a 720 px e zoom
Chrome reale al 200%. Il test automatizzato cambia l’attacco tramite il
selettore nativo. Screen reader non verificato.
**Orientamento utensile** parte chiuso e la spunta parte disattivata.
Un selettore sceglie un solo boss dell’attacco corrente. L’indice si
conserva passando fra attacchi e il vettore si conserva chiudendo il
dettaglio o disattivando la spunta. Se il vettore è invalido, il dettaglio
si apre e il focus torna ai campi di direzione. Il rapporto distingue
verso e angolo dell’utensile dall’asse di inserimento della vite.
L’opzione riguarda una posa statica e resta fuori dal JSON del progetto.
La prova Chrome verifica recupero da vettori non unitari o entranti,
selezione, risultato e ritorno al controllo coassiale su desktop, a 390
e 720 px e al 200% effettivo. Screen reader non verificato.
[Contratto e limiti](accessory-mounts.md#accesso-nominale-ai-boss)


### Obliquo facoltativo e borsa

In **Topologia del telaio**, la rimozione dell’obliquo lascia l’innesto
teorico disponibile per le quote. Il dialogo lo indica quando si seleziona
la rimozione. Un attacco o una borsa automatica possono impedire la
modifica. Per conservare la borsa, chiudere il dialogo, aprire **Posizione e
sagoma** nell’editor borsa e salvare la sagoma personalizzata prima di
riprovare. Il contorno salvato rimane uguale e il tubo assente viene
escluso dalle verifiche di luce.
[Contratto](frame-topology.md)

Nei nuovi attacchi, nelle guide e nella pompa, i selettori escludono i
tubi rimossi. Se il tubo proposto in precedenza è assente, l’editor propone
il piantone. La posizione resta modificabile prima del salvataggio. Questo
riguarda il riferimento nominale dell’attacco, senza verifica del montaggio
fisico.

### Archivio condiviso cifrato

In **Condivisione cifrata → Apri una copia cifrata**, il dettaglio **Archivio
condiviso** parte chiuso ed è disponibile solo se l'operatore ha scelto un relay
all'avvio. L'utente inserisce il token, cerca e seleziona esplicitamente una
copia; la chiave di decifratura è separata. Errori di token, rete o chiave
conservano il progetto e permettono di correggere i campi. La conferma precede
la sostituzione del documento. Il token non viene salvato e la chiave non viene
inviata al servizio. [Contratto](project-archive.md#apertura-da-studio)

### Consultazione dell'archivio pubblico

Il dettaglio **Archivio pubblico** nell'archivio progetti parte chiuso e compare
solo se l'operatore ha configurato un relay all'avvio. Ricerca e selezione sono
esplicite; l'etichetta distingue i progetti pubblici non cifrati dalle copie
private. Se un risultato non esiste più, l'errore resta visibile senza sostituire
il documento. Con modifiche non salvate, l'apertura richiede conferma.
[Contratto](project-archive.md#consultazione-pubblica-da-studio)

### Gestione pubblica del proprietario

Nel dettaglio pubblico, **Gestione del proprietario** parte chiuso. Prima di
pubblicare il progetto corrente l'utente rivede l'intero JSON, conferma di
averlo controllato e digita `PUBLIC`. Una modifica del progetto invalida la
revisione; errori e campi restano visibili per la correzione. La rimozione si
applica solo al risultato selezionato e richiede conferma. Il token proprietario
non viene conservato e il campo si svuota alla chiusura. [Contratto](project-archive.md#gestione-pubblica-da-studio)

### Preset del solo pneumatico

In **Libreria parti**, la famiglia **Pneumatico** offre le destinazioni
anteriore e posteriore. **Verifica applicazione** conserva la bici
corrente e segnala un diametro incompatibile. La proposta mostra se
il collegamento al preset di ruota intera sarà sostituito. La conferma
conserva cerchio, mozzo, asse e ruota opposta, oltre alla fonte delle
misure del nuovo pneumatico. Il percorso di prova usa import della
libreria, recupero da diametro errato, conferma da tastiera e riapertura.
Verificati desktop, 390 px, reflow a 720 px e zoom Chrome reale al 200%.
Screen reader non verificato.
[Contratto](component-library.md#parti-e-montaggio)

### Preset della guida cavo

Nella libreria parti, **Guida cavo** propone solo guide esterne già configurate.
L'utente sceglie esplicitamente l'ID; l'anteprima mostra lunghezza e larghezza
prima della conferma. Un percorso incompatibile lascia il progetto invariato e
indica quale canale controllare. Modificare destinazione invalida l'anteprima.
Il preset conserva posa, canali e percorsi e non certifica il componente reale.
[Contratto](component-library.md#guida-cavo-esterna-associata-a-un-id)

### Studio beam separato

Il comando è nella palette **Topologia del telaio**. Il dialogo apre
un documento beam già esistente, mostra corpi dichiarati e datum posteriore
astratto e avvia su richiesta una build locale sincrona. I link compaiono solo
dopo verifica degli artefatti. Errori e occupazione consentono di riprovare;
chiudere durante la build non ferma il processo e la risposta tardiva non viene
applicata a una successiva apertura. Il progetto corrente e la cronologia
restano invariati. Provati da tastiera errore e recupero, risposta tardiva,
reflow e zoom; il dialogo non è stato verificato con screen reader.

Per il profilo con supporto posteriore esplicito, l'inventario distingue le
due piastre e l'asse solido dai soli datum astratti e riporta gli estremi
dichiarati. L'avviso conserva visibili i limiti su contatto completo, ruota e
giunzioni. La prova comprende recupero da file errato, passaggio fra i due
profili, build reale, tastiera, 390 e 720 px, desktop e zoom Chrome al 200%.

### Cassone nello studio cargo

Il documento cargo opzionale con cassone mostra nel dialogo lo spessore
nominale e i limiti su fissaggi e resistenza. Aprire, ricalcolare, salvare e
avviare la build conserva il profilo senza alterare il progetto corrente.
Il valore è dichiarato alla creazione del documento da CLI o MCP. Verificati
recupero da errore, tastiera e reflow desktop, 390 e 720 px; screen reader
non verificato.

### Esportazione FreeCAD del cassone cargo

Il dialogo cargo mantiene il flusso **Esporta FreeCAD** esistente: si sceglie
FCStd o STEP, si genera e si scarica il file verificato. Il profilo
`nominal-long-john-bucket-v1` è accettato dalla route `/api/freecad-build`
insieme a `nominal-long-john-v1`; il corpo cavo usa l'inviluppo neutro del
cassone già descritto. Non vengono aggiunti controlli: cambiano solo
l'etichetta del profilo nel riepilogo e il testo del dialogo, presenti in
italiano, inglese, tedesco, spagnolo, francese e portoghese.

La prova HTTP mirata usa il documento salvato con cassone, verifica risposta
200, profilo, download e assenza di modifiche al progetto. Una prova statica
controlla la chiave `freecad.profile.nominal-long-john-bucket-v1` e i testi in
tutte e sei le lingue. La route respinge ancora un profilo non dichiarato.
La verifica browser di tastiera, focus, stati di attesa/errore, download e
reflow a 390/720/1366 px e zoom 200% resta da eseguire dopo il gate del grafo,
per non avviare browser durante il gate in corso. Screen reader non verificato.
[Contratto FreeCAD](freecad-export.md) · [Fixtures cargo](bakfiets-study.md#cassone-aperto-nominale)

**Smoke browser successivo.** Dopo il gate, caricare
`examples/bakfiets-bucket-study-document.json` da **Cargo a passo lungo →
Documento dello studio**, aprire **Esporta FreeCAD**, scegliere FCStd e STEP e
verificare che il payload di `/api/bakfiets-document` contenga
`bucket_wall_mm: 5` e che `/api/freecad-build` riceva il profilo
`nominal-long-john-bucket-v1`. Controllare pulsante abilitato, stato di attesa,
download, errore e recupero, tastiera, 390/720/1366 px e zoom Chrome 200%;
lo script di riferimento è `scripts/studio_freecad_smoke.cjs`. Senza cassone
lo stesso flusso deve omettere `bucket_wall_mm` e mantenere il profilo
`nominal-long-john-v1`.

### Nodo nominale su membro

Nell'editor della topologia, il riferimento di un nodo offre anche un membro
modellato: in questo caso si mostra la posizione percentuale e si nascondono i
campi XYZ. L'aiuto distingue la connessione nominale da un attacco fisico.
Un ciclo viene respinto mantenendo aperto il dialogo per correggerlo. Provati
apertura e salvataggio, recupero, tastiera, desktop, 390/720 px e zoom Chrome
al 200%; screen reader non verificato.

### Metal starter chooser

A rider comparing frame fit opens **New project**, chooses **Metal starters**
under **Starting geometry**, then picks **Purpose**, **Archetype**, and
**Size**. Native selects keep their labels and keyboard order. A purpose change
updates the archetypes and preserves the size. The name field keeps a custom
name and shows the localized archetype and size as its default. Create opens
the editable frame and its nominal fork and wheels. Cancel closes the dialog
and leaves the current project in place. A failed creation keeps the selections
and exposes the error in the dialog.

The size choices, fit datums and evidence are described in [Metal starter
projects](metal-starters.md). Run `scripts/studio_metal_starters_smoke.cjs` on
both editions for selection, accessibility and JSON round trips. The existing
phone rotation dialog pauses selection while the device is portrait.

### Nuovo progetto guidato

Il pulsante **Procedura guidata** nel dialogo **Nuovo progetto** lascia
intatta la creazione diretta. I quattro passaggi ammettono valori proposti,
ritorno e salto; il dettaglio chiuso per la bozza usa il formato condiviso
con MCP. Import o servizio non validi mostrano l'errore e consentono il
recupero. Riepilogo e conferma precedono la sostituzione; una conferma
separata protegge modifiche non salvate. Tastiera, desktop, 390/720 px e zoom
Chrome al 200% verificati; screen reader non verificato.

### Collegamento nominale del fodero alla piastra

Il controllo resta nel dettaglio **Offset degli attacchi** del singolo
fodero. Passare a un altro fodero conserva il valore nella bozza.
Se l'estremità esce dalla piastra, il motore respinge la modifica e
Studio riapre gli offset, seleziona il fodero interessato e porta il
focus al messaggio. Applicazione e rimozione modificano solo la
dichiarazione del collegamento. Tastiera, salvataggio e riapertura,
desktop, 390/720 px e Chrome al 200% verificati. Screen reader da
verificare. [Contratto](frame-topology.md)

### Pilot Leptos: manicotto superiore

Solo nel server pilota opt-in, un dialogo separato riproduce i quattro campi e
le azioni del manicotto superiore di Studio tramite lo stesso Worker. Il
confronto con Studio verifica errori, recupero, disclosure, Escape, focus,
annullamento, aggiunta/modifica/rimozione e documento/disegno equivalenti.
Verificati tastiera, 1366 × 768, 390 × 844 e Chrome reale 200%; schermate in
`build/leptos-pilot/`. È uno studio in italiano su un documento isolato, non
include il manicotto inferiore o la cronologia Studio e non è stato verificato
con screen reader. [Perimetro e prova](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/pilot/leptos/README.md#pannello-di-studio-manicotto-superiore)

### Esportazione della sagoma borsa

Il comando SVG 1:1 si trova con i risultati di **Borse e carichi**.
Compare dopo il salvataggio di una borsa e usa il contorno risolto
senza modificare il progetto. Il testo vicino al comando indica come
controllare il segmento da 100 mm dopo la stampa. Verificati tastiera,
download e contenuto, desktop, 390/720 px e Chrome al 200%. La prova
misura il file SVG; la stampa fisica e lo screen reader restano da
verificare. [Contratto](cargo-envelopes.md#sagoma-salvata-in-scala-11)

### Lettura e modifica diretta del telaio

Sul disegno, il passaggio del puntatore su un tubo rivela la scheda di lettura.
Clic, tocco, Invio o Spazio la fissano. Il pulsante «Modifica» nella testata porta al
campo del componente. I tubi principali e la scatola del movimento aprono Tubi e costruzione, il tubo sterzo apre la lunghezza in Dimensioni primarie. Un fodero apre Foderi verticali o Foderi orizzontali sul lato selezionato. Un ponticello porta al comando del proprio editor nella stessa scheda. Centro-centro, sviluppo e ingombro finito campionato hanno righe
distinte. Le inclinazioni sono quelle delle tangenti orientate dall'inizio alla
fine del membro rispetto al piano XY del telaio, espresse come angoli positivi al decimo di grado.
La scheda mostra le quote disponibili.
Si apre accanto al tubo lasciando libere le maniglie dove lo spazio lo consente. Il materiale e la massa richiedono dati attribuiti al tubo.

Selezionando un tubo, i nodi che gli appartengono assumono un bordo tratteggiato.
Ogni nodo nominato compare una volta anche quando unisce più membri. Nella
laterale, un attacco alla scatola movimento o all’asse posteriore sposta il
riferimento comune. In pianta lo stesso attacco scorre trasversalmente. Sul
longtail si trascinano gli angoli del piano: il bordo posteriore ne varia la
lunghezza, quello anteriore la posizione, il movimento verticale l’altezza.
In pianta la larghezza varia simmetricamente. Le saette scorrono sui propri
ospiti. [Inventario e contratto per le famiglie](direct-editing.md)

Le maniglie seguono la proiezione corrente. Dal movimento centrale si modifica
la posizione relativa all'asse posteriore. Un attacco su un membro può scorrere
lungo quel membro, una quota bloccata limita le direzioni disponibili.
Trascinare o usare Tab e le frecce. Maiusc arrotonda le lunghezze al millimetro
e gli angoli a mezzo grado. Esc ripristina il documento all'inizio del gesto.
Il rilascio registra l'ultima anteprima valida in un solo passo di cronologia.

La scheda fissata espone l'aggiunta e la rimozione di pieghe. Il piantone
standard conserva altezza e scostamento della sua singola piega. Per un tubo
di catalogo il comando esplicito copia le stazioni di spessore del grezzo,
il verso, il rifilo e la fonte nel profilo personalizzato. Se il profilo
corrisponde ancora a quella copia, rimuovere l'ultima piega ripristina il
catalogo. I foderi dichiarati usano posizione e offset in pianta e laterale.
Il ponticello usa la freccia a metà corda. I limiti di ciascuna catena CAD
restano quelli descritti in advanced-tubing.md, rear-triangle.md e step-ocp.md.

La prova `node scripts/studio_direct_edit_smoke.cjs` usa l’origine indicata da
`BIKECRAFT_STUDIO_URL`. Eseguirla sia sul server Python sia sul server statico
del bundle compilato. Copre il mouse a 1366 × 768, il tocco a 390 × 844, la
tastiera, i blocchi e il salvataggio con riapertura. Per ogni destinazione di
«Modifica nella scheda…» controlla scheda, focus e documento. Nei campi quotati
di sterzo e movimento centrale verifica anche il ritorno dallo schema al campo.

### Apertura dei risultati in SolidCraft web

In **Risultati 3D** la Self-hosted affianca **Apri in SolidCraft web** a **File SolidCraft**. Il pulsante e le istruzioni compaiono quando il nativo è disponibile e seguono la lingua di Studio. Tab dal download porta al pulsante; Invio apre l’editor in una nuova scheda. La riga di aiuto indica **File → Open from computer** e spiega che BikeCraft non invia il progetto. Il download nativo resta disponibile per ripetere un salvataggio annullato. Verificati ricaricamento della pagina, sei lingue, risultato a 390 e 720 CSS px e zoom CSS al 200%. [Prova e perimetro Online](solidcraft-web-export.md#percorso-consegnato-nella-10)


### Quote contestuali nella vista laterale

Selezionare un tubo evidenzia la sua corda. Lunghezza centro–centro e inclinazione si modificano nella scheda compatta. Il riquadro accanto alla parte mostra le quote relative disponibili, per esempio la luce ruota–telaio e l’angolo fra due tubi. Un nodo selezionato da tastiera permette di scegliere fra i membri incidenti e la misura dal datum. Le quote si digitano con clic o Invio e si trascinano con mouse o tocco. La corda tratteggiata segue l’anteprima risolta; il rilascio registra un unico passo di cronologia. Quando la misura viola un vincolo il campo rimane disponibile per la correzione. Esc chiude il campo o la selezione. Nella scheda compatta del tubo si possono correggere anche diametro e parete quando sono dichiarati; **Apri la scheda…** porta alla palette completa.

Scheda, quote relative e valori del trascinamento lasciano libere la sagoma e le maniglie. Il posizionamento si aggiorna con zoom, spostamento della vista e trascinamento. Quando manca spazio accanto alla parte, il riquadro cerca un angolo libero della vista. Se anche gli angoli sono occupati, il riquadro va al margine inferiore del disegno.

Le prove dedicate sono `node scripts/studio_direct_edit_smoke.cjs --dimensions-only` e `node scripts/studio_overlay_layout_smoke.cjs`. Lo smoke completo comprende lo spostamento dei nodi dei due cargo anteriori. [Contratto e significato delle misure](direct-editing.md).

### Tubi aggiunti dal disegno

Il comando **Aggiungi tubo** è in **Altro** nella barra delle viste. Un primo aggancio fissa l’origine dell’anteprima; il secondo conferma il tubo e apre la sua scheda. I controlli di scelta del nodo o di ospite e percentuale sono equivalenti al puntamento e restano utilizzabili con Tab e Invio. La scheda del tubo selezionato contiene il comando di eliminazione; Canc agisce sulla stessa selezione. Il core fornisce le stesse guide e verifica le stesse transazioni nel worker WebAssembly di entrambe le edizioni. [Perimetro degli agganci e semantica di cancellazione](direct-editing.md#aggiunta-ed-eliminazione-dei-tubi-dal-disegno-incremento-d)

### Cambio di tipo dalla scheda Topologia

I quattro preset ordinari e le famiglie applicabili sono raggiungibili nella scheda anche dopo un blocco o il montaggio di componenti. Il core prova la configurazione di destinazione sul documento corrente. Se deve sostituire dati dichiarati, la conferma elenca i gruppi interessati, le quote incompatibili e i componenti mantenuti. Escape o Annulla conservano il documento corrente. Conferma crea un solo passo nella cronologia. Gli studi autonomi a trave e a motore mantengono il proprio editor.

### Piani dei foderi orizzontali e verticali


Da **Piano foderi orizzontali**, **Piano foderi verticali** o dalla laterale, selezionare il fodero con clic, tocco o Invio.
La coppia in chiaro è la proiezione dei foderi dell’altra famiglia. La legenda sopra il disegno la identifica. In **Parti visibili** si può nascondere ciascun lato. Se i due lati si sovrappongono in laterale, Tab permette di selezionarli separatamente.
**Aggiungi piega** divide l’intervallo più lungo fra gli innesti e le pieghe già
presenti. Il comando crea uno scostamento trasversale nei due piani dei foderi
e verticale in laterale. Il modello ammette tre raccordi circolari per lato. Trascinare il punto
sull’arco cambia la posizione lungo la corda e lo scostamento laterale. Le
frecce spostano il punto, Esc annulla il gesto e il rilascio registra una sola
modifica. Durante il gesto si leggono le luci della gomma e delle corone.
Sotto il disegno restano visibili gli intervalli di luce e lo sviluppo per lato.
Per la gomma e le corone le luci sono intervalli per gli ingombri di studio: il core usa la distanza
dalla mezzeria meno il raggio esterno del fodero. In prossimità di un’estremità
piana la distanza fra i solidi STEP può essere maggiore. Un valore negativo
richiede di esaminare gli inviluppi nel rapporto del carro.

**Different stays per side** in the plan controls is the same option as in the
stay cards, for the family drawn in true size (see
[Different stays per side](#different-stays-per-side)). Off, a bend drag or
arrow move in any view is mirrored onto the other stay; on, it changes the
dragged side only.
Nella scheda **Foderi orizzontali → Posizioni e raggi delle pieghe** si possono
impostare percentuale della corda, offset Y e Z e raggio per il lato scelto.
Nel disegno, fissare la scheda del tubo per rimuovere una piega per indice.
Al primo intervento sui foderi tubolari impliciti, Studio crea i profili
modificabili mantenendo gli innesti anteriori, i raggi e i vertici esistenti.
Gli estremi posteriori usano il punto di attacco standard sul forcellino, fuori
dalla sede dell’asse. Annulla ripristina il carro implicito.
Il vecchio carro con giogo richiede **Configura carro**
per passare a foderi tubolari. Quando il modello non supporta una piega,
la scheda mostra il motivo accanto al comando disabilitato.
Le quote in piano hanno unità e al massimo un decimale.

L’asse longitudinale della vista segue, in XZ, la corda fra i punti medi
dei due innesti anteriori e dei due posteriori. L’asse trasversale segue Y.
Una curva laterale complanare si vede in vera grandezza. Con innesti fuori
piano o pieghe anche in Z un avviso identifica la proiezione. Sviluppo,
distinta di taglio e controlli di luce usano sempre il percorso tridimensionale.
L’ingombro della corona usa il diametro esterno dichiarato quando disponibile
e il primitivo negli altri casi. I riferimenti OLD e DS rimangono distinti.

Nel piano verticale la corda parte dagli innesti sella dichiarati. La scheda
**Foderi verticali** permette di modificare posizione, freccia laterale e
verticale e raggio di ciascuna piega. Il disegno proietta il freno posteriore
montato e aggiorna la luce su entrambi i lati. Il limite inferiore usa il raggio
massimo del tubo e la distanza fra le sezioni. Il limite superiore usa punti
della superficie esterna contro i solidi dichiarati del freno.

Eseguire `scripts/studio_chain_plane_smoke.cjs` con `BIKECRAFT_STUDIO_URL`
per ciascuna edizione, aggiungendo `--seat` per i verticali, e `BIKECRAFT_UX_ARTIFACTS` per le schermate, il documento
salvato e le misure di confronto a 1366 × 768 e 390 × 844 CSS px.

#### Different stays per side

The **Chain stays** and **Seat stays** cards start with **Different stays per
side** (#136, #137). Task: decide whether the two stays of the family stay
mirrored or are designed one by one. Primary control: the checkbox and its
help line; the side selector, section, bends, attachment points and catalogue
tube keep their places. Initial state: off for mirrored stays, on when the
document declares it or when its two stays already differ, so a project saved
before opens unchanged.

Off, **Apply section to both stays**, the bend fields, **Attachment points**,
**Apply to both stays** (catalogue) and the slide reach both sides in one
revision. On, the buttons read **Apply to this stay** and change the side
chosen in **Rear triangle part** only; the catalogue tube, its slide and plane
are chosen per side. Turning the option off copies the selected side, mirrored,
onto the other; Undo restores both. **Attachment points** (collapsed) gives the
front end (BB or seat cluster) and the dropout end as forward, outward and up
offsets, outward measured from the centre plane on both sides; a stay hosted on
a declared tube keeps its front attachment in the rear triangle editor and says
so. **Clearance by side** lists tyre, outer chainrings (chain stays) and disc or
caliper lower bounds for the drive and non-drive stays; it hides on a frame
without a mounted wheel, drivetrain or brake. Errors stay in the card alert or
the group alert, the focus returns to the field or checkbox. Contract:
[Different stays per side](rear-triangle.md#different-stays-per-side). Run
`scripts/studio_asymmetric_stays_smoke.cjs` with `BIKECRAFT_STUDIO_URL` on each
edition at 1366 × 768 and 390 × 844.

#### Bent tube from catalog

The **Chain stays** and **Seat stays** cards end with a **Bent tube from
catalog** group: task, choose a pre-bent catalogue stay and fit it; primary
controls family, diameter, tube and **Apply to both stays** (**Apply to this stay**
with different stays per side); once applied, the
slide (tip cut), bend plane and **Apply slide and plane**, the cut readouts, the
warnings and **Unlock from catalog** with its explanation. The group hides when
the bootstrap has no catalogue stays. Invalid slides keep the focus on the
field with a message; core rejections appear in the group's alert. Contract and
limits: [Catalogue bent stays](rear-triangle.md#catalogue-bent-stays). Run
`scripts/studio_catalog_stays_smoke.cjs` with `BIKECRAFT_STUDIO_URL` on each
edition.

A tube with partial dimensions shows the catalogue page and a localized
explanation before the user applies it. After application, the group shows the
developed length and shape rotation. The slide and stock trim fields are absent
from keyboard navigation. The same source snapshot is retained in project JSON.

### Orientamento di Studio

Phones and tablets use Studio in landscape. A localized
modal pauses Studio while the viewport is portrait. Rotating back keeps the project,
unsaved edits and active dialog, and returns focus to the previous control. Narrow
desktop windows keep their responsive layout, including at 200% zoom. Paper
orientation remains available in Scaled sheet and the sheet defaults.

Run `scripts/studio_orientation_smoke.cjs` on both editions with
`BIKECRAFT_STUDIO_URL` to check the six languages, rotation and focus restoration.

### Mezzerie e quote standard nel disegno

In **Parti visibili**, **Mezzerie dei tubi** attiva le linee tratto-punto in
laterale e nei piani dei foderi. La scelta vale anche per gli SVG del disegno e
per le tavole SVG e PDF. Le sfumature dei tubi aiutano a distinguerli in Studio.
Gli export usano la verniciatura del progetto.

**Quote standard** accende le quote di geometria nella vista laterale.
Le due opzioni principali partono accese. **Impostazioni disegno** apre la
finestra con le quote individuali, raggruppate per posizione, telaio e
avantreno. Ogni casella mostra sigla e nome, anche nel layout a colonna
singola. Le scelte di visualizzazione restano nel browser.
Sul telefono in orizzontale compaiono stack, reach, BB drop, passo, angolo sella (SA) e angolo
sterzo (HA), dove applicabili. Una quota utente sugli stessi riferimenti ha
precedenza. Per modificare una quota del telaio sul posto, seleziona il tubo o
la maniglia come nelle altre viste.
Il disegno usa le stesse sigle della tabella sotto il disegno e di
**Impostazioni disegno** in tutte le lingue. Le lunghezze sono in mm, come indicato nella legenda,
e gli angoli mantengono il simbolo °. Le sigle sono ETT, TT, ST, HT, HA, SA, CS,
WB, FC, BBD, Stack, Reach, Trail, A-C, Rake e LHS (stack inferiore della serie
sterzo). Il nome tradotto resta nel suggerimento e nel nome accessibile.
Testo, linee e richiami delle quote standard hanno opacità 0,8, che torna piena
al passaggio del puntatore, al focus e durante la modifica sul posto.

Run `scripts/studio_drawing_display_smoke.cjs` on both editions with
`BIKECRAFT_STUDIO_URL` for dimension choices and exports at the desktop and phone
landscape sizes, and for English labels at 200% Chrome zoom.
### Step-through front tubes

In **Topology**, the **Step-through** preset creates a low upper tube. The
**Step-through layout** editor exposes **No top tube**, spacing, head joint
offset and seat joint offset beside the dimensioned topology sketch. The
optional bridge opens its attachment and section fields. Apply is one undoable
edit. Invalid joins leave the previous drawing and the entered values available
for correction.

The default spacing is 1.5 nominal upper-tube outside diameters, measured
perpendicularly between the two straight endpoint chords in the nominal frame
plane. For a custom tube the reference size is the height at its first
declared stock station. Positive offsets move each join up its own host from
the parallel position, along the head axis or seat centreline. Bridge stations
are percentages of developed length, measured from the seat end of the upper
tube and the bottom-bracket end of the down tube. The bridge uses the
standard declared extra-member section and attachment contract. Saved frames
without a step-through layout continue to use their declared topology.
New longtail step-through frames use the same front layout. Material tandem
and front-cargo variants use their family-specific member and joint layouts.

Run `scripts/studio_step_through_smoke.cjs` on both editions with
`BIKECRAFT_STUDIO_URL`, `BIKECRAFT_EDITION` and `BIKECRAFT_UX_ARTIFACTS`.

### Full-window drawing and dimension layout

Studio uses the browser viewport and scrolls inside open panels. The
**Measurements and results** bar starts collapsed every time Studio loads.
Click or tap the bar, press Enter or Space on it, or use Alt+Shift+D to
toggle it. On short viewports, the contents open over the lower drawing to keep its scale.
Build status and recovery remain by the project controls, and
**Review results** opens the bar and focuses the 3D results. Mobile portrait
still requires rotation to landscape.

To make crowded standard side-view dimensions readable, drag the dimension
line or focus its value and use an arrow key. The line moves along its normal;
angle arcs move radially. The drag snaps to the stacking grid, while labels
can use a leader to reach clear space. Escape or a two-finger gesture cancels
the drag. Custom entries in **Dimensions and notes** keep their existing
placement controls. **Drawing settings** includes **Reset dimension layout**.
Each completed move or reset is one project edit that Undo can restore.

The optional frame-level `dimension_layout` object stores signed integer
lane offsets by standard dimension ID. An absent or empty object uses the
automatic layout; older readers apply their existing unknown-field rules.
Studio drawing SVG and raster exports use the on-screen lanes. Scaled SVG
and PDF sheets and the Studio drawing DXF apply the same step count to their
paper/model lanes in 30 mm increments. Visibility and ground/frame reference
settings continue to determine which readings are drawn. Presentation-only
offsets do not drive the geometry or change the values.

Run `scripts/studio_fullwindow_smoke.cjs` on both editions with
`BIKECRAFT_STUDIO_URL` to verify the viewport, disclosure, drag, exports,
persistence, and accessibility.

### Component exports

**Export drawing** defaults to the complete view. On an assembly, **Selected
components only** opens the part and group checkboxes. With a selection,
**Download component BOM (CSV)** uses the saved inventory rows and quantities.
An overlapping group and individual choice produce one row per component.
SVG and raster exports use the visible geometry and keep the view framing.
A selection with no geometry in the active view leaves the BOM action available
when the inventory has matching rows. The design, history, and visibility
settings stay intact.

**Scaled sheet** shares the selection and gives it the existing paper and scale
controls. Scoped DXF and scaled sheets use the resolved view and exclude frame
readings and annotations. DXF remains 1:1 in millimetres. Close either dialog to
return focus to its entry point.

In Self-hosted **3D results**, **Individual STEP bodies** lists names from the
verified SolidCraft build shown in the results. Export a listed body as a
standalone STEP in assembly coordinates. Inside **CAD preview**, **Download
preview mesh (OBJ)** becomes available after the viewer has loaded that build's
mesh. The download uses those same bytes. A failed preview keeps Retry available.

Run `scripts/studio_ux_smoke.cjs --component-exports-only` for Self-hosted and add
`--online` for Online. The smoke covers keyboard input, CSV and drawing contents,
scale, focusable controls with axe, and the phone portrait orientation prompt.
