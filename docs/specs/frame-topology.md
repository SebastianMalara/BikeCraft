# Topologia del telaio e tubi aggiuntivi

In Studio apri **Tubi e costruzione**, poi **Topologia del telaio**. Puoi togliere o ripristinare il tubo orizzontale standard e aggiungere fino a otto tubi tondi dritti. Ogni tubo collega due ospiti distinti tra piantone, orizzontale, obliquo, sterzo e altri tubi aggiuntivi. L’attacco segue l’asse risolto dell’ospite, anche se curvo. Lo 0% corrisponde al suo inizio e il 100% alla fine. Per un ospite aggiuntivo le percentuali seguono l’asse rettilineo dall’attacco iniziale all’attacco finale. Il diametro e la parete sono uniformi.

Il progetto con rinforzo concatenato elenca il rinforzo prima del suo ospite per dimostrare che l’ordine dei membri non governa la risoluzione. [Progetto concatenato](../../examples/chained-reinforcement-study.json)

Il documento step-through di esempio ha l’orizzontale rimosso e un traverso tra piantone e obliquo. La stessa geometria alimenta disegno laterale, pianta, distinta d’officina e modello cavo SolidCraft. I corpi sono annulari a estremità piane e si intersecano in corrispondenza dei giunti. Restano aperte sgolature del traverso, saldature e verifiche strutturali. [Progetto di esempio](../../examples/step-through-study.json)

L’assenza dell’orizzontale lascia disponibili le quote e i riferimenti teorici usati per risolvere il telaio. Il valore di scavalco a metà dell’orizzontale è assente in quel caso. I componenti fissati a un ospite rimosso devono essere riposizionati. Un telaio aperto può avere una borsa a contorno dichiarato e la verifica considera anche i tubi aggiunti.

## Automazione e salvataggio

Il campo facoltativo `geometry.topology` conserva `omit_top_tube` e `extra_tubes`. Ogni tubo ha un identificatore stabile, due attacchi `{tube, fraction}`, `diameter_mm` e `wall_mm`. Le frazioni del documento vanno da 0 a 1. Su un assieme il campo risiede in `frame.geometry`.

Passa `changes: {topology: …}` a `project_geometry` via MCP. `changes: {topology: null}` ripristina la configurazione standard. Il comando CLI `geometry` usa la stessa operazione. Gli ospiti aggiuntivi si indicano con il loro ID. I nomi degli ospiti standard sono riservati e i membri vengono risolti dopo i loro ospiti. Il documento e i risultati mantengono l’ordine di inserimento. Un attacco a un tubo assente, un ciclo, due punti coincidenti o uno spessore incompatibile fanno fallire la modifica senza sostituire il progetto valido. Il blocco telaio si applica anche alla topologia.

P81 è parziale. Restano tubi aggiunti curvi o a sezione variabile, attacchi ai forcellini, mixte, altre rimozioni e confronto diretto con BikeCAD Pro. [Tubi aggiuntivi in BikeCAD](https://www.bikecad.ca/extra_tubes) · [Telaio step-through](https://www.bikecad.ca/step_through_frame) · [Telaio mixte](https://www.bikecad.ca/mixte)
