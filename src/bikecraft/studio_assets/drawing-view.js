const display = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 3});
const zoomStep = 1.25;

export function bindDrawingView(board, tools, cancelNodeDrag, onCamera) {
  const $ = id => tools?.querySelector("#drawing-" + id);
  const zoomIn = $("zoom-in");
  const zoomOut = $("zoom-out");
  const fitButton = $("fit");
  const panButton = $("pan");
  const lockButton = $("lock-scale");
  const indicator = $("lock-indicator");
  const panIndicator = $("pan-indicator");
  const scaleReadout = $("view-scale");
  const cameras = new Map();
  let base;
  let baseAttribute;
  let svg;
  let view;
  let lockedScale;
  let ready = !tools;
  let panMode = false;
  let pointer;
  let pressedId;
  let suppressClick = false;
  let pinch;
  let firstTouch;

  function fitting() {
    const {width, height} = svg.getBoundingClientRect();
    return {width, height, fit:Math.min(width/base[2], height/base[3]),
      cx:base[0]+base[2]/2, cy:base[1]+base[3]/2};
  }

  function state() {
    const fitted = fitting();
    const camera = cameras.get(view);
    return {...fitted, cx:camera?.cx ?? fitted.cx, cy:camera?.cy ?? fitted.cy,
      scale:lockedScale ?? fitted.fit*(camera?.factor ?? 1)};
  }

  function apply() {
    if (!svg || !base) return;
    const {width,height,fit,cx,cy,scale} = state();
    if (!width || !height) return;
    const custom = lockedScale !== undefined || cameras.has(view);
    const w = width/scale;
    const h = height/scale;
    svg.setAttribute("viewBox", custom ? [cx-w/2,cy-h/2,w,h].join(" ") : baseAttribute);
    onCamera?.(svg);
    if (!tools) return;
    const label = Math.round(scale/fit*100) + "% · " + display.format(scale) + " px/mm";
    if (scaleReadout.textContent !== label) scaleReadout.textContent = label;
    indicator.hidden = lockedScale === undefined;
    lockButton.setAttribute("aria-pressed", String(lockedScale !== undefined));
  }

  function setCamera({cx,cy,scale,fit}) {
    cameras.set(view, {cx,cy,factor:scale/fit});
    if (lockedScale !== undefined) lockedScale = scale;
    apply();
  }

  function fit() {
    cameras.delete(view);
    if (lockedScale !== undefined) lockedScale = fitting().fit;
    apply();
  }

  function zoom(factor, point, dx = 0, dy = 0) {
    if (!ready) return;
    const current = state();
    const low = Math.min(current.scale,current.fit/4);
    const high = Math.max(current.scale,current.fit*16);
    const scale = Math.max(low, Math.min(high,current.scale*factor));
    const anchor = point ?? {x:current.cx,y:current.cy};
    const ratio = current.scale/scale;
    setCamera({...current, scale,
      cx:anchor.x+(current.cx-anchor.x)*ratio-dx/scale, cy:anchor.y+(current.cy-anchor.y)*ratio-dy/scale});
  }

  function endPan() {
    if (!pointer) return;
    const id = pointer.id;
    pointer = undefined;
    board.removeAttribute("data-view-dragging");
    if (board.hasPointerCapture(id)) board.releasePointerCapture(id);
  }

  function setPan(active) {
    panMode = active;
    panButton?.setAttribute("aria-pressed", String(active));
    board.toggleAttribute("data-pan-mode", active);
    if (panIndicator) panIndicator.hidden = !active;
    if (!active) endPan();
  }

  zoomIn?.addEventListener("click", () => zoom(zoomStep));
  zoomOut?.addEventListener("click", () => zoom(1/zoomStep));
  fitButton?.addEventListener("click", fit);
  panButton?.addEventListener("click", () => setPan(!panMode));
  lockButton?.addEventListener("click", () => {
    const current = state();
    if (lockedScale === undefined) {
      lockedScale = current.scale;
      setCamera(current);
    } else {
      lockedScale = undefined;
      setCamera(current);
    }
  });

  board.addEventListener("wheel", event => {
    if (!event.altKey || event.ctrlKey || !event.deltaY) return;
    if (!ready && pressedId !== undefined) {
      cancelNodeDrag?.();
      suppressClick = true;
    }
    if (!ready || !svg) return;
    const transform = svg.getScreenCTM();
    if (!transform) return;
    event.preventDefault();
    const point = new DOMPoint(event.clientX,event.clientY).matrixTransform(transform.inverse());
    const pixels = event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? svg.clientHeight : 1);
    zoom(zoomStep ** (-Math.sign(pixels) * Math.min(1, Math.abs(pixels)/100)), point);
    if (pointer) Object.assign(pointer, {x:event.clientX, y:event.clientY, camera:state()});
  }, {passive:false});
  board.addEventListener("keydown", event => {
    if (!ready || !svg || event.target !== board || event.altKey || event.ctrlKey || event.metaKey) return;
    const directions = {ArrowLeft:[-1,0], ArrowRight:[1,0], ArrowUp:[0,-1], ArrowDown:[0,1]};
    const direction = directions[event.key];
    if (direction) {
      const current = state();
      setCamera({...current, cx:current.cx+direction[0]*40/current.scale, cy:current.cy+direction[1]*40/current.scale});
    } else if (event.key === "+" || event.key === "=") zoom(zoomStep);
    else if (event.key === "-") zoom(1/zoomStep);
    else if (event.key === "0") fit();
    else if (event.key === "Escape" && panMode) setPan(false);
    else return;
    event.preventDefault();
  });
  function beginPan(event) {
    suppressClick = true;
    board.setAttribute("data-view-dragging", "");
    event.preventDefault();
    event.stopImmediatePropagation();
    board.focus({preventScroll:true});
    pointer = {id:event.pointerId, x:event.clientX, y:event.clientY, camera:state()};
    board.setPointerCapture(event.pointerId);
  }
  board.addEventListener("pointerdown", event => {
    if (pointer || pinch) return;
    suppressClick = false;
    if (event.button === 0) pressedId = event.pointerId;
    if (ready && svg && (panMode || event.altKey) && event.button === 0) beginPan(event);
  }, true);
  board.addEventListener("pointermove", event => {
    if (!pointer && event.altKey && event.buttons === 1 && event.pointerId === pressedId) {
      cancelNodeDrag?.();
      if (ready && svg) beginPan(event);
    }
    if (pointer?.id !== event.pointerId) return;
    event.stopImmediatePropagation();
    const camera = pointer.camera;
    setCamera({...camera, cx:camera.cx-(event.clientX-pointer.x)/camera.scale,
      cy:camera.cy-(event.clientY-pointer.y)/camera.scale});
  }, true);
  for (const type of ["pointerup","pointercancel"]) {
    board.addEventListener(type, event => {
      if (event.pointerId === pressedId) pressedId = undefined;
    }, true);
  }
  board.addEventListener("pointerleave", event => {
    if (!board.hasPointerCapture(event.pointerId) && event.pointerId === pressedId) pressedId = undefined;
  });
  board.addEventListener("lostpointercapture", event => {
    if (pointer?.id === event.pointerId) endPan();
  });
  board.addEventListener("click", event => {
    if (panMode || (suppressClick && event.detail)) event.stopImmediatePropagation();
    suppressClick = false;
  }, true);
  // A single touch still scrolls or edits a node. Claim a pair only when both
  // contacts started on this drawing (possibly on different SVG elements).
  function touches(event, ids) {
    const pair = [...event.touches].filter(t => ids ? ids.includes(t.identifier)
      : board.contains(t.target) || (t.identifier === firstTouch?.identifier && t.target === firstTouch.target));
    if (pair.length !== 2) return;
    const [a,b] = pair;
    return {ids:[a.identifier,b.identifier], x:(a.clientX+b.clientX)/2, y:(a.clientY+b.clientY)/2,
      distance:Math.hypot(a.clientX-b.clientX, a.clientY-b.clientY)};
  }
  board.addEventListener("touchstart", event => {
    // A node preview replaces the SVG. Its original touch target can be
    // detached by the time the second finger lands on the same board.
    if (event.touches.length === 1) firstTouch = event.touches[0];
    const pair = touches(event);
    if (!pair?.distance || !svg) { pinch = undefined; return; }
    cancelNodeDrag?.();
    if (!ready) return;
    event.preventDefault();
    endPan();
    pinch = pair;
  }, {passive:false});
  board.addEventListener("touchmove", event => {
    if (!pinch) return;
    const pair = touches(event, pinch.ids);
    if (!pair?.distance) return;
    event.preventDefault();
    const anchor = new DOMPoint(pinch.x,pinch.y).matrixTransform(svg.getScreenCTM().inverse());
    zoom(pair.distance/pinch.distance, anchor, pair.x-pinch.x, pair.y-pinch.y);
    pinch = pair;
  }, {passive:false});
  for (const type of ["touchend","touchcancel"]) {
    board.addEventListener(type, event => {
      pinch = undefined;
      if (!event.touches.length) firstTouch = undefined;
    });
  }
  const observer = new ResizeObserver(apply);
  observer.observe(board);

  return {
    render(nextView, reset) {
      svg = board.matches("svg") ? board : board.querySelector("svg");
      if (!svg) return;
      baseAttribute = svg.getAttribute("viewBox");
      const box = svg.viewBox.baseVal;
      base = [box.x,box.y,box.width,box.height];
      if (reset) {
        cameras.clear();
        setPan(false);
      }
      view = nextView;
      apply();
    },
    disconnect() { observer.disconnect(); },
    placeOriginAt(screenPoint, scale) {
      setCamera({...state(),scale});
      const position = screenPoint.matrixTransform(svg.getScreenCTM().inverse());
      const camera = state();
      setCamera({...camera,cx:camera.cx-position.x,cy:camera.cy-position.y});
    },
    baseBox() { return base; },
    baseAttribute() { return baseAttribute; },
    setReady(value) {
      ready = value;
      for (const button of [zoomIn,zoomOut,fitButton,panButton,lockButton]) button.disabled = !ready;
      if (!ready) endPan();
    },
  };
}
