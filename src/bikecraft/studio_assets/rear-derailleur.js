const parameters = [
  ["pitch_gap_mm", "Distanza fra cerchi primitivi (mm)", 8, 0, 80],
  ["cage_length_mm", "Interasse pulegge (mm)", 75, 25, 200],
  ["cage_angle_deg", "Inclinazione gabbia (°)", 35, -75, 85],
  ["guide_angle_deg", "Inclinazione puleggia superiore (°)", 20, -60, 80],
  ["guide_teeth", "Denti puleggia superiore", 11, 8, 30, 1],
  ["tension_teeth", "Denti puleggia inferiore", 11, 8, 30, 1],
];
const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 1});

export function bindRearDerailleur(panel) {
  const type = panel.querySelector("#rear-derailleur-type");
  const editor = panel.querySelector("#rear-derailleur-editor");
  const controls = parameters.map(([key, title, initial, min, max, step], index) => {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "number";
    input.id = `rear-derailleur-${key}`;
    input.min = min;
    input.max = max;
    input.step = step ?? "any";
    input.required = true;
    label.append(title, input);
    panel.querySelector(index < 3 ? "#rear-derailleur-primary" : "#rear-derailleur-advanced").append(label);
    return {key, initial, input};
  });
  const metrics = panel.querySelector("#rear-derailleur-metrics");
  const route = panel.querySelector("#rear-derailleur-route");
  let mounted = false;
  function availability() {
    const active = mounted && type.value === "study";
    type.disabled = !mounted;
    editor.hidden = !active;
    for (const {input} of controls) input.disabled = !active;
  }
  type.addEventListener("input", availability);
  return {
    sync(drivetrain, result) {
      mounted = Boolean(drivetrain);
      const pose = drivetrain?.rear_derailleur;
      type.value = pose ? "study" : "none";
      for (const {key, initial, input} of controls) input.value = pose?.[key] ?? initial;
      availability();
      if (!result) {
        metrics.textContent = "";
        route.textContent = "";
        return;
      }
      const teeth = drivetrain.cassette[drivetrain.selected_cog].teeth;
      metrics.textContent = `Pignone ${teeth} denti · distanza ${number.format(result.pitch_gap_mm)} mm · interasse ${number.format(result.cage_length_mm)} mm.`;
      route.textContent = {
        resolved: `Percorso teorico ${number.format(result.route.length_mm)} mm · linea tratteggiata nel disegno.`,
        overlapping_pitch_circles: "Percorso non mostrato: cerchi primitivi a contatto o sovrapposti.",
        obstructed_projection: "Percorso non mostrato: un tratto attraversa un altro cerchio primitivo in vista laterale.",
      }[result.route.status];
    },
    changes(current) {
      if (type.value === "none") return current ? null : undefined;
      const values = Object.fromEntries(controls.map(({key, input}) => [key, input.valueAsNumber]));
      return controls.some(({key}) => values[key] !== current?.[key]) ? values : undefined;
    },
  };
}
