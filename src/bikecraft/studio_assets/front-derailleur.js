import {bindMessage, number} from "./i18n.js";

const dimensions = [
  ["mount_height_mm", "frontShift.height", 105, 25, 300, "mount"],
  ["direct_spacing_mm", "frontShift.spacing", 22, 12, 50, "direct"],
  ["pitch_gap_mm", "frontShift.pitchGap", 4, 0, 40, "primary"],
  ["cage_length_mm", "frontShift.cageLength", 65, 25, 120, "advanced"],
  ["cage_width_mm", "frontShift.cageWidth", 12, 5, 35, "advanced"],
  ["cage_angle_deg", "frontShift.cageAngle", 20, -15, 60, "advanced"],
  ["cage_yaw_deg", "frontShift.cageYaw", 0, -20, 20, "advanced"],
];

export function bindFrontDerailleur(panel) {
  const get = (name) => panel.querySelector("#front-derailleur-" + name);
  const family = get("family");
  const visibility = get("cage");
  const swing = get("swing");
  const controls = dimensions.map(([key, title, initial, min, max, group]) => {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "number";
    input.id = "front-derailleur-" + key;
    input.min = min;
    input.max = max;
    input.step = "any";
    input.required = true;
    bindMessage(label, title);
    label.append(input);
    get(group).append(label);
    return {key, initial, input, group};
  });
  let mounted = false;
  function availability() {
    const active = mounted && family.value !== "none";
    const cage = active && visibility.value === "show";
    family.disabled = !mounted;
    get("editor").hidden = !active;
    get("cage-options").hidden = !cage;
    get("direct").hidden = family.value !== "direct";
    visibility.disabled = !active;
    swing.disabled = !cage;
    for (const {input, group} of controls) {
      input.disabled = group === "direct" ? !active || family.value !== "direct"
        : group === "mount" ? !active : !cage;
    }
  }
  family.addEventListener("input", availability);
  visibility.addEventListener("input", availability);

  return {
    sync(drivetrain, result) {
      mounted = Boolean(drivetrain);
      const setup = drivetrain?.front_derailleur;
      family.value = setup?.mount_family ?? "none";
      visibility.value = setup?.show_cage === false ? "hide" : "show";
      swing.value = setup?.swing ?? "radial_and_lateral";
      for (const {key, initial, input} of controls) input.value = setup?.[key] ?? initial;
      availability();
      const mount = result?.mount;
      bindMessage(get("mount-status"), {
        resolved: mount?.clamp_diameter_mm === null ? "frontShift.positioned" : "frontShift.clampDiameter",
        outside_seat_tube: "frontShift.outside",
        clamp_requires_straight_round_tube: "frontShift.needsRound",
      }[mount?.status], () => ({value:number(mount.clamp_diameter_mm)}));
      bindMessage(get("cage-status"), {
        hidden: "frontShift.hidden", requires_multiple_chainrings: "frontShift.needsRing", resolved: "frontShift.metrics",
      }[result?.cage_status], () => ({
        count:drivetrain.chainrings[result.active_chainring_index].teeth,
        gap:number(result.active_pitch_gap_mm),
      }));
    },
    changes(current) {
      if (family.value === "none") return current ? null : undefined;
      const values = {mount_family: family.value, show_cage: visibility.value === "show", swing: swing.value};
      for (const {key, input, initial} of controls) {
        values[key] = input.disabled ? current?.[key] ?? initial : input.valueAsNumber;
      }
      return Object.entries(values).some(([key, value]) => value !== current?.[key]) ? values : undefined;
    },
  };
}
