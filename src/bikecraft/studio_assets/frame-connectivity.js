import {bindMessage, text} from "./i18n.js";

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
  const memberLabel = id => {
    const label = document.createElement("span");
    if (labels[id]) bindMessage(label, labels[id]);
    else label.textContent = id.replace(/^extra_tube_/, "");
    return label;
  };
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
  return {
    sync(graph, stale) {
      content.hidden = !graph || stale;
      bindMessage(status, stale ? "special.stale" : graph ? "" : label("unavailable"));
    },
    render(graph) {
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
