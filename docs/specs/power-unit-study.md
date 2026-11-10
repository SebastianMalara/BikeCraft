# Studio gruppo motore, gearbox e batteria

In Studio apri **Forcella e cockpit**, **Motore e gearbox** e **Studia gruppo e batteria**. Seleziona il tipo, imposta la rotazione e modifica dimensioni e uscita nel dettaglio. Puoi posizionare la batteria sul lato interno o esterno dell’obliquo, su un portapacchi posteriore già presente nell’assieme o ometterla. **Scarica parametri JSON** salva la configurazione. **Carica parametri e punti di attacco** legge lo stesso formato. [Configurazione di esempio](../../examples/power-unit-study.json)

## Documento portatile dello studio

Nel dettaglio **Documento dello studio**, **Salva studio motore e batteria**
scarica la bici di riferimento e la configurazione risolta. **Apri studio
motore e batteria** riapre il file nello stesso dialogo e usa la bici
incorporata. Il progetto aperto in Studio resta separato. La riapertura del
dialogo parte dalla bici corrente. L’apertura e il salvataggio del documento
richiedono il server Studio locale per la convalida.

Il documento v1 usa `study_document_version: 1` e `kind: "power_unit"`.
`document` contiene il telaio o l’assieme normalizzato, incluso il
portapacchi se richiesto dalla batteria. `configuration` conserva tutti i
parametri risolti, compresi posa della batteria, rotazione, fonte e punti
dichiarati. La riapertura rifiuta parametri mancanti e supporti assenti.
Il formato dei soli parametri resta disponibile. Questo documento
descrive uno studio di inviluppi separato dall’assieme della bici.

```sh
bikecraft power-unit-document-create progetto.json --configuration examples/power-unit-study.json > studio.json
bikecraft power-unit-document-load studio.json
bikecraft power-unit-document-solve studio.json
```

MCP espone gli equivalenti `power_unit_document_create`,
`power_unit_document_load` e `power_unit_document_solve`. Per il CAD di
studio si usano il documento incorporato e la configurazione con
`power-unit --build` o `power_unit_build`.

### Fixture portatile con motore e batteria

La [fixture portatile](../../examples/power-unit-study-document.json) è
generata dal [telaio road](../../tests/fixtures/core_contract/v1/road.json)
e dalla [configurazione pubblicata](../../examples/power-unit-study.json).
Si apre direttamente nel dialogo Studio oppure via CLI e MCP. Il provino
dichiara un ingombro motore/gearbox, due coppie di punti di attacco
nominalmente allineate e un ingombro batteria all’interno dell’obliquo.
L’asse pedivelle passa per l’origine. L’uscita è a
`[-38, -52, 8]` mm nel riferimento del telaio.

Le prove rigenerano la fixture via CLI e confrontano la risoluzione in
CLI e MCP. La prova CAD estrae il telaio e la configurazione dal documento validato e riapre
nativo e STEP, controllando i due ingombri, i loro volumi e il
posizionamento. Punti di attacco e uscita rimangono riferimenti nominali.
La fixture rappresenta uno studio di ingombri e lascia fuori componenti
commerciali, staffe, fori e cinematica della trasmissione.
[Prova](../../tests/test_power_unit.py)

### Preset batteria della libreria

Apri **Posizione e ingombro della batteria → Preset batteria** e applica
una batteria inclusa o importata in **Libreria parti**. Il risultato
aggiorna solo le dimensioni dell’inviluppo, alla posa già calcolata.
Il documento portatile conserva una copia del preset e delle sue evidenze.
Se si modifica manualmente una dimensione e si ricalcola, la copia non
viene più associata al risultato. Lo studio rifiuta una batteria assente,
un preset di un’altra famiglia o una copia con quote incoerenti. I
rapporti di ingombro e i relativi limiti restano quelli dello studio.

```sh
bikecraft power-unit-document-apply-battery studio.json preset-batteria.json > studio-aggiornato.json
```

MCP offre `power_unit_document_apply_battery(study, preset)`. Il
file dei soli parametri conserva le quote e la posa. Per conservare
anche il riferimento del preset usa il documento portatile.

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

Il rapporto CLI, MCP e WASM include `frame_connectivity`, conservato nel
piano CAD sotto `power_unit`. I collegamenti indicano riferimenti nominali
di posa. Il corpo del gruppo usa l'asse pedivelle come riferimento astratto.
La batteria, se presente, riporta il punto sulla superficie dell'obliquo o
del piano del portapacchi, il punto sulla faccia dell'inviluppo e la distanza
dichiarata tra i due. Il portapacchi risolto rimane un riferimento
dell'assieme e il CAD di questo studio genera soltanto il telaio e gli
inviluppi del gruppo e della batteria. Le coppie `mount_pairs` restano
confronti di coordinate prive di un corpo ospite dichiarato. `project.connectivity`
espone anche `nominal_graph`: contiene `housing` e `battery` come membri, ma
`connections` resta vuoto e lo stato è `nominal_placement_only`. Gli host
`crank_axis`, `down_tube` e `rear_rack` restano ancoraggi di posa con i campi
originali di stazione, gap e datum; il gap dichiarato non è un montaggio e
nessuno degli host entra nei membri del gruppo motore. Con batteria assente
resta il solo `housing`; su portapacchi l'host è un `assembly_reference`, senza
membri o corpi fittizi per portapacchi o asse.

In Studio, apri **Riferimenti di posa nominale** nel risultato per leggere
l’asse pedivelle astratto e il riferimento della batteria, se presente, con
posizione lungo il supporto e distanza dalla superficie. Il portapacchi è
indicato come riferimento dell’assieme. La fonte dichiarata o il carattere
generico dello studio restano visibili nel rapporto. Durante le modifiche
il riepilogo conserva il focus e mostra l’avviso di risultato precedente
fino al ricalcolo. Verificati tastiera, recupero, salvataggio e riapertura
su desktop, a 390 px e in reflow a 720 px. Focus e ricalcolo verificati
anche a zoom reale Chrome 200%. Screen reader non provato.

### Supporto di montaggio opt-in

Il documento può includere `mounting_support` con quote esplicite della
piastra e dei fori:

```json
{"plate_length_mm": 120, "plate_height_mm": 30,
 "plate_thickness_mm": 6, "hole_diameter_mm": 8, "hole_axis": [0, 1, 0]}
```

Il profilo FreeCAD `power-unit-mount-plate-v1` usa la posa e le due coppie
`mount_pairs` già risolte dal solver. Verifica che lo stato sia `aligned`, che
le coppie siano entro la tolleranza dichiarata e coincidenti fra riferimento
unit e frame, che i fori siano complanari all'asse scelto, che ciascun foro
stia dentro la piastra e che le due aperture non si tocchino né si sovrappongano
nel piano. La distanza proiettata deve essere maggiore del diametro del foro;
non viene aggiunto alcun margine strutturale inventato. I centri dei fori e l'interasse sono quindi derivati
dai riferimenti, non da quote vendor.

La fixture [`power-unit-mount-interface-study.json`](../../examples/power-unit-mount-interface-study.json)
esporta un solo corpo `power_unit_mount_plate`: 120×30×6 mm, due fori Ø8 con
assi `[0,1,0]`, centri `[50,38,12]` e `[-42,38,8]`, interasse
`92,0869 mm`. FreeCAD 1.1.4 riapre FCStd e STEP con un solido; i datum
`mounting_hole_1`, `mounting_hole_2`, `mounting_plane` e `crank_axis` restano
separati dal corpo. Non vengono modellati motore, staffe del telaio, viti,
filetti, saldature, interferenze, resistenza o fabbricabilità. La piastra è un
modello nominale, non una verifica di montaggio o compatibilità con un prodotto
commerciale.

P84 resta parziale. Restano interfacce di prodotto con staffe e forature
specifiche, corpi reali o integrati nell’obliquo, verifiche di montaggio e
confronto diretto con Pro. [Gearbox in BikeCAD](https://www.bikecad.ca/pinion) · [Motore e batteria in BikeCAD](https://www.bikecad.ca/shimano_steps) · [Motore integrato in BikeCAD](https://www.bikecad.ca/vinka)

### Involucro riutilizzabile

La famiglia generica `power_housing` descrive soltanto lunghezza, larghezza e altezza dell’ingombro rettangolare, non un prodotto, meccanismo, attacchi o compatibilità. In Studio si applica da **Corpo e uscita → Preset involucro**. CLI usa `bikecraft power-unit-document-apply-housing studio.json preset.json` e MCP espone `power_unit_document_apply_housing`. L’operazione conserva tipo, posa, uscita, attacchi dichiarati e batteria, e ricalcola lo studio prima di restituire il documento. Il legame facoltativo viene verificato al caricamento; modificando le quote in Studio viene rimosso. I vecchi documenti senza legame restano validi. Le quote assunte non sono dati OEM né una verifica di montaggio.
