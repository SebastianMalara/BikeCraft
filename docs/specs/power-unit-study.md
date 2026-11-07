# Studio gruppo motore, gearbox e batteria

In Studio apri **Forcella e cockpit**, **Motore e gearbox** e **Studia gruppo e batteria**. Seleziona il tipo, imposta la rotazione e modifica dimensioni e uscita nel dettaglio. Puoi posizionare la batteria sul lato interno o esterno dell’obliquo, su un portapacchi posteriore già presente nell’assieme o ometterla. **Scarica parametri JSON** salva la configurazione. **Carica parametri e punti di attacco** legge lo stesso formato. [Configurazione di esempio](../../examples/power-unit-study.json)

## Riferimenti e verifiche

- L’asse pedivelle resta all’origine del movimento. X punta avanti, Y a sinistra e Z in alto. Il valore positivo di rotazione porta X verso Z. Il centro corpo e l’uscita sono dichiarati nel riferimento locale del gruppo. Il tipo etichetta lo studio e le dimensioni restano configurabili.
- L’uscita sul lato trasmissione ha Y pari alla linea catena dichiarata con segno negativo. Il rapporto fornisce la distanza proiettata dall’asse posteriore. Il modello non calcola il percorso della catena.
- La posizione batteria è una percentuale dello sviluppo dell’obliquo dal movimento verso lo sterzo, oppure della lunghezza del piano del portapacchi. Il lato interno è quello rivolto verso il triangolo. L’inviluppo segue la tangente e usa la superficie del tubo nel punto scelto.
- `mount_pairs` accetta da due a otto coppie `{unit_mm, frame_mm}` nel formato `[X,Y,Z]`. Il primo punto è locale al gruppo. Il secondo è nel sistema del telaio. Lo scostamento radiale è nel piano X/Z e quello assiale è lo scarto firmato lungo Y. La tolleranza si applica alla distanza 3D. Il confronto riguarda i punti dichiarati. La fonte può essere registrata in `source`.
- Gli intervalli confrontano il corpo con obliquo e piantone e, per la batteria, anche con orizzontale e corpo del gruppo quando presenti. Gli inviluppi sono dichiarati. L’installazione completa richiede la verifica degli altri elementi, compreso lo spazio di estrazione della batteria.

## CLI, MCP e CAD

```sh
bikecraft power-unit progetto.json --configuration examples/power-unit-study.json
bikecraft power-unit progetto.json --configuration examples/power-unit-study.json --build
```

Su MCP, `project_power_unit` calcola lo studio e `power_unit_build` genera il modello. Entrambi accettano `document` e `configuration` facoltativa. `core_execute` espone il calcolo come `project.power_unit`. Il comando di build esporta il telaio di riferimento con gli ingombri rettangolari al posto della scatola movimento convenzionale. La cartella contiene il piano con configurazione, controlli e file SolidCraft e STEP.

P84 resta parziale. Restano interfacce di prodotto con staffe e forature, corpi reali o integrati nell’obliquo, verifiche di montaggio e confronto diretto con Pro. [Gearbox in BikeCAD](https://www.bikecad.ca/pinion) · [Motore e batteria in BikeCAD](https://www.bikecad.ca/shimano_steps) · [Motore integrato in BikeCAD](https://www.bikecad.ca/vinka)
