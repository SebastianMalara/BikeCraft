# Modifica diretta sul disegno

**Estensione compatibile (b, e), vista laterale.** I campi precedenti conservano significato e formato. Sui membri misurabili, `editable_parts[id].side` aggiunge i due estremi proiettati in mm, le misure della corda (lunghezza centro–centro 3D e inclinazione in laterale rispetto al suolo) e le quote contestuali disponibili. I valori sono calcolati dal core sulla posa risolta. Un consumatore può ignorare `side`. Le curve del modello condiviso sono manipolabili qui solo se hanno una proiezione curva laterale; la transazione laterale pilota `offset_z_mm`. Le curve senza freccia laterale restano gestite dalla vista nel piano del rispettivo fodero.

Le inclinazioni della corda in `side.angle` seguono i campi angolari del telaio: valore positivo, asse della corda senza verso, arrotondamento visibile a un decimo di grado. La transazione conserva il verso della corda esistente mentre applica il valore positivo.

Anche `drawing_nodes[id].side` espone lunghezza e inclinazione rispetto al BB (all’asse posteriore quando si sposta il BB) e la coordinata orizzontale relativa. Ogni `side` espone `points` in coordinate del disegno, `length` in mm, `angle` in gradi e `context` con voci `{key,value,unit,relative_to?}`. Una traversa vista di testa espone la lunghezza e un angolo nullo. L’angolo è quello della retta in laterale, positivo in salita verso l’anteriore, modulo 180°. La lunghezza sviluppata resta un valore distinto della scheda officina.

La scheda compatta usa `createPartCard` e `dimensionField` in `compact-part-card.js`. Quest’ultimo riceve nome, unità, valore, stato di blocco, una funzione facoltativa di anteprima e la transazione da eseguire al rilascio o alla conferma. Il thread componenti può riusare entrambi senza conoscere tubi o proiezioni. La scheda del tubo modifica lunghezza, inclinazione e, quando il documento li dichiara, diametro e parete. Le sezioni di catalogo o generate conservano la propria scheda di destinazione.

Nella laterale la selezione del tubo quota la corda. Un clic sul nodo, oppure Invio o Spazio dopo Tab, permette di scegliere un tubo incidente o la misura del nodo. Un clic sul valore apre il campo; Invio o il segno di spunta applicano, Esc annulla. Trascinando il valore orizzontalmente si vede in tratteggio la corda candidata; Maiusc riduce il passo. Un gesto concluso produce un solo passo di cronologia. Il core cerca prima uno spostamento dell’estremo che conservi l’altra quota. Su un attacco guidato segue i gradi di libertà consentiti; se la misura richiesta è irraggiungibile, mantiene il documento iniziale. Una traversa vista di testa si ridimensiona attraverso le stazioni trasversali. Il gesto di modifica resta nella laterale.

Il contesto include fino a tre letture pertinenti. Le distanze dagli estremi sono in linea retta, gli angoli fra corde sono quelli minori nella proiezione. Per il piantone si vedono la sporgenza dall’innesto superiore e la luce ruota–telaio misurata dal core. Per i foderi dichiarati si usano i limiti inferiori delle luci gomma e pedivella in rotazione, quando disponibili. All’asse anteriore, con una scarpa montata, compare la luce proiettata fra punta e ruota nella posa corrente. Dopo la conferma della quota le letture relative si chiudono; tornano alla modifica successiva. Cambiare selezione, chiudere con Esc o terminare il trascinamento di un nodo rimuove le quote temporanee.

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

Nella candidata i componenti aprono la relativa scheda o il dialogo. I tubi hanno una scheda di lettura e comandi piega per i profili supportati. Quote in linea, quote relative transitorie e valori editabili delle schede compatte sono i successivi incrementi (b) e (c).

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

Per esempio il longherone sinistro del longtail espone entrambi gli angoli del piano e la stazione della saetta che vi arriva. Le traverse riusano gli stessi ID per gli angoli. I quattro nodi del piano variano la configurazione dichiarata e il core aggiorna i membri nella stessa transazione. Le stazioni già modificate e gli altri membri restano nel documento; la convalida controlla anche la luce minima ruota–piano. Un grafo di studio che sostituisce il disegno con un proprio SVG restituisce indici vuoti fino alla migrazione del documento.

### Verifica dell’incremento (a)

Test Rust in `bikecraft-presentation::direct_edit`, test della transazione in `tests/test_longtail_project.py` e gesti reali in `scripts/studio_direct_edit_smoke.cjs`. Lo smoke completo esercita mouse e tocco, frecce, annulla/ripeti e riapertura. Apre i sei preset da **Nuovo**, prova le quattro topologie anteriori, il telaio senza obliquo e il longtail ramificato. Controlla anche che gli studi di famiglia mostrino soltanto maniglie riferite al loro documento. L’opzione `--families-only --review` percorre le topologie a 1650 × 962 per la revisione visiva. Con `--families-only --zoom` lo stesso percorso usa Chrome al 200%. Per un nuovo telaio registrare nodi e membri in `geometry.topology` del progetto e aggiungere la sua fixture alla prova dei gesti.
