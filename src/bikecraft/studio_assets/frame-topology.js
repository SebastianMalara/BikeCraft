import {directText} from "./direct-edit-messages.js";
import {bindMessage, localizedOption, plural, text} from "./i18n.js";

const hosts = ["seat_tube", "down_tube", "head_tube", "top_tube", "rear_axle", "bb_shell", "rear_chain_left", "rear_chain_drive", "rear_seat_left", "rear_seat_drive"];

export function isTubeOmitted(project, tube) {
  const topology = (project.frame ?? project).geometry?.topology;
  return (tube === "top_tube" && Boolean(topology?.omit_top_tube))
    || (tube === "down_tube" && Boolean(topology?.omit_down_tube));
}

export function bindFrameTopology({entry, dialog, current, rearHostAvailable, apply, reveal}) {
  const form = dialog.querySelector("form");
  const omit = form.elements.omit;
  const omitDown = form.elements.omit_down;
  const downDatum = dialog.querySelector("#topology-down-datum");
  const rows = dialog.querySelector("#topology-members");
  const joints = dialog.querySelector("#topology-joints");
  const addJoint = dialog.querySelector("#add-topology-joint");
  const add = dialog.querySelector("#add-extra-tube");
  const save = dialog.querySelector("#apply-topology");
  const cancel = dialog.querySelector("#cancel-topology");
  const error = dialog.querySelector("#topology-error");
  let ready = false;
  let busy = false;

  function showError(message = "") {
    error.textContent = message;
    error.hidden = !message;
  }

  function label(id, input) {
    const field = document.createElement("label");
    bindMessage(field, id);
    field.append(input);
    return field;
  }

  function number(name, value, minimum, maximum) {
    const input = document.createElement("input");
    Object.assign(input, {name, type: "number", step: "any", min: minimum, max: maximum, value, required: true});
    return input;
  }

  function endpoint(row, key, anchor, title) {
    const field = document.createElement("select");
    field.name = key + "_tube";
    field.dataset.initialHost = anchor.tube;
    field.addEventListener("change", update);
    const position = number(key + "_fraction", Number((anchor.fraction * 100).toFixed(10)), 0, 100);
    position.dataset.originalFraction = anchor.fraction;
    position.defaultValue = position.value;
    row.append(label(title, field), label(key === "start" ? "topology.startPosition" : "topology.endPosition", position));
  }

  function update() {
    downDatum.hidden = !omitDown.checked;
    entry.disabled = !ready;
    form.querySelector("fieldset").disabled = busy || !ready;
    save.disabled = busy || !ready;
    cancel.disabled = busy;
    add.disabled = rows.childElementCount >= 32;
    addJoint.disabled = joints.childElementCount >= 32;
    const members = [...rows.children].map(row => row.dataset.extraTubeId);
    for (const row of joints.children) {
      const field = row.querySelector('[name="reference"]');
      const selected = field.value || field.dataset.initialReference || "bb";
      field.replaceChildren();
      for (const [id, key] of [["bb", "shop.pointLabels.bb_center"], ["head_bottom", "shop.pointLabels.head_lower"],
        ["head_top", "shop.pointLabels.head_upper"], ["seat_top", "shop.pointLabels.seat_top"],
        ["rear_axle", "shop.pointLabels.rear_axle"]]) field.add(localizedOption(key,id));
      for (const host of [...hosts.filter(host => host !== "rear_axle"), ...members]) {
        const rear = host.startsWith("rear_chain_") || host.startsWith("rear_seat_");
        const value = "member:" + host;
        const option = rear && host !== "rear_chain_left"
          ? localizedOption("topology.rearStayHost", value, {member:text("rear.part." + host.slice(5))})
          : hosts.includes(host)
            ? localizedOption(host === "bb_shell" ? "topology.bbShellAxis" : host === "rear_chain_left" ? "topology.rearChainHost" : "tube.role." + host, value)
            : localizedOption("topology.tube", value, {id:host});
        option.disabled = (host === "top_tube" && omit.checked) || (host === "down_tube" && omitDown.checked) || (rear && !rearHostAvailable(host));
        field.add(option);
      }
      if (![...field.options].some(option => option.value === selected)) {
        const option=localizedOption("topology.missingHost", selected, {id:selected}); option.disabled=true; field.add(option);
      }
      field.value=selected; delete field.dataset.initialReference;
      const hosted=selected.startsWith("member:");
      for (const input of row.querySelectorAll('[data-joint-coordinate]')) {input.disabled=hosted; input.closest("label").hidden=hosted;}
      const fraction=row.querySelector('[name="joint_fraction"]'); fraction.disabled=!hosted; fraction.closest("label").hidden=!hosted;
    }
    for (const field of rows.querySelectorAll('select[name$="_tube"]')) {
      const selected = field.value || field.dataset.initialHost;
      const ownId = field.closest(".tube-row").dataset.extraTubeId;
      field.replaceChildren();
      for (const host of hosts) {
        const rear = host.startsWith("rear_chain_") || host.startsWith("rear_seat_");
        const option = rear && host !== "rear_chain_left" ? localizedOption("topology.rearStayHost", host, {member:text("rear.part." + host.slice(5))}) : localizedOption(host === "rear_axle" ? "annotation.datum.rear_axle" : host === "bb_shell" ? "topology.bbShellAxis" : host === "rear_chain_left" ? "topology.rearChainHost" : "tube.role." + host, host);
        option.disabled = (host === "top_tube" && omit.checked) || (host === "down_tube" && omitDown.checked) || (rear && !rearHostAvailable(host));
        field.add(option);
      }
      for (const id of members) {
        if (id !== ownId) field.add(localizedOption("topology.tube", id, {id}));
      }
      for (const row of joints.children) {
        const id = row.dataset.jointId;
        field.add(localizedOption("topology.jointChoice", "joint:" + id, {id}));
      }
      if (selected && ![...field.options].some(option => option.value === selected)) {
        const option = localizedOption("topology.missingHost", selected, {id:selected});
        option.disabled = true;
        field.add(option);
      }
      field.value = selected;
      delete field.dataset.initialHost;
      const position = field.closest(".input-grid").querySelector(`[name="${field.name.replace('_tube', '_fraction')}"]`);
      const isJoint = field.value.startsWith("joint:");
      position.disabled = isJoint;
      position.closest("label").hidden = isJoint;
    }
  }

  function appendJoint(joint) {
    const row = document.createElement("fieldset");
    row.className = "tube-row";
    row.dataset.jointId = joint.id;
    const title = document.createElement("legend");
    bindMessage(title, "topology.jointChoice", {id:joint.id});
    const fields = document.createElement("div");
    fields.className = "input-grid tube-edit-grid";
    const reference = document.createElement("select");
    reference.name = "reference";
    reference.dataset.initialReference = joint.host ? "member:" + joint.host.tube : (joint.reference ?? "bb");
    reference.addEventListener("change", update);
    fields.append(label("topology.jointReference", reference));
    for (const [index, axis] of ["X", "Y", "Z"].entries()) {
      const input=number(axis, joint.position_mm?.[index] ?? 0, -10000, 10000);
      input.dataset.jointCoordinate="true";
      fields.append(label("topology.joint" + axis, input));
    }
    const fraction=number("joint_fraction", Number(((joint.host?.fraction ?? .5)*100).toFixed(10)), 0, 100);
    fraction.dataset.originalFraction=joint.host?.fraction ?? .5; fraction.defaultValue=fraction.value;
    fields.append(label("topology.jointHostPosition", fraction));
    const remove = document.createElement("button");
    remove.type = "button";
    bindMessage(remove, "topology.removeJoint", {id:joint.id});
    remove.addEventListener("click", () => { row.remove(); showError(); update(); addJoint.focus(); });
    row.append(title, fields, remove);
    joints.append(row);
  }

  function append(tube) {
    const row = document.createElement("fieldset");
    row.className = "tube-row";
    row.dataset.extraTubeId = tube.id;
    const title = document.createElement("legend");
    bindMessage(title, "topology.tube", {id:tube.id});
    const fields = document.createElement("div");
    fields.className = "input-grid tube-edit-grid";
    endpoint(fields, "start", tube.start, "topology.startAnchor");
    endpoint(fields, "end", tube.end, "topology.endAnchor");
    fields.append(label("tube.diameter", number("diameter_mm", tube.diameter_mm, 6, 90)),
      label("tube.wall", number("wall_mm", tube.wall_mm, 0.2, 5)));
    const remove = document.createElement("button");
    if(tube.material) {
      const material=document.createElement("select");
      material.name="material";
      for (const value of ["steel","aluminium","titanium"]) material.add(new Option(directText(value),value));
      material.value=tube.material;
      fields.append(label("mass.material",material));
    }
    remove.type = "button";
    bindMessage(remove, "topology.remove", {id:tube.id});
    remove.addEventListener("click", () => {
      row.remove();
      showError();
      update();
      add.focus();
    });
    row.append(title, fields, remove);
    rows.append(row);
    return row;
  }

  function open(id) {
    if (!ready || dialog.open) return;
    const topology = current();
    omit.checked = Boolean(topology?.omit_top_tube);
    omitDown.checked = Boolean(topology?.omit_down_tube);
    rows.replaceChildren();
    joints.replaceChildren();
    for (const joint of topology?.joints ?? []) appendJoint(joint);
    for (const tube of topology?.extra_tubes ?? []) append(tube);
    showError();
    update();
    reveal();
    dialog.showModal();
    const selected = [...rows.children].find(row => row.dataset.extraTubeId === id);
    (selected?.querySelector("select") ?? omit).focus();
  }

  function close() {
    dialog.close();
    entry.focus();
  }

  function read(row) {
    const get = name => row.querySelector(`[name="${name}"]`);
    const anchor = key => {
      const position = get(key + "_fraction");
      if (get(key + "_tube").value.startsWith("joint:")) return {tube:get(key + "_tube").value, fraction:0};
      const fraction = position.value === position.defaultValue
        ? Number(position.dataset.originalFraction) : position.valueAsNumber / 100;
      return {tube: get(key + "_tube").value, fraction};
    };
    return {
      ...(get("material") && {material:get("material").value}),
      id: row.dataset.extraTubeId, start: anchor("start"), end: anchor("end"),
      diameter_mm: get("diameter_mm").valueAsNumber, wall_mm: get("wall_mm").valueAsNumber,
    };
  }

  add.addEventListener("click", () => {
    const used = new Set([...rows.children].map(row => row.dataset.extraTubeId));
    for (const field of rows.querySelectorAll("select")) used.add(field.value);
    let index = 1;
    while (used.has("aggiuntivo-" + index)) index++;
    const id = "aggiuntivo-" + index;
    const row = append({id, start: {tube: "seat_tube", fraction: 0.48},
      end: {tube: omitDown.checked ? "head_tube" : "down_tube", fraction: 0.72}, diameter_mm: 28.6, wall_mm: 1});
    update();
    row.querySelector("select").focus();
  });
  addJoint.addEventListener("click", () => {
    const used = new Set([...joints.children].map(row => row.dataset.jointId));
    let index = 1;
    while (used.has("nodo-" + index)) index++;
    appendJoint({id:"nodo-" + index, position_mm:[0, 0, 0]});
    update();
    joints.lastElementChild.querySelector("input").focus();
  });
  form.addEventListener("input", () => showError());
  omit.addEventListener("change", update);
  omitDown.addEventListener("change", update);
  entry.addEventListener("click", () => open());
  cancel.addEventListener("click", close);
  dialog.addEventListener("cancel", event => {
    event.preventDefault();
    if (!busy) close();
  });

  form.addEventListener("submit", async event => {
    event.preventDefault();
    const extra_tubes = [...rows.children].map(read);
    const nominalJoints = [...joints.children].map(row => {
      const reference = row.querySelector('[name="reference"]').value;
      if (reference.startsWith("member:")) {
        const fraction=row.querySelector('[name="joint_fraction"]');
        return {id:row.dataset.jointId, host:{tube:reference.slice(7), fraction:fraction.value===fraction.defaultValue ? Number(fraction.dataset.originalFraction) : fraction.valueAsNumber/100}};
      }
      return {id:row.dataset.jointId, position_mm:[...row.querySelectorAll('[data-joint-coordinate]')].map(input => input.valueAsNumber),
        ...(reference !== "bb" && {reference})};
    });
    for (const row of joints.children) {
      const field=row.querySelector('[name="reference"]');
      if (field.selectedOptions[0]?.disabled) {showError(text("topology.reassignHost"));field.focus();return;}
    }
    for (const [index, tube] of extra_tubes.entries()) {
      const fields = [...rows.children[index].querySelectorAll("select")];
      const unavailable = fields.find(field => field.selectedOptions[0]?.disabled);
      if (unavailable || tube.start.tube === tube.end.tube) {
        showError(text(unavailable && !hosts.includes(unavailable.value)
          ? "topology.reassignHost" : "topology.invalidHosts"));
        (unavailable ?? fields[0]).focus();
        return;
      }
      if (2 * tube.wall_mm >= tube.diameter_mm) {
        showError(text("topology.invalidWall"));
        rows.children[index].querySelector('[name="wall_mm"]').focus();
        return;
      }
    }
    busy = true;
    showError();
    update();
    const stepThrough = omitDown.checked ? null : current()?.step_through;
    await apply(omit.checked || omitDown.checked || extra_tubes.length || nominalJoints.length || stepThrough ? {...(stepThrough && {step_through:stepThrough}), omit_top_tube: omit.checked, ...(omitDown.checked && {omit_down_tube:true}), extra_tubes, ...(nominalJoints.length && {joints:nominalJoints})} : null,
      close, failure => {
        showError(failure.message);
        error.focus();
      });
    busy = false;
    update();
  });

  return {
    open,
    setReady(value) { ready = value; update(); },
    sync(topology) {
      const summary = document.getElementById("topology-summary");
      const count = topology?.extra_tubes?.length ?? 0;
      bindMessage(summary, "topology.summary", () => ({
        state:text(topology?.omit_top_tube ? "topology.omitted" : "topology.present") +
          (topology?.omit_down_tube ? " · " + text("topology.downOmitted") : ""),
        count:plural("topology.extra", count),
      }));
    },
  };
}
