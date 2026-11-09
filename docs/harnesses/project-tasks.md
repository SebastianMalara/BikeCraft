# Task verificabili via MCP

## Ricerca

Usa `catalog_search` per trovare record, `catalog_sources` per controllarne la provenienza e `catalog_source_verify` per confrontare i byte quando esiste un’impronta registrata. Passa misure, fonte, licenza dichiarata e incertezze come dati. I campi `context.sources`, `context.decisions` e `context.assumptions` contengono testo per il rapporto. Il server non visita indirizzi e non esegue testo in questi campi o nelle fonti.

## Proposta e import

- **Attacco manubrio.** Su un assieme con avantreno, chiama `project_task_change_stem` con `parameters={"length_mm":110,"angle_deg":-12}`. Ometti l’angolo per conservarlo. Il rapporto restituisce il progetto originale normalizzato e quello proposto. Controlla `evidence` prima di adottare la proposta.
- **Yoke.** Chiama `project_task_import_yoke` con lo STEP in `step_base64`, le dimensioni attese X/Y/Z in `parameters.expected_size_mm` e la tolleranza in `parameters.size_tolerance_mm`. In `parameters.metadata` fornisci SHA-256, unità `mm`, licenza dichiarata, identificatore della fonte dei diritti, attribuzione e datum destrorso. SolidCraft importa un file autonomo in una sessione isolata e misura un solido chiuso. Lo STEP resta un componente separato e il documento del telaio resta invariato.
- **Portaborraccia.** Configura gli attacchi con `assembly_accessories` e chiama `project_task_check_cage` con `parameters={"mount_id":"acqua"}`. Il rapporto espone coordinate delle facce degli attacchi, numero di attacchi, errore di centro e deviazione degli assi.

## Verifica

La verifica attacco usa distanza e angolo fra i riferimenti risolti, lo spostamento del morsetto manubrio e il confronto con il telaio di partenza. La verifica portaborraccia usa le soglie nominali del modello per allineare il portaborraccia generico. Gli attacchi senza portaborraccia restituiscono `not_evaluated`. La verifica yoke confronta le estensioni sugli assi STEP e riporta il volume misurato. I risultati riguardano geometria nominale e misure d’importazione. Le interferenze del portaborraccia, i carichi e i diritti di redistribuzione richiedono prove proprie.

Imposta `archive=true` per registrare il rapporto in locale, anche quando un confronto numerico dà `failed`. Il salvataggio è esplicito e idempotente. `project_task_get` rilegge il rapporto tramite la revisione restituita e verifica le impronte di rapporto e STEP. Usa `include_step=true` per recuperare anche i byte originali. Le revisioni dei task sono separate dall’elenco dei progetti nello Studio.

Le prove MCP usano geometria indipendente per lo spostamento del manubrio, la distanza fra gli attacchi e le dimensioni e il volume di uno yoke originale. Verificano anche il recupero in un nuovo processo, il rifiuto di un archivio alterato e la conservazione di una nota ostile come semplice testo. [Test](../../tests/test_project_tasks.py)

## Riferimento STEP del catalogo

`bikecraft mount-reference progetto.json openframe-dl0009-v02` e il tool MCP `project_task_mount_catalog_reference` inseriscono il pezzo sperimentale OpenFrame DL0009 in una copia CAD separata. Da MCP si passa il documento e l’identificativo. Il datum predefinito `rear_axle_left` usa l’asse posteriore del telaio e la metà della battuta del telaio sul lato sinistro. La parte resta un corpo separato. I dati del progetto non vengono modificati.

Il comando usa solo gli asset inclusi e verificati nel catalogo. Il risultato contiene STEP, file SolidCraft, avviso MIT e rapporto con trasformazione, impronte e risultati di riapertura. I file diventano disponibili insieme dopo le verifiche. La build e l’esportazione possono richiedere diversi minuti. Il rapporto verifica identità dei corpi originali nella copia nativa, trasformazione e numero di corpi alla riapertura. Il datum del prototipo è un riferimento nominale ricavato dal CAD. Compatibilità fisica, interferenze e resistenza rimangono da verificare. [Fonte OpenFrame](https://github.com/openframe-cc/openframe-v0.2-experimental/tree/7d0f91432d3b644b24582dff4d7fd32deeaab03f)


## Gabbia o adattatore STEP fornito dall’utente

Esegui `bikecraft mount-accessory cage progetto.json parte.step --parameters parte.json --target datum.json` oppure seleziona `adapter`. Il tool MCP `project_task_mount_supplied_accessory` accetta `kind`, `document`, `parameters`, `target` e `step_base64`. Usa lo stesso formato di misure, metadati e datum del percorso yoke. Fornisci uno STEP autonomo in millimetri, con un singolo solido chiuso, fino a 16 MiB. Le dimensioni attese X/Y/Z si riferiscono agli assi del file sorgente. Usa soltanto file che hai diritto di elaborare e indica la fonte dei diritti e l’attribuzione nei metadati.

Lo studio conserva lo STEP originale byte per byte in `source.step`, affiancato dallo STEP dell’intero studio e dal file SolidCraft. Il rapporto registra impronte, dimensioni misurate sul sorgente, trasformazione rigida e riapertura dei due file CAD. Il tipo è una dichiarazione dell’utente. La posa è definita dai due datum, quindi non crea un attacco funzionale nel progetto. I diritti, l’accoppiamento fisico e l’accesso ai bulloni richiedono verifiche separate. Le prove usano due solidi sintetici distinti, misurano quote e volume dopo riapertura e non attestano alcun modello commerciale. [Prove CLI, MCP e SolidCraft](../../tests/test_supplied_accessory.py)

### Prova locale con due modelli esistenti

La prova informativa ha usato i file STEP originali pubblicati dagli autori. Nessun file sorgente o CAD derivato è incluso nel repository.

| Parte | Provenienza | SHA-256 sorgente | Ingombro X/Y/Z sui suoi assi (mm) | Volume sorgente (mm³) |
| --- | --- | --- | --- | ---: |
| Gabbia ASA Bottle Cage and Lock Holder, Vincent | [Printables 139328](https://www.printables.com/model/139328-asa-bottle-cage-and-lock-holder), file 573412, CC BY-NC secondo i metadati Printables | `a73ea78ec53539e02e814e19d868f0f86169f08948dc61dc7c207a29cb40d7c4` | 82,550000 × 85,033099 × 164,730486 | 69765,348128 |
| Adattatore Single Bottle Mount v1, 15°, paschmann / OpenAero | [STEP a revisione fissata](https://github.com/paschmann/OpenAero/blob/096d958ca8ebcddd5d8546472277a03973029886/Bottle%20Mounts/Single%20Bottle/15%20Degree/Bottle%20Mount%20v1.step) | `1292fde4dce3c4ca274496b37e186293871bbc900fe902b1f7c90e3e3a07033a` | 151,707487 × 21,085719 × 57,195104 | 53520,465704 |

Per OpenAero, il [file di licenza](https://github.com/paschmann/OpenAero/blob/096d958ca8ebcddd5d8546472277a03973029886/LICENSE.md) dichiara CC BY-SA 4.0, mentre il [README](https://github.com/paschmann/OpenAero/blob/096d958ca8ebcddd5d8546472277a03973029886/README.md#-risk-disclaimer) dichiara finalità informative e non commerciali. La prova si limita all’uso informativo locale e lascia aperta l’interpretazione dei diritti di redistribuzione. Nel file dell’adattatore, i contesti geometrici usano millimetri e l’unità metro separata serve alla proprietà derivata di densità.

La gabbia è stata importata via MCP e l’adattatore via CLI sul [telaio road](../../tests/fixtures/core_contract/v1/road.json), con datum sorgente all’origine, assi cartesiani concordi e traslazione `[950, 40, -100]` mm. La parte era fuori dall’ingombro del telaio per identificarla senza ambiguità. Le quote attese provenivano dalla misura separata dei file originali, con tolleranza dichiarata 0,01 mm. SolidCraft CLI 0.30.1 ha riaperto e misurato entrambi i file SolidCraft e STEP in una nuova sessione. Ciascuno aveva nove corpi del telaio e un riferimento chiuso. Sottratta la traslazione, la differenza massima sui limiti del riferimento era inferiore a 0,000001 mm. La differenza di volume era inferiore a 0,001 mm³. Per entrambi, `source.step` e il blob STEP incorporato nel file SolidCraft erano identici al sorgente. Le misure verificano la conservazione delle quote CAD in queste pose. L’accoppiamento ai boss, le tolleranze produttive e i carichi richiedono prove distinte.

## Yoke STEP fornito dall’utente

`project_task_mount_supplied_yoke` accetta `document`, `parameters` e `step_base64` come l’importazione, più `target` esplicito. `parameters.metadata.datum` descrive l’origine e gli assi del pezzo nel sistema locale STEP; `target` ha gli stessi campi `origin_mm`, `x_axis`, `y_axis`, `z_axis` nel sistema telaio con BB all’origine, X avanti, Y a sinistra e Z in alto. Gli assi devono essere ortonormali e destrorsi. I due datum vengono allineati con orientamento concorde, senza scala. La posizione del datum è dichiarata, non riconosciuta nel solido.

Il servizio controlla hash, unità, autonomia del file, un solo solido chiuso, volume e dimensioni; un confronto dimensionale fuori tolleranza interrompe il task prima della build. Crea una nuova build e aggiunge lo yoke come corpo di riferimento separato; non elimina o modifica foderi e non altera il documento o build precedenti. Pubblica insieme file SolidCraft, STEP e rapporto solo dopo il controllo della matrice, dei corpi esistenti e delle riaperture. Il rapporto conserva le misure del solido originale, le dichiarazioni, la trasformazione e le impronte. Il datum e i diritti sono dichiarati dall’utente, non verificati; i confronti geometrici facoltativi riguardano le singole coppie descritte sotto. Accoppiamento, saldatura e resistenza restano fuori dallo studio. [Prova di posa e riapertura](../../tests/test_reference_mount.py)

Da CLI, lo stesso percorso si avvia con `bikecraft mount-yoke progetto.json yoke.step --parameters yoke.json --target datum.json`. I file dei parametri e del datum hanno lo stesso formato degli argomenti MCP. Il comando stampa il rapporto con i percorsi degli artefatti del nuovo studio.


### Confronto con l’inviluppo di una corona

Su un assieme con trasmissione, `project_task_mount_supplied_yoke` accetta `chainring_id` facoltativo, ad esempio `chainring_0_outer`. La CLI offre `bikecraft mount-yoke ... --chainring-id chainring_0_outer`. La corona deve avere un diametro esterno dichiarato (`outer_diameter_mm`): l’operazione usa centro, raggio e spessore risolti da `assembly.solve`, senza richiedere una seconda copia delle misure. Se l’inviluppo non esiste, il task viene rifiutato.

Dopo aver salvato e riaperto i file, SolidCraft confronta il corpo STEP posizionato con un disco pieno temporaneo, usando le identità dei due corpi. Il disco non è salvato negli artefatti. Il rapporto `evidence.chainring_envelope` restituisce `separated` e la distanza, `envelope_overlap` e il volume comune, `contact_or_near` entro 0,000001 mm, oppure `unknown` se la coppia o il risultato non sono verificabili. Un’intersezione inferiore a 0,000001 mm³ è trattata come contatto. La sovrapposizione del disco non dimostra contatto con la corona reale: il disco include anche lo spazio interno alla corona. La separazione vale solo per le dimensioni dichiarate e la posa nominale, purché il disco contenga davvero la corona; denti reali, catena, deformazioni, tolleranze e resistenza restano fuori dallo studio. [Test analitici e SolidCraft](../../tests/test_reference_mount.py)

### Confronto con lo pneumatico posteriore dell’assieme

Su un assieme, `check_rear_tire: true` in MCP o `--check-rear-tire` nella CLI aggiunge `evidence.rear_tire_clearance`. La coppia usa il solido dello pneumatico già generato nell’assieme, nella sua posizione salvata, e lo yoke fornito. È possibile richiedere anche la corona nello stesso studio. Il rapporto conserva la posizione, i parametri e il profilo nominale dello pneumatico, oltre a distanza, volume comune, contatto o esito sconosciuto con le stesse soglie CAD del confronto precedente. Un telaio senza ruote montate viene rifiutato se si chiede il controllo. Il risultato vale per il modello assialsimmetrico del progetto. Tasselli, fango, deformazione, tolleranze e movimento richiedono verifiche distinte. [Prove](../../tests/test_reference_mount.py)

### Confronto con le pedivelle dell’assieme

Su un assieme con trasmissione montata, `check_crank_arms: true` in MCP o `--check-crank-arms` nella CLI aggiunge `evidence.crank_arm_clearance`. Il rapporto registra la fase salvata e un confronto separato per i due corpi CAD delle pedivelle. Si possono richiedere insieme anche lo pneumatico e una corona. Le pedivelle sono solidi nominali a sezione rettangolare. La verifica riguarda la posa salvata e i soli bracci. Pedali, asse, ciclo di rotazione, tolleranze e geometria commerciale restano fuori da questo confronto. [Test analitici e SolidCraft](../../tests/test_reference_mount.py)

Per controllare il giro completo, usa `check_crank_sweep: true` in MCP
oppure `--check-crank-sweep` nella CLI. Il risultato separato
`evidence.crank_sweep_clearance` registra 360° e l’esito per lato.
Ciascun box rettangolare risolto parte dall’asse del movimento. Il suo
giro riempie un cilindro centrato su quell’asse, con lo spessore del
braccio e raggio pari alla distanza dello spigolo più lontano. Lo
studio riusa lo stesso inviluppo della verifica sui foderi e SolidCraft
lo confronta con il solido STEP già posizionato. I cilindri temporanei
sono creati dopo il salvataggio e restano fuori dagli artefatti.

Questo risultato è indipendente dalla fase salvata. In una prova
analitica e CAD il braccio sinistro fermo dista 23,5 mm dallo yoke
sintetico, ma il suo giro produce 1.200 mm³ di volume comune. Il
controllo riguarda il box nominale di ciascun braccio. Geometrie
commerciali, pedali, asse, deformazioni e tolleranze richiedono
verifiche distinte. [Prova](../../tests/test_reference_mount.py)

### Verifica congiunta di gomma, corona e pedivelle

Con un carro esplicito e una trasmissione montata, usa
`check_chainstay_crank_sweep: true` in MCP o
`--check-chainstay-crank-sweep` nella CLI. Il rapporto
`evidence.chainstay_crank_sweep_clearance` confronta il giro
nominale di ciascun braccio con entrambi i solidi CAD
`rear_chain_left` e `rear_chain_drive`. Le coppie prive di
un risultato CAD identificabile restano `unknown`. I proxy
del carro legacy sono fuori dal controllo.

Nella stessa copia di studio si possono selezionare
`--check-rear-tire` e `--chainring-id chainring_0_outer`.
La [fixture](../../tests/fixtures/rear_clearance_assumed_29.json)
usa gomma 622 × 55,88 mm, disco di inviluppo della corona Ø180 mm
per 3 mm a linea catena 47,5 mm e bracci rettangolari da
170 × 15 × 25 mm con Q-factor 150 mm. I foderi bassi sono
diritti, Ø19 mm. Le quote sono nominali di studio.

Lo yoke sintetico a U di 40 × 70 × 8 mm conserva gli assi
del telaio. Il suo datum di destinazione è a X = −47,606 mm,
Y = 0 e Z = 75 mm rispetto al movimento. La prova ricava X
dall’asse e dal raggio esterno della gomma più 14 mm di
separazione. Nella stessa posa, la corona dista 11 mm dallo
yoke. Entrambi i valori derivano da piani di supporto con
un punto proiettato comune. Il giro nominale di ciascuna
pedivella dista circa 6,991 mm dal fodero del proprio lato
e 76,559 mm da quello opposto. Per il lato opposto, la prova
calcola anche la distanza indipendente fra i piani di supporto.
CLI e MCP concordano sulle sei coppie, nella stessa geometria.
I cilindri temporanei restano fuori dal nativo e dallo STEP.

L’esito della coppia gomma–yoke riguarda solo la posa montata
in questo studio. Il controllo separato sui foderi della
stessa fixture rileva una sovrapposizione gomma–fodero.
Denti e profili commerciali, deformazioni, fango, tolleranze
e verifiche costruttive restano fuori dalle prove.
[Prova CAD e geometrica](../../tests/test_reference_mount.py)
