import {boot, redraw, update} from '/pilot-bridge.js';

const form=document.querySelector('#form'), input=document.querySelector('#reach');
const apply=document.querySelector('#apply'), undo=document.querySelector('#undo');
const status=document.querySelector('#status'), drawing=document.querySelector('#drawing');
let current='', pending=true;
const history=[];
function sync() {
  form.setAttribute('aria-busy',String(pending));
  input.disabled=apply.disabled=pending || !current;
  undo.disabled=pending || !current || !history.length;
}
function applyResult(raw) {
  const result=JSON.parse(raw);
  if (!result.document || typeof result.svg!=='string' || !Number.isFinite(result.controls?.reach)) throw Error('Invalid result');
  current=JSON.stringify(result.document); drawing.innerHTML=result.svg; input.value=String(result.controls.reach);
}
async function initialise() {
  try {applyResult(await boot());status.textContent='Disegno pronto.';}
  catch {status.textContent='Motore non disponibile. Ricarica la pagina e riprova.';}
  finally {pending=false;sync();}
}
form.addEventListener('submit',async event=>{
  event.preventDefault();const value=input.valueAsNumber;
  if (!Number.isFinite(value)) return;
  if (value<=100 || value>=700) {status.textContent='Inserisci un reach tra 100 e 700 mm, estremi esclusi.';return;}
  if (!current || pending) return;
  const previous=current;pending=true;status.textContent='Aggiornamento del disegno…';sync();
  try {
    applyResult(await update(previous,value));
    if (history.length===50) history.shift();history.push(previous);
    status.textContent='Disegno aggiornato.';
  } catch {status.textContent='Quota non applicabile. Controlla il valore e riprova.';}
  finally {pending=false;sync();}
});
undo.addEventListener('click',async()=>{
  const previous=history.at(-1);if (!previous || pending) return;
  pending=true;status.textContent='Ripristino del disegno…';sync();
  try {applyResult(await redraw(previous));history.pop();status.textContent='Ultima modifica annullata.';}
  catch {status.textContent='Ripristino non riuscito. Riprova.';}
  finally {pending=false;sync();}
});
sync();initialise();
