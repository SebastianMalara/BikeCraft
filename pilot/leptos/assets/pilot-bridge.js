import {CoreClient} from '/core-client.js';
import {number, text} from '/i18n.js';
let revision = 0;
let client;
export async function boot() {
  const response = await fetch('/api/project', {cache:'no-store'});
  if (!response.ok) throw new Error('Bootstrap failed');
  const data = await response.json();
  client = new CoreClient(() => {});
  await client.start(++revision, data);
  return redraw(JSON.stringify(data.document));
}
export async function redraw(document) {
  const result = await client.request(++revision, {documentJson:document, view:'side'});
  return JSON.stringify(result);
}
export async function update(document, reach) {
  const result = await client.request(++revision, {operation:'project.geometry', view:'side',
    payload:{document:JSON.parse(document), changes:{reach}}});
  return JSON.stringify(result);
}

export function isSleevePage() { return location.pathname === '/pilot-seat-sleeve'; }
export async function updateSleeve(document, sleeve) {
  const result = await client.request(++revision, {operation:'project.geometry', view:'side',
    payload:{document:JSON.parse(document), changes:{seat_sleeve:JSON.parse(sleeve)}}});
  return JSON.stringify(result);
}
export function showSleeveDialog() {
  document.querySelector('#seat-sleeve-advanced').open=false;
  document.querySelector('#seat-sleeve-dialog').showModal();
}
export function closeSleeveDialog() { document.querySelector('#seat-sleeve-dialog').close(); }
export function focusSleeveEntry() { document.querySelector('#seat-sleeve-edit').focus(); }
export function revealSleeveError() {
  document.querySelector('#seat-sleeve-advanced').open=true;
  queueMicrotask(()=>document.querySelector('#seat-sleeve-error').focus());
}
export function installSleeveValidity() {
  document.querySelector('#seat-sleeve-form').addEventListener('invalid',()=>{
    document.querySelector('#seat-sleeve-advanced').open=true;
  },true);
}
export function sleeveError(error) {
  const messages={
    'Seat sleeve dimensions are out of bounds':'sleeve.dimensions',
    'Seat sleeve requires a circular seat tube section':'sleeve.roundOnly',
    'Seat sleeve must stay on the upper straight segment':'sleeve.upperFit',
    'Seat sleeves overlap on the straight seat tube':'sleeve.overlap',
  };
  return messages[error?.message] ? text(messages[error.message]) : error?.message || 'Non è stato possibile aggiornare il manicotto.';
}
export function sleeveSummary(raw) {
  const sleeve=JSON.parse(raw).seat_sleeve;
  if (!sleeve) return '';
  const radii=sleeve.bore_profile_mm.map(([,radius])=>radius);
  const diameters=[Math.min(...radii),Math.max(...radii)].map(radius=>number(2*(radius+sleeve.wall_mm)));
  return text('sleeve.summary',{length:number(sleeve.length_mm),diameter:[...new Set(diameters)].join('–'),gap:number(sleeve.rear_disk_gap_mm)});
}

// The experiment supplies this controller; no CoreClient is started on this page.
export function isHostPage() { return location.pathname === '/pilot-host-sleeve' || (location.pathname === '/' && new URLSearchParams(location.search).get('leptos_sleeve') === '1'); }
export function hostSubmit(value) { window.__hostSleeveSubmit(JSON.parse(value)); }
