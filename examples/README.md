# Esempi

I progetti con ruote sono predisposti per aprirsi con entrambi i punti di contatto sullo stesso piano e inclinazione zero nel riferimento di costruzione. La lunghezza nominale asse–sede corona nelle configurazioni dimostrative è quella necessaria per lo stack, la serie sterzo e le ruote indicate. Nelle bakfiets la forcella cargo è dimensionata per la ruota anteriore e il dislivello fra le basi sterzo. Il tandem di partenza ha entrambi i movimenti centrali alla stessa altezza. Lo studio dedicato al secondo movimento conserva il dislivello di 27 mm e la propria forcella nominale.

`albarda-m.json` mantiene le quote principali pubblicate da Nordest. La forcella dimostrativa ha lunghezza nominale 397,77 mm e offset 53 mm. Il [riferimento storico](../tests/fixtures/historical/albarda-m.json) conserva la configurazione discussa con l’utente con forcella da 410 mm e serie sterzo provvisoria da 12 mm. I modelli Albarda personalizzati mantengono la forcella da 410 mm e adottano una quota inferiore nominale della serie sterzo di 4,87 mm. L’[assieme storico](../tests/fixtures/historical/albarda-custom-assembly.json) permette di riprodurre la posa precedente. Queste quote di studio sono calcolate, le altezze effettive degli pneumatici dipendono da cerchio e pressione.

I diametri e spessori fuori catalogo, il raggio e l’inizio della piega piantone, i foderi, lo yoke e gli innesti sul tubo sterzo restano assunzioni di studio.

`geometry-table.csv`: fixture sintetica per il formato tabellare dell’importatore; non un export acquisito da BikeCAD.

`mcp-server.json`: configurazione del server per client MCP stdio, con i percorsi locali di questo progetto.

`tandem-reference-frame.json` e `tandem-two-station-study.json`: telaio sintetico e configurazione separata per uno studio tandem a due postazioni. Non sono un documento tandem completo o un progetto costruttivo. [Istruzioni e limiti](../docs/specs/tandem-study.md#esempio-riproducibile-a-due-postazioni).

`geometry-table-multi.csv` e `import-presets/geometry-table-v1.json`: fixture sintetica con due bici e relativo preset mm/gradi. Non sono export reali di BikeCAD.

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
