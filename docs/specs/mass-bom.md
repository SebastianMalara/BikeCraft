# Distinta, masse e baricentro

BC-015 aggiunge un inventario di massa esplicito ai componenti modellati, più elementi esterni, ciclista e carico. In Studio la massa del ciclista si modifica in Ciclista; Masse e carichi ne mostra il riepilogo non modificabile. Il perimetro è **l’inventario rappresentato e inserito**, non una certificazione che una bici reale sia completa. I solidi CAD di studio possono sovrapporsi e non rappresentare gli spessori reali: non vengono sommati automaticamente per ricavare il peso.

## Fonti e dati mancanti

Ogni record distingue massa `measured` (misurata), `declared` (dichiarata dalla fonte) e `calculated` (calcolata). La fonte è obbligatoria; il software conserva ciò che l’utente dichiara e non trasforma una dichiarazione in una misura verificata. Il record conserva variante e quantità. I gruppi modellati rappresentano assiemi disgiunti — ad esempio telaio completo, ruota completa o guarnitura — senza sommare contemporaneamente un assieme e i suoi figli.

Il calcolo da materiale usa volume in mm³ e densità in g/cm³:

```text
massa_g = volume_mm3 × densità_g_cm3 / 1000
```

Richiede materiale, fonte della densità, fonte del volume e qualificazione `qualified_physical`. Quest’ultima è un’attestazione dell’utente sul volume, non una verifica automatica. Un volume dichiarato `proxy` è rifiutato. Un volume estratto da un CAD esterno può essere inserito soltanto con fonte e qualificazione; i volumi dei generici BikeCraft non vengono proposti come masse reali.

Un record assente o senza massa resta sconosciuto. Il rapporto distingue somma dei valori noti da totale dell’inventario: quest’ultimo non è disponibile quando mancano masse di elementi previsti. Il subtotale noto non viene presentato come peso finale.

## Inventario e revisione

L’assieme v1 può conservare `mass_properties`, con un dizionario `components` e una lista `loads`. I componenti hanno identificatori semantici; il loro record conserva una copia dei parametri pertinenti e delle versioni dei generatori (`component_snapshot`). Il risolutore confronta questa copia con il componente corrente: se non coincide, il record è `stale` e non contribuisce al totale finché non viene aggiornato o riconfermato esplicitamente. La riconferma non è automatica quando si salva o si modifica una riga diversa.

`loads` contiene elementi `rider`, `cargo` o `extra_component` con identificatore, etichetta, quantità, variante e record. Permette di includere parti non ancora modellate, con posizione e fonte dichiarate. Non è un generatore di manichini, portapacchi o bagagli. Voci di componenti non più presenti sono riportate separatamente come orfane, non cancellate silenziosamente né sommate alla bici corrente.

La quantità dei gruppi modellati è uno: ad esempio una ruota è l’assieme completo e i pedali sinistro e destro sono distinti. Le quantità degli elementi aggiunti moltiplicano massa e momenti; la posizione fornita rappresenta il baricentro complessivo di quella riga.

## Posizioni, incertezza e carichi

Un baricentro di componente non viene inventato dal centro del suo ingombro. Le coordinate `center_mm` sono nel sistema telaio: BB origine, X avanti, Y sinistra del ciclista, Z alto. Occorrono base (`measured`, `declared` o `assumed`) e fonte della posizione. Una posizione assunta rimane dichiarata come tale nei risultati.

Con masse `mᵢ` e centri `cᵢ`, il baricentro è `Σ(mᵢcᵢ) / Σmᵢ`. Un totale con massa o posizione mancante non produce un baricentro completo. Il rapporto separa bici, ciclista, carico e combinazione. La distribuzione statica usa i contatti a terra risolti con gli effettivi raggi delle ruote, anche quando diversi. Il centro viene ruotato e traslato nello stesso riferimento prima del calcolo:

```text
F_anteriore = M g × (x_baricentro − x_contatto_posteriore) / interasse
F_posteriore = M g − F_anteriore
```

`g = 9,80665 m/s²`; il risultato distingue newton e massa equivalente. Reazioni negative non vengono nascoste o forzate a zero: indicano che l’equilibrio ipotizzato su entrambi i contatti non è possibile. Non sono verificate dinamica, frenata, pendenza, stabilità laterale o resistenza strutturale.

L’incertezza di massa, volume, densità e posizione è facoltativa ma esplicita. Assenza non significa zero: il valore nominale può essere noto mentre i limiti restano sconosciuti. Gli intervalli sono propagati in modo conservativo, senza interpretarli come intervalli statistici o garanzie. Una qualifica assunta o un dato mancante accompagna i risultati derivati. Se il limite inferiore della massa totale è zero, il baricentro nominale può essere calcolato ma i suoi limiti e quelli delle reazioni restano sconosciuti.

Le tolleranze degli appoggi sono facoltative e simmetriche rispetto alle quote correnti. Comprendono X e Z di entrambi gli assi nel riferimento del telaio e i due raggi effettivi. Una fonte è obbligatoria. Usa zero per una quota trattata come fissa. Da questi limiti si ricavano intervalli conservativi per tangente comune alle gomme, interasse al suolo, braccio del baricentro e reazioni. Le quote nominali restano quelle del progetto. Con raggi potenzialmente nulli, assi potenzialmente invertiti o una tangente comune che il calcolo non riesce a garantire per tutto l’intervallo, le reazioni nominali restano visibili e i relativi limiti sono indeterminati. I progetti senza queste tolleranze usano gli appoggi nominali.

## Modifica e canali

`assembly.mass_properties` aggiunge o modifica i dati nell’assieme; un telaio semplice viene promosso con le ruote generiche già previste dal flusso dell’assieme. `project.geometry` accetta `mass_properties_changes` nella transazione condivisa. Le modifiche contengono una patch `components` (record o `null` per cancellare), una lista `loads` sostitutiva facoltativa, `ground_uncertainty` per impostare le tolleranze degli appoggi (`null` per rimuoverle) e `reconfirm_components` per riconfermare esplicitamente i componenti indicati. Le operazioni di modifica ignorano snapshot forniti dal chiamante e conservano o rigenerano la copia secondo la modifica effettiva. Il JSON salvato rimane un documento modificabile, non una prova crittografica dell’autenticità dei dati.

CLI/MCP e WASM/Studio usano il medesimo dominio. Il JSON del progetto conserva fonti, ipotesi, limiti e revisioni. Il rapporto JSON conserva l’analisi strutturata; la distinta CSV include quantità, varianti, stato e fonti. Gli artefatti allegati a una build CAD appartengono alla stessa revisione del modello e sono coperti dagli hash del manifest. Una build di un telaio semplice non deve aggiungere implicitamente ruote per produrre il rapporto.

## UX e prova di uscita

Il gruppo «Distinta e masse» presenta prima completezza, subtotali e righe mancanti o da riconfermare. L’utente seleziona un elemento e apre i dettagli di massa, fonte, posizione e calcolo solo quando necessari. Ciclista, carico e componenti esterni hanno righe esplicite. In **Baricentro e reazioni a terra**, il comando **Tolleranze degli appoggi** apre le quote e la fonte. Il riepilogo mostra l’intervallo dell’interasse o il motivo per cui è indeterminato. Errori e recupero rimangono raggiungibili, con annulla/ripristina e salvataggio JSON.

La chiusura richiede prove indipendenti di baricentro e reazioni, masse e quantità, propagazione dei limiti e dati mancanti, rifiuto dei proxy, invalidazione dopo modifiche, canali nativo/WASM/CLI/MCP, interfaccia accessibile e responsive, JSON/CSV e collegamento dei report alla revisione CAD. L’esito e i limiti sono registrati nel parity report dopo l’esecuzione.

BikeCAD documenta baricentri della bici e del ciclista determinati sperimentalmente e il loro posizionamento rispetto al BB o al suolo. Il calcolo aggregato BikeCraft è una capacità propria: una formula interna o un confronto fra motori non ne prova l’equivalenza numerica con Pro. Nessun nuovo confronto diretto BikeCAD è disponibile per questo incremento. [BikeCAD: centro di massa](https://www.bikecad.ca/COM), consultato il 6 novembre 2026.
