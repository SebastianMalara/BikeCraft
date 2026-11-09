import {CoreClient} from '/core-client.js';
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
