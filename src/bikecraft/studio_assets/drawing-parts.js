const partGroups = [
  ["Telaio", [
    ["Tubo orizzontale", '[data-tube="top_tube"]'],
    ["Tubo obliquo", '[data-tube="down_tube"]'],
    ["Piantone", '[data-tube="seat_tube"]'],
    ["Tubo sterzo", '[data-view-part="head_tube"]'],
    ["Scatola movimento", '[data-view-part="bb_shell"]'],
    ["Foderi alti", '[data-view-part="seat_stays"]'],
    ["Foderi bassi", '[data-view-part="chain_stays"]'],
    ["Fodero alto sinistro", '[data-rear-part="seat_left"]'],
    ["Fodero alto destro", '[data-rear-part="seat_drive"]'],
    ["Fodero basso sinistro", '[data-rear-part="chain_left"]'],
    ["Fodero basso destro", '[data-rear-part="chain_drive"]'],
    ["Forcellino sinistro", '[data-rear-part="dropout_left"]'],
    ["Forcellino destro", '[data-rear-part="dropout_drive"]'],
  ]],
  ["Ruote", [
    ["Ruota anteriore", '[data-wheel="wheel.front"]', "front"],
    ["Ruota posteriore", '[data-wheel="wheel.rear"]', "rear"],
  ]],
  ["Avantreno e seduta", [
    ["Forcella", '[data-component="fork"], [data-view-part="fork"]'],
    ["Serie sterzo", '[data-component="headset"]'],
    ["Attacco manubrio", '[data-component="stem"]'],
    ["Manubrio", '[data-component="handlebar"]'],
    ["Sella", '[data-seating="saddle"]'],
    ["Reggisella", '[data-seating="post"]'],
  ]],
  ["Trasmissione e freni", [
    ["Guarnitura", '[data-drivetrain="crankset"]'],
    ["Cassetta", '[data-drivetrain="cassette"]'],
    ["Deragliatore", '[data-drivetrain="front-derailleur"]'],
    ["Cambio", '[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])'],
    ["Catena", '[data-drivetrain-part="chain_route"]'],
    ["Pedali", '[data-drivetrain="pedals"]'],
    ["Freno anteriore", '[data-brake="front"]'],
    ["Freno posteriore", '[data-brake="rear"]'],
  ]],
  ["Accessori", [
    ["Attacchi e accessori", "[data-accessory]"],
    ["Parafango anteriore", '[data-fender="front"]'],
    ["Parafango posteriore", '[data-fender="rear"]'],
    ["Portapacchi", "[data-rack]"],
    ["Pompa", "[data-pump]"],
    ["Carico", "[data-cargo]"],
    ["Cavi e guide", "[data-cable-guide], [data-cable-route]"],
  ]],
  ["Riferimenti", [
    ["Griglia", 'rect[fill="url(#bike-grid)"]'],
    ["Quote geometriche", '[data-view-part="dimensions"], [data-rear-measure]'],
    ["Quote e note aggiunte", "[data-drawing-annotations]"],
    ["Maniglie", "[data-drag]"],
  ]],
];

export function bindDrawingParts(drawing, panel, {wheelVisible, setWheelVisible}) {
  const parts = [];
  const hidden = new Set();
  const reset = panel.querySelector("button");
  const groups = panel.querySelector(".drawing-part-groups");
  const overlayHint = panel.querySelector("#drawing-parts-overlay-hint");
  const fieldsets = [];
  let ready = false;
  for (const [name, entries] of partGroups) {
    const fieldset = document.createElement("fieldset");
    const legend = document.createElement("legend");
    legend.textContent = name;
    fieldset.append(legend);
    groups.append(fieldset);
    fieldsets.push(fieldset);
    for (const [name, selector, wheel] of entries) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = true;
      label.append(input, name);
      fieldset.append(label);
      const part = {selector, wheel, input, label, nodes: []};
      parts.push(part);
      input.addEventListener("change", () => {
        if (wheel) {
          setWheelVisible(wheel, input.checked);
        } else {
          if (input.checked) hidden.delete(selector);
          else hidden.add(selector);
          apply(part);
        }
      });
    }
  }

  function apply({selector, input, nodes}) {
    input.checked = !hidden.has(selector);
    for (const node of nodes) {
      if (input.checked) node.removeAttribute("display");
      else node.setAttribute("display", "none");
    }
  }

  function syncWheels() {
    for (const {wheel, input} of parts) {
      if (wheel) input.checked = wheelVisible(wheel);
    }
  }

  function setReady(next) {
    ready = next;
    const clearPlan = drawing.dataset.rearClearPlan === "true";
    let showHint = false;
    for (const {nodes, input, label} of parts) {
      const suppressed = clearPlan && nodes.some(node => node.matches("[data-seating], [data-drivetrain]"));
      input.disabled = !ready || suppressed;
      if (suppressed && !label.hidden) showHint = true;
    }
    overlayHint.hidden = !showHint;
    reset.disabled = !ready;
  }

  function render(resetInputs) {
    if (resetInputs) hidden.clear();
    for (const part of parts) {
      part.nodes = Array.from(drawing.querySelectorAll(part.selector));
      part.label.hidden = !part.nodes.length;
      if (!part.wheel) apply(part);
    }
    for (const fieldset of fieldsets) fieldset.hidden = !fieldset.querySelector("label:not([hidden])");
    panel.hidden = fieldsets.every(fieldset => fieldset.hidden);
    syncWheels();
    setReady(ready);
  }

  reset.addEventListener("click", () => {
    hidden.clear();
    for (const part of parts) {
      if (part.wheel) setWheelVisible(part.wheel, true);
      else apply(part);
    }
  });
  return {render, setReady, syncWheels};
}
