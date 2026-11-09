# Norme di riferimento per sterzo e toe clearance

Questa pagina risponde al criterio «norme/licenze e campo di applicazione» di #22 per i controlli di sterzo e toe clearance. È un perimetro documentale: BikeCraft non implementa soglie ISO o EN, non incorpora requisiti e **non attribuisce conformità** a nessuna norma. Il criterio resta aperto: servono le clausole, oggi non consultabili (vedi sotto).

Le verifiche sono del 9 novembre 2026. Ogni fonte è marcata con il modo in cui è stata letta:

- **CEN**: pagine del catalogo CEN/TC 333 lette direttamente.
- **Catalogo ISO**: scheda pubblica ISO, letta tramite ricerca web, perché `iso.org` risponde 403 alle richieste automatiche. Il testo di scopo non è stato aperto in un browser: da riconfermare sulla scheda prima di citarlo in un documento ufficiale.
- **Non consultato**: nessuna fonte ufficiale letta; non è riportato nulla.

## Norme e campo di applicazione

| Norma e edizione | Perimetro dichiarato dalla fonte | Fonte |
|---|---|---|
| ISO 4210-2:2023 (3ª ed., gennaio 2023). EN ISO 4210-2:2023, pubblicata il 25 gennaio 2023. Emendamento 1 in preparazione sia in ISO sia in CEN (*Under Drafting*). | Requisiti di sicurezza di progetto, assemblaggio e prova per biciclette giovani adulti con altezza massima della sella da 635 mm a meno di 750 mm, city e trekking, mountain bike e da corsa con sella di almeno 635 mm, comprese le pieghevoli. **Esclude** biciclette specializzate come quelle da consegna, reclinate, tandem, BMX e per uso gravoso o competizioni riconosciute. | [Catalogo ISO](https://www.iso.org/standard/78077.html) · [CEN/TC 333](https://standards.cencenelec.eu/ords/f?p=205:32:::::FSP_ORG_ID,FSP_LANG_ID:6314,25&cs=1FE5A8567188A5C6922D63DD8D69E6E2A) |
| ISO 4210-5:2023, EN ISO 4210-5:2023 (versione corretta ad agosto 2023). | Metodi di prova dello sterzo per la ISO 4210-2. Il sommario pubblico elenca prove meccaniche su manopole, flessione e torsione di attacco e manubrio, prolunghe e fatica. Il 2023 aumenta la coppia di prova per la sicurezza torsionale attacco–cannotto. | [Catalogo ISO](https://www.iso.org/standard/78080.html) |
| ISO 4210-3:2023 e ISO 4210-6:2023 (EN ISO 4210-6:2023). | Metodi di prova comuni e metodi di prova di telaio e forcella per la ISO 4210-2. Solo i titoli sono stati letti. | [Catalogo ISO](https://www.iso.org/standard/78078.html) · [ISO 4210-6](https://www.iso.org/standard/78081.html) |
| ISO 8098:2023 (EN ISO 8098:2023). Emendamento 1 in preparazione. | Biciclette per bambini con altezza massima della sella oltre 435 mm e sotto 635 mm, con trasmissione alla ruota posteriore. Esclude le biciclette per acrobazie come le BMX. Sotto i 635 mm di sella rimanda a questa norma, da 635 mm in su alla serie ISO 4210. | [Catalogo ISO](https://www.iso.org/standard/78085.html) |
| EN 15194:2017+A1:2023, biciclette a pedalata assistita. Revisione prEN 15194 in inchiesta, voto previsto 20 novembre 2026. ISO/TS 4210-10:2020 (specifica tecnica EPAC). | Il catalogo CEN riporta titolo e date. Della specifica ISO è stata letta solo la scheda come voce di catalogo; lo scopo delle due norme non è stato consultato. | [CEN/TC 333](https://standards.cencenelec.eu/ords/f?p=205:32:::::FSP_ORG_ID,FSP_LANG_ID:6314,25&cs=1FE5A8567188A5C6922D63DD8D69E6E2A) · [ISO/TS 4210-10](https://www.iso.org/standard/80890.html) |
| EN 17860 «Carrier cycles», parti 1–7 (2024–2026): termini, monotraccia leggeri, pluritraccia leggeri, pesanti, parte elettrica, trasporto passeggeri, rimorchi. | Il catalogo CEN riporta titoli e date. Gli scopi non sono stati consultati. | [CEN/TC 333](https://standards.cencenelec.eu/ords/f?p=205:32:::::FSP_ORG_ID,FSP_LANG_ID:6314,25&cs=1FE5A8567188A5C6922D63DD8D69E6E2A) |
| EN 17406 e prEN ISO 26544, classificazione delle biciclette per uso. | Solo titoli e stati nel catalogo CEN (la seconda in redazione). Non consultati. | [Pubblicate](https://standards.cencenelec.eu/ords/f?p=205:32:::::FSP_ORG_ID,FSP_LANG_ID:6314,25&cs=1FE5A8567188A5C6922D63DD8D69E6E2A) · [Programma di lavoro](https://standards.cencenelec.eu/ords/f?p=205:22:::::FSP_ORG_ID,FSP_LANG_ID:6314,25&cs=1FE5A8567188A5C6922D63DD8D69E6E2A) |

## Tipi di bicicletta dichiarati da BikeCraft

| Tipo nel progetto | Norma che il catalogo indica | Nota |
|---|---|---|
| Strada, gravel, mountain bike rigida | ISO 4210-2 se rientrano nella fascia di altezza sella dichiarata nello scopo. | Il modello non classifica l’altezza massima della sella ai fini della norma. |
| Tandem | Esclusi dalla ISO 4210-2 per scopo. Nessuna voce che citi i tandem nelle liste CEN/TC 333 lette. | Non è una prova che non esista una norma: non l’ho trovata. |
| Bakfiets, long john | Le biciclette da consegna sono escluse dalla ISO 4210-2. Il catalogo CEN ha la serie EN 17860 per i *carrier cycles*. | Un equivalente ISO non è stato verificato: `iso.org` non era leggibile. |
| Bici per bambini | ISO 8098 sotto i 635 mm di sella. | Nessun profilo BikeCraft per questa fascia. |

## Cosa calcola già il modello e cosa manca

| Argomento | Già calcolato | Manca |
|---|---|---|
| Sterzata e toe overlap | Rotazione rigida da −70° a +70° e distanze scarpa–pneumatico con limiti conservativi, anche in scansione. Vedi [sterzata](steering-study.md). | Nessuna soglia normativa. La guida di misura della toe clearance ISO non è implementata (già dichiarato in [sterzata](steering-study.md)). |
| Avantreno | Pneumatico, corona e tubo obliquo fino a ±110°, con corsa della forcella e sterzo congiunti. | Le clausole su limiti di sterzata, fine corsa e distanze minime. |
| Mani, leve, accessori | Ingombri dichiarati dall’utente rispetto ai tubi, alle borracce e alla pompa. | Misure normative di prossimità e ingombro delle mani. |
| Prove meccaniche della ISO 4210-5, 4210-6 | Nessuna. BikeCraft non esegue prove di flessione, torsione o fatica. | Modelli strutturali validati e accesso ai metodi. |
| Altezza della sella e fascia dello scopo | Non classificata. | Classificazione del tipo di bicicletta. |

## Cosa le fonti pubbliche non permettono di stabilire

- Quale clausola della ISO 4210-2 tratti geometria dello sterzo e toe clearance, e con quale metodo di misura. I sommari pubblici consultati non la mostrano; le ricerche sulle schede ISO non hanno restituito titoli di clausola.
- Qualsiasi valore limite, angolo o distanza minima. Non sono riportati qui né implementati.
- Se le biciclette tandem e da trasporto abbiano requisiti equivalenti in ambito ISO.
- Se il regolamento UCI rimandi a una norma ISO o EN su sterzo o toe clearance. La pagina dell’indice UCI letta non include il testo del regolamento, quindi nulla è dedotto su questo punto.

## Accesso e licenza necessari

1. **Testo delle clausole.** ISO 4210-2:2023 e, per i metodi, ISO 4210-3, 4210-5 e 4210-6, da acquistare con licenza da ISO o dall’ente nazionale membro CEN. Per le biciclette da trasporto la EN 17860 dal catalogo CEN/TC 333 tramite l’ente nazionale. Per i bambini la ISO 8098.
2. **Riuso.** Citare soglie, tabelle o figure nel prodotto o nel repository richiede l’autorizzazione dell’editore. [Copyright ISO](https://www.iso.org/copyright.html). Il repository può registrare, come per i controlli UCI, identificatori, edizione, impronta del documento consultato e confronti con descrizioni proprie.
3. **Perimetro.** Prima di qualsiasi soglia occorre fissare edizione e fascia (altezza sella, tipo), poiché l’emendamento 1 della ISO 4210-2 è in preparazione.
4. **Prove.** Con le clausole in mano, un controllo implementabile va confrontato con un caso risolto indipendentemente. Fino ad allora, nessun risultato BikeCraft è presentato come conforme o non conforme.

Il criterio «Norme/licenze e campo di applicazione verificati» di #22 resta quindi **parziale**: perimetro e titoli sono documentati, le clausole no. Il confronto con BikeCAD Pro resta a 1/90. [Controlli UCI](uci-checks.md) · [Guida BikeCAD alla toe clearance ISO](https://bikecad.ca/iso_toe_clearance)
