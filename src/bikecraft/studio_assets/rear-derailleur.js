import {bindMessage, number} from "./i18n.js";

const parameters = [
  ["pitch_gap_mm", "rearShift.pitchGap", 8, 0, 80],
  ["cage_length_mm", "rearShift.pulleySpacing", 75, 25, 200],
  ["cage_angle_deg", "rearShift.cageAngle", 35, -75, 85],
  ["guide_angle_deg", "rearShift.upperAngle", 20, -60, 80],
  ["guide_teeth", "rearShift.upperTeeth", 11, 8, 30, 1],
  ["tension_teeth", "rearShift.lowerTeeth", 11, 8, 30, 1],
];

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
    bindMessage(label, title);
    label.append(input);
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
      bindMessage(metrics, result && "rearShift.metrics", () => ({
        count:drivetrain.cassette[drivetrain.selected_cog].teeth,
        gap:number(result.pitch_gap_mm, 1), spacing:number(result.cage_length_mm, 1),
      }));
      bindMessage(route, {
        resolved: "rearShift.route", overlapping_pitch_circles: "rearShift.overlap",
        obstructed_projection: "rearShift.obstructed",
      }[result?.route.status], () => ({length:number(result.route.length_mm, 1)}));
    },
    changes(current) {
      if (type.value === "none") return current ? null : undefined;
      const values = Object.fromEntries(controls.map(({key, input}) => [key, input.valueAsNumber]));
      return controls.some(({key}) => values[key] !== current?.[key]) ? values : undefined;
    },
  };
}
