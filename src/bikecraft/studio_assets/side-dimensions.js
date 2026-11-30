import { CoreClient, CoreUnavailableError } from "./core-client.js";
import { directText } from "./direct-edit-messages.js";
import { number, text } from "./i18n.js";
import { dimensionField } from "./compact-part-card.js";
import { standardDimensionEdit } from "./standard-dimensions.js";
import { overlayPartIds } from "./drawing-overlays.js";

const ns = "http://www.w3.org/2000/svg";
const modelFor = (result, id) =>
  id?.startsWith("node:") ? result?.drawing_nodes[id.slice(5)]?.side : result?.editable_parts[id]?.side;
const name = (id) =>
  id.startsWith("node:")
    ? directText("nodeDatum")
    : id.startsWith("extra_tube_")
      ? id.slice(11)
      : text("shop.memberLabels." + id);
export function bindSideDimensions({ drawing, current, apply, resources, overlays, dismissCard }) {
  const box = document.createElement("aside");
  box.id = "drawing-side-dimensions";
  box.hidden = true;
  const title = document.createElement("div"),
    fields = document.createElement("div"),
    context = document.createElement("div");
  title.className = "dimension-member";
  context.className = "relative-dimensions";
  box.append(title, fields, context);
  document.body.append(box);
  let selection,
    scene,
    line,
    observer,
    source,
    dragging = false;
  overlays.watch(box,"context",()=>overlayPartIds(selection?.member,selection?.node,scene),()=>{
    const rect=source?.isConnected && source.getBoundingClientRect();
    return rect ? {x:rect.x+rect.width/2,y:rect.y+rect.height/2} : null;
  });
  const compact = member => {
    const card=document.querySelector("#drawing-tube-card.pinned:not([hidden])");
    return card?.dataset.member===member ? card : null;
  };
  let timer,
    revision = 0,
    running = false,
    wanted,
    ghost;
  // Read-only gesture previews must not supersede a document transaction.
  let worker,
    started,
    ticket = 0;
  async function trial(member, dimension, value, node, document) {
    if (!started) {
      worker = new CoreClient(() => {
        started = null;
      });
      const { core, core_resources_sha256, core_resources_json } = resources();
      started = worker
        .start(++ticket, { core, core_resources_sha256, core_resources_json })
        .catch((e) => {
          started = null;
          throw e;
        });
    }
    await started;
    try {
      return await worker.request(++ticket, {
        operation: "studio.side_dimension",
        view: "side",
        payload: { member, dimension, value, node, document },
      });
    } catch (e) {
      if (e instanceof CoreUnavailableError) started = null;
      throw e;
    }
  }
  function clearTrial() {
    clearTimeout(timer);
    revision++;
    wanted = null;
    ghost?.remove();
    ghost = null;
  }
  async function runTrial() {
    if (running || !wanted) return;
    running = true;
    const { member, key, value, node, doc, version } = wanted;
    wanted = null;
    try {
      const result = await trial(member, key, value, node, doc);
      if (version !== revision || current().document !== doc) return;
      const model = modelFor(result, member);
      if (!model) return;
      ghost?.remove();
      ghost = document.createElementNS(ns, "polyline");
      ghost.classList.add("dimension-preview");
      ghost.setAttribute("points", model.points.map((p) => p.join(",")).join(" "));
      drawing.querySelector("svg").append(ghost);
      showContext(model);
    } catch {
      if (version === revision) {
        ghost?.remove();
        showContext(modelFor(scene, member));
      }
    } finally {
      running = false;
      if (wanted) runTrial();
    }
  }
  function previewValue(member, key, value, node, doc) {
    if (value == null) {
      clearTrial();
      if (scene && selection) showContext(modelFor(scene, selection.member));
      return;
    }
    clearTimeout(timer);
    wanted = { member, key, value, node, doc, version: ++revision };
    timer = setTimeout(runTrial, 36);
  }
  function close() {
    clearTrial();
    observer?.disconnect();
    line?.remove();
    box.hidden = true;
    selection = scene = source = line = null;
    overlays.update();
  }
  function positionWitness() {
    if (!scene || !line) return;
    const svg = drawing.querySelector("svg"),
      matrix = svg?.getScreenCTM();
    if (!matrix) return;
    const model = modelFor(scene, selection.member);
    if (!model) return close();
    const [a, b] = model.points.map((p) => new DOMPoint(...p).matrixTransform(matrix));
    const dx = b.x - a.x,
      dy = b.y - a.y,
      len = Math.hypot(dx, dy);
    const offset = len > 1 ? [(dy / len) * 20, (-dx / len) * 20] : [0, -20];
    const [ax, ay] = [a.x + offset[0], a.y + offset[1]],
      [bx, by] = [b.x + offset[0], b.y + offset[1]];
    const inv = matrix.inverse();
    line.setAttribute(
      "points",
      [
        [a.x, a.y],
        [ax, ay],
        [bx, by],
        [b.x, b.y],
      ]
        .map((p) => {
          const v = new DOMPoint(...p).matrixTransform(inv);
          return v.x + "," + v.y;
        })
        .join(" "),
    );
  }
  function show(result, member, node, focus = false) {
    if (drawing.dataset.projection !== "side" || !modelFor(result, member)) return close();
    if (!source?.isConnected) {
      source = node
        ? drawing.querySelector('[data-drag="' + CSS.escape(node) + '"]')
        : [
            ...drawing.querySelectorAll(
              "[data-tube],[data-extra-tube],[data-rear-part],[data-proxy-stay]",
            ),
          ].find(
            (el) =>
              el.dataset.tube === member ||
              "extra_tube_" + el.dataset.extraTube === member ||
              el.dataset.proxyStay === member ||
              el.dataset.rearPart === member.replace("stay_", "_"),
          );
    }
    scene = result;
    selection = { member, node };
    observer?.disconnect();
    line?.remove();
    const svg = drawing.querySelector("svg");
    line = document.createElementNS(ns, "polyline");
    line.classList.add("dimension-witness");
    svg.append(line);
    observer = new MutationObserver(positionWitness);
    observer.observe(svg, { attributes: true, attributeFilter: ["viewBox"] });
    const part = modelFor(result, member);
    title.replaceChildren();
    fields.replaceChildren();
    context.replaceChildren();
    const card=compact(member);
    box.classList.toggle("tube-labelled",Boolean(card));
    const nodeName = node && source?.getAttribute("aria-label")?.split(" · ")[0];
    const members = node
      ? Object.keys(result.editable_parts).filter(
          (id) => result.editable_parts[id].side && result.editable_parts[id].nodes.includes(node),
        )
      : [];
    if (node && result.drawing_nodes[node]?.side) members.push("node:" + node);
    if (members.length > 1) {
      const select = document.createElement("select");
      select.setAttribute("aria-label", directText("memberAtJoint"));
      for (const id of members) select.add(new Option(name(id), id));
      select.value = member;
      select.onchange = () => show(result, select.value, node, true);
      title.append(select);
    } else title.textContent = name(member);
    if (nodeName) {
      const label = document.createElement("small");
      label.dataset.selectedDatum = node;
      label.textContent = nodeName;
      title.prepend(label);
    }
    box.setAttribute("aria-label", [directText("partDimensions"),nodeName,name(member)].filter(Boolean).join(" · "));
    for (const key of ["length", "angle"]) {
      if (!Number.isFinite(part[key]) || card?.querySelector('[data-dimension="'+key+'"]')) continue;
      const {id, label} = standardDimensionEdit(member, key, directText(key === "length" ? "chord" : "sideAngle"));
      const field = dimensionField({
        key,
        label,
        value: part[key],
        unit: key === "length" ? "mm" : "°",
        step: key === "length" ? 0.5 : 0.1,
        disabled: result.constraints.frame_locked || dragging,
        preview: (v) => previewValue(member, key, v, node, result.document),
        apply: async (v) => {
          const ok = await apply(member, key, v, node, result.document);
          if (ok) show(current(), member, node, true);
          return ok;
        },
      });
      if (id) {
        field.dataset.standardDimensionEdit = id;
        field.title = label;
      }
      fields.append(field);
    }
    showContext(part);
    positionWitness();
    if (focus) fields.querySelector("button")?.focus({ preventScroll: true });
  }
  function showContext(part) {
    context.replaceChildren();
    for (const item of part?.context ?? []) {
      if (item.key==="seatExtension" && selection.member==="seat_tube" && compact(selection.member)) continue;
      if (item.key==="seatStayDrop" && !dragging &&
          compact(selection.member)?.querySelector('[data-dimension="seat_stay_drop"]')) continue;
      const label = document.createElement("small");
      const value = number(item.value, 1) + (item.unit === "°" ? "°" : " mm");
      if (item.key === "jointAngle" && item.relative_to) {
        label.textContent = "∠ " + name(item.relative_to) + " " + value;
        label.setAttribute(
          "aria-label",
          directText(item.key) + " · " + name(item.relative_to) + " " + value,
        );
      } else {
        const caption = item.key === "seatStayDrop" ? text("geometry.field.seat_stay_drop") : directText(item.key);
        label.textContent = caption + " " + value;
        if (item.relative_to) label.textContent += " · " + name(item.relative_to);
      }
      context.append(label);
    }
    box.hidden=!fields.childElementCount && !context.childElementCount && !title.querySelector("select");
    overlays.layout();
  }
  function forNode(result, id, focus) {
    const parts = Object.entries(result.editable_parts).filter(
      ([, p]) => p.side && p.nodes.includes(id),
    );
    const preferred = parts.find(([m]) => m === selection?.member) ?? parts[0];
    if (preferred) show(result, preferred[0], id, focus);
    else show(result, "node:" + id, id, focus);
  }
  drawing.addEventListener("bikecraft:dimension-member", (e) => {
    source = e.detail.el;
    show(current(), e.detail.id);
  });
  drawing.addEventListener("bikecraft:dimension-node", (e) => {
    const { result, id, stage } = e.detail;
    dragging = stage === "move";
    if (stage === "finish") {
      close();
      return;
    }
    source = drawing.querySelector('[data-drag="' + CSS.escape(id) + '"]');
    forNode(result, id, stage === "keyboard");
  });
  drawing.addEventListener("keydown", (e) => {
    const node = e.target.closest("[data-drag]");
    if (node && node.dataset.drag !== "seat_stay_joint" && !node.dataset.drag.startsWith("component/") && [" ", "Enter"].includes(e.key)) {
      e.preventDefault();
      dismissCard();
      source = node;
      forNode(current(), node.dataset.drag, true);
    }
  });
  document.addEventListener("bikecraft:preview", close);
  document.addEventListener(
    "pointerdown",
    (e) => {
      const movingView = drawing.contains(e.target) &&
        (e.altKey || e.pointerType==="touch" || drawing.hasAttribute("data-pan-mode"));
      if (!movingView && !box.contains(e.target) &&
          !e.target.closest("#drawing-tube-card,[data-drag],#drawing-view-tools")) close();
    },
    true,
  );
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && selection && !box.querySelector("input")) {
      const target = source;
      close();
      target?.focus({ preventScroll: true });
    }
  });
  new ResizeObserver(positionWitness).observe(drawing);
  return { close, previewValue };
}
