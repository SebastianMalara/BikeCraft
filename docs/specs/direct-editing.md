# Modifica diretta sul disegno

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

**Estensione compatibile (b, e), vista laterale.** I campi precedenti conservano significato e formato. Sui membri misurabili, `editable_parts[id].side` aggiunge i due estremi proiettati in mm, le misure della corda (lunghezza centro–centro 3D e inclinazione in laterale rispetto al suolo) e le quote contestuali disponibili. I valori sono calcolati dal core sulla posa risolta. Un consumatore può ignorare `side`. Le curve del modello condiviso sono manipolabili qui solo se hanno una proiezione curva laterale; la transazione laterale pilota `offset_z_mm`. Le curve senza freccia laterale restano gestite dalla vista nel piano del rispettivo fodero.

Le inclinazioni della corda in `side.angle` seguono i campi angolari del telaio: valore positivo, asse della corda senza verso, arrotondamento visibile a un decimo di grado. La transazione conserva il verso della corda esistente mentre applica il valore positivo.

Anche `drawing_nodes[id].side` espone lunghezza e inclinazione rispetto al BB (all’asse posteriore quando si sposta il BB) e la coordinata orizzontale relativa. Ogni `side` espone `points` in coordinate del disegno, `length` in mm, `angle` in gradi e `context` con voci `{key,value,unit,relative_to?}`. Una traversa vista di testa espone la lunghezza e un angolo nullo. L’angolo è quello della retta in laterale, positivo in salita verso l’anteriore, modulo 180°. La lunghezza sviluppata resta un valore distinto della scheda officina.

La scheda compatta usa `createPartCard` e `dimensionField` in `compact-part-card.js`. Quest’ultimo riceve nome, unità, valore, stato di blocco, una funzione facoltativa di anteprima e la transazione da eseguire al rilascio o alla conferma. Il thread componenti può riusare entrambi senza conoscere tubi o proiezioni. La scheda del tubo modifica lunghezza, inclinazione e, quando il documento li dichiara, diametro e parete. Le sezioni di catalogo o generate conservano la propria scheda di destinazione.

Nella laterale la selezione del tubo quota la corda. Un clic sul nodo, oppure Invio o Spazio dopo Tab, permette di scegliere un tubo incidente o la misura del nodo. Un clic sul valore apre il campo; Invio o il segno di spunta applicano, Esc annulla. Trascinando il valore orizzontalmente si vede in tratteggio la corda candidata; Maiusc riduce il passo. Un gesto concluso produce un solo passo di cronologia. Il core cerca prima uno spostamento dell’estremo che conservi l’altra quota. Su un attacco guidato segue i gradi di libertà consentiti; se la misura richiesta è irraggiungibile, mantiene il documento iniziale. Una traversa vista di testa si ridimensiona attraverso le stazioni trasversali. Il gesto di modifica resta nella laterale.

Il contesto include fino a tre letture pertinenti. Le distanze dagli estremi sono in linea retta, gli angoli fra corde sono quelli minori nella proiezione. Per il piantone la scheda compatta mostra la sporgenza dall’innesto superiore e il riquadro mostra la luce ruota–telaio misurata dal core. Per i foderi dichiarati si usano i limiti inferiori delle luci gomma e pedivella in rotazione, quando disponibili. All’asse anteriore, con una scarpa montata, compare la luce proiettata fra punta e ruota nella posa corrente. Cambiare selezione, chiudere con Esc o terminare il trascinamento di un nodo rimuove le quote temporanee.

I progetti cargo anteriori `long_john` e `wheel_deck` di `release/1.0` espongono pianale, traverse e colonna come topologia. La stessa transazione quota e modifica i loro membri. Il tandem di questa revisione usa ancora il disegno di studio.

Inventario del documento e del disegno alla candidata e195246. Il progettista parte da una parte nella laterale o nella pianta del carro. Il primo incremento termina quando il gesto modifica il documento, il disegno ricalcolato e un solo passo di cronologia. Le quote sono in mm e gradi, nella posa risolta dal motore.

| Telaio | Nodi e quote del modello | Disegno della candidata e lavoro necessario |
|---|---|---|
| Diamante, strada, gravel, MTB rigida, personalizzato e minivelo 406/451 | BB, asse posteriore, estremi sterzo e piantone, tre innesti. Reach/stack o coppia pilotante, angoli, lunghezze, arretramenti e larghezze. | Maniglie principali in laterale, OLD e scatola in pianta. Distinguere i punti fisici dei foderi dai riferimenti che li pilotano. |
| Step-through, telaio senza obliquo | Innesti dei tubi presenti, estremi supplementari con stazione sull’ospite | Il core espone le stazioni. Collegare ciascuna al tubo e omettere gli innesti teorici dei tubi assenti. |
| Mixte | Due longheroni, estremi su sterzo e asse trasversale o su foderi, eventuali nodi ospitati | Frazioni singole già disponibili. Il moto lungo l’asse trasversale si vede in pianta. |
| Ramificato e configurazione libera | Nodi XYZ relativi a un datum, nodi a frazione su un membro, tubi dipendenti da altri tubi | Maniglie già generate. Un nodo condiviso deve avere una sola identità fra i membri incidenti, anche con membri dichiarati in ordine diverso da quello di risoluzione. |
| Longtail, quattro varianti anteriori | Quattro angoli del piano, due longheroni, due traverse e due saette. Altezza, lunghezza, larghezza e posizione anteriore del piano, stazioni delle saette | Le maniglie della candidata scrivono nelle coordinate generate e la validazione le respinge. Pilotare il piano dalla sua configurazione e conservare gli ancoraggi delle saette. |
| Carro dichiarato di tutte le famiglie | Estremi dei quattro foderi, stazione sull’ospite oppure offset, riferimenti dei forcellini, ponticelli e pieghe | Gli estremi e i ponticelli hanno maniglie. Una piastra vincola gli offset ammessi. Il carro implicito usa invece estremi derivati dalla geometria primaria. |
| Tandem, long-john/bakfiets, quattro varianti ciascuno | Nel tandem due postazioni e traverse. Nel cargo piattaforma, sterzo remoto, forcella e rinvio. Configurazione propria e grafo risolto | Nella candidata il disegno principale sostituisce l’SVG di riferimento con lo studio. Le sue coordinate non pilotano i membri reali. Il thread famiglie trasferisce i membri alla topologia del progetto. |
| Beam, power unit, grafo di connettività senza piantone | Datum e corpi dello studio o profilo CAD dedicato | Nessuna vista di progetto modificabile nella candidata. Il contratto si applica quando la famiglia offre membri e transazioni di progetto. |

| Parte selezionabile | Riferimenti e valori principali | Contesto previsto e destinazione |
|---|---|---|
| Tubi principali e supplementari | Due estremi, lunghezza e inclinazione, sezione e parete | Angolo al giunto, stazione e luce gomma se calcolata. Dimensioni primarie, Tubi e costruzione o Topologia |
| Manicotti superiore e inferiore | Estremità riferita al piantone, lunghezza, parete e arretramento | Tratto rettilineo disponibile e luce gomma. Tubi e costruzione |
| Foderi, ponticelli, forcellini | Estremi, offset e stazione, sezione, larghezza OLD | Luce ruota e pedivella quando risolta. Foderi verticali/orizzontali |
| Ruote anteriore e posteriore | Asse, BSD, altezza e larghezza gomma | Altezza asse, luce telaio/parafango. Ruote |
| Forcella rigida o ammortizzata e serie sterzo | Corona e asse, lunghezza, offset, corsa/compressione, spessori inferiore/superiore | Avancorsa e luce gomma. Forcella o Serie sterzo |
| Attacco e manubrio piano/strada | Centro morsetti, lunghezza e angolo attacco, larghezza, rise/sweep oppure reach/drop | Posizione mani rispetto al BB. Attacco o Manubrio |
| Sella e reggisella, anche telescopico | Morsetto, riferimento sella, altezza esposta, arretramento e inclinazione | Inserimento residuo, altezza e arretramento rispetto al BB. Sella o Reggisella |
| Guarnitura, cassetta, pedali, catena e deragliatori | Asse BB, asse pedale, lunghezza pedivella, Q-factor, fase, linea catena e inviluppi | Luce a terra e fra pedivella e fodero se risolta. Trasmissione |
| Freni a disco e a pattino | Asse e riferimento di montaggio, diametro disco/posizione pista o distanza boss e pattino | Posizione relativa a cerchio e forcella/fodero. Freni |
| Attacchi e borracce | Stazione sull’ospite, interasse, diametro e altezza | Offset e sporgenza. Borracce e accessori |
| Portapacchi, borse e carichi | Piano e attacchi, altezza, lunghezza e larghezza | Luce ruota o inviluppo vicino. Borracce e accessori |
| Parafanghi, pompa, cavi e guide | Asse ruota o ospite, luce e apertura, lunghezza compressa, stazione guida e raggio cavo | Distanza dal rispettivo ospite. Borracce e accessori |
| Ciclista e scarpe | Contatti e riferimento punta/tallone, lunghezza scarpa e posizione tacchetta | Luce punta–ruota se disponibile. Ciclista |

La selezione apre la scheda compatta accanto alla parte. I tubi espongono la scheda di lettura e i comandi piega per i profili supportati. I componenti espongono i valori modificabili e il collegamento al pannello di dettaglio.

## Contratto di parte modificabile

La risposta di anteprima indica i nodi disponibili per la proiezione e le parti cui appartengono. Un nodo ha un ID stabile, coordinate risolte e quote pilotanti nella modalità corrente. Una parte riferisce i nodi per ID, dichiara le quote principali, le misure contestuali e la destinazione nella scheda. Gli estremi agganciati a un nodo nominato condividono la sua maniglia. Le quote contestuali richiedono dati risolti del documento. La vista cockpit resta dedicata al manubrio.

Il motore riceve documento iniziale, ID nodo, proiezione, posizione bersaglio e quote pilotanti. Applica la transazione geometrica, risolve nuovamente tutti i membri e restituisce la stessa struttura del caricamento. In Studio il trascinamento mostra le quote pilotanti, le frecce spostano di un millimetro, Esc annulla e il rilascio registra l’ultima anteprima valida. La selezione di un nodo lascia le palette nella posizione corrente. Una famiglia che fornisce joints ed extra_tubes usa lo stesso percorso.

### Innesti sul piantone

La laterale distingue `top_seat_joint` e `seat_stay_joint`. Quando i punti
coincidono, la seconda maniglia è accessibile con una breve linea di richiamo.
Il trascinamento del nodo dei foderi usa `seat_stay_drop`, in millimetri lungo
il tratto diritto superiore del piantone a partire dal giunto dell’orizzontale.
Zero indica la coincidenza dei nodi. Trascinare l’orizzontale aggiorna anche
il ribassamento relativo, così il giunto dei foderi resta fermo. Il core rifiuta
una posizione sopra l’orizzontale o oltre il tratto diritto. I blocchi seguono
la transazione di geometria anche quando l’orizzontale richiede di aggiornare
entrambe le quote.

La scheda Foderi verticali mostra la quota con una lettera nello schema. La
scheda compatta la espone alla selezione del fodero o del nodo. I carri
dichiarati conservano gli offset individuali e le stazioni preesistenti.
Nei telai senza piantone i foderi continuano a usare i loro ospiti dichiarati.
Il preset Gravel parte da 75 mm. I documenti privi del campo e gli altri
preset partono da 0 mm.

### Formato dell’anteprima

`drawing_nodes[id]` contiene `xy` (coordinate SVG in mm), `point` (XYZ a terra relativi al BB), `drivers` e l’eventuale `motion_node`, il datum che governa lo spostamento in questa proiezione. In pianta una stazione sull’asse trasversale usa la frazione del documento. In laterale espone le quote del datum coincidente.

`editable_parts[id]` contiene i campi seguenti.

| Campo | Uso |
|---|---|
| `nodes` | ID delle maniglie incidenti presenti nella proiezione. Selezionare il tubo evidenzia questi nodi con un contorno tratteggiato. |
| `dimensions` | Unione delle quote pilotanti delle maniglie. Il prefisso `v/` identifica i controlli della modalità attiva; gli altri percorsi sono relativi a `geometry`. |
| `primary` | Coppie ordinate chiave–valore lette dalla configurazione del componente. La scheda di destinazione identifica l’editor che le usa. |
| `context` | Tipi di misura pertinenti alla selezione. L’incremento (b) dovrà risolvere disponibilità, riferimenti e unità prima di disegnarle. |
| `destination` | ID breve della palette e ID del controllo. La selezione del membro determina anche lato o istanza da aprire. |

Per esempio il longherone sinistro del longtail espone entrambi gli angoli del piano e la stazione della saetta che vi arriva. Le traverse riusano gli stessi ID per gli angoli. I quattro nodi del piano variano la configurazione dichiarata e il core aggiorna i membri nella stessa transazione. Le stazioni già modificate e gli altri membri restano nel documento; la convalida controlla anche la luce minima ruota–piano. Gli studi applicati di tandem e long-john espongono i riferimenti delle ruote e della forcella del proprio SVG. Il long-john storico espone anche il cassone.

### Verifica dell’incremento (a)

Test Rust in `bikecraft-presentation::direct_edit`, test della transazione in `tests/test_longtail_project.py` e gesti reali in `scripts/studio_direct_edit_smoke.cjs`. Lo smoke completo esercita mouse e tocco, frecce, annulla/ripeti e riapertura. Apre i sei preset da **Nuovo**, prova le quattro topologie anteriori, il telaio senza obliquo e il longtail ramificato. Nel tandem, nel cargo a pianale basso e nel cargo con pianale sopra la ruota controlla i nodi condivisi di ogni tubo e trascina una maniglia della topologia. L’opzione `--families-only --review` percorre le topologie a 1650 × 962 per la revisione visiva. Con `--families-only --zoom` lo stesso percorso usa Chrome al 200%. Per un nuovo telaio registrare nodi e membri in `geometry.topology` del progetto e aggiungere la sua fixture alla prova dei gesti.

### Componenti montati · incremento (c)

Il core assegna a ogni parte disegnata un ID e aggiunge `component: true` alla sua voce. La scheda compatta usa i campi di `primary`, ciascuno con chiave, valore e ID del controllo. Un clic o un tocco sulla parte, oppure Invio dalla tastiera, mostra le maniglie disponibili nella proiezione corrente. La scheda usa lo stesso contenitore, posizionamento e comando di apertura dei tubi. Se il documento contiene un modello di catalogo associato, la scheda riporta il nome e le fonti dei parametri.

La maniglia `component/<parte>/<campo>` contiene il punto risolto, la chiave e l’ID della parte. Per esempio, la lunghezza dell’attacco si trascina dal morsetto, il diametro del cerchio dal bordo e l’interasse della borraccia dal secondo attacco. La larghezza del manubrio si trascina nella vista cockpit. Le quote che si sovrappongono hanno bersagli distinti collegati al riferimento. Le frecce variano di un millimetro, un grado o un dente. Il campo numerico permette anche i decimali. In ogni proiezione la scheda conserva i campi utilizzabili anche quando manca una direzione naturale per trascinarli.

Durante il gesto, accanto al valore modificato si leggono la posizione orizzontale della maniglia dal movimento centrale e la sua altezza da terra.

Il worker inoltra i valori esatti a `studio.component_edit` e i gesti a `studio.move_node`. Entrambi risolvono il documento con le transazioni dei pannelli. Ogni movimento riparte dal documento iniziale del gesto. Al rilascio Studio memorizza un solo passo. Gli ID di attacchi, guide e percorsi individuano l’istanza. Gli indici di corone e pignoni individuano la riga della trasmissione anche quando si modifica un rapporto diverso da quello innestato. Il test Rust `component_edit::tests` e lo smoke Playwright `scripts/studio_component_edit_smoke.cjs` esercitano questo contratto.

## Aggiunta ed eliminazione dei tubi dal disegno (incremento d)

In modalità di modifica, **Aggiungi tubo** accetta due estremi in successione. Avvicinando il puntatore a una guida si vede l’aggancio; dopo il primo estremo si vede anche il segmento provvisorio. Con il tocco si indica direttamente il punto. Da tastiera si può scegliere un nodo, oppure un membro e la sua percentuale, e confermare ciascun estremo. Esc annulla la scelta in corso. Il core proietta le guide nella posa a terra della vista laterale o nel piano dei foderi attivo e conserva gli estremi nel riferimento locale del telaio.

Il tubo compare nella scheda della parte con i dati di fabbricazione. **Modifica nella scheda** porta al membro selezionato in Topologia, dove si cambiano diametro, parete e materiale. Le maniglie dei suoi estremi seguono il contratto della parte. Il tubo nasce in acciaio, tondo diritto, Ø 16 × 0,9 mm oppure Ø 12 × 0,8 mm per un rinforzo sul carro. La stazione rimane associata all’ospite anche dopo una modifica della geometria.

**Elimina tubo** e il tasto Canc operano sulla selezione. Per un membro strutturale Studio chiede conferma e indica i riferimenti che ne dipendono. Il core rifiuta la rimozione di un membro obbligatorio, generato dalla famiglia o ancora referenziato. Per rimuovere un ospite occorre prima spostare o rimuovere i suoi dipendenti. Ogni operazione accettata produce un solo passo in Annulla/Ripristina; una scelta incompleta, un blocco o una giunzione impossibile conserva il progetto precedente.

| Dove | Disponibilità |
|---|---|
| Telaio ordinario, aperto, mixte, ramificato e longtail | Laterale e pianta. Agganci su ospiti fisici tondi rettilinei a diametro costante o a conicità lineare supportata, compresi i foderi dichiarati compatibili. Un nodo condiviso richiede una superficie reale sulla quale completare la sgolatura. |
| Stazione vicina a una testa o su un tubo già sgolato | Il core controlla che l’impronta completa ricada sul materiale disponibile e rifiuta un taglio parziale. |
| Riferimenti d’asse isolati, tratti curvi, sezioni ovali | Il disegno offre i soli agganci per cui il core può costruire entrambe le sgolature. |
| Cargo anteriore long-john e wheel-deck | Comando disabilitato. Il modello di fabbricazione dell’editor non risolve gli innesti del rinvio di sterzo. |
| Studio tandem, altri grafi di studio e vista cockpit | Comando disabilitato quando il disegno non offre la topologia fabbricabile del progetto. |

Il controllo di fabbricazione campiona 720 generatrici. In scheda la lunghezza finita è l’estensione lungo l’asse dopo entrambe le sgolature. La distanza fra i punti d’innesto è una misura distinta. Il documento alimenta disegno, massa, distinta e percorsi di sgolatura, controlli geometrici, SolidCraft e STEP. Le luci e le interferenze riportate sono controlli sugli inviluppi dei componenti modellati. La massa è calcolata dalla geometria e dalla densità nominale del materiale.

La prova dei gesti è in `scripts/studio_drawing_tubes_smoke.cjs`. Le transazioni sono esercitate in `crates/bikecraft-presentation/src/tube_editor.rs`; la riapertura degli output è provata in `tests/test_drawing_tubes_cad.py`.

Per il modello 3D, il percorso verificato è **Risultati 3D → SolidCraft** con riapertura del nativo e dello STEP, oppure STEP diretto OCP sugli assiemi supportati da quel backend. Il nativo FreeCAD comprende il tubo. Con FreeCAD 1.1.4 il suo esportatore STEP separato può rifiutare la riapertura del profilo di sgolatura al controllo avanzato delle curve sulle superfici. In quel caso l’esportatore termina con errore; il progetto può produrre lo STEP dal percorso SolidCraft.
