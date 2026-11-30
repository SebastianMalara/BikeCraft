import {bindDrawingView} from "./drawing-view.js";
import {bindMessage, text} from './i18n.js';

// Keep generated drawing primitives and local fragment references only.
// The detached view never needs scripts, CSS, remote images or interactive SVG.
export function cloneSafeSvg(svg) {
  const copy = svg.cloneNode(true);
  const allowed = new Set(['svg','title','desc','defs','pattern','path','rect','g','circle',
    'polyline','text','line','polygon','ellipse','filter','fecolormatrix','lineargradient',
    'radialgradient','stop','clippath','mask','marker','tspan','use']);
  for (const node of [...copy.querySelectorAll('*')]) {
    if (node.namespaceURI !== 'http://www.w3.org/2000/svg' ||
        !allowed.has(node.localName.toLowerCase()) || node.matches('[data-drag], [data-headset-target]')) node.remove();
  }
  for (const node of [copy, ...copy.querySelectorAll('*')]) {
    for (const attr of [...node.attributes]) {
      const value = attr.value;
      const url = /url\s*\(/i.test(value);
      if (/^on/i.test(attr.name) || ['tabindex','style','src','srcset'].includes(attr.name.toLowerCase()) ||
          (attr.localName.toLowerCase() === 'base') ||
          value.includes('\\') ||
          (attr.localName.toLowerCase() === 'href' && !/^#[A-Za-z_][\w:.-]*$/.test(value)) ||
          (url && !/^url\(\s*#[A-Za-z_][\w:.-]*\s*\)$/i.test(value))) node.removeAttributeNode(attr);
    }
  }
  return copy;
}

// Each Studio window holds only its own direct window reference: no shared
// channel, storage, project serialization, or background network service.
export function bindDetachedDrawing({entry, status, drawing, paint}) {
  let detached = null;
  let scheduled = false;
  let camera;
  let sourceBox;

  function closed() {
    camera?.disconnect();
    camera = undefined;
    sourceBox = undefined;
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
      for (const hint of detached.document.querySelectorAll('.drawing-gestures [data-l10n]'))
        hint.textContent = text(hint.dataset.l10n);
      target.dataset.projection = drawing.dataset.projection || '';
      const svg = drawing.querySelector('svg');
      if (!svg) { target.replaceChildren(); return; }
      const copy = cloneSafeSvg(svg);
      paint?.(copy);
      target.replaceChildren(copy);
      const box = copy.getAttribute('viewBox');
      camera.render(target.dataset.projection, sourceBox !== box);
      sourceBox = box;
    } catch {
      // A navigated window may no longer be same-origin. Never send it data.
      closed();
    }
  }
  function schedule() {
    if (detached && !scheduled) { scheduled = true; requestAnimationFrame(update); }
  }
  const observer = new MutationObserver(schedule);
  function observe() { observer.observe(drawing, {subtree:true, childList:true, attributes:true, characterData:true}); }
  observe();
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
      const link = doc.createElement('link'); link.rel = 'stylesheet'; link.href = new URL('studio.css', import.meta.url).href;
      doc.head.append(meta, link);
      doc.body.className = 'detached-drawing';
      const heading = doc.createElement('h1'); heading.id = 'detached-heading';
      const help = doc.createElement('p'); help.id = 'detached-help';
      const close = doc.createElement('button'); close.type = 'button'; close.id = 'detached-close';
      close.addEventListener('click', () => child.close());
      const canvas = doc.createElement('main'); canvas.id = 'drawing';
      const gestures = doc.importNode(document.getElementById('drawing-gestures'), true);
      canvas.tabIndex = 0;
      canvas.setAttribute('aria-describedby', gestures.id);
      doc.body.append(heading, help, close, gestures, canvas);
      camera = bindDrawingView(canvas);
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
  window.addEventListener('pagehide', () => {
    observer.disconnect();
    scheduled = false;
    const previous = detached;
    if (previous) closed();
    if (previous && !previous.closed) previous.close();
  });
  window.addEventListener('pageshow', () => { observe(); });
}
