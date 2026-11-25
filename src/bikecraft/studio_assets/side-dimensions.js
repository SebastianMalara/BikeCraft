import { CoreClient, CoreUnavailableError } from "./core-client.js";
import { directText } from "./direct-edit-messages.js";
import { number, text } from "./i18n.js";
import { dimensionField } from "./compact-part-card.js";

const ns = "http://www.w3.org/2000/svg";
const modelFor = (result, id) =>
  id?.startsWith("node:") ? result?.drawing_nodes[id.slice(5)]?.side : result?.editable_parts[id]?.side;
const name = (id) =>
  id.startsWith("node:")
    ? directText("nodeDatum")
    : id.startsWith("extra_tube_")
      ? id.slice(11)
      : text("shop.memberLabels." + id);
export function bindSideDimensions({ drawing, current, apply, resources }) {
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
  }
  function position() {
    if (!scene || box.hidden) return;
    const svg = drawing.querySelector("svg"),
      matrix = svg?.getScreenCTM();
    if (!matrix) return;
    const model = modelFor(scene, selection.member);
    if (!model) return close();
    box.classList.toggle(
      "tube-labelled",
      !selection.node && Boolean(document.querySelector("#drawing-tube-card.pinned:not([hidden])")),
    );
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
    const area = drawing.getBoundingClientRect();
    const left = Math.max(3, area.left),
      top = Math.max(3, area.top);
    const right = Math.min(innerWidth - 3, area.right),
      bottom = Math.min(innerHeight - 3, area.bottom);
    box.style.visibility = right - left < 70 || bottom - top < 25 ? "hidden" : "visible";
    const w = box.offsetWidth,
      h = box.offsetHeight;
    const clamp = (v, min, max) => Math.max(min, Math.min(max, v));
    const middle = [(ax + bx) / 2, (ay + by) / 2];
    const card = document
      .querySelector("#drawing-tube-card.pinned:not([hidden])")
      ?.getBoundingClientRect();
    const places = [
      [middle[0] - w / 2, middle[1] - h - 4],
      [middle[0] - w / 2, middle[1] + 4],
      [middle[0] - w - 10, middle[1] - h / 2],
      [middle[0] + 10, middle[1] - h / 2],
      [left, top],
      [right - w, bottom - h],
      [left, bottom - h],
      [right - w, top],
    ];
    const obstacles = [
      card,
      ...[a, b].map((p) => ({ left: p.x - 6, right: p.x + 6, top: p.y - 6, bottom: p.y + 6 })),
    ].filter(Boolean);
    const score = ([x, y]) =>
      obstacles.reduce(
        (sum, r) =>
          sum +
          Math.max(0, Math.min(x + w, r.right) - Math.max(x, r.left)) *
            Math.max(0, Math.min(y + h, r.bottom) - Math.max(y, r.top)),
        0,
      );
    const [x, y] = places
      .map(([x, y]) => [clamp(x, left, right - w), clamp(y, top, bottom - h)])
      .sort((p, q) => score(p) - score(q))[0];
    box.style.left = x + "px";
    box.style.top = y + "px";
  }
  function show(result, member, node, focus = false, settled = false) {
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
    observer = new MutationObserver(position);
    observer.observe(svg, { attributes: true, attributeFilter: ["viewBox"] });
    const part = modelFor(result, member);
    title.replaceChildren();
    fields.replaceChildren();
    context.replaceChildren();
    box.hidden = false;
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
    box.setAttribute("aria-label", directText("partDimensions") + " · " + name(member));
    for (const key of ["length", "angle"]) {
      if (!Number.isFinite(part[key])) continue;
      const label = directText(key === "length" ? "chord" : "sideAngle");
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
          if (ok) show(current(), member, node, true, true);
          return ok;
        },
      });
      fields.append(field);
    }
    showContext(part);
    context.hidden = settled;
    position();
    if (focus) fields.querySelector("button")?.focus({ preventScroll: true });
  }
  function resume() {
    if (context.hidden && selection) {
      context.hidden = false;
      position();
    }
  }
  box.addEventListener("pointerdown", resume);
  box.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") resume();
  });
  function showContext(part) {
    context.replaceChildren();
    if (!part) return;
    for (const item of part.context) {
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
    show(current(), e.detail.id, null, false, e.detail.settled);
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
      source = node;
      forNode(current(), node.dataset.drag, true);
    }
  });
  document.addEventListener("bikecraft:preview", close);
  document.addEventListener(
    "pointerdown",
    (e) => {
      if (!box.contains(e.target) && !e.target.closest("#drawing-tube-card,[data-drag]")) close();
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
  window.addEventListener("resize", position);
  document.addEventListener("scroll", position, true);
  new ResizeObserver(position).observe(box);
  return { close, previewValue };
}
