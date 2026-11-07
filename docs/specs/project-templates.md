# Template riutilizzabili

In Studio, **Progetto → Template riutilizzabili** apre un file JSON e indica il gruppo che verrà sostituito. **Applica template** registra una singola modifica annullabile. In **Crea un template dal progetto** puoi scaricare una copia riutilizzabile del gruppo scelto. I file si possono conservare o condividere separatamente dal progetto.

| Tipo | Che cosa si trasferisce |
|---|---|
| Progetto intero | Telaio o assieme con il proprio nome, quote, componenti e impostazioni salvate nel documento. |
| Geometria telaio | Forma e quote del telaio con le rispettive evidenze. Identità, modalità, blocchi e componenti appartengono al progetto di destinazione. Il core rifiuta modifiche a una quota bloccata. |
| Componenti montati | Ruote, configurazioni dei componenti, accessori e associazioni ai preset. Telaio e dati di massa si conservano. Un’incompatibilità di montaggio interrompe l’applicazione. |
| Quote del disegno | Quote associate ai riferimenti e coordinate di disegno, indipendenti dalle note e dalle quote pilotanti. |
| Note del disegno | Note e relativi riferimenti, indipendenti dalle quote. |
| Colori e decal | Livrea, eccezioni per parte, scritte e loghi. |

L’applicazione sostituisce tutto il gruppo selezionato, anche se è vuoto. Due annotazioni con lo stesso ID nella combinazione finale causano un errore. Le annotazioni trasferite conservano i propri riferimenti. Se un riferimento manca, il disegno lo segnala come per una quota creata nel progetto.

## CLI, MCP e formato

```sh
bikecraft template export bici-origine.json dimensions > quote.template.json
bikecraft template apply bici-destinazione.json quote.template.json > bici-aggiornata.json
```

I tool MCP `project_template_extract(document, kind)` e `project_template_apply(document, template)` restituiscono rispettivamente `template` e `document`. Il formato BikeCraft usa `template_version: 1`, `kind` e `data`. Il core normalizza e valida il risultato prima di restituirlo. Per applicare un progetto intero serve un documento BikeCraft versionato, che può essere ottenuto esportando da un progetto normalizzato.

## Copertura

P86 è parziale. Restano template separati per visibilità, misure del rider, fotografia calibrata e cartiglio. Il registro dei confronti diretti con BikeCAD Pro rimane a 1/90. [Template in BikeCAD Pro](https://www.bikecad.ca/templates_in_bikecadpro)
