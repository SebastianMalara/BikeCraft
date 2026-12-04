import {sourceLink} from "./component-library.js";
import {applyPreset} from "./drivetrain-grid-model.js";
import {bindMessage, localizedOption, number, text} from "./i18n.js";

const panelSlots = {
  fork: ["fork"], headset: ["headset"], stem: ["stem"], cockpit: ["handlebar"],
  seatpost: ["seatpost"], drivetrain: ["crankset", "cassette"],
  brakes: ["rotor_front", "rotor_rear", "caliper_front", "caliper_rear"],
  wheels: ["hub_front", "hub_rear"],
};
const familyOf = slot => slot.replace(/_(front|rear)$/, "");
const sideOf = slot => slot.split("_")[1];
const groups = {
  fork: "front_end", headset: "front_end", stem: "front_end", handlebar: "front_end",
  seatpost: "seating", crankset: "drivetrain", cassette: "drivetrain",
};
const dimensions = {
  fork: {axle_to_crown:"fork_length", offset:"fork_offset", steerer_upper:"steerer_diameter_mm",
    hub_spacing:"fork_hub_old_mm", axle_diameter:"fork_axle_diameter_mm"},
  headset: {upper_stack_height:"upper_headset_stack_mm", lower_stack_height:"lower_headset_stack"},
  stem: {length:"stem_length_mm", clamp_height:"stem_clamp_height_mm",
    clamp_diameter:"stem_bar_clamp_diameter_mm", steerer_upper:"stem_steerer_clamp_diameter_mm"},
  handlebar: {clamp_diameter:"handlebar_clamp_diameter_mm", reach:"drop_reach_mm",
    drop:"drop_depth_mm", width_at_initial_bend:"drop_width_mm"},
  seatpost: {diameter:"post_diameter_mm", setback:"post_setback_mm", minimum_insertion:"minimum_insertion_mm"},
  crankset: {crank_length:"crank_length_mm", chainline:"chainline_mm", q_factor:"q_factor_mm",
    spindle_diameter:"spindle_diameter_mm"},
  rotor: {rotor_diameter:"rotor_diameter_mm", rotor_thickness:"rotor_thickness_mm"},
  hub: {hub_spacing:"hub_old_mm", axle_diameter:"axle_diameter_mm"},
};
const otherMeasures = {
  fork: {uncut_steerer:"catalogPreset.uncut", tire_clearance:"catalogPreset.clearance"},
  seatpost: {stock_length:"catalogPreset.stock"},
  handlebar: {width_outside_to_outside:"catalogPreset.outside", width_at_tails:"catalogPreset.tails"},
};
const kinds = {brake_rotor:"rotor", disc_brake_caliper:"caliper"};
const splitTeeth = value => value?.match(/\d+/g)?.map(Number);
const meanLine = rows => rows.reduce((sum, row) => sum + row.chainline_mm, 0) / rows.length;

function fromReference(row, sources) {
  const family = kinds[row.kind] ?? row.kind;
  const mm = row.dimensions_mm ?? {};
  const angles = row.angles_deg ?? {};
  const spec = row.interfaces ?? {};
  const parameters = Object.fromEntries(Object.entries(dimensions[family] ?? {})
    .filter(([field]) => field in mm).map(([field, key]) => [key, mm[field]]));
  if (family === "stem") {
    if (angles.rise !== undefined) parameters.stem_angle_deg = angles.rise;
    else if (angles.included_angle !== undefined) parameters.stem_angle_deg = 90 - angles.included_angle;
  }
  if (family === "handlebar") {
    parameters.handlebar_kind = "drop";
    if (angles.flare !== undefined) parameters.drop_flare_deg = angles.flare;
  }
  if (family === "seatpost") parameters.post_kind = "rigid";
  if (family === "caliper" && spec.brake_mount) parameters.mount_family = spec.brake_mount;
  if (family === "crankset" && spec.chainring_combination) {
    parameters.chainring_teeth = splitTeeth(spec.chainring_combination);
  }
  if (family === "cassette") {
    const teeth = row.drivetrain?.cassette_teeth ?? splitTeeth(spec.sprocket_teeth);
    if (teeth?.length) parameters.cassette_teeth = teeth;
  }
  if (!Object.keys(parameters).length) return [];
  const other = Object.fromEntries(Object.entries(otherMeasures[family] ?? {}).map(([key, label]) => [label, mm[key] ?? null]));
  const {upper_shis, lower_shis, rotor_mount, position, brake_mount} = spec;
  if (spec.steerer_standard) other["catalogPreset.taper"] = spec.steerer_standard;
  if (spec.brake_mount) other["catalogPreset.mount"] = spec.brake_mount === "flat_mount" ? "Flat Mount" : spec.brake_mount;
  const interfaces = {upper_shis, lower_shis, rotor_mount, brake_mount,
    upper_steerer:mm.upper_steerer_nominal, crown_race_seat:mm.crown_race_seat,
    headset_crown_race:mm.crown_race_seat_nominal};
  const base = {catalog_version:1, id:row.id, brand:row.brand, model:row.model ?? row.name,
    parameters, interfaces, other, position, sources:row.source_ids.map(id => sources.get(id)).filter(Boolean)};
  if (family === "crankset" && spec.crank_arm_lengths) {
    return row.interfaces.crank_arm_lengths.replace(/\s*mm/g, "").split(" / ").map(Number)
      .filter(Number.isFinite).map(length => ({...base, variant:`${length} mm · ${spec.chainring_combination}`,
        parameters:{...parameters, crank_length_mm:length}}));
  }
  return [{...base, variant:row.variant ?? row.sku ?? ""}];
}

function fromLibrary(preset) {
  const {id, name, parameters, evidence} = preset;
  if (typeof id !== "string" || typeof name !== "string" || !parameters) return null;
  const stem = preset.family === "stem" && id.startsWith("ritchey-");
  const rotor = preset.family === "disc_rotor" && /^(shimano|sram)-/.test(id);
  if (!stem && !rotor) return null;
  const match = /^(\S+) (.+?) (\d+ mm)(?: (.+))?$/.exec(name);
  if (!match) return null;
  const [, brand, model, size, suffix] = match;
  const mount = rotor ? suffix : undefined;
  const urls = [...new Set(Object.values(evidence ?? {}).map(item => item?.reference).filter(url => typeof url === "string"))];
  return {catalog_version:1, id, brand, model, variant:suffix ? `${size} · ${suffix}` : size,
    family:stem ? "stem" : "rotor", parameters, interfaces:mount ? {rotor_mount:mount} : {},
    sources:urls.map(url => ({url, title:`${brand} ${model}`}))};
}

function savedSnapshot(binding) {
  if (!binding) return undefined;
  if (binding.catalog_version !== 1) return fromLibrary(binding);
  if (["id", "brand", "model", "variant"].some(key => typeof binding[key] !== "string")
      || !binding.parameters || typeof binding.parameters !== "object" || Array.isArray(binding.parameters)) {
    return undefined;
  }
  return binding;
}

function isCurrent(doc, slot, preset) {
  const family = familyOf(slot);
  const component = doc[groups[family]] ??
    doc[family === "hub" ? "wheels" : "brakes"]?.[sideOf(slot)];
  if (!component || (family === "fork" && component.suspension)) return false;
  return Object.entries(preset.parameters).every(([key, value]) => {
    switch (key) {
      case "fork_length": case "fork_offset": case "lower_headset_stack":
        return doc.frame?.geometry[key] === value;
      case "chainring_teeth": case "cassette_teeth": {
        const sorted = rows => [...rows].sort((a, b) => a - b).join(",");
        return Array.isArray(value) &&
          sorted(component[key === "chainring_teeth" ? "chainrings" : "cassette"].map(row => row.teeth)) === sorted(value);
      }
      case "chainline_mm": return Math.abs(meanLine(component.chainrings) - value) < 1e-6;
      case "mount_family": return component.mount_family === value ||
        (value === "flat_mount" && component.mount_family === "flat_thru");
      default: return component[key] === value;
    }
  });
}

function gearRows(doc, slot, values) {
  const teeth = slot === "crankset" ? values.chainring_teeth : values.cassette_teeth;
  const key = slot === "crankset" ? "chainrings" : "cassette";
  if (!teeth && values.chainline_mm === undefined) return undefined;
  const old = doc.drivetrain;
  const rows = teeth ? applyPreset(old, key, teeth)[key] : old[key];
  if (values.chainline_mm === undefined) return rows;
  const offset = values.chainline_mm - meanLine(rows);
  return rows.map(row => ({...row, chainline_mm:row.chainline_mm + offset}));
}

function element(tag, message, parent) {
  const node = document.createElement(tag);
  if (message) bindMessage(node, message);
  parent?.append(node);
  return node;
}

function selectField(parent, message) {
  const label = element("label", null, parent);
  element("span", message, label);
  return element("select", null, label);
}

function choices(select, values, selection) {
  select.replaceChildren(localizedOption("catalogPreset.choose", ""), ...[...new Set(values)]
    .map(value => new Option(value || text("catalogPreset.standard"), value)));
  select.value = selection ?? "";
}

function slotName(slot) {
  const family = familyOf(slot);
  if (family === "hub") return localizedOption("wheel." + sideOf(slot), slot);
  if (family === "rotor" || family === "caliper") {
    return localizedOption("catalogPreset.brakeSlot", slot, () => ({
      part:text("catalogPreset." + family), side:text("brake." + sideOf(slot)),
    }));
  }
  return localizedOption("library.family." + slot, slot);
}

const fitErrors = new Map([
  ["Stem steerer clamp diameter must match steerer diameter", "catalogPreset.steererFit"],
  ["Stem bar clamp diameter must match handlebar clamp diameter", "catalogPreset.barFit"],
  ["Catalog headset SHIS does not match the fork", "catalogPreset.shisFit"],
  ["Catalog rotor mount does not match the hub", "catalogPreset.rotorFit"],
  ["Catalog caliper mount does not match the configured brake", "catalogPreset.caliperFit"],
  ["Configure a disc brake on this wheel first", "catalogPreset.discRequired"],
  ["Front hub OLD differs from fork hub OLD", "library.error.hubFrontOld"],
  ["Front axle diameter differs from fork axle diameter", "library.error.hubFrontAxle"],
  ["Rear hub OLD differs from the frame rear OLD", "library.error.hubRearOld"],
  ["Rear hub axle diameter exceeds the declared dropout hole.", "library.error.hubRearAxle"],
]);

export const catalogErrorMessage = error => ({id:fitErrors.get(error.message) ?? "catalogPreset.failed"});

export function bindComponentCatalog({current, commit}) {
  let rows = [];
  let ready = false;
  let lastDoc;
  const pickers = Object.entries(panelSlots).map(([panel, slots]) => {
    const details = element("details");
    details.className = "component-catalog";
    details.dataset.catalogPanel = panel;
    details.hidden = true;
    // The enclosing editor treats input events as live geometry edits.
    details.addEventListener("input", event => event.stopPropagation());
    document.querySelector(`#panel-${panel} > .section-content`).prepend(details);
    const summary = element("summary", null, details);
    element("span", "catalogPreset.title", summary);
    const badge = element("small", null, summary);
    const content = element("div", null, details);
    content.className = "component-catalog-fields";
    const destination = slots.length === 1 ? null : selectField(content, "catalogPreset.component");
    destination?.replaceChildren(...slots.map(slotName));
    const vendor = selectField(content, "catalogPreset.vendor");
    const model = selectField(content, "catalogPreset.model");
    const variant = selectField(content, "catalogPreset.variant");
    const actions = element("div", null, content);
    actions.className = "component-catalog-actions";
    const apply = element("button", "catalogPreset.apply", actions);
    const restore = element("button", "catalogPreset.restore", actions);
    apply.type = restore.type = "button";
    const unavailable = element("span", null, actions);
    unavailable.id = `catalog-${panel}-unavailable`;
    unavailable.className = "visually-hidden";
    const notice = element("p", null, content);
    notice.setAttribute("role", "status");
    const failure = element("p", null, content);
    failure.setAttribute("role", "alert");
    failure.className = "error";
    element("p", "catalogPreset.note", content);
    const facts = element("div", null, content);
    let selectedSlot = slots[0];
    let bound;
    let available = [];
    let desired;
    let showing;
    let owner;

    function display() {
      const doc = current();
      const slot = destination?.value ?? slots[0];
      const saved = doc?.component_presets?.[slot];
      return {doc, slot, bound:savedSnapshot(saved)};
    }

    function readOptions(level) {
      const models = available.filter(row => row.brand === vendor.value);
      if (level === "vendor") choices(model, models.map(row => row.model));
      const variants = models.filter(row => row.model === model.value);
      if (level !== "variant") {
        variant.replaceChildren(localizedOption("catalogPreset.choose", ""), ...variants.map((row, index) =>
          row.variant ? new Option(row.variant, String(index)) : localizedOption("catalogPreset.standard", String(index))));
        if (variants.length === 1) variant.value = "0";
      }
      desired = variant.value === "" ? undefined : variants[Number(variant.value)];
      update();
    }

    function setFacts(preset) {
      if (preset === showing) return;
      showing = preset;
      facts.replaceChildren();
      if (!preset) return;
      const entries = [
        ...Object.entries(preset.other ?? {}).map(([key, value]) => [key, value, " mm"]),
        ...["upper_shis", "lower_shis", "rotor_mount"].flatMap(key => preset.interfaces?.[key]
          ? [[key === "rotor_mount" ? "vendor.rotorMount" : "vendor.field." + key, preset.interfaces[key], ""]] : []),
      ];
      if (entries.length) {
        const list = element("dl", null, facts);
        for (const [key, value, unit] of entries) {
          element("dt", key, list);
          const dd = element("dd", null, list);
          if (value === null) bindMessage(dd, "catalogPreset.unpublished");
          else dd.textContent = typeof value === "number" ? number(value) + unit : value;
        }
      }
      const sources = Array.isArray(preset.sources)
        ? preset.sources.filter(item => typeof item?.url === "string" && typeof item?.title === "string") : [];
      if (sources.length) {
        const source = element("p", null, facts);
        for (const [index, {url, title}] of sources.entries()) {
          if (index) source.append(" · ");
          source.append(sourceLink(url, title));
        }
      }
    }

    function update() {
      const {doc, slot, bound: binding} = display();
      bound = binding;
      const active = Boolean(bound && doc);
      const modified = active && !isCurrent(doc, slot, bound);
      const mounted = doc && (!["crankset", "cassette"].includes(slot) || doc.drivetrain);
      const allowed = Boolean(ready && mounted);
      vendor.disabled = !allowed;
      model.disabled = !allowed || !vendor.value;
      variant.disabled = !allowed || !model.value;
      apply.disabled = !allowed || !desired;
      restore.hidden = !modified;
      restore.disabled = !allowed;
      bindMessage(unavailable, !mounted ? "catalogPreset.mountFirst"
        : !ready ? "project.updating" : !desired ? "catalogPreset.chooseVariant" : null);
      for (const action of [apply, restore]) {
        if (action.disabled) action.setAttribute("aria-describedby", unavailable.id);
        else action.removeAttribute("aria-describedby");
      }
      if (mounted) {
        bindMessage(notice, active ? modified ? "library.state.modified" : "library.state.matching" : null);
      } else {
        bindMessage(notice, "catalogPreset.mountFirst");
      }
      badge.textContent = active ? ` · ${bound.brand} ${bound.model}` : "";
      const anyModified = slots.some(other => {
        const saved = doc?.component_presets?.[other];
        const snapshot = savedSnapshot(saved);
        return snapshot && !isCurrent(doc, other, snapshot);
      });
      if (anyModified) {
        if (badge.textContent) badge.append(" · ");
        element("span", "library.state.modified", badge);
      }
      setFacts(desired ?? bound);
    }

    function read(reset = false) {
      const {doc, slot, bound: binding} = display();
      // Keep keyboard focus and a draft choice across ordinary geometry edits.
      if (reset || slot !== selectedSlot || binding?.id !== owner?.id || binding?.variant !== owner?.variant) {
        owner = binding;
        selectedSlot = slot;
        const family = familyOf(slot);
        available = rows.filter(row => row.family === family && (!row.position || row.position === sideOf(slot)));
        choices(vendor, available.map(row => row.brand), binding?.brand);
        const models = available.filter(row => row.brand === vendor.value);
        choices(model, models.map(row => row.model), binding?.model);
        readOptions("model");
        if (binding && model.value) {
          const variants = models.filter(row => row.model === model.value);
          const index = variants.findIndex(row => row.id === binding.id && row.variant === binding.variant);
          variant.value = index < 0 ? "" : String(index);
          readOptions("variant");
          // Show the project's saved revision until a new choice is made.
          desired = undefined;
        }
        if (reset) bindMessage(failure, null);
      }
      details.hidden = !rows.length || Boolean(doc?.special_frame) || (panel === "drivetrain" && !doc?.drivetrain);
      update();
    }
    function change(level) {
      bindMessage(failure, null);
      readOptions(level);
    }
    destination?.addEventListener("change", () => read(true));
    vendor.addEventListener("change", () => change("vendor"));
    model.addEventListener("change", () => change("model"));
    variant.addEventListener("change", () => change("variant"));
    async function use(snapshot, button) {
      if (button.disabled || !snapshot) return;
      bindMessage(failure, null);
      const {doc, slot} = display();
      const hadFocus = document.activeElement === button;
      try {
        const rows = gearRows(doc, slot, snapshot.parameters);
        await commit(doc, {slot, snapshot, ...(rows && {gear_rows:rows})}, error =>
          bindMessage(failure, catalogErrorMessage(error).id));
      } catch (error) {
        bindMessage(failure, catalogErrorMessage(error).id);
      }
      if (hadFocus && (document.activeElement === document.body || document.activeElement === button)) {
        const target = button.hidden || button.disabled ? variant.disabled ? summary : variant : button;
        target.focus();
      }
    }
    apply.addEventListener("click", () => use(desired, apply));
    restore.addEventListener("click", () => use(bound, restore));
    return {read, update};
  });

  return {
    choices(slot) {
      return rows.filter(row => row.family === familyOf(slot) &&
        (!row.position || row.position === sideOf(slot)));
    },
    gearRows,
    load(references, library) {
      const sources = new Map((references?.sources ?? []).map(source => [source.id, source]));
      const referencesById = new Map((references?.components ?? []).map(row => [row.id, row]));
      const builtIn = library.presets.map(fromLibrary).filter(Boolean).map(row => ({
        ...row, interfaces:{...row.interfaces, ...referencesById.get(row.id)?.interfaces},
      }));
      const existing = new Set(builtIn.map(row => row.id));
      const curated = (references?.components ?? []).filter(row =>
        !existing.has(row.id) && (row.model || ["fork", "headset", "handlebar", "brake_rotor", "crankset"].includes(row.kind)));
      rows = [...builtIn, ...curated.flatMap(row => fromReference(row, sources)
        .filter(preset => preset.variant || row.kind !== "hub")
        .map(preset => ({...preset, variant:preset.variant || row.name, family:kinds[row.kind] ?? row.kind})))];
      rows.sort((a, b) => a.brand.localeCompare(b.brand) || a.model.localeCompare(b.model) ||
        a.variant.localeCompare(b.variant, undefined, {numeric:true}));
      for (const picker of pickers) picker.read(true);
    },
    sync(canApply) {
      ready = canApply;
      const doc = current();
      for (const picker of pickers) {
        if (doc !== lastDoc) picker.read();
        else picker.update();
      }
      lastDoc = doc;
    },
  };
}
