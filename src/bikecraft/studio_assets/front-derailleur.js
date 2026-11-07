const dimensions = [
  ["mount_height_mm", "Altezza attacco dal BB (mm)", 105, 25, 300, "mount"],
  ["direct_spacing_mm", "Interasse verticale degli appoggi (mm)", 22, 12, 50, "direct"],
  ["pitch_gap_mm", "Distanza radiale dal cerchio primitivo (mm)", 4, 0, 40, "primary"],
  ["cage_length_mm", "Lunghezza gabbia (mm)", 65, 25, 120, "advanced"],
  ["cage_width_mm", "Larghezza interna gabbia (mm)", 12, 5, 35, "advanced"],
  ["cage_angle_deg", "Angolo radiale verso il retro (°)", 20, -15, 60, "advanced"],
  ["cage_yaw_deg", "Rotazione laterale gabbia (°)", 0, -20, 20, "advanced"],
];
const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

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
    label.append(title, input);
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
      if (!result) {
        get("mount-status").textContent = "";
        get("cage-status").textContent = "";
        return;
      }
      const mount = result.mount;
      get("mount-status").textContent = {
        resolved: mount.clamp_diameter_mm === null
          ? "Ingombro dell’attacco posizionato sul piantone."
          : `Diametro del piantone al collarino ${number.format(mount.clamp_diameter_mm)} mm.`,
        outside_seat_tube: "Attacco non mostrato. Scegli un’altezza con un solo tratto di piantone a quella quota.",
        clamp_requires_straight_round_tube: "Collarino non mostrato. Serve un tratto diritto e tondo a diametro costante.",
      }[mount.status];
      const active = drivetrain.chainrings[result.active_chainring_index].teeth;
      get("cage-status").textContent = {
        hidden: "Gabbia nascosta. L’attacco resta nel progetto.",
        requires_multiple_chainrings: "Per mostrare la gabbia aggiungi una seconda corona.",
        resolved: `Corona ${active} denti · distanza radiale ${number.format(result.active_pitch_gap_mm)} mm.`,
      }[result.cage_status];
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
