# Preferenze di Studio

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

Apri **Preferenze** nella testata. Scegli la vista all’avvio, mostra o nascondi la griglia e ingrandisci il testo dell’editor. La griglia del disegno di lavoro si riflette nel relativo export SVG o immagine.

Apri **Impostazioni iniziali delle tavole** per impostare formato, orientamento, unità, griglia e risoluzione raster. Per i testi generati nel cartiglio puoi scegliere italiano o inglese. Per la tavola puoi scegliere sans serif o monospaziato. Le tavole hanno un controllo separato per la propria griglia. Puoi modificare questi valori nel dialogo della tavola durante la sessione. Le pagine già aggiunte alla raccolta conservano le impostazioni con cui sono state preparate.

**Salva preferenze** conserva le impostazioni nel browser. Il documento della bici e le sue quote conservano la stessa revisione. In **Importa, esporta o ripristina** puoi scaricare la bozza come JSON e riaprirla in un altro browser. Aprire un file o scegliere i valori iniziali aggiorna la bozza. Le modifiche diventano attive dopo **Salva preferenze**. Un file incompatibile lascia intatta la bozza.

## Lingua al primo avvio

Finché non salvi le preferenze, Studio sceglie la lingua dell’interfaccia (e quella iniziale dei cartigli) da `navigator.languages`, nell’ordine del browser. Ogni voce è ridotta al codice di lingua (`it-IT` → `it`, `pt-BR` → `pt`); le lingue non supportate sono saltate. Le lingue supportate sono italiano, inglese, tedesco, spagnolo, francese e portoghese. Se nessuna corrisponde, Studio usa l’inglese. L’attributo `lang` della pagina segue la lingua attiva.

La scelta salvata in **Preferenze** (`bikecraft:preferences:v1` → `ui_language`) ha sempre la precedenza e resta valida nelle visite successive. Il primo avvio non scrive nulla nell’archivio del browser. Non si usano paese, indirizzo IP né richieste esterne. **Ripristina valori iniziali** riporta la bozza alla lingua rilevata. Prova: `node scripts/test_browser_language.cjs` e `node scripts/studio_language_smoke.cjs`. Gli smoke browser di Studio fissano `locale: 'it-IT'`, perché i loro controlli usano i testi italiani.

## Canali e formato

Le preferenze di Studio usano `preferences_version: 1`. Formato, unità e lingua sono enum dichiarati. La risoluzione va da 72 a 300 dpi. Le impostazioni del browser e il loro JSON sono separati dai file di progetto.

La lingua del cartiglio e il carattere della tavola si impostano anche con `bikecraft sheet --language it|en --font sans|mono`, nei parametri del tool MCP `drawing_sheet` e nelle impostazioni per pagina degli export multipli. [Contratto delle tavole](drawing-sheet.md)

Il PDF incorpora il carattere DejaVu scelto. Le immagini usano gli stessi font distribuiti con il convertitore. Il file SVG dichiara la famiglia e prevede un carattere di riserva nel visualizzatore. I due file DejaVu sono ridistribuiti senza modifiche. [Licenza DejaVu](../../src/bikecraft/data/licenses/DejaVuSans.txt)

## Copertura

Restano lingua dell’intera interfaccia, temi, impostazioni delle finestre e una scelta più ampia di caratteri per interfaccia, quote e cartigli.

## Vista disegno separata

In Studio, **Apri vista separata** apre una finestra di sola lettura da
spostare su un altro monitor. Segue automaticamente il disegno corrente,
la vista selezionata e l’inquadratura della finestra Studio che l’ha aperta.
Le modifiche si fanno nella finestra originale. **Mostra vista separata**
riporta in primo piano quella già aperta; il pulsante **Chiudi** nella vista
separata la chiude. Se il browser blocca l’apertura, consenti le finestre a
comparsa per Studio e riprova.

Ogni finestra Studio mantiene un riferimento privato alla propria vista. Non
sono usati canali condivisi o archivi per trasferire il progetto: resta solo
una copia temporanea del disegno visualizzato. La chiusura o navigazione della
finestra separata interrompe gli aggiornamenti; chiudere Studio chiude la sua
vista. La posizione sul monitor è gestita dal sistema e non viene salvata.
[Prova di isolamento e sincronizzazione](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_detached_drawing_smoke.cjs)
