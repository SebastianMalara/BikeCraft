# Curare il catalogo componenti

Il JSON versionabile è la fonte di verità, SQLite è una vista esportata per ricerca e query. Non conviene iniziare con uno scraping massivo di schede eterogenee.

I conteggi correnti derivano da `src/bikecraft/data/catalog.json`. La ricognizione [vendor-components.md](specs/vendor-components.md) resta una snapshot alla base `0c99c97` (25 componenti, 32 tubi e 28 fonti) e non descrive lo stato corrente.

| Voce | Conteggio |
|---|---:|
| Componenti | 60 |
| Record di componente `dimensioned` | 52 |
| Record di componente `metadata` | 6 |
| Record di componente `exact_asset` | 1 |
| Record di componente `unspecified` | 1 |
| Conflitti dichiarati | 1 |
| Tubi dritti (vedi `tube_counts_by_source`) | 203 |
| Foderi piegati (vedi `bent_stay_counts_by_source`) | 29 |
| Fonti | 59 |

Le famiglie presenti sono `handlebar` (7), `hub` (7), `stem` (6), `brake_rotor` (5), `crankset` (5), `fork` (5), `seatpost` (5), `disc_brake_caliper` (4), `headset` (4), `bb_shell` (2), `brake_lever` (2), `cassette` (2), `dropout` (2), `rim_brake_caliper` (2), e `frame`, `yoke` (1 ciascuna). I record recenti includono SRAM Paceline X 160 mm Center Lock, Shimano GRX FC-RX820-2, Hope Pro5 front 100/110 e rear 135, Growtac EQUAL 140/160 e le scatole Paragon T47 BB2040/BB2042.

## Scelte aggiunte in Studio

**Progetto → Libreria parti** contiene 37 varianti SKU Ritchey, con lunghezza e interfacce nominali pubblicate, e 27 rotori Shimano/SRAM. Gli attacchi manubrio usano l'orientamento di montaggio a rialzo positivo; il controllo dell'accoppiamento esistente rifiuta diametri non corrispondenti. I rotori applicano solo diametro e spessore a un freno a disco già configurato: nessuna pista frenante, interfaccia mozzo o posizione pinza viene dedotta. La forma rimane un inviluppo di studio. [Ritchey WCS C220 84D](https://ritcheylogic.com/bike/stems/wcs-c220-84d-stem) · [C220 73D](https://ritcheylogic.com/bike/stems/wcs-c220-73d-stem) · [WCS Toyon](https://ritcheylogic.com/bike/stems/wcs-toyon-stem) · [Comp 4-Axis-44 84D](https://ritcheylogic.com/bike/stems/comp-4-axis-44-84d-stem).

## Straight round tube stock

**Tubes and construction** has a supplier, series, and code picker for the top
and down tube assignments. Generic choices show dimensions in place of a
manufacturer code. Each branded choice links to its catalogue edition and actual
PDF page. An archive label identifies a superseded edition. Listed editions and
historical documents both leave commercial availability unverified. Selecting
stock runs the existing cut-length and margin calculation. The picker assigns
stock geometry. Material, joining procedure, and suitability for a frame member
remain design decisions.

### Generic design values

The generic series offers plain-wall and double-butted design values. The
entries are unbranded, have no order codes, and represent no product for sale.
The project persists a dimensional identifier under the existing `code` key.

| Design use informing the size | Nominal outside diameter × stock length (mm) |
|---|---|
| Top tube | 25.4 × 600, 28.6 × 600 or 650, 31.7 × 600 or 650 |
| Down tube and oversize stock | 35 × 650 or 750, 38 × 670 or 750, 44 × 660 |

The 25.4 and 28.6 mm sizes occur in the Columbus, Dedacciai and Reynolds
catalogues. The 31.7, 35 and 38 mm conventions follow Columbus and Dedacciai
steel. Reynolds lists nearby 31.75, 34.9 and 38.1 mm outside diameters, which
remain exact in its own records. The 44 mm option follows the oversize Columbus
and Dedacciai stock. The 600–750 mm range follows the stock lengths of the
corresponding top and down tube examples in the source table below.

Plain walls are 0.8, 0.9 or 1.0 mm. The paired butted options use the same
thickness at both ends and a 0.5, 0.6 or 0.7 mm middle, consistent with common
published gauges. For example, Columbus Zona and Reynolds 853 publish
0.8/0.5/0.8 and 0.9/0.6/0.9 mm profiles. Each generic butt uses an 80 mm end
and a 40 mm transition. These zone lengths are nominal modelling choices.

### Source coverage

| Manufacturer document | PDF pages with records | Total rows | Added here |
|---|---|---:|---:|
| [Columbus Steel Catalogue 2021](https://www.columbustubi.com/wp-content/uploads/2020/12/Columbus-2021-Steel-Catalogue-v2-web.pdf#page=13) | 13–14, 18 | 36 | 4 |
| [Dedacciai Steel Tubing, 01.2025](https://dedacciai.com/pub/media/wysiwyg/download/dedacciai-steel-tubes-catalog-2025.pdf) | 3, 5–8 | 6 | 1 |
| [Dedacciai ZERO / ZERO UNO, 03/2017](https://dedacciai.com/media/wysiwyg/download/steel.pdf) | 4–5, 7, 11–13 | 14 | 3 |
| [Dedacciai K-19 Titanium, 01.2024](https://dedacciai.com/media/wysiwyg/download/Manuals/Manuale_tubi_titanio_min.pdf) | 3, 5–6 | 9 | 9 |
| [Dedacciai AEGIS and FIRE Aluminum, 01/2017](https://dedacciai.com/media/wysiwyg/download/aluminum1.pdf) | 4, 6, 8, 12–14 | 17 | 17 |
| [Reynolds Technology OEM Parts List, 2019](https://www.torchandfile.com/assets/images/PARTS%20LIST%202019.pdf) | 6, 8, 10–12, 14, 16, 18 | 99 | 99 |
| BikeCraft nominal round tube design values | — | 20 | 20 |

The Reynolds document is the manufacturer's list hosted by its former official
US distributor. It contributes 6 × 525, 22 × 631, 6 × 725, 28 × 853, 9 × 853
Pro Team, 9 × 921, and 19 × 953. The 2019 OEM list, 2021 Columbus edition and
2017 Dedacciai steel edition are marked archived. Dedacciai still lists its
steel 2025, titanium 2024 and aluminium 2017 catalogues on its downloads page.
[Reynolds on its former distributor](https://www.reynoldstechnology.biz/newsletter-march-2021-torch-and-file-monthly/)
· [Reynolds 2025 price list announcement](https://www.reynoldstechnology.biz/reynolds-newsletter-winter-24/)
· [Columbus 2022 edition](https://www.columbustubi.com/wp-content/uploads/2021/09/Columbus-2022-Steel-Catalog-v3-web.pdf)
· [Dedacciai downloads](https://dedacciai.com/downloads/tubes)

Zones follow the source order. Reynolds specifies left to right on page 5.
Dedacciai dimensions follow the drawings left to right, including when the
painted end is shown at the right. The existing reverse option changes cut
orientation. A single-butt profile has one constant segment on each side of its
only transition. Some Dedacciai drawings dimension the total and every zone
except one. That zone is the exact difference. The transition shape is the
generator's existing linear assumption.

The straight-stock picker excludes non-round, tapered, bent, externally
butted, sleeved and over-three-wall-zone stock. A selectable metadata stub
would imply it can supply the round profile and cut calculations. Headset
stock, steerer tubes, fork blades and rear stays are outside these frame tube
assignments. For example, the round Dedacciai dual-use MTAC286B326, MTAC317B526
and MTAC350B726 need four constant wall zones. Reynolds DZB also needs four.
Reynolds SS6110, SS6120, SS6310, BX5058, BX5048, BX5129 and CX5200, and
Dedacciai MTO350U102 have published zone totals that differ from their stock
lengths. The Dedacciai MTV317B506 drawing omits a wall at the last zone.
These entries remain excluded pending dimensions that resolve the discrepancies.

`tube_counts_by_source` describes every straight tube record in the JSON,
including generic stock. Schema validation recomputes the counts from `tubes`
whenever this field is supplied. Older schema v1 catalogues may omit it.
`bent_stay_counts_by_source` does the same for the `bent_stays` records,
grouped by their primary source (`columbus-2023-bent-stays`: 23, `dedacciai-steel-2025`: 6).

## Livelli di affidabilità

- **Tubo circolare documentato:** diametro, lunghezza e zone di spessore trascritte dal catalogo. Il generatore supporta questa geometria; la transizione dello spessore resta un’interpolazione lineare esplicitamente assunta.
- **Dimensioni pubblicate:** dati sufficienti per una scheda o alcuni riferimenti d’installazione, non per ricostruire tutta la superficie del componente. Esempi: forcella SEIDO e manubrio Ritchey.
- **Solo metadati:** identità, fonte e informazioni disponibili; non si genera una forma esatta. Esempi: manubrio Ritchey Beacon e leva Tektro RL726.
- **Proxy di progetto:** appartiene alla specifica o al generatore, non diventa un componente di marca perché gli assomiglia.

## Procedura per un nuovo componente

1. Identificare produttore, modello, variante, codice, revisione e unità. Preferire disegno tecnico o catalogo ufficiale alla descrizione di un rivenditore; una fonte commerciale va identificata come tale.
2. Registrare URL, data, pagina/revisione e impronta del file quando disponibile. Conservare il file solo se i diritti o l’uso privato lo consentono; pubblicare un link non equivale ad avere una licenza CAD.
3. Trascrivere misure e condizioni: un massimo pneumatico dipende anche da lunghezza carro, chainline, corona, cerchio e tolleranze. Non trasformare una combinazione pubblicata in una compatibilità universale.
4. Controllare le somme e le unità, rileggere il disegno. Non riempire le quote mancanti con zero. Le misure dedotte da foto vanno in un proxy separato.
5. Conservare eventuali contraddizioni. Nel record Albarda il diametro collare differisce fra pagina inglese e spagnola: è ancora irrisolto.
6. Se si acquisisce un STEP autorizzato, registrare licenza, hash, assi e riferimenti d’installazione. Solo dopo questa verifica assegnare uno stato di geometria riutilizzabile.
7. Eseguire test catalogo e build di prova, esportare un nuovo snapshot SQLite con un nuovo nome/versione.

L’agente può occuparsi di ricerca, estrazione, confronto e preparazione del record. Le dimensioni mancanti o contraddittorie restano visibili, invece di essere inventate per completare il modello.

## Forcella SEIDO MGV410

Il record `dimensioned` collega ciascuna delle otto quote alla scheda del
produttore e alla tabella MGV del manuale. Il campo storico `crown_width`
indica il diametro esterno della corona della forcella. Il manuale è
identificato dal suo SHA-256 e rimane una fonte citata. Il record espone
quote nominali, massa dichiarata e formati pneumatico indicati dal
produttore. [Scheda SEIDO](https://www.seido-components.com/products/mgv-fork)
· [Manuale, PDF p. 14](https://cdn.shopify.com/s/files/1/0560/1918/9819/files/Seido_Fork_Manual.pdf?v=1723802445#page=14)

## Serie sterzo Cane Creek Hellbender 70

Il record BAA1187R espone separatamente i riferimenti SHIS superiore
ZS44/28.6 e inferiore EC44/40, i diametri nominali e gli stack da 8 e
12 mm. Per l'EC44/40 Cane Creek indica anche una profondità di alesaggio
di 15 mm. Questa quota riguarda la sede della calotta e si cerca
separatamente dallo stack esterno. Il catalogo restituisce riferimenti
nominali e le relative fonti. [Scheda Hellbender 70](https://www.canecreek.com/products/hellbender-70)
· [Supporto EC44/40](https://support.canecreek.com/support/solutions/articles/62000202393-do-you-make-an-adapter-that-will-allow-me-to-use-a-tapered-fork-on-my-bike-)

## Guarniture SRAM Road e Road Wide

Force 1 Wide FC-FRC-1W-D2 dichiara 47,5 mm di linea catena e 6,5 mm di
offset della corona. RED FC-RED-E1 2x dichiara 45 mm e offset zero.
Il catalogo separa le due quote e le interfacce DUB Road e Road Wide.
La massa RED da 545 g è riferita alla configurazione 172,5 mm con corone
48/35. Per la Force, la pagina di servizio elenca più opzioni della scheda
prodotto, quindi il record rimane al livello del modello. [Force 1 Wide](https://www.sram.com/en/sram/models/fc-frc-1w-d2)
· [Servizio Force 1 Wide](https://www.sram.com/en/service/models/fc-frc-1w-d2)
· [RED](https://www.sram.com/en/sram/models/fc-red-e1)

## Rotori con quote dichiarate

Cinque record `brake_rotor` coprono due famiglie. Quattro Shimano distinguono
RT-6B750 a sei fori e RT-CL750 CENTER LOCK, ciascuno nei diametri nominali 200
e 220 mm, con spessore nominale pubblicato di 2,2 mm. Il quinto è SRAM
Paceline X 160 mm Center Lock: la tabella di pagina 92 riporta diametro esterno
160 mm, spessore 1,85 mm e diametro carrier 115 mm; la sezione Z-Z aggiunge gli
offset verso le flange dei rivetti (0,3 e 2,6 mm), la distanza dalla faccia di
montaggio alla spline della ghiera (10,8 mm) e il diametro spline di 40,3 mm.

Diametro, spessore e interfaccia riportano ciascuno la fonte del modello. Le
pagine Shimano e il [PDF SRAM, p. 92](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=92)
sono citati, non distribuiti; la fonte SRAM è registrata con SHA-256
`1a3b44a34032a82c6810bf60acc847e1814964a483197335f211b151d32da00a`. La qualità
`dimensioned` riguarda solo queste quote: non sono note sagoma completa, pista
frenante, envelope 3D o dati CAD. La ricerca per diametro, spessore e interfaccia
non verifica compatibilità di pinza, adattatore, mozzo o telaio; verificare le
specifiche dei componenti effettivamente scelti.

## Altre famiglie recenti

- **Freni a disco.** Due record Growtac EQUAL distinguono Ø140 senza adattatore
  e posteriore Ø160 con adattatore non incluso; l'interasse fori dichiarato è
  34 mm dalla tavola del 28 settembre 2022. L'adattatore non è catalogato.
- **Mozzi.** Tre record Hope Pro5 Center Lock Straight Pull: anteriore 100,
  anteriore 110 e posteriore 135. La riga 135 riporta la nota della tavola per
  142×12; PCD e offset sono separati per lato, senza dedurre battuta, end cap o
  compatibilità.
- **Guarniture.** Shimano GRX FC-RX820-2 è un record `dimensioned` 2×12 con
  chainline, Q-factor e PCD dalla tabella Shimano 2024–2025; le lunghezze di
  pedivella restano opzioni del modello. Le guarniture SRAM sono nella sezione
  sopra.

## Cassette e corone

Il catalogo comprende 355 cassette da 8 a 13 velocità e 824 combinazioni di
corone per strada, gravel e MTB. I marchi sono Shimano, SRAM, Campagnolo,
microSHIFT, SunRace, Garbaruk, e*thirteen, Classified, Rotor, Box Components,
TRP, Praxis, Wolf Tooth, Race Face, absoluteBLACK e FSA.

- Ogni cassetta riporta la sequenza completa dei pignoni, il corpetto, la
  catena e il sistema o passo di cambiata. Riporta anche il peso, se è
  ufficiale.
- Ogni combinazione di corone riporta i denti, il BCD o lo standard direct
  mount, le velocità e la differenza tra le corone.
- Tutte le fonti nuove sono documenti ufficiali del produttore, citati per
  pagina. Nessun valore usa `unofficial_values`.

Nel wizard della trasmissione di Studio le scelte sono ordinate per numero di
velocità e poi per gamma, raggruppate per velocità. Le corone vendute per più
velocità hanno un gruppo con l'elenco stampato, per esempio `10/11/12`. Formato dei record,
matrice di copertura e lacune sono in
[`docs/specs/drivetrain-catalog.md`](specs/drivetrain-catalog.md#cassettes-and-chainring-sets).

## Yoke e forcellini

Per uno yoke servono famiglia, materiale, processo, interfaccia scatola BB,
estremi dei foderi, sezioni e spessori, posizione rispetto al BB, spazio per
pneumatico e corona, linea catena e fattore Q. Il record `dimensioned` del kit
JBYPM3019 collega alla scheda BFS le quote del grezzo, la piega con la sua
tolleranza e le condizioni di riferimento. I limiti dichiarati per pneumatici,
linea catena e fattore Q si riferiscono alle configurazioni del fornitore.
Posa, giunzioni e ingombro dell'assieme richiedono dati del progetto.
[Scheda BFS JBYPM3019](https://www.bikefabsupply.com/yokes-mtbgravel/p/jbypm3019-plate-yoke-kit-mtb-29x26275x28-tire-for-19mm-stays-any-bb-shell).

Per i forcellini servono lato, OLD, asse e filetto, piano di appoggio mozzo,
coordinate degli attacchi foderi, standard cambio e pinza, eventuale inserto e
regolazione. La scheda Paragon DR0079 riporta cinque quote nominali e le
interfacce UDH e Flat Mount. Il disco da 160 mm richiede un adattatore.
Le boccole sono componenti separati e Firsthand ne prescrive la saldatura.
OLD, datum locali e geometria completa rimangono da stabilire.
Il PDF storico DR0079 rispondeva HTTP 404 alla verifica del 9 novembre
2026. Il catalogo conserva il riferimento storico e attribuisce le
quote alla scheda Firsthand consultabile.
[Scheda Firsthand DR0079](https://firsthand.bike/products/dropout-titanium-sram-udh-flat-mount-140-160-integrated-eccentric).

Le scatole Paragon T47 in 4130 BB2040 e BB2042 espongono la larghezza
fornita di 69 e 74 mm, con sovrametallo dichiarato per la ripresa. Diametro
esterno, scarico interno e quote di filetto sono campi separati. Il
catalogo conserva la provenienza per campo e lascia la compatibilità
alla verifica dell'assieme. [Scheda tecnica Firsthand](https://firsthand.bike/collections/paragon-machine-works/products/bb-shell-steel-t47-2-od-108mm).

L’evoluzione utile del formato è un insieme di **interfacce con sistemi di riferimento** (`rear_axle`, `bb_axis`, `stay_socket_left`, ecc.), insieme a regole di compatibilità con condizioni. Questo permetterà a un agente di proporre una sostituzione senza confondere somiglianza visiva e accoppiamento corretto.

## Fonti del seed

- Columbus Steel Catalogue 2021. La pagina 14 documenta 21 tubi circolari
  29’r, Zona e Cromor. La pagina 13 documenta 11 tubi circolari Spirit HSS,
  Life ed EL Oversize nel catalogo BikeCraft. Il PDF pubblico coincide per
  SHA-256 con il PDF fornito dall’utente. L’estremità verniciata è l’origine
  delle stazioni. Le varianti ovalizzate, coniche e piegate richiedono quote
  di sezione e transizione separate. [Catalogo Columbus](https://www.columbustubi.com/wp-content/uploads/2020/12/Columbus-2021-Steel-Catalogue-v2-web.pdf#page=13)
- [Nordest Albarda 3, EN](https://nordestcycles.com/en/product/albarda-3-frame) e [ES](https://nordestcycles.com/producto/cuadro-albarda-3).
- [SEIDO MGV 410](https://www.seido-components.com/products/mgv-fork).
- [Ritchey Comp Beacon](https://ritcheylogic.com/bike/handlebars/comp-beacon-handlebar).
- [Bicycle Fabrication Supply JBYPM3019](https://www.bikefabsupply.com/yokes-mtbgravel/p/jbypm3019-plate-yoke-kit-mtb-29x26275x28-tire-for-19mm-stays-any-bb-shell).
- [Paragon DR0079, scheda Firsthand](https://firsthand.bike/products/dropout-titanium-sram-udh-flat-mount-140-160-integrated-eccentric).

Le fonti correnti sono 29; oltre al seed includono SRAM Road Frame Fit 2024
(Paceline X), Growtac EQUAL, Hope Pro5, Shimano GRX 2024–2025 e Paragon T47.

Le masse e le quote non costituiscono approvazione del produttore. Il database non contiene né prezzi né disponibilità corrente.

## Validazione e ricerca strutturata

Ogni caricamento del catalogo valida lo schema v1, le unità mm/deg/g, i record,
le quote finite, l'unicità degli ID e i riferimenti alle fonti, inclusi i conflitti.
Campi sconosciuti e versioni non supportate vengono rifiutati. La validazione
controlla la coerenza dei dati, non verifica autonomamente la fonte web.

```sh
bikecraft catalog-schema
bikecraft catalog-validate src/bikecraft/data/catalog.json
bikecraft catalog --kind handlebar --dimension '{"name":"clamp_diameter","unit":"mm","minimum":31.8,"maximum":31.8}'
bikecraft catalog --interface 'BSA 68'
```

I filtri dimensionali sono intervalli inclusivi, combinati in AND. Quote assenti
non corrispondono a nessun intervallo; non si applicano tolleranze implicite.
Per i tubi sono disponibili `od` e `stock_length` in mm; per i componenti i nomi
in `dimensions_mm` e `angles_deg`, più `mass` in g quando presente.
`interface` cerca testo nelle interfacce dichiarate: non calcola accoppiamenti.
`geometry_status` filtra lo stato pubblicato; `published_geometry_only` indica
quote di geometria del telaio, non un asset 3D.

Via MCP, `catalog_search` espone gli stessi filtri e restituisce sempre
`compatibility: not_evaluated`. `catalog_validate` controlla un payload candidato
senza installarlo. Gli asset STEP autorizzati, i datum locali dei componenti e
le verifiche di accoppiamento restano lavoro successivo di BC-006; questo
incremento non aggiunge né dichiara disponibili superfici CAD esatte.

### Leve ausiliarie

`bikecraft catalog RL726 --kind brake_lever --geometry-quality metadata`
trova il riferimento Tektro RL726. Lo stesso filtro in MCP usa `query`,
`kind` e `geometry_quality`. La quota `handlebar_mount_outer_diameter`
è il diametro esterno nominale del manubrio nella sede del morsetto
della leva. Il tipo serve alla ricerca nel catalogo e non genera
un componente dell’assieme. [Fonte Tektro CY2026, p. 50](https://www.tektro.com/upload/Product/CY2026%20-%20Tektro.pdf#page=50)

## Riepilogo della copertura dichiarata

`bikecraft catalog-coverage` e il tool MCP `catalog_coverage` restituiscono lo
stesso rapporto JSON deterministico. Il catalogo delle fonti elenca i tipi di
componente presenti, il numero di record per qualità geometrica dichiarata,
quelli con conflitti e il numero di fonti con o senza hash. I record senza
qualità sono `unspecified`; non vengono promossi automaticamente. I tubi sono
conteggiati separatamente per famiglia, senza attribuire loro quei livelli.

La libreria riutilizzabile elenca invece tutte le sue famiglie registrate,
destinazioni, numero di preset, livelli geometrici e basi dell'evidenza per
parametro; una famiglia senza preset resta visibile con conteggio zero. I due
registri usano classificazioni diverse: il rapporto non li abbina né pretende
di elencare tutte le famiglie possibili. Un hash dichiarato non significa che i
byte della fonte siano stati verificati. Livelli, evidenza e asset sono dati
dichiarati, non certificazioni di geometria, montaggio o compatibilità fisica.
Per verificare i byte delle fonti usa la procedura sotto.

## Aggiornamento riproducibile

Preparare un catalogo JSON candidato, registrando solo hash di file di fonte
realmente disponibili e verificati. Per creare un nuovo snapshot senza
sovrascrivere un database esistente:

```sh
bikecraft catalog-update candidato.json data/components-nuovo.sqlite \
  --source columbus-2021 /percorso/catalogo.pdf
```

Ripetere `--source ID FILE` per ogni file disponibile. Il comando valida il
catalogo e confronta ogni file fornito con il relativo SHA-256 prima di creare
il database; un hash mancante, errato o un ID sconosciuto interrompe l'operazione.
Il risultato JSON riporta le fonti verificate e quelle non controllate, oltre al
manifest incorporato nello snapshot. Con `--require-all-sources` la creazione
riesce solo se tutte le fonti hanno un hash e sono state fornite e verificate.
Il catalogo corrente non soddisfa ancora questa condizione: 12 fonti su 29 hanno
un hash dichiarato e 17 no. `--require-all-sources` resta quindi non soddisfatto.
Conservare il rapporto JSON con la revisione del catalogo.
La verifica riguarda i byte locali, non dimostra che le quote siano trascritte
correttamente, che una pagina web sia aggiornata o che esistano diritti d'uso.


### Riferimenti del cockpit

La scheda Comp Beacon 46 cm conserva la larghezza nominale 460 mm e la
larghezza alle estremità inferiori 586 mm come quote distinte, secondo la
[tavola Ritchey](https://cdn.sanity.io/files/pbcwwn3b/production/c219fe70604c31e208185c7196d140ff65f5f519.pdf#page=1).
Questa non definisce un modello CAD completo. La scheda Tektro RL726 riporta
unicamente il diametro nominale 26 mm del manubrio nella sede della leva;
la geometria della leva e l'accoppiamento restano non verificati. Entrambe
le schede sono classificate `metadata`, non come asset CAD esatti.

## Pre-bent stays (`bent_stays`, issue #135)

The optional `bent_stays` section holds pre-bent chain and seat stays exactly as
the manufacturer prints them. It is separate from `tubes`, which keeps only
straight circular stock, and catalogs without it stay valid.

| Vendor | Document | Pages | Rows |
| --- | --- | --- | ---: |
| Columbus | [Columbus 2023 Steel Catalog v4](https://columbustubi.com/wp-content/uploads/2023/06/Columbus-2023-Steel-Catalog-v4-web.pdf#page=28) (`columbus-2023-bent-stays`, SHA-256 recorded) | bends 28–30, sections 22–23 | 23 |
| Columbus | Columbus Steel Catalogue 2021 (`columbus-2021`), re-read as `confirmed_by` | bends 28–30, sections 22–23 | same 23, identical values |
| Dedacciai | [Steel Tubes Products Overview, Rev. 01.2025](https://dedacciai.com/pub/media/wysiwyg/download/dedacciai-steel-tubes-catalog-2025.pdf#page=11) (`dedacciai-steel-2025`, SHA-256 recorded) | 11–14 | 6 |

The 23 Columbus rows are 3 single-bend, 9 double-bend and 1 triple-bend chain stays and
9 double-bend and 1 single-bend seat stays. Each row records code, stay type,
family and description as printed, every bend (distance from the tip, radius,
deflection, printed letter, turn direction), outside diameter, length, central
or plain-gauge wall, butt wall and length where printed, oval section, taper
length and tip diameter, and the source pages. All ten rows quoted in issue #135
match the official tables. Printed inconsistencies stay visible in `notes` and
`aliases`: `SLF114OV410133E` appears twice in every edition and is recorded
once; `SLF114OV410001133CR` is spelled differently in the 2023 tables.

Reading conventions, stored in `bent_stays.conventions`:

- Distances run from the tip, the tapered end that goes to the dropout, to the
  bend vertex (the intersection of the adjacent straight axes), parallel to the
  tip straight, as the drawings dimension them.
- Each angle is the deflection between the two straights at its bend. The
  printed letter is assigned by where the drawing places it: in double bends Y
  belongs to the bend nearest the tip and X to the second; in the triple bend
  Y, X and Z belong to the first, second and third bend.
- All bends of one tube lie in one plane and alternate direction, as drawn.
  The bend plane relative to the frame, tolerances and post-bend length are not
  given and stay absent.
- The Columbus Tubing 2027 Framebuilder Workbook V17 (October 2026) lists stays
  under new codes with bend labels only and no dimensions, so these codes may no
  longer be orderable.

Dedacciai stations and angular readings retain their dimension-line references.
`pair_axis` records the projected straight headings in plan and elevation, with
signs read from the lower half of the plan and the side view. Zero denotes the
datum or the straight elevation. Stations are the dimensioned bend marks. The
185 mm station on pages 12 and 13 runs along the tip straight. The second
station on page 12 is horizontal, so the 142 mm tip gap and 557 mm installed
span locate the inclined straight datum. The 335 mm station for MPV160B206
runs along the middle straight datum. The fit and conversion are specified in
[Catalogue bent stays](specs/rear-triangle.md#catalogue-bent-stays).

| Dedacciai code | PDF page | Published section applied in the model |
| --- | ---: | --- |
| MPO240C2024 | 11 | Ø12.5 mm round tip widening linearly over 270 mm to a 30 × 16 mm oval, 30 mm in the side view (#166) |
| MPV160B207 | 12 | Round Ø16 × 0.7 mm |
| MPV160B206 | 13 | Round Ø16 × 0.7 mm |
| MPO240C2022 | 14 | Ø12.5 mm round tip widening linearly over 270 mm to a 30 × 16 mm oval, 30 mm in the side view (#166) |
| MPV160B208 | 14 | Round Ø16 × 0.7 mm |
| MPV190B6022 | 14 | Round Ø19 × 0.6 mm |

The two oval rows record `oval_axes: "side_plan"` (the side view dimensions
the 30 mm axis) and `taper_length_mm: 270`, both as drawn on pages 11 and 14.
The four round rows print a Ø12.5 mm tip but no taper length, so their round
section is applied without a taper. Butting is not modelled.

Applying a Columbus row (#166) models its section the same way: the printed
taper from the tip diameter, and the oval where one is printed. The tables
print the round OD and the oval dimensions separately, without saying where
the oval starts, how it is reached or how it is oriented. The model places the
larger axis in the side view, reaches the oval linearly at the end of the
printed taper and keeps it to the joint end, and the stay records these three
properties in `section.assumed` (`orientation`, `transition`, `extent`). Studio
lists them under Section shape. 13 Columbus rows carry all three; the 10 round
rows with a printed taper declare none.

All six have partial dimensions. The 557 and 554 mm pair spans are plan
projections. They cannot establish either blank length or stock trim. The 2025
catalogue leaves these other rows underdimensioned for a locked fit:

| Dedacciai code | Page | Missing centreline data |
| --- | ---: | --- |
| MPO240C2027 | 11 | Bend stations and elevation bend radius |
| MPO240C2026 | 11 | Stations and a heading for each straight of the triple bend |
| MPV160B2027, MPV160B2026 | 12 | Plan and elevation bend stations |
| MPV190B602 | 13 | Inclination of the middle straight datum to which the angles are drawn, relative to the horizontal station dimensions. This sheet omits both pair span and tip gap. |
| MPV180A510, MPV180A506 | 15 | Plan bend radius and deflection |

The Reynolds parts list gives bend angles without positions or radii.

## Studio component presets (issue #134)

The first batch spreads coverage across all eight Studio panels. It favours
road and gravel workhorse ranges with manufacturer specifications, matching
available size combinations, and common interfaces. Representative sizes are
enough to exercise variant selection. The dated Columbus and FSA drawings are
identified in the records, with current production status unverified. Existing
Ritchey stems, Shimano/SRAM rotors, and applicable component references are
reused. Catalog records without a usable Studio measurement remain searchable
under Project → Parts Library.

| Panel | First-batch models and source edition | New records |
| --- | --- | ---: |
| Fork | Columbus Carbon Line 2021 v4, PDF pp. 4, 8 and 10. Futura Disc, Gravel and Cross, with both published Cross rakes. Columbus now lists Futura Gravel as Futura All Roads. | 4 |
| Headset | Deda IN-4, Catalogue 2026 printed p. 223 (PDF p. 225). FSA Orbit C-40 No.42 assembly drawing, printed p. 98 (PDF p. 1). Ritchey Comp Integrated IS, current undated technical page, straight variant. | 3 |
| Stem | Deda Zero100, Catalogue 2026 printed p. 114 (PDF p. 116). FSA Omega, undated specifications and references. Studio uses the positive-rise orientation from the published angles. | 6 |
| Handlebar | Deda Zero100 RHM, Catalogue 2026 printed p. 110 (PDF p. 112). FSA Omega Compact Alloy product specifications and Handlebar Dimension Chart v4 p. 1; Ritchey Comp VentureMax product specifications. Undated sources. | 6 |
| Seatpost | Deda Zero100 12 mm, Catalogue 2026 printed p. 116 (PDF p. 118). FSA Gossamer and Ritchey Comp 2-Bolt, undated product specifications. | 5 |
| Drivetrain | FSA Gossamer Pro AGX+ 2× product specifications and SKU table. Shimano CS-HG710-12 combination table and SRAM XPLR XG-1251 service specifications. Undated web editions. | 4 |
| Brakes | Shimano GRX BR-RX820 product specification and SRAM Apex AXS support article. Undated web editions. | 2 |
| Wheels | Shimano HB-TC500-12 and FH-TC500-HL specifications and SRAM Zipp ZR1 specifications. Undated web editions. | 4 |

A preset applies published measurements that match a Studio field's datum.
Outside-to-outside handlebar width, width at the tails, uncut steerer length,
nominal tyre clearance and stock seatpost length are supplemental specifications.
For example, stock seatpost length does not determine exposed length and insertion.
The catalog leaves unpublished values absent. The drawing still uses editable
study dimensions for the rest of the envelope. The drivetrain grid keeps its
study thickness and spacing when applying tooth counts. The published crankset
chainline sets the study's mean chainline while retaining its relative ring offsets.

Configured clamp diameters and axle dimensions pass through the assembly checks.
The catalog also compares declared SHIS steerer and crown-race dimensions when
the project supplies a matching datum, and compares known hub/rotor interfaces
and the configured caliper mount. Studio's generic head-tube bore does not
identify a headset bearing seat. Deda's published 31.7 mm clamp stays 31.7 mm,
so both mating fields must agree for the assembly to be valid.

The project saves a versioned snapshot under the existing component binding map.
The snapshot stores the model, variant, applied measurements and source links.
Editing a measurement changes the project geometry and marks the binding as
modified. Restore uses the saved snapshot, including when the live catalog no
longer includes the variant.

The Columbus Spirit HSS externally butted seat tubes SLFM13520001, SLFM13580001, SLFM13635001 and SLFM13710001 have OD 31.7 mm and OD2 32.5 mm. The straight tube model stores only the 31.7 mm OD, so it does not represent their external butt geometry; the wall profile is retained. The catalogue lists 27.2 mm reduction sleeves. Tube mass and geometry computed using a constant OD are approximations. Columbus does not specify mass or the exact external transition shape. [Source: Columbus Steel Catalogue 2021, PDF page 18](https://www.columbustubi.com/wp-content/uploads/2020/12/Columbus-2021-Steel-Catalogue-v2-web.pdf#page=18).
