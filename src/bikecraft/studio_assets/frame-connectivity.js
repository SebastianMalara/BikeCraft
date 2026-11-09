import {bindMessage, number, text} from "./i18n.js";

const labels = {
  bb_shell:"shop.memberLabels.bb_shell", seat_tube:"shop.memberLabels.seat_tube",
  head_tube:"shop.memberLabels.head_tube", top_tube:"tube.role.top_tube", down_tube:"tube.role.down_tube",
  chain_left:"shop.memberLabels.chainstay_left", rear_chain_left:"shop.memberLabels.chainstay_left",
  chain_drive:"shop.memberLabels.chainstay_drive", rear_chain_drive:"shop.memberLabels.chainstay_drive",
  seat_left:"shop.memberLabels.seatstay_left", rear_seat_left:"shop.memberLabels.seatstay_left",
  seat_drive:"shop.memberLabels.seatstay_drive", rear_seat_drive:"shop.memberLabels.seatstay_drive",
  rear_chain_bridge:"rear.part.chain_bridge", rear_seat_bridge:"rear.part.seat_bridge",
  rear_dropout_left:"rear.part.dropout_left", rear_dropout_drive:"rear.part.dropout_drive",
  bb:"shop.pointLabels.bb_center", seat_top:"shop.pointLabels.seat_top",
  rear_axle:"annotation.datum.rear_axle",
  rear_dropout_reference_left:"shop.pointLabels.dropout_left_reference",
  rear_dropout_reference_drive:"shop.pointLabels.dropout_drive_reference",
};

const labelText = id => labels[id] ? text(labels[id]) : id.replace(/^extra_tube_/, "");

const memberLabel = id => {
  const label = document.createElement("span");
  if (labels[id]) bindMessage(label, labels[id]);
  else label.textContent = id.replace(/^extra_tube_/, "");
  return label;
};

// A report is valid only for the preview that initiated it, even on reopening
// an identical document. Abstract datum anchors never create graph edges.
export function bindFrameConnectivity({details, button, status, progress, result, heading, groups, anchors, envelopes, current, request, onError}) {
  let generation = 0, ready = false, pending = false, focusMoved = false;
  const syncButton = () => {
    button.disabled = !ready;
    button.setAttribute("aria-disabled", String(pending));
    button.setAttribute("aria-busy", String(pending));
    progress.hidden = !pending;
  };
  button.addEventListener("focusout", () => { if (pending) focusMoved = true; });
  const reset = () => {
    generation++;
    pending = false;
    result.hidden = true;
    bindMessage(status, null);
    bindMessage(button, "connectivity.run");
    syncButton();
  };
  details.addEventListener("toggle", () => { if (!details.open) reset(); });
  button.addEventListener("click", async () => {
    if (!ready || pending) return;
    const ticket = ++generation;
    const snapshot = JSON.stringify(current());
    focusMoved = document.activeElement !== button;
    pending = true;
    result.hidden = true;
    bindMessage(status, null);
    syncButton();
    try {
      const report = await request(JSON.parse(snapshot));
      if (ticket !== generation || snapshot !== JSON.stringify(current()) || !details.open) return;
      groups.replaceChildren();
      const members = new Map(report.members.map(member => [member.id, member]));
      for (const component of report.components) {
        const group = document.createElement("li");
        const list = document.createElement("ul");
        for (const id of component) {
          const item = document.createElement("li");
          item.append(memberLabel(id));
          if (members.get(id)?.basis.includes("proxy")) {
            const badge = document.createElement("span");
            badge.append(" ");
            const label = document.createElement("span");
            bindMessage(label, "connectivity.proxy");
            badge.append(label); item.append(badge);
          }
          list.append(item);
        }
        group.append(list); groups.append(group);
      }
      anchors.replaceChildren();
      for (const anchor of report.anchors.filter(item => item.host_kind === "abstract_datum")) {
        const item = document.createElement("li");
        item.append(memberLabel(anchor.member), " → ", memberLabel(anchor.host));
        anchors.append(item);
      }
      const ids = report.non_material_proxies.map(item => item.id).join(", ");
      envelopes.hidden = !ids;
      if (ids) bindMessage(envelopes, "connectivity.envelopes", {ids});
      bindMessage(status, null);
      result.hidden = false;
      if (!focusMoved && document.activeElement === button) heading.focus();
    } catch (error) {
      if (ticket !== generation || snapshot !== JSON.stringify(current()) || !details.open) return;
      onError(error);
      bindMessage(status, "connectivity.failed");
      bindMessage(button, "connectivity.retry");
    } finally {
      if (ticket === generation) { pending = false; syncButton(); }
    }
  });
  return {
    sync: reset,
    setReady(value) {
      if (ready && !value) { ready = value; reset(); }
      else { ready = value; syncButton(); }
    },
  };
}

export function bindStudyConnectivity(get, prefix) {
  const content = get("connectivity-content");
  const status = get("connectivity-state");
  const members = get("connectivity-members");
  const label = id => prefix + "." + id;
  // The resolved front frame sits in its own closed disclosure inside the
  // existing one; its open state survives recalculation.
  let front;
  const section = () => {
    if (front || prefix !== "tandem.connectivity") return front;
    const root = document.createElement("details");
    root.className = "study-front-frame";
    root.hidden = true;
    const summary = document.createElement("summary");
    bindMessage(summary, "tandem.front.title");
    const help = document.createElement("p");
    bindMessage(help, "tandem.front.help");
    const heading = id => {
      const node = document.createElement("h5");
      bindMessage(node, id);
      return node;
    };
    const lists = {members: document.createElement("ul"), connections: document.createElement("ul"),
      anchors: document.createElement("ul")};
    root.append(summary, help, heading("tandem.front.members"), lists.members,
      heading("tandem.front.connections"), lists.connections,
      heading("tandem.front.anchors"), lists.anchors);
    members.parentNode.append(root);
    front = {root, ...lists};
    return front;
  };
  const renderFront = graph => {
    const target = section();
    if (!target) return;
    const frame = graph?.front_frame;
    target.root.hidden = !frame;
    if (!frame) return;
    const item = (...parts) => {
      const row = document.createElement("li");
      row.append(...parts);
      return row;
    };
    const line = (id, values) => {
      const span = document.createElement("span");
      bindMessage(span, id, values);
      return span;
    };
    target.members.replaceChildren(...frame.members.map(member => item(memberLabel(member.id))));
    target.connections.replaceChildren(...frame.connections.map(link => item(line("tandem.front.link", () => ({
      a: labelText(link.a), b: labelText(link.b)})))));
    target.anchors.replaceChildren(...frame.anchors.map(anchor => item(line("tandem.front.anchor", () => ({
      member: labelText(anchor.member), host: labelText(anchor.host),
      percent: anchor.fraction == null ? "—" : number(anchor.fraction * 100, 1)})))));
  };
  return {
    sync(graph, stale) {
      content.hidden = !graph || stale;
      bindMessage(status, stale ? "special.stale" : graph ? "" : label("unavailable"));
    },
    render(graph) {
      renderFront(graph);
      members.replaceChildren(...Object.entries(graph?.members ?? {}).map(([member, anchors]) => {
        const row = document.createElement("div");
        const name = document.createElement("dt");
        const ends = document.createElement("dd");
        bindMessage(name, label(member));
        if (anchors.length === 1) bindMessage(ends, label(anchors[0]));
        else bindMessage(ends, "special.connectivity.endpoints", () => ({
          start: text(label(anchors[0])),
          end: text(label(anchors[1])),
        }));
        row.append(name, ends);
        return row;
      }));
    },
  };
}
