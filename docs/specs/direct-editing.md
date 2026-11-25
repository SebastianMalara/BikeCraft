# Modifica diretta sul disegno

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

Il worker inoltra i valori esatti a `studio.component_edit` e i gesti a `studio.move_node`. Entrambi risolvono il documento con le transazioni dei pannelli. Ogni movimento riparte dal documento iniziale del gesto. Al rilascio Studio memorizza un solo passo. Gli ID di attacchi, guide e percorsi individuano l’istanza. Gli indici di corone e pignoni individuano la riga della trasmissione anche quando si modifica un rapporto diverso da quello innestato. Il test Rust `component_edit::tests` e lo smoke Playwright `scripts/studio_component_edit_smoke.cjs` esercitano questo contratto.
