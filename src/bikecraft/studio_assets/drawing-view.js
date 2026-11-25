const display = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 3});
const zoomStep = 1.25;

export function bindDrawingView(board, tools) {
  const $ = id => tools.querySelector("#drawing-" + id);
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
  let ready = false;
  let panMode = false;
  let pointer;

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

  function zoom(factor, point) {
    if (!ready) return;
    const current = state();
    const low = Math.min(current.scale,current.fit/4);
    const high = Math.max(current.scale,current.fit*16);
    const scale = Math.max(low, Math.min(high,current.scale*factor));
    const anchor = point ?? {x:current.cx,y:current.cy};
    const ratio = current.scale/scale;
    setCamera({...current, scale,
      cx:anchor.x+(current.cx-anchor.x)*ratio, cy:anchor.y+(current.cy-anchor.y)*ratio});
  }

  function endPan() {
    if (!pointer) return;
    const id = pointer.id;
    pointer = undefined;
    if (board.hasPointerCapture(id)) board.releasePointerCapture(id);
  }

  function setPan(active) {
    panMode = active;
    panButton.setAttribute("aria-pressed", String(active));
    board.toggleAttribute("data-pan-mode", active);
    panIndicator.hidden = !active;
    if (!active) endPan();
  }

  zoomIn.addEventListener("click", () => zoom(zoomStep));
  zoomOut.addEventListener("click", () => zoom(1/zoomStep));
  fitButton.addEventListener("click", fit);
  panButton.addEventListener("click", () => setPan(!panMode));
  lockButton.addEventListener("click", () => {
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
    if (!ready || !event.altKey || event.ctrlKey || !event.deltaY || pointer) return;
    const transform = svg.getScreenCTM();
    if (!transform) return;
    event.preventDefault();
    const point = new DOMPoint(event.clientX,event.clientY).matrixTransform(transform.inverse());
    zoom(event.deltaY < 0 ? zoomStep : 1/zoomStep, point);
  }, {passive:false});
  board.addEventListener("keydown", event => {
    if (!ready || event.target !== board || event.altKey || event.ctrlKey || event.metaKey) return;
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
  board.addEventListener("pointerdown", event => {
    if (!ready || !panMode || event.button !== 0 || pointer) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    board.focus({preventScroll:true});
    pointer = {id:event.pointerId, x:event.clientX, y:event.clientY, camera:state()};
    board.setPointerCapture(event.pointerId);
  }, true);
  board.addEventListener("pointermove", event => {
    if (pointer?.id !== event.pointerId) return;
    const camera = pointer.camera;
    setCamera({...camera, cx:camera.cx-(event.clientX-pointer.x)/camera.scale,
      cy:camera.cy-(event.clientY-pointer.y)/camera.scale});
  });
  board.addEventListener("lostpointercapture", event => {
    if (pointer?.id === event.pointerId) pointer = undefined;
  });
  board.addEventListener("click", event => {
    if (panMode) event.stopImmediatePropagation();
  }, true);
  new ResizeObserver(apply).observe(board);

  return {
    render(nextView, reset) {
      svg = board.querySelector("svg");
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
