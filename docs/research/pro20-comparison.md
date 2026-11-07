# Confronti candidati con BikeCAD Pro 20.1

Queste sono **dieci prove proposte, senza nuovi risultati Pro**. Le schede [P14–P54](pro20-cases/) sono modelli vuoti, non fixture osservate. Il solo confronto precedente nel registro resta quello già documentato per P05. Un risultato numerico del programma qui sotto non aggiorna il registro e non dimostra da solo l'equivalenza dell'operazione: occorrono input realmente equivalenti, datum verificati, una tolleranza motivata e la revisione dell'intero flusso.

## Preparazione della prova

Partire da un modello Pro 20.1 isolato e registrare versione, sistema di unità, modello, schermate dei pannelli, sequenza esatta e valori **prima e dopo**. L'export già osservato del modello stradale italiano riporta: reach 392, stack 566, carro BB–asse 405, drop 70, lunghezza sterzo 145, forcella asse–corona 378 e rake 45 mm; angolo sterzo 73° e angolo corda BB–sommità piantone 74°. È un punto di partenza, non una ricostruzione completa: leggere anche pneumatici, quote di giunzione, dimensioni BB/piantone, componenti e ogni altro parametro da cui dipende il caso. L'omonima quota 374 mm dei foderi nella vista ausiliaria non è la distanza BB–asse da 405 mm. [Export precedente e limiti](bikecad-csv-validation.md).

Per ogni prova scegliere **prima di acquisire il risultato** tolleranza e criterio, coerenti con precisione e arrotondamento visualizzati da Pro. Annotare separatamente le convenzioni eventualmente diverse, incluse coordinate del telaio o proiettate sul terreno. Salvare il documento BikeCraft, il risultato numerico native/WASM usato e il corrispondente output Pro; conservare una copia integra dell'export, evitando di pubblicare dati personali. Se un campo Pro non è visibile o esportabile, se non si possono allineare datum o input, oppure se una funzione non esiste in 20.1, segnare la prova come **non confrontabile**, non come riuscita o fallita.

| ID | Prova da acquisire e cambiamento suggerito | Evidenza e cautele |
|---|---|---|
| P14 | Pannello forcella: asse–corona 378→388 mm, rake 45 mm e angolo sterzo 73° invariati. | CSV Pro ha già le etichette `Forcella / Lunghezza forcella (asse a corona)` e `Forcella / Rake`; registrare anche front center, interasse e posizione di asse/corona se disponibili. Verificare i datum. |
| P24 | Pannello ruote: registrare BSD, altezza e larghezza nominale pneumatico; aumentare la sola altezza di 5 mm. | Registrare diametro esterno, centro ruota e quote BB; verificare la definizione del raggio. Il solo ingombro generico non dimostra identità della sezione pneumatico. |
| P35 | Dimensioni primarie: reach/stack 392/566→397/571 mm. | CSV Pro: `Telaio / Reach`, `Telaio / Stack`; annotare head-top, front center e interasse se esportabili. |
| P36 | Dimensioni primarie: registrare orizzontale effettivo e angolo iniziali, poi aumentare il primo di 5 mm mantenendo il secondo. | Registrare i due input, reach e stack risultanti, lunghezza/angolo piantone e giunti. Verificare la definizione dell'angolo prima di confrontare. |
| P37 | Dimensioni primarie: registrare front center iniziale, aggiungere 5 mm mantenendo lunghezza tubo sterzo 145 mm. | Registrare front center, lunghezza sterzo, reach e stack; verificare che il front center sia misurato nella stessa direzione e dagli stessi centri. |
| P41 | Dimensioni primarie: drop 70 mm, leggere altezza BB; richiedere altezza aumentata di 5 mm. | Registrare drop risolto, altezza BB, raggio effettivo delle due ruote e quote asse. Ruote diverse inclinano il telaio: distinguere piano a terra e coordinate del telaio. |
| P43 | Dimensioni primarie: carro BB–asse 405→410 mm con drop 70 mm. | Registrare i due input e distanza orizzontale BB–asse; CSV Pro ha `Telaio / Lunghezza fodero orizzontale` e `Telaio / Abbassamento M.C.`. |
| P44 | Dimensioni primarie: misurare gap gomma–piantone, chiederne un aumento di 5 mm; provare prima piantone dritto, poi una piega semplice riproducibile. | Registrare profilo e diametro della gomma, diametri BB/piantone, arco e riferimenti, gap, carro e posizione asse. BikeCraft supporta qui solo sezioni tonde costanti e ramo posteriore; profili o convenzioni Pro diversi rendono il caso non confrontabile. |
| P53 | Pannello trasmissione: una configurazione generica, ad esempio pedivella 170 mm, Q 150 mm, chainline nominale 45 mm, se riproducibile in 20.1. | Registrare input e quote effettive, definizioni della chainline e del Q-factor e lato guida. BikeCraft usa primitive generiche; non sono prova di denti/interfacce reali. |
| P54 | Pannello rapporti: corona 40 denti e pignoni 20 e 10, cadenza 90 rpm, raggio effettivo condiviso. | Registrare tutte le corone/pignoni, rapporto selezionato, circonferenza, sviluppo e velocità. Raggio/circonferenza o definizioni non allineabili impediscono il confronto. |

Le posizioni sella P45–P48 richiedono prima una mappatura del riferimento: Pro documenta come default il punto più profondo configurabile, BikeCraft usa il suo riferimento generico con offset locali. Lo stesso numero inserito senza identificare il punto non basta. [Guida Pro: posizione](https://www.bikecad.ca/saddle_position), [altezza](https://www.bikecad.ca/saddle_height).

## Sequenza per le 26 prove mancanti

Partire da due copie di un modello sintetico con quote riconoscibili. Riutilizzare lo stesso modello per i flussi operativi e derivarne varianti controllate per ruote, piantone e trasmissione. I gruppi qui sotto sono candidati. Registrare per ciascuna riga il risultato osservato in entrambi i programmi, la versione e il riferimento all’artefatto prima di aggiornare il conteggio.

| Ordine | Righe | Evidenza da raccogliere |
|---|---|---|
| 1 | P76, P77, P69 | Salvare e riaprire nel formato proprio di ogni programma, verificando due quote. Cambiare una quota confermata e registrare i valori dopo modifica, annulla e ripeti. Esportare la vista laterale in SVG, riaprirla e confrontare almeno tre datum omologhi dopo aver stabilito la scala. |
| 2 | P06, P79, P80 | Esportare in Pro un CSV di due modelli con quote distinte e confrontare entrambi gli import BikeCraft. Nascondere e ripristinare una parte distinguibile e controllare che l’altra resti visibile. Aprire la vista ausiliaria del carro e confrontare i riferimenti dei foderi. |
| 3 | P14, P24, P26, P35, P36, P41, P43, P44, P49 | Acquisire le quote nelle due configurazioni indicate sopra. Per P26 usare due raggi distinti e confrontare altezza BB, appoggi e assetto. Per P49 bloccare il telaio, cambiare la forcella o la ruota e misurare i datum del telaio e le quote a terra prima e dopo. |
| 4 | P45, P46, P47, P48, P62, P63 | Allineare il riferimento sella e partire dal piantone dritto. Confrontare obiettivo e posa risultante per altezza, sella e morsetto. Misurare lo spostamento del riferimento e controllare esposizione e arretramento. Sul telescopico confrontare estensione e posa dopo 40 mm di compressione, se il controllo è riproducibile in Pro 20.1. |
| 5 | P53, P54 | Acquisire lunghezza pedivella, Q, linea catena e rapporti con corona, pignoni, raggio effettivo e cadenza comuni. |
| 6 | P01, P03, P23 | Misurare i due assi di una sezione ovale, i punti e il raggio di una piega circolare, e lo spostamento di asse e forcellino durante una regolazione orizzontale dello slider con telaio libero e bloccato. |

P11 è una riserva se uno dei casi non si può allineare. Salvare un reggisella personale e riapplicarlo a un altro modello, confrontando diametro e arretramento. La scheda P37 resta utile per rilevare la convenzione dell’avancentro. Il modo orizzontale introdotto nella v21 richiede quella versione o un caso 20.1 con datum dimostrati equivalenti. [Libreria parti](https://www.bikecad.ca/standard_parts_library) · [Avancentro](https://www.bikecad.ca/front_center) · [Versione 21](https://www.bikecad.ca/version_21).

## Raccolta e confronto

L'estrattore si limita al CSV Pro italiano per un singolo modello con le intestazioni osservate; categoria, etichetta e unità devono coincidere esattamente. Accetta duplicati solo se hanno valori identici e riporta tutte le righe. Non presume che la medesima etichetta esista in tutte le versioni o lingue.

```sh
python3 scripts/pro20_compare.py csv-cell examples/import-presets/bikecad-pro-20.1-it-numeric.csv \
  --category Telaio --label Reach --unit mm
```

Per una nuova prova, copiare la scheda interessata **fuori dalla directory dei modelli**; riempire `setup` con i due stati e i parametri reali, `input_equivalence` con la giustificazione, `acceptance_basis` con criterio/tolleranza fissati prima dell'osservazione. Inserire per ciascuna misura unità, valori realmente letti ed `absolute_tolerance` nella medesima unità. Eliminare dalla copia una misura solo se si documenta perché non è disponibile e si rivede il perimetro del caso; la disponibilità di una singola quota non completa automaticamente un'intera operazione.

`pro_source` e `bikecraft_source` richiedono `path` e SHA-256 dei rispettivi file di evidenza; i percorsi relativi partono dalla cartella della scheda. Per calcolare un'impronta locale, ad esempio, `shasum -a 256 percorso/al/file`. Usare una scheda per scenario osservato, con file/screenshot aggiuntivi e riferimenti nel testo quando necessari. Il file sorgente può essere uno screenshot o un export: il programma controlla la sua impronta, **non** dimostra che i numeri trascritti coincidano col suo contenuto né verifica le convenzioni dichiarate.

```sh
python3 scripts/pro20_compare.py compare /percorso/alla/scheda.json
```

Il risultato `incomplete` indica fonti, valori, unità, note o tolleranze mancanti; `compared` indica soltanto che sono stati calcolati gli scarti rispetto alle tolleranze dichiarate. Ogni misura riporta `within_tolerance` individualmente, anche quando altre misure non lo sono. Il codice di uscita 2 segnala errore o scheda incompleta; una differenza fuori tolleranza resta nel risultato e richiede valutazione umana. L'associazione di ogni valore all'evidenza, la corretta equivalenza degli input, l'indipendenza delle prove e la decisione sul registro restano a carico del revisore.
