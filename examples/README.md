# Esempi

Nei preset e negli studi BikeCraft la forcella, la serie sterzo e le ruote sono dati di ingresso. Con stack e reach assegnati la lunghezza del tubo sterzo chiude il telaio sui punti di contatto ed è dichiarata al decimo di millimetro. Nelle bakfiets anche il dislivello fra le basi sterzo è una quota di telaio. La piccola rotazione residua dovuta all’arrotondamento è inclusa nelle misure a terra.

`albarda-m.json`: caso dimostrativo. Reach/stack/angoli/lunghezze principali provengono dalla geometria pubblicata Nordest. Forcella e pneumatici si riferiscono al setup discusso con l’utente; il calcolo non disegna questi componenti.

**Assunzioni:** diametri e spessori dei tubi fuori dal catalogo, inizio/raggio della piega piantone, forma e attacchi dei foderi, yoke, punti di innesto sul tubo sterzo, spessore sotto la testa forcella. Il valore 12 mm dell’headset è una quota provvisoria, non il disegno di uno specifico Cane Creek. Va sostituito con una misura reale prima di dedurre l’assetto.

La lunghezza forcella è interpretata come distanza rettilinea asse–sede corona: confrontare il disegno del produttore prima di usare la previsione d’assetto. Le altezze pneumatico sono nominali e dipendono da cerchio/pressione.

`geometry-table.csv`: fixture sintetica per il formato tabellare dell’importatore; non un export reale da CAD di terze parti.

`mcp-server.json`: configurazione del server per client MCP stdio, con i percorsi locali di questo progetto.

`tandem-reference-frame.json` e `tandem-two-station-study.json`: telaio sintetico e configurazione separata per uno studio tandem a due postazioni. Non sono un documento tandem completo o un progetto costruttivo. [Istruzioni e limiti](../docs/specs/tandem-study.md#esempio-riproducibile-a-due-postazioni).

`geometry-table-multi.csv` e `import-presets/geometry-table-v1.json`: fixture sintetica con due bici e relativo preset mm/gradi. Non sono export reali da CAD di terze parti.

`mixte-mounted-assembly-study.json`: assieme mixte sintetico con ruote,
avantreno, sella, trasmissione e freni generici. I corpi CAD sono nominali e
distinti. [Limiti e prova indipendente](../docs/specs/frame-topology.md#mixte-montata-inventario-nominale).

`beam-plate-path-study.json`: studio beam con percorso nominale tra sterzo e
movimento centrale attraverso una piastra posteriore dichiarata. La prova
riguarda la connettività nominale. [Limiti](../docs/specs/beam-study.md#percorso-nominale-attraverso-una-piastra).

`mixte-hosted-joint-study.json` e `beam-hosted-joint-study.json`: due studi
sintetici con nodo nominale sull'asse di un membro, senza affermazioni su
saldatura, compatibilità o costruibilità.

`tandem-step-through-study-document.json`: studio tandem portabile con frontale step-through e traverso nominale, esportabile in FCStd e STEP. Il sottografo tandem copre le due postazioni e il retrotreno, non certifica i giunti anteriori o la costruzione. [Perimetro](../docs/specs/tandem-study.md).
