# Studio tandem

In Studio apri **Forcella e cockpit**, **Tandem** e **Studia due postazioni**. La distanza orizzontale e il dislivello fra i movimenti definiscono la seconda postazione. I dettagli consentono di regolare piantone posteriore, selle, manubrio posteriore e dentature. Il disegno distingue la catena di sincronizzazione dalla trasmissione finale. **Scarica parametri JSON** esporta la configurazione per la CLI.

## Riferimenti

- L’origine è il movimento anteriore. Il movimento posteriore è a X negativo. Si conserva l’avantreno del progetto di riferimento e si trasla l’asse posteriore con il nuovo movimento. Il motore ricalcola l’assetto sulla tangente comune alle gomme, l’interasse e le due altezze da terra.
- L’altezza delle selle si misura dal termine del rispettivo piantone lungo l’asse locale. Il manubrio posteriore è un riferimento X/Z dal termine del piantone anteriore. Su un assieme dotato di cockpit viene riportato anche il centro manubrio anteriore risolto.
- La sincronizzazione corre sul lato sinistro e la trasmissione finale sul lato destro. In ciascun circuito il modello calcola raggi primitivi e lunghezza teorica fra due ruote dentate complanari. Con linee sfalsate o cerchi sovrapposti il risultato identifica il vincolo e omette il percorso del circuito interessato. La cadenza posteriore su quella anteriore è il rapporto fra denti di sincronizzazione anteriori e posteriori.

## CLI e MCP

```sh
bikecraft tandem progetto.json --configuration studio-tandem.json
```

Senza configurazione si usano i parametri di studio. Su MCP, `project_tandem` accetta `document` e `configuration` facoltativa. `core_execute` espone la stessa operazione come `project.tandem`. Studio, CLI e MCP usano il core Rust. Il calcolo legge il progetto come riferimento e mantiene separati i parametri del tandem.

### Esempio riproducibile a due postazioni

Il [telaio di riferimento sintetico](../../examples/tandem-reference-frame.json) è un
normale documento telaio; la [configurazione tandem](../../examples/tandem-two-station-study.json)
è un file separato con tutti i parametri espliciti. Non è un documento tandem completo.
Dal checkout, con BikeCraft installato:

```sh
bikecraft tandem examples/tandem-reference-frame.json --configuration examples/tandem-two-station-study.json
bikecraft tandem examples/tandem-reference-frame.json --configuration examples/tandem-two-station-study.json --build
```

Il primo comando risolve le due postazioni e i circuiti; il secondo richiede
SolidCraft e genera lo studio CAD nominale descritto sotto. Il movimento posteriore
è a `[-805, 0, 27]` mm rispetto a quello anteriore, e la distanza tra movimenti
è `sqrt(805² + 27²)` mm. Entrambe le catene sono studi geometrici teorici, non
componenti CAD montati. Le prove `tests/test_tandem.py` confrontano CLI e MCP;
la prova opzionale `BIKECRAFT_INTEGRATION=1 pytest tests/test_tandem_cad.py -k real_tandem`
costruisce e riapre nativo e STEP, verificando corpi, sezioni e volumi nominali.
La fixture non dimostra giunzioni, compatibilità fisica o resistenza strutturale.

P83 resta parziale. Il modello ha due postazioni, geometria schematica e catene a lunghezza teorica continua. Restano il documento CAD tandem completo, più di due postazioni, fasi e interferenze delle pedivelle, collegamenti e tensionamento reali e confronto diretto con Pro. [Guida tandem BikeCAD](https://www.bikecad.ca/tandems)

### Studio CAD nominale

`bikecraft tandem progetto.json --configuration configurazione.json --build` e il tool MCP
`tandem_build` generano uno studio SolidCraft e STEP in millimetri. I riferimenti dei due
movimenti e dei tubi posteriori derivano da `project.tandem`; il triangolo anteriore conserva
la geometria risolta del progetto. Il secondo movimento assume diametro, larghezza e parete
del primo; boom 38 × 1 mm, tubo sella posteriore 28,6 × 0,8 mm, orizzontale posteriore
31,8 × 0,9 mm, foderi 16 × 0,8 e 19 × 0,9 mm sono sezioni circolari ipotizzate.
I foderi sono singoli elementi nel piano centrale, non una coppia destra/sinistra.

I corpi restano separati e sovrapposti, senza sgolature o saldature: non sono specificati
forcellini, ruote, forcella, catene, giunzioni o idoneità strutturale. Il file CAD è uno
studio fisso: per cambiare le dimensioni occorre rigenerarlo dal progetto. Sono accettati
solo documenti telaio diamond standard con tubo sella rettilineo, senza sezioni personalizzate,
tubi aggiuntivi, manicotti o carro esplicito; le altre forme vengono rifiutate. Il fascicolo
verifica dimensioni e volumi nominali e la riapertura dei corpi nativi e STEP; non dimostra
la costruibilità né la compatibilità fisica.
