import {bindMessage, text} from './i18n.js';

// Each Studio window holds only its own direct window reference: no shared
// channel, storage, project serialization, or background network service.
export function bindDetachedDrawing({entry, status, drawing}) {
  let detached = null;
  let scheduled = false;

  function closed() {
    detached = null;
    bindMessage(entry, 'detached.open');
    bindMessage(status, 'detached.closed');
  }
  function update() {
    scheduled = false;
    if (!detached) return;
    if (detached.closed) { closed(); return; }
    try {
      const target = detached.document.querySelector('#drawing');
      if (!target) { closed(); return; }
      detached.document.documentElement.lang = document.documentElement.lang;
      detached.document.title = text('detached.title');
      detached.document.querySelector('#detached-heading').textContent = text('detached.title');
      detached.document.querySelector('#detached-help').textContent = text('detached.help');
      detached.document.querySelector('#detached-close').textContent = text('common.close');
      target.dataset.projection = drawing.dataset.projection || '';
      const svg = drawing.querySelector('svg');
      if (!svg) { target.replaceChildren(); return; }
      const copy = svg.cloneNode(true);
      // The drawing is generated locally, but do not bring interactive controls,
      // executable nodes or external references into the separate view.
      copy.querySelectorAll('script, foreignObject, [data-drag]').forEach(node => node.remove());
      for (const node of [copy, ...copy.querySelectorAll('*')]) {
        for (const attr of [...node.attributes]) {
          if (/^on/i.test(attr.name) || attr.name === 'tabindex' ||
              ((attr.localName === 'href') && !attr.value.startsWith('#'))) node.removeAttributeNode(attr);
        }
      }
      target.replaceChildren(copy);
    } catch {
      // A navigated window may no longer be same-origin. Never send it data.
      closed();
    }
  }
  function schedule() {
    if (detached && !scheduled) { scheduled = true; requestAnimationFrame(update); }
  }
  const observer = new MutationObserver(schedule);
  observer.observe(drawing, {subtree:true, childList:true, attributes:true, characterData:true});
  entry.addEventListener('click', () => {
    if (detached && !detached.closed) {
      try { detached.focus(); schedule(); return; } catch { closed(); }
    }
    let child;
    try { child = window.open('about:blank', '_blank', 'popup,width=1000,height=700'); }
    catch { bindMessage(status, 'detached.blocked'); return; }
    if (!child) { bindMessage(status, 'detached.blocked'); return; }
    try {
      child.opener = null;
      const doc = child.document;
      doc.documentElement.lang = document.documentElement.lang;
      const meta = doc.createElement('meta'); meta.name = 'viewport'; meta.content = 'width=device-width, initial-scale=1';
      const link = doc.createElement('link'); link.rel = 'stylesheet'; link.href = new URL('studio.css', location.href).href;
      doc.head.append(meta, link);
      doc.body.className = 'detached-drawing';
      const heading = doc.createElement('h1'); heading.id = 'detached-heading';
      const help = doc.createElement('p'); help.id = 'detached-help';
      const close = doc.createElement('button'); close.type = 'button'; close.id = 'detached-close';
      close.addEventListener('click', () => child.close());
      const canvas = doc.createElement('main'); canvas.id = 'drawing';
      doc.body.append(heading, help, close, canvas);
      detached = child;
      child.addEventListener('pagehide', () => { if (detached === child) closed(); }, {once:true});
      bindMessage(entry, 'detached.show');
      bindMessage(status, 'detached.opened');
      update();
      child.focus();
    } catch {
      child.close();
      closed();
      bindMessage(status, 'detached.blocked');
    }
  });
  window.addEventListener('pagehide', () => { observer.disconnect(); if (detached && !detached.closed) detached.close(); });
}
