# Esempi

`albarda-m.json`: caso dimostrativo. Reach/stack/angoli/lunghezze principali provengono dalla geometria pubblicata Nordest. Forcella e pneumatici si riferiscono al setup discusso con l’utente; il calcolo non disegna questi componenti.

**Assunzioni:** diametri e spessori dei tubi fuori dal catalogo, inizio/raggio della piega piantone, forma e attacchi dei foderi, yoke, punti di innesto sul tubo sterzo, spessore sotto la testa forcella. Il valore 12 mm dell’headset è una quota provvisoria, non il disegno di uno specifico Cane Creek. Va sostituito con una misura reale prima di dedurre l’assetto.

La lunghezza forcella è interpretata come distanza rettilinea asse–sede corona: confrontare il disegno del produttore prima di usare la previsione d’assetto. Le altezze pneumatico sono nominali e dipendono da cerchio/pressione.

`geometry-table.csv`: fixture sintetica per il formato tabellare dell’importatore; non un export acquisito da BikeCAD.

`mcp-server.json`: configurazione del server per client MCP stdio, con i percorsi locali di questo progetto.

`tandem-reference-frame.json` e `tandem-two-station-study.json`: telaio sintetico e configurazione separata per uno studio tandem a due postazioni. Non sono un documento tandem completo o un progetto costruttivo. [Istruzioni e limiti](../docs/specs/tandem-study.md#esempio-riproducibile-a-due-postazioni).

`geometry-table-multi.csv` e `import-presets/geometry-table-v1.json`: fixture sintetica con due bici e relativo preset mm/gradi. Non sono export reali di BikeCAD.

`mixte-mounted-assembly-study.json`: assieme mixte sintetico con ruote,
avantreno, sella, trasmissione e freni generici; corpi CAD nominali distinti,
non una specifica di montaggio o di fabbricazione. Limiti e prova indipendente
in [topologia](../docs/specs/frame-topology.md#mixte-montata-inventario-nominale).
