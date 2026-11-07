const dimensions = [
  ["length_mm", "Lunghezza scarpa (mm)", 270, 120, 400, "main"],
  ["width_mm", "Larghezza scarpa (mm)", 100, 40, 170, "main"],
  ["fore_aft_mm", "Distanza asse–punta (mm)", 95, 0, 400, "position"],
  ["height_mm", "Altezza ingombro scarpa (mm)", 48, 15, 130, "advanced"],
  ["lateral_offset_mm", "Offset verso l’esterno (mm)", 0, -30, 30, "advanced"],
  ["pitch_deg", "Inclinazione punta verso l’alto (°)", 0, -45, 45, "advanced"],
  ["yaw_deg", "Rotazione punta verso l’esterno (°)", 0, -30, 30, "advanced"],
  ["cleat_length_mm", "Lunghezza tacchetta (mm)", 35, 15, 95, "cleat"],
  ["cleat_width_mm", "Larghezza tacchetta (mm)", 35, 15, 90, "cleat"],
  ["cleat_stack_mm", "Spessore tacchetta (mm)", 6, 1, 30, "cleat"],
];
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

function bindFoot(panel, side) {
  const get = (name) => panel.querySelector(`#shoe-${side}-${name}`);
  const mounting = get("mounting");
  const reference = get("reference");
  const records = new Map();
  for (const [key, title, initial, min, max, group] of dimensions) {
    const label = document.createElement("label");
    const caption = document.createElement("span");
    caption.textContent = title;
    const input = document.createElement("input");
    input.id = `shoe-${side}-${key}`;
    input.type = "number";
    input.min = min;
    input.max = max;
    input.step = "any";
    input.required = true;
    label.append(caption, input);
    get(group).append(label);
    records.set(key, {input, caption, initial, group});
  }
  const {input: distance, caption} = records.get("fore_aft_mm");
  const length = records.get("length_mm").input;

  function availability() {
    const active = mounting.value !== "none";
    const clipless = mounting.value === "clipless";
    get("editor").hidden = !active;
    get("cleat").hidden = !clipless;
    reference.disabled = !active;
    for (const {input, group} of records.values()) input.disabled = !active || group === "cleat" && !clipless;
    caption.textContent = reference.value === "toe" ? "Distanza asse–punta (mm)" : "Distanza asse–tallone (mm)";
    const valid = distance.disabled || distance.valueAsNumber > 0 && distance.valueAsNumber < length.valueAsNumber;
    distance.setCustomValidity(valid ? "" : "La distanza deve essere maggiore di zero e minore della lunghezza della scarpa.");
  }
  mounting.addEventListener("input", availability);
  length.addEventListener("input", availability);
  distance.addEventListener("input", availability);
  reference.addEventListener("input", () => {
    const remaining = length.valueAsNumber - distance.valueAsNumber;
    if (Number.isFinite(remaining)) distance.value = Number(remaining.toFixed(9));
    availability();
  });

  return {
    sync(shoe, result) {
      mounting.value = shoe?.mounting ?? "none";
      reference.value = shoe?.fore_aft_reference ?? "toe";
      for (const [key, {input, initial}] of records) input.value = shoe?.[key] ?? initial;
      availability();
      get("result").textContent = result
        ? `Asse–punta ${format.format(result.axle_to_toe_mm)} mm · asse–tallone ${format.format(result.axle_to_heel_mm)} mm`
        : "";
    },
    values(current) {
      if (mounting.value === "none") return null;
      const values = {mounting: mounting.value, fore_aft_reference: reference.value};
      for (const [key, {input, initial}] of records) {
        values[key] = input.disabled ? current?.[key] ?? initial : input.valueAsNumber;
      }
      return values;
    },
  };
}

export function bindPedalFit(panel) {
  const sides = ["left", "right"];
  const sections = Object.fromEntries(sides.map((side) => [side, panel.querySelector(`#shoe-${side}`)]));
  const feet = Object.fromEntries(sides.map((side) => [side, bindFoot(sections[side], side)]));
  return {
    sync(current, result) {
      for (const side of sides) feet[side].sync(current?.[side], result?.feet[side]);
    },
    changes(current) {
      const values = Object.fromEntries(sides.map((side) => [side, feet[side].values(current?.[side])]));
      const changed = sides.some((side) => {
        if (!values[side]) return Boolean(current?.[side]);
        return Object.entries(values[side]).some(([key, value]) => value !== current?.[side]?.[key]);
      });
      if (!changed) return undefined;
      return values.left || values.right ? values : null;
    },
    select(side) {
      sections[side].open = true;
      sections[side].querySelector(":scope > summary").focus();
    },
  };
}
