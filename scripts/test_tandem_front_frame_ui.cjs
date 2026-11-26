// Run: node scripts/test_tandem_front_frame_ui.cjs graph.json
// Drives the real Studio modules against a minimal DOM stand-in; no browser.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

class Node_ {
  constructor(tag) { this.tag = tag; this.childNodes = []; this.attrs = {}; this.hidden = false; this.nodeType = 1; this.open = false; this.parentNode = null; }
  append(...items) { for (const i of items) { const n = typeof i === 'string' ? Object.assign(new Node_('#text'), {nodeType: 3, data: i}) : i; n.parentNode = this; this.childNodes.push(n); } }
  replaceChildren(...items) { this.childNodes = []; this.append(...items); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return this.attrs[k] ?? null; }
  hasAttribute(k) { return k in this.attrs; }
  removeAttribute(k) { delete this.attrs[k]; }
  set textContent(v) { this.childNodes = []; if (v) this.append(String(v)); }
  get textContent() { return this.childNodes.map(c => c.nodeType === 3 ? c.data : c.textContent).join(''); }
  set className(v) { this.attrs.class = v; }
  get classList() { return {contains: name => (this.attrs.class || '').split(/\s+/).includes(name)}; }
  walk(visit) { visit(this); this.childNodes.forEach(c => c.walk && c.walk(visit)); }
}
globalThis.Node = {TEXT_NODE: 3};
const root = new Node_('html');
globalThis.document = {
  documentElement: root,
  createElement: tag => new Node_(tag),
  getElementById: () => null,
  querySelectorAll: () => [],
};

(async () => {
  const dir = path.join(__dirname, '../src/bikecraft/studio_assets');
  const load = name => import('file://' + path.join(dir, name));
  const {bindStudyConnectivity} = await load('frame-connectivity.js');
  const {setLanguage, supportedLanguages} = await load('i18n.js');
  const solved = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
  const nodes = {};
  const get = id => nodes[id] ??= new Node_(id);
  const members = get('connectivity-members');
  get('connectivity-content').append(members);
  const view = bindStudyConnectivity(get, 'tandem.connectivity');

  for (const graph of [solved.step, solved.diamond]) {
    view.render(graph);
    view.sync(graph, false);
    const front = get('connectivity-content').childNodes.find(n => n.tag === 'details');
    assert.ok(front, 'front frame disclosure exists inside the existing one');
    assert.equal(front.open, false, 'starts closed (progressive disclosure)');
    assert.equal(front.hidden, false);
    const text = front.textContent;
    assert.match(text, /nominal|nominali/i);
    assert.match(text, /non sono verificati/);
  }
  view.render(solved.step);
  const front = get('connectivity-content').childNodes.find(n => n.tag === 'details');
  const lists = front.childNodes.filter(n => n.tag === 'ul');
  const memberText = lists[0].textContent;
  assert.match(memberText, /traverso-basso/);
  assert.equal(lists[0].childNodes.length, solved.step.front_frame.members.length);
  assert.ok(!solved.step.front_frame.members.some(m => m.id === 'top_tube'));
  assert.equal(lists[1].childNodes.length, solved.step.front_frame.connections.length);
  assert.match(lists[2].textContent, /48/); assert.match(lists[2].textContent, /72/);
  // Re-render keeps the user's open state and one single section.
  front.open = true;
  view.render(solved.step);
  assert.equal(get('connectivity-content').childNodes.filter(n => n.tag === 'details').length, 1);
  assert.equal(front.open, true);
  // The diamond lists the top tube; a graph without front_frame hides the section.
  view.render(solved.diamond);
  assert.match(lists[0].textContent, /./);
  assert.equal(lists[0].childNodes.length, solved.diamond.front_frame.members.length);
  view.render({...solved.diamond, front_frame: undefined});
  assert.equal(front.hidden, true);
  view.render(null);
  assert.equal(front.hidden, true);
  // Every language resolves every new message.
  view.render(solved.step);
  for (const language of supportedLanguages) {
    setLanguage(language);
    for (const graph of Object.values(solved)) {
      assert.doesNotThrow(() => view.render(graph), language);
    }
  }
  console.log('tandem front frame UI ok');
})().catch(e => { console.error(e); process.exit(1); });
