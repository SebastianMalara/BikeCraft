# Importazione offline di quote BCAD

In Studio aprire **Importa**, scegliere **BikeCAD (.bcad)** e selezionare un preset per le quote mancanti. **Verifica importazione** mostra la vista laterale del candidato, la versione dichiarata, le quote lette dal file, le assunzioni e il numero di proprietà non convertite. Il progetto aperto viene sostituito solo dopo conferma. Il progetto importato si salva e si riapre come normale JSON BikeCraft.

Via CLI, `bikecraft import-bcad modello.bcad --preset road` produce il rapporto. Con `--document` produce il solo progetto. In MCP, `geometry_import_bcad` accetta il testo UTF-8, il preset e un nome opzionale. La lettura XML è un’operazione dell’adapter locale. Il risolutore nativo e quello del browser ricevono il documento normalizzato. Non serve avviare BikeCAD né collegarsi a Internet.

## Quote e modalità

| Gruppo | Perimetro |
| --- | --- |
| Avantreno | Le modalità BCAD 0, 1 e 3 mappano rispettivamente orizzontale effettivo e angolo, avancentro e lunghezza sterzo, reach e stack. Le coppie devono essere complete. I modi basati sul cockpit conservano il preset e generano un avviso. |
| Movimento centrale | Il valore è interpretato come BB drop o altezza da terra solo con il selettore corrispondente. Il risolutore conserva il modo scelto. |
| Carro e piantone | Lunghezza carro solo in modalità lunghezza. Lunghezza piantone solo in modalità centro–sommità. Angolo del piantone, estensione e forme speciali restano assunzioni. |
| Ruote | Diametri esterni e larghezza posteriore dal file quando presenti. Il diametro interno di riferimento del cerchio rimane quello del preset. |
| Altre proprietà | Angolo sterzo diretto. Tubi sagomati, componenti, grafiche e informazioni personali restano fuori dall’importazione. |

Il progetto BikeCraft conserva il riferimento SHA-256 nelle quote importate. I valori calcolati da una quota sorgente insieme a dati del preset, come l’altezza del pneumatico o il BB drop ricavato dall’altezza, sono dichiarati assunzioni. Un campo sovraccarico senza selettore supportato non viene interpretato automaticamente. [Mappatura del produttore](https://www.bikecad.ca/node/108965) · [Definizione dell’angolo del piantone](https://www.bikecad.ca/angle_from_bb_to_top_of_seat_tube)

Il parser accetta proprietà Java XML in UTF-8 fino a 500 kB, incluso il riferimento standard al DTD Java, che non viene caricato. Altre dichiarazioni di tipo, entità personalizzate, proprietà duplicate o strutture annidate sono rifiutate. Il file sorgente è trattato come dati locali.

## Evidenza

Il campione stradale pubblico usato localmente dichiara versione **15.0** e contiene 6.193 proprietà. Importa 392,3 mm di reach, 565,6 mm di stack, 73° di sterzo, 405 mm di carro e 70 mm di BB drop. Il file non è incluso nel repository. Le prove ripetibili usano una fixture ridotta con quote numeriche e selettori. Questo prova l’importazione BikeCraft e lascia **P07** senza confronto riproducibile con un’edizione Pro identificata. Il registro rimane a **1/90**. [Campione BIKED++](https://github.com/Lyleregenwetter/BIKED_multimodal/blob/cb6796a29d7c3d0d8365cde34897d065f710ac52/BikeCAD_17.1_configuration/BIKE/Road.bcad) · [Prove](../../tests/test_bcad.py) · [Registro](bikecad-parity-ledger-v1.md)
