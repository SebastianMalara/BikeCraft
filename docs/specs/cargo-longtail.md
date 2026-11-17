# Geometria cargo longtail

## Stato e perimetro

Questo incremento aggiunge una lettura geometrica **longtail** sopra il solver telaio esistente:
ruote dichiarate dal documento, piano di carico posteriore dichiarato, assetto a terra con raggi
diversi, interasse, sbalzo, altezza del piano e distanza laterale ruota-piano. Non aggiunge membri
al telaio e non modifica il grafo di connettività.

Il long john frontale resta lo studio a due assi di [bakfiets-study.md](bakfiets-study.md). Questo
incremento non lo duplica e non lo sostituisce: rifiuta un piano davanti al movimento centrale e
rimanda a `project.bakfiets`. Le due famiglie restano separate nel modello, non solo nella prosa.

**CARGO GEOMETRY COMPLETE** significa, per questo perimetro: sorgenti primarie verificate,
fixture 559/406 riproducibile, operazione nativa, canali CLI/MCP, export SVG 2D e limiti espliciti.
Non significa che un telaio cargo sia pronto per la costruzione.

## Fonti primarie

Consultate l'11 novembre 2026. Le citazioni sono testuali; la traduzione è nostra e non sostituisce
la fonte.

| Fonte | Citazione | Uso nel modello |
| --- | --- | --- |
| [Bicicapace — Justlong](https://www.bicicapace.com/bikes/justlong/) | “The longtail family has 20" tyres and a rigid frame tail for good stability, even with heavy loads.” | Classifica Justlong come **longtail** con coda rigida e ruote da 20". |
| [Bicicapace — disegno tecnico Justlong](https://www.bicicapace.com/newsite/wp-content/uploads/2025/06/Justlong-Technicals.jpg) | Quote riportate: `1990`, `800x150`, `550`, `740`, `580`, `970`, `500`. | Solo `1990`, `800x150` e `550` sono usate come confronto di proporzioni. Le altre non vengono interpretate. |
| [Bicicapace — Classic](https://www.bicicapace.com/bikes/classic/) | “The Classic is a traditional utility bike: practical, easy to ride and perfect for everyday transport. Its main feature is ready-to-use load space, with the large front bag or the flatbed.” | Bicicapace ha anche un front-loader compatto (Classic, disegno `1700`), distinto dalla Justlong. Non è usato come prova long john. |
| [Omnium — Cargo](https://omniumcargo.com/cargo/) | Specifiche: “Front Wheel 406”, “Rear Wheel 622”, “Rack dimensions 83cm x 50cm”, “Maximum loading weight on front rack 75 kg”. | Esempio produttivo di **long john**: carico anteriore, ruota anteriore piccola 406 e posteriore 622. |
| [Yuba — FAQ 26"/20"](https://yubabikes.eu/faq/why-is-the-front-wheel-26-larger-than-the-rear-wheel-20/) | “The small 20" rear wheel allows the weight of your cargo or passengers to be positioned as low as possible, lowering the centre of gravity. […] The large 26" front wheel provides the comfort, steering precision, and stability needed to tackle any obstacle.” | Il 26" anteriore / 20" posteriore è una scelta **longtail**, non una configurazione long john. |
| [Schwalbe — Motion Big Apple 50-559](https://www.schwalbetires.com/Motion-Big-Apple-11159658) | Scheda prodotto `50-559`, 2026. | Diametro di calettamento 559 mm per la ruota anteriore della fixture. |
| [Schwalbe — Motion Big Apple 55-406](https://www.schwalbetires.com/Motion-Big-Apple-11159655) | Scheda prodotto `55-406`, 2026. | Conferma il cerchio 406 mm per la ruota posteriore; la fixture dichiara una sezione nominale di 50 mm, non la larghezza 55 della scheda. |
| [Schwalbe — dimensioni pneumatico](https://www.schwalbe.com/en/technology-faq/tire-dimensions/) | “The inner tire diameter must match the rim shoulder diameter.” | Il diametro ETRTO è il riferimento del calettamento; il modello usa BSD/2 + altezza dichiarata. |

## Justlong non è un long john

La distinzione usata dal modello è geometrica:

- **Long john**: carico **davanti** al ciclista, spesso con secondo sterzo e tirante; esempio
  produttivo Omnium Cargo con ruota anteriore 406, posteriore 622 e rack anteriore 83 × 50 cm.
  Il solver esistente `project.bakfiets` risolve due assi, tirante e cassone.
- **Longtail**: coda rigida **dietro** al ciclista, piano sopra/oltre la ruota posteriore; esempio
  Bicicapace Justlong, 20" su entrambe le ruote, piano pubblicato 800 × 150, lunghezza 1990.
- **Ibrido 26"/20"**: è una longtail con ruota anteriore grande e posteriore piccola, come la
  scelta documentata da Yuba. Non è una Justlong di serie (che è 20/20) e non è un long john
  (che di norma ha ruota anteriore piccola e posteriore grande).

Il solver rifiuta `project.longtail` se il piano dichiarato comincia davanti al movimento centrale:
quella è una disposizione long john e deve passare da `project.bakfiets`. Il rifiuto è un errore
di validazione, non un avviso.

## Contratto

### Operazione core

`project.longtail` è un'operazione pura, read-only, disponibile nel core nativo e, dallo stesso core Rust ricompilato, nel motore WebAssembly di Studio (operazione in sola lettura del Worker). Il payload
contiene `document` e `configuration`; non accetta altri campi. Il documento è un telaio BikeCraft
(nativo o legacy), anche un assieme con `assembly_version`; le ruote vengono lette da
`front_bsd`, `front_tire_height`, `rear_bsd`, `rear_tire_height`.

La configurazione dichiara l'inviluppo del piano posteriore:

| Campo | Unità | Intervallo | Significato |
| --- | --- | --- | --- |
| `deck_front_from_axle_mm` | mm | -300…900 | Bordo anteriore del piano rispetto all'asse posteriore, +X avanti. |
| `deck_length_mm` | mm | 200…1500 | Lunghezza del piano. Il bordo posteriore deve cadere dietro l'asse. |
| `deck_width_mm` | mm | 80…700 | Larghezza dichiarata del piano. |
| `deck_thickness_mm` | mm | 5…100 | Spessore del piano. |
| `deck_top_from_axle_mm` | mm | 50…700 | Quota del piano sopra l'asse posteriore, nel riferimento telaio. |
| `load_height_mm` | mm | 0…1500, facoltativo | Inviluppo di carico sopra il piano; nessun supporto strutturale. |
| `load_width_mm` | mm | 50…700, facoltativo | Larghezza dell'inviluppo di carico; se supera il piano viene segnalato. |
| `min_tire_clearance_mm` | mm | 0…200, default 10 | Distanza minima richiesta fra piano e sommità della ruota posteriore. |

Il piano è orizzontale nel riferimento telaio. Con ruote di raggio diverso il telaio è inclinato
rispetto al suolo: il piano eredita quell'inclinazione e il report la espone come
`deck.ground.slope_deg`. Non viene raddrizzato artificialmente.

### Risultato

Campi principali:

- `layout`: sempre `longtail`.
- `wheels.front`/`wheels.rear`: `bsd_mm`, `tire_height_mm`, `radius_mm`, `axle_mm`, e
  `ground.x_mm`/`ground.height_mm`.
- `deck.frame`: bordo anteriore, bordo posteriore, quota superiore e inferiore, larghezza, spessore.
- `deck.ground`: proiezione a terra, quota del piano e del fondo all'asse, sbalzo posteriore,
  lunghezza proiettata, sommità della ruota e inclinazione.
- `load`: inviluppo facoltativo, volume dichiarato in litri.
- `ground`: `pitch_deg`, `bb_height_mm`, `trail_mm`, `effective_head_angle_deg`,
  `wheelbase_mm`, `front_center_mm`, `rear_center_mm`, `overall_length_wheels_mm`,
  `overall_length_envelope_mm`.
- `proportions`: rapporti piano/interasse, sbalzo/interasse, quota del piano, quota del fondo,
  quota della ruota anteriore sul totale dei due raggi.
- `checks`: `state` (`clear`, `tight`, `overlap`, `not_overlapping`), distanza minima misurata,
  distanza richiesta, piano dietro l'asse e dietro il movimento centrale.
- `drawing`: vista laterale con coordinate a terra in millimetri, `bounds_mm`, polilinee di telaio,
  piano, ruote e carico facoltativo.
- `warnings`: limiti espliciti, inclusi piano non membro strutturale e assenza di verifica.

### Formule

Con `r_f = front_bsd/2 + front_tire_height`, `r_r = rear_bsd/2 + rear_tire_height`:

- il solver telaio trova l'assetto che porta entrambi i pneumatici sul piano di terra;
- l'interasse a terra è `front_center_ground_mm + rear_center_ground_mm`;
- la quota del piano all'asse è la proiezione del punto `(rear_axle.x, deck_top_z)` nel riferimento
  a terra;
- lo sbalzo posteriore è `rear_axle_ground_x - deck_rear_ground_x`;
- la distanza ruota-piano è il minimo della differenza verticale fra la linea del fondo piano e la
  sommità del cerchio posteriore, sull'intervallo in cui i due si sovrappongono in vista laterale.
  Il minimo è valutato agli estremi e nel punto stazionario; se non c'è sovrapposizione orizzontale
  il valore è `null` e lo stato è `not_overlapping`.

## Fixture 559/406

File: [telaio](../../examples/longtail-559-406-frame.json) e
[configurazione](../../examples/longtail-559-406-study.json).

Il telaio è uno studio dichiarato, **non una replica Justlong**: reach 480, stack 650, angolo
sterzo 68°, carro 650, BB drop 45, forcella 440/45. Le ruote sono 559 × 50 davanti e 406 × 50
dietro; il piano è 800 × 150 × 25, con bordo anteriore 515 mm avanti all'asse e quota 297 mm sopra
l'asse. La quota 297 è scelta perché, con ruota posteriore 406 × 50, porta il piano a circa
550 mm da terra, la quota del disegno Justlong.

Valori risolti (tolleranza di prova 1e-6 mm salvo indicazione):

| Grandezza | Valore |
| --- | --- |
| Interasse a terra | 1401,014795 mm |
| Lunghezza totale con le ruote | 1983,514795 mm |
| Lunghezza totale dell'inviluppo (piano compreso) | 2021,641989 mm |
| Passo a terra | 1,194053° |
| Altezza BB | 221,522398 mm |
| Avancorsa | 92,226522 mm |
| Quota piano all'asse | 549,935507 mm |
| Quota fondo piano all'asse | 524,940936 mm |
| Sbalzo posteriore | 291,127193 mm |
| Lunghezza proiettata del piano | 799,826281 mm |
| Distanza ruota-piano | 19,004127 mm |
| Stato | `clear` |

Confronto con le quote pubblicate Justlong: 1983,5 mm contro 1990 mm (differenza 6,5 mm), piano
800 × 150 come pubblicato, quota 549,94 mm contro 550 mm. La vicinanza numerica non è una prova di
replica: telaio, forcella, ruota anteriore 559 e quote di studio sono dichiarati, non misurati sul
prodotto. La Justlong di serie è 20/20; questa fixture è una longtail 26/20.

![Vista laterale della fixture longtail 559/406](../images/longtail-559-406.png)

La tavola è generata da `bikecraft longtail ... --svg` sulla fixture qui sopra. Mostra telaio,
forcella, ruote, piano e quote di studio; non è un disegno costruttivo.

## Canali

CLI:

```sh
bikecraft longtail examples/longtail-559-406-frame.json \
  --configuration examples/longtail-559-406-study.json > studio.json
bikecraft longtail examples/longtail-559-406-frame.json \
  --configuration examples/longtail-559-406-study.json --svg studio.svg
```

Il JSON è l'output nativo; `--svg` scrive la vista laterale risolta. L'SVG è una tavola di studio:
quote in millimetri, ruote, telaio, piano e avvertenza di non verifica strutturale.

MCP:

```python
project_longtail(document=frame, configuration=study)
```

`core_execute` espone la stessa operazione come `project.longtail`. Il core Python di riferimento
non implementa l'operazione e risponde `native_operation`: CLI, MCP e WASM usano il core Rust.

## Studio

In **Topologia del telaio → Studi di telai speciali**, separati dai preset del telaio, ci sono **Tandem**, **Long John · cargo anteriore** e **Longtail · cargo posteriore**. Tandem e Long John aprono i loro dialoghi esistenti; Longtail apre questo studio. Un click non cambia il progetto: gli studi lavorano su una copia o su un proprio documento, e chiudendo il dialogo il focus torna alla voce di Topologia.

Lo studio longtail parte dal **preset 26″ / 20″** (la fixture 559/406) oppure, su richiesta, da una copia del telaio aperto. Si modificano ruote (cerchi 406, 451, 507, 559, 584, 622 e altezza delle gomme), piano posteriore, inviluppo di carico facoltativo e, nel dettaglio avanzato, reach, stack, angolo sterzo, carro (400–699 mm), abbassamento BB e forcella. I limiti dei campi coincidono con quelli del core e del modello telaio; un valore rifiutato porta al campo, un piano davanti al movimento centrale è segnalato come long john, e il disegno conserva l'ultimo risultato valido. Le modifiche di geometria passano da `project.geometry` sul telaio di studio, poi `project.longtail` calcola il risultato.

Il risultato mostra la vista laterale 2D con interasse, quota del piano all'asse e sbalzo, più interasse, lunghezza con il piano, distanza ruota–piano con stato testuale (libera, sotto il minimo, interferenza), altezza BB, avancorsa e inclinazione a terra. **Salva studio longtail** scarica `{"longtail_study_version": 1, "document": …, "configuration": …}`; **Apri studio longtail** lo ricontrolla e ricalcola. **Scarica vista SVG** esporta il disegno mostrato. Lo studio non è una topologia del telaio, non entra nel progetto e non genera CAD o verifiche strutturali.

Nell’edizione online Longtail funziona interamente nel motore WebAssembly, come Tandem e Long John: i loro documenti di studio sono convalidati e salvati nel browser, mentre il CAD resta alle edizioni self-hosted e desktop.

## Progetto longtail dal wizard

Il wizard bici offre ora **Longtail** e usa la fixture 559/406 come base. A
differenza del dialogo di studio descritto sopra, la conferma crea il progetto
attivo: `geometry.longtail` conserva la configurazione del piano e del carico,
`rear_triangle` dichiara foderi e piastre, e `topology` conserva quattro nodi e
sei membri della coda. I due longheroni e le due traverse formano il piano
nominale; due sostegni terminano sui longheroni e partono da membri materiali
del carro. Gli attacchi dei quattro foderi e quelli alle piastre sono espliciti.
Non vengono collegati membri mediante il solo datum dell'asse.

Wizard e Topologia ora usano `project.special_frame.apply` con famiglia
`longtail`, che riusa questa stessa costruzione materiale e il solver di luce.
[Catalogo e contratto comune](special-frames.md).

`project.longtail.apply` è l'operazione comune nativa/WASM. Accetta un documento
facoltativo (in assenza usa la fixture), modifiche `configuration`, modifiche
`geometry` limitate ai campi del wizard e una `topology` anteriore facoltativa.
Restituisce il documento e il riepilogo `longtail`: input risolti, identificativi
dei membri, stato di connettività e luce del piano. Riapplicare l'operazione
rigenera i membri riservati `longtail-*`; i documenti senza longtail non cambiano.
Il piano interamente davanti al BB, le interferenze e la luce sotto il minimo
sono rifiutati senza cambiare l'input. Spessori sotto 6 mm restano ammessi nello
studio d'inviluppo, ma non nel progetto con tubi.

La vista attiva e gli export di disegno riusano i membri del documento telaio.
Ogni risoluzione di un progetto longtail ricontrolla la posizione e la luce minima
ruota-piano con lo stesso minimo analitico dello studio. Sono comprese le modifiche
alle quote generali, alle ruote e agli pneumatici; negli assiemi si usano le ruote
montate effettive. Un conflitto o una luce sotto il minimo rifiuta la modifica
senza sostituire il progetto valido. Anche disegni, officina e CAD rifiutano un
progetto modificato esternamente che non supera questo controllo.

L'officina include lunghezze nominali dei sei tubi della coda e dodici datums
per gli estremi, compresi gli attacchi dei sostegni ai foderi e ai longheroni.
Il cambio origine e l'inclinazione del banco trasformano anche questi datums;
i CSV conservano gli stessi identificativi. Lo studio laterale usa i foderi
dichiarati e i tubi aggiuntivi senza duplicare il carro con proxy.

Gli export SVG, PNG, tavole PDF e DXF includono la coda. FreeCAD e SolidCraft
sono verificati con salvataggio e riapertura nativa e reimportazione STEP in mm
per i quattro anteriori del wizard: diamante 17 corpi, step-through 16, mixte 18,
ramificato 17. Le traverse perpendicolari alla vista laterale restano solidi 3D;
la loro proiezione puntiforme viene omessa dallo schizzo di riferimento CAD.
Il piano è un'intelaiatura tubolare nominale, senza superficie piena, giunti
sagomati, saldature o qualifica strutturale. Il controllo ruota-piano non certifica
gli altri ingombri o le interfacce reali. Lo studio separato continua a funzionare
come prima e non applica modifiche al progetto.

Prove e limiti: [verifica milestone 2](../verification/longtail-wizard-m2-2026-11-16.md).

## Prove

[tests/test_cargo_longtail.py](../../tests/test_cargo_longtail.py):

- `test_longtail_geometry_and_mixed_wheels`: BSD 559/406, raggi, contatti a terra, interasse,
  quote del piano, sbalzo, distanza, polilinee e prove di provenienza.
- `test_assembly_wheels_govern_mixed_bsd`: le istanze ruota di un assieme con `assembly_version`
  governano 559/406 e danno lo stesso assetto del documento telaio.
- `test_tire_conflict_is_reported_without_faking_a_build`: piano che interseca la ruota, stato
  `overlap`, avviso esplicito.
- `test_front_deck_and_invalid_configuration_are_rejected`: piano davanti al BB rifiutato come
  long john; piano corto, campo sconosciuto e configurazione mancante rifiutati.
- `test_long_john_remains_a_separate_two_axis_study`: la fixture long john resta risolta con
  ruota anteriore 250 e posteriore 359; non compare `deck`.
- `test_cli_mcp_and_svg_export`: CLI, MCP e core restituiscono gli stessi valori; l'SVG è XML
  valido e contiene le polilinee.
- `test_svg_renderer_is_deterministic_and_scales_with_millimetres`: export deterministico.

Test Rust in `crates/bikecraft-core/src/longtail.rs`: minimo analitico della distanza, piano che
taglia la ruota, nessuna sovrapposizione e validazione della configurazione.

## Limiti e gap

- Il piano è un **inviluppo dichiarato**, non un membro del telaio. Non sono modellati foderi
  posteriori aggiuntivi, portapacchi, attacchi, saldature, bulloni, piastre o percorso del carico.
- Non c'è verifica strutturale, di fatica, di frenata, di sterzo o di caso di carico. Il carico
  facoltativo è solo un volume geometrico.
- Il pneumatico è un cerchio di raggio `BSD/2 + altezza dichiarata`; larghezza del cerchio,
  pressione, forma reale della sezione e flessione non sono modellate.
- Il piano è orizzontale nel riferimento telaio e quindi inclinato a terra con raggi diversi.
  Un piano orizzontale rispetto al suolo richiederebbe una coda non modellata.
- La larghezza 150 del piano è la quota del disegno Justlong; il disegno non chiarisce se sia la
  larghezza totale del portapacchi o una misura parziale. Il modello la tratta come dichiarata.
- La fixture non è una Justlong e non è un long john. Non autorizza quote di produzione né una
  distinta componenti.
- Il long john 26" anteriore non è verificato: la famiglia long john usa di norma ruota anteriore
  piccola. Lo studio a due assi esistente resta la sede di quella geometria.
- Non c'è export CAD né build SolidCraft per questa operazione. L'export è SVG 2D.
- Non c'è confronto con un disegno quotato completo del produttore: la Justlong pubblica un
  disegno con poche quote, non una tabella geometria completa.
