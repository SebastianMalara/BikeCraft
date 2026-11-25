# Telai cargo anteriori nel documento

| Tipo | Posizione del piano | Avantreno | Preset generici, lunghezza × altezza da terra |
| --- | --- | --- | --- |
| Long-john a pianale basso | Fra ciclista e pneumatico anteriore. I due traversi sostengono i bordi del piano sul trave basso orizzontale. | Risalita del trave fino al tubo sterzo anteriore. Tirante a lato sotto il piano. | Standard 710 × 285 mm, lungo 920 × 295 mm |
| Cargo con pianale sopra la ruota | Il portapacchi prosegue oltre l’asse della ruota anteriore. | Dal piede del piantone del ciclista sale una trave fino alla testa della forcella, sotto il portapacchi. Il tirante risale verso la leva della forcella. | Standard 830 × 605 mm, compatto 710 × 595 mm |

Il wizard e Topologia chiamano la stessa operazione Rust. Il disegno quotato usa gli estremi risolti dei membri, i diametri della sezione e le posizioni degli assi. Le quote di partenza sono lunghezza e altezza del piano, BSD anteriore e angolo del tubo sterzo anteriore. Il passo è il risultato della posa a terra. BSD indica il diametro di calettamento del pneumatico. Le altezze pneumatico predefinite sono 45 mm per il pianale basso e 55 mm per il pianale sopra la ruota. Le due ruote toccano il medesimo piano. [Riferimenti e assunzioni](../deploy/licenses.md#quote-di-riferimento-dei-telai-cargo-anteriori)

Nel documento, `geometry.front_cargo` identifica famiglia e variante iniziale. Il modello attivo è `geometry.topology`. Ruote, forcella, tubo sterzo anteriore, sella e carro usano le stesse convenzioni dei telai ordinari. In queste famiglie reach e stack del telaio individuano la testa dello sterzo **anteriore**. Il piantone del ciclista ha nodi propri. Le modifiche ai nodi si conservano riaprendo il JSON e alimentano direttamente la scheda officina. Il rinvio è rappresentato in posizione neutra. CAD e STEP del documento sono indisponibili fino alla modellazione delle articolazioni. I documenti dello studio cinematico precedente restano leggibili con i loro parametri.

## Inventario della candidata di partenza

| Famiglia o geometria | Ingresso nella candidata e stato | Destinazione |
| --- | --- | --- |
| Long-john | Wizard e Topologia applicavano una dichiarazione speciale sopra un telaio di riferimento bloccato. La maschera cinematica separata aveva quattordici quote. | Telaio materiale a pianale basso. |
| Cargo con pianale sopra la ruota | Assente dal catalogo. | Seconda famiglia materiale autonoma. |
| Tandem | Wizard, Topologia, dialogo di studio con grafo e CAD propri. Disegno principale bloccato. | Ora usa la topologia del documento, con quattro quote di avvio e una seconda scatola movimento materiale. Il vecchio studio conserva il calcolo delle catene. |
| Longtail | Documento con nodi e tubi, wizard, dialogo di studio separato. | Avvio a quattro quote. I nodi della coda aggiornano lunghezza, larghezza e quota del piano rettangolare nel documento. Restano attivi i controlli sulla luce ruota e sui foderi. |
| Diamante, step-through, mixte, ramificato | Preset ordinari di Topologia e varianti del wizard. | Già nel disegno principale. |
| Minivelo 406/451 | Due telai rigidi nel wizard e nei preset Nuovo. | Già nel disegno principale. |
| Beam e senza piantone | Studio di membri e supporti beam, oppure topologia esplicita di sola connettività con profilo CAD parziale. | Conservare lo studio quando mancano i vincoli di una bici completa. |
| Grafo libero | Documento nominale di giunti e membri arbitrari da CLI/MCP, esportabile come insieme di corpi. | Studio libero, può mancare ogni asse ruota. |
| Power unit | Studio di carcassa, attacchi e uscita motrice. | Sottogruppo meccanico. |
| Pieghevole | Voce disabilitata nel wizard. | Manca un modello delle cerniere e della piega. |

In Topologia le due famiglie materiali usano la stessa conferma di sostituzione e lo stesso Annulla dei telai ordinari. Le quote dell’avantreno provengono dalla maschera cargo. La quota C del tubo sella riserva il tratto per il collarino anche sopra i membri del triangolo del ciclista. Gli innesti già più bassi conservano la loro posizione.

### Passaggio dal rinvio neutro al CAD

Le aste e le leve dei due cargo hanno estremi di mezzeria in posa neutra. Per la build servono l’asse di rotazione del piantone di comando e quello della forcella, la posizione e l’orientamento dei perni a entrambe le estremità del tirante, il tipo di articolazione e i suoi limiti angolari. Occorre distinguere i corpi fissi dalle leve solidali ai due alberi e dal tirante mobile. Restano da definire sedi, boccole e giochi assiali e radiali. Con questi dati si potranno chiudere la catena cinematica e verificare corsa e interferenze con trave, pianale e pneumatico prima del confronto fra CAD, STEP e disegno.
