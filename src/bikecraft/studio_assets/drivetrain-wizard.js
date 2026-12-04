import {applyPreset, MAX_TEETH, MIN_TEETH, PARTS} from "./drivetrain-grid-model.js";
import {bindMessage, decimal, localizedOption, text} from "./i18n.js";

const TYPES = ["derailleur", "internal", "single_speed", "belt", "powershift", "schlumpf"];
const BINDINGS = ["crankset", "cassette", "front_derailleur", "rear_derailleur", "hub_rear"];
const stageId = drive => drive?.catalog?.internal_drive?.id ?? drive?.hub_drive?.catalog_id ??
  drive?.crank_drive?.catalog_id;
const productName = row => [row.brand, row.model ?? row.name, row.variant || row.sku].filter(Boolean).join(" ");
const toothList = rows => rows.map(row => row.teeth).join(" / ");
const systemOf = row => row?.interfaces?.drive_system ?? row?.drivetrain?.system_type;

function driveType(drive) {
  if (drive?.crank_drive?.system?.startsWith("schlumpf")) return "schlumpf";
  if (drive?.hub_drive?.system === "classified_powershift") return "powershift";
  if (drive?.catalog?.internal_drive || drive?.hub_drive) return "internal";
  return ["single_speed", "belt"].includes(drive?.sizing?.mode) ? drive.sizing.mode : "derailleur";
}

function snapshot(doc) {
  const component_presets = Object.fromEntries(BINDINGS.filter(slot =>
    doc.component_presets?.[slot] && (slot !== "hub_rear" || driveType(doc.drivetrain) === "powershift"))
    .map(slot => [slot, doc.component_presets[slot]]));
  return {drivetrain:doc.drivetrain, ...(Object.keys(component_presets).length && {component_presets})};
}

function replaceBindings(doc, saved, dropRearHub) {
  const presets = {...doc.component_presets};
  for (const slot of BINDINGS) {
    if (slot !== "hub_rear" || dropRearHub) delete presets[slot];
  }
  Object.assign(presets, saved.component_presets);
  return {...doc, component_presets:presets};
}

function parseTeeth(field, limit) {
  const value = field.value.trim();
  const counts = value.split(/\s*[\/,]\s*/).map(Number);
  const valid = /^\d+(?:\s*[/,]\s*\d+)*$/.test(value) && counts.length <= limit &&
    new Set(counts).size === counts.length && counts.every(n => MIN_TEETH <= n && n <= MAX_TEETH);
  field.setCustomValidity(valid ? "" : text("driveWizard.teethError", {min:MIN_TEETH, max:MAX_TEETH, limit}));
  return field.reportValidity() ? counts : null;
}

function element(parent, tag, copy) {
  const child = document.createElement(tag);
  if (copy) bindMessage(child, copy);
  parent.append(child);
  return child;
}

export function bindDrivetrainWizard({attach, grid, catalog, current, request, commit, focusGrid, setError}) {
  const change = document.querySelector("#change-drivetrain");
  const restore = document.querySelector("#restore-drivetrain");
  const configuration = document.querySelector("#drivetrain-configuration");
  const dialog = element(document.body, "dialog");
  dialog.id = "drivetrain-wizard";
  const title = element(dialog, "h2", "driveWizard.title");
  title.id = "drivetrain-wizard-title";
  dialog.setAttribute("aria-labelledby", title.id);
  const body = element(dialog, "div");
  body.className = "drive-wizard-body";
  const heading = element(body, "h3");
  heading.tabIndex = -1;
  const fields = element(body, "div");
  const notice = element(body, "p");
  notice.setAttribute("role", "status");
  const error = element(body, "p");
  error.className = "dialog-error";
  error.setAttribute("role", "alert");
  const actions = element(dialog, "div");
  actions.className = "actions";
  const cancel = element(actions, "button", "common.cancel");
  const back = element(actions, "button", "wizard.back");
  const next = element(actions, "button", "wizard.next");
  next.className = "primary";

  let records = [], sources = new Map(), ready = false, draft, step, busy = false, preview, trigger, saved;

  const say = (key, values) => bindMessage(notice, key, values);
  const showError = errorValue => {
    bindMessage(error, null);
    error.textContent = errorValue?.message ?? "";
  };
  const branch = () => draft.configs.get(draft.type);
  const singleFront = () => draft.type !== "derailleur";
  const singleRear = () => singleFront() && draft.type !== "powershift";
  const products = type => records.filter(row => {
    const system = systemOf(row);
    if (type === "internal") return row.kind === "internal_drive" && !/schlumpf|powershift/i.test(system ?? "");
    if (type === "powershift") return system === "classified_powershift" && row.kind === "hub";
    return /schlumpf/i.test(system ?? "") && row.kind !== "crankset";
  });
  const steps = () => ["type", "front", "rear",
    ...(["internal", "derailleur", "belt"].includes(draft.type) ? ["fit"] : []), "review"];

  function updateButtons() {
    cancel.disabled = back.disabled = busy;
    back.hidden = step === 0;
    const review = steps()[step] === "review";
    bindMessage(next, review ? "special.catalog.apply" : "wizard.next");
    next.disabled = busy || (review && !preview);
  }

  function field(key, copy, control = "input") {
    const label = element(fields, "label");
    element(label, "span", copy);
    const input = element(label, control);
    input.dataset.driveWizard = key;
    return input;
  }

  function options(key, copy, values, placeholder, onChange) {
    const input = field(key, copy, "select");
    input.append(localizedOption(placeholder, ""), ...values.map(({id, name}) => new Option(name, id)));
    input.value = branch()[key] ?? "";
    input.addEventListener("change", () => {
      branch()[key] = input.value;
      onChange?.(input.value);
    });
    return input;
  }

  function describeSource(record, parent) {
    if (!record) return;
    const list = element(parent, "div");
    for (const id of record.source_ids ?? []) {
      const source = sources.get(id);
      if (!source || !/^https?:\/\//i.test(source.url)) continue;
      const link = element(list, "a");
      link.href = source.url;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.textContent = source.document ?? source.title ?? id;
    }
  }

  function gearStep(key, slot, single) {
    const config = branch();
    const front = slot === "crankset";
    const choices = catalog.choices(slot).filter(row => {
      const classified = /classified/i.test(row.interfaces?.driver_interface ?? row.interfaces?.freehub ?? row.brand);
      if (draft.type === "powershift" && !front) return classified;
      if (classified) return false;
      const teeth = row.parameters[front ? "chainring_teeth" : "cassette_teeth"];
      return draft.type !== "belt" && (!single || (front && teeth?.length === 1));
    });
    const toothKey = front ? "chainring_teeth" : "cassette_teeth";
    const names = new Map(choices.map((row, i) => [String(i), row]));
    const desired = config[slot];
    const value = [...names.entries()].find(([, row]) => row.id === desired?.id && row.variant === desired.variant)?.[0];
    const picker = names.size ? options(slot + "Choice", "catalogPreset.title", [...names].map(([id, row]) =>
      ({id, name:productName(row)})), "driveWizard.manual", selected => {
      config[slot] = names.get(selected);
      if (config[slot]?.parameters[toothKey]) config[key] = config[slot].parameters[toothKey].join(" / ");
      if (front && config[slot]?.parameters.crank_length_mm) config.length = config[slot].parameters.crank_length_mm;
      render(false);
      fields.querySelector(`[data-drive-wizard="${slot}Choice"]`)?.focus();
    }) : null;
    if (picker) picker.value = value ?? "";
    const input = field(key, draft.type === "belt" ? (front ? "driveWizard.beltFront" : "driveWizard.beltRear")
      : front ? "drive.chainrings" : single ? "driveWizard.rearCog" : "drive.cassette");
    input.value = config[key];
    input.required = true;
    input.readOnly = Boolean(desired?.parameters[toothKey]);
    input.addEventListener("input", () => { input.setCustomValidity(""); config[key] = input.value; });
    if (front) {
      const length = field("length", "drive.crank_length_mm");
      length.type = "number";
      length.step = "any";
      length.required = true;
      length.min = "1";
      length.value = config.length;
      length.readOnly = Boolean(desired?.parameters.crank_length_mm);
      length.addEventListener("input", () => { config.length = length.value; });
    }
  }

  function productPicker(type) {
    const rows = products(type);
    const picker = options("product", "catalogPreset.model", rows.map(row => ({id:row.id, name:productName(row)})),
      "catalogPreset.choose", () => {
        branch().internalGear = undefined;
        render(false);
        fields.querySelector('[data-drive-wizard="product"]')?.focus();
      });
    const row = rows.find(row => row.id === picker.value);
    if (!rows.length) {
      picker.disabled = true;
      say("driveWizard.unavailable");
    }
    describeSource(row, fields);
    const ratios = row?.drivetrain?.ratios ?? row?.interfaces?.internal_ratios?.split(",");
    if (ratios?.length) {
      const gear = options("internalGear", "driveWizard.gear", ratios.map((ratio, i) =>
        ({id:String(i), name:`${i + 1} · ${decimal(Number(ratio), 3)}`})), "catalogPreset.choose");
      gear.remove(0);
      gear.value = branch().internalGear ?? "0";
    }
  }

  function fitOptions() {
    const config = branch();
    if (draft.type === "derailleur") {
      for (const side of ["front", "rear"]) {
        const key = side + "_derailleur";
        const optionsForSide = records.filter(row => row.kind === key);
        if (!optionsForSide.length || (side === "front" && config.frontTeeth.split(/[/,]/).length < 2)) continue;
        options(key, side === "front" ? "drive.frontDerailleur" : "drive.rearDerailleur",
          optionsForSide.map(row => ({id:row.id, name:productName(row)})), "driveWizard.manual", () => {
            config[key + "_mount"] = undefined;
            render(false);
            fields.querySelector(`[data-drive-wizard="${key}"]`)?.focus();
          });
        const row = optionsForSide.find(row => row.id === config[key]);
        const mounts = row?.drivetrain?.mounts ?? [];
        if (mounts.length) options(key + "_mount", "driveWizard.mount",
          mounts.map(id => ({id, name:id})), "driveWizard.unknown");
        describeSource(row, fields);
      }
    } else if (draft.type === "internal") {
      const row = records.find(row => row.id === config.product);
      const specs = row?.drivetrain ?? {};
      const fitFields = specs.system_type === "gearbox" ? ["gearbox_mount"]
        : ["rear_dropout", "rear_axle", "rear_torque_reaction"];
      for (const key of fitFields) {
        const input = field(key, "driveWizard." + key);
        input.value = config.frameFit[key] ?? "";
        input.addEventListener("input", () => { config.frameFit[key] = input.value.trim(); });
      }
      const requirements = Object.entries(specs).filter(([key]) => /mount|dropout|axle|torque/.test(key))
        .flatMap(([, value]) => value).filter(value => typeof value === "string");
      if (requirements.length) element(fields, "p").textContent = requirements.join(" · ");
    } else {
      const pitch = field("pitch", "sizing.pitch");
      Object.assign(pitch, {type:"number", required:true, min:"5.1", max:"29.9", step:"any", value:config.pitch});
      pitch.addEventListener("input", () => { config.pitch = pitch.value; });
      say("driveWizard.beltFit");
    }
    if (!fields.childElementCount) say("driveWizard.fitUnknown");
  }

  function render(focus = true) {
    const stage = steps()[step];
    fields.replaceChildren();
    bindMessage(heading, "driveWizard.step", () =>
      ({current:step + 1, total:steps().length, title:text(stage === "review" ? "wizard.review" : "driveWizard." + stage)}));
    say(null);
    showError();
    if (stage === "type") {
      const input = field("type", "driveWizard.type", "select");
      input.append(...TYPES.map(type => localizedOption("driveWizard.type." + type, type)));
      input.value = draft.type;
      input.addEventListener("change", () => {
        draft.type = input.value;
        if (!draft.configs.has(draft.type)) draft.configs.set(draft.type, initialConfig(draft.source));
        bindMessage(heading, heading.dataset.l10n, () =>
          ({current:1, total:steps().length, title:text("driveWizard.type")}));
      });
    }
    if (stage === "front") {
      if (draft.type === "schlumpf") productPicker(draft.type);
      gearStep("frontTeeth", "crankset", singleFront());
    }
    if (stage === "rear") {
      if (["internal", "powershift"].includes(draft.type)) productPicker(draft.type);
      gearStep("rearTeeth", "cassette", singleRear());
    }
    if (stage === "fit") fitOptions();
    updateButtons();
    if (focus) { body.scrollTop = 0; heading.focus(); }
  }

  function initialConfig(source) {
    const drive = source.drivetrain;
    const same = draft.type === driveType(drive);
    const sourceFront = drive?.chainrings ?? [];
    const sourceRear = drive?.cassette ?? [];
    const catalogBinding = drive?.catalog ?? {};
    const config = {
      length:drive?.crank_length_mm ?? 170,
      frontTeeth:toothList(singleFront() ? [sourceFront[drive?.selected_chainring] ?? {teeth:40}]
        : sourceFront.length ? sourceFront : [{teeth:40}, {teeth:24}]),
      rearTeeth:toothList(singleRear() ? [sourceRear[drive?.selected_cog] ?? {teeth:19}]
        : sourceRear.length ? sourceRear : [11, 13, 15, 17, 19, 21, 24, 28, 32, 36].map(teeth => ({teeth}))),
      pitch:drive?.sizing?.belt_pitch_mm ?? 11,
      frameFit:same ? {...catalogBinding.frame_fit} : {},
    };
    if (same) Object.assign(config, {
      crankset:source.component_presets?.crankset, cassette:source.component_presets?.cassette,
      product:stageId(drive), internalGear:String(catalogBinding.internal_drive?.gear_index ??
        drive?.hub_drive?.selected_ratio ?? drive?.crank_drive?.selected_ratio ?? 0),
      front_derailleur:catalogBinding.front_derailleur_id, rear_derailleur:catalogBinding.rear_derailleur_id,
      front_derailleur_mount:catalogBinding.front_derailleur_mount,
      rear_derailleur_mount:catalogBinding.rear_derailleur_mount,
    });
    return config;
  }

  async function buildPreview() {
    const config = branch();
    const source = draft.source;
    const type = draft.type;
    const same = type === driveType(source.drivetrain);
    let doc = source.drivetrain ? source : (await request("assembly.drivetrain", {document:source})).document;
    const drive = doc.drivetrain;
    const gearChanges = {};
    for (const [key, values] of [["chainrings", config.frontCounts], ["cassette", config.rearCounts]]) {
      const actual = drive[key].map(row => row.teeth);
      if (values.length !== actual.length || values.some((value, i) => value !== actual[i])) {
        Object.assign(gearChanges, applyPreset(drive, key, values));
      }
    }
    if (singleRear() && (type === "belt" || !same || !source.drivetrain)) {
      const front = (gearChanges.chainrings ?? drive.chainrings)[0];
      const rear = (gearChanges.cassette ?? drive.cassette)[0];
      if (type === "belt") gearChanges.cassette = [{...rear, chainline_mm:front.chainline_mm}];
    }
    const sizingMode = type === "belt" ? "belt" : singleRear() ? "single_speed" : "derailleur";
    const sizing = same ? drive.sizing : undefined;
    const changes = {...gearChanges, crank_length_mm:Number(config.length)};
    if (sizing || sizingMode !== "derailleur") changes.sizing = {...sizing, mode:sizingMode, belt_pitch_mm:Number(config.pitch)};
    else if (!same) changes.sizing = null;
    if (!same && source.drivetrain) {
      for (const key of ["catalog", "hub_drive", "crank_drive", "rear_derailleur", "front_derailleur"]) {
        if (drive[key] != null) changes[key] = null;
      }
    }
    if (type === "internal") {
      changes.catalog = {...(same && drive.catalog), internal_drive:{id:config.product, gear_index:Number(config.internalGear ?? 0)},
        frame_fit:{drive_line:"chain", ...Object.fromEntries(Object.entries(config.frameFit).filter(([, value]) => value !== ""))}};
    }
    const previous = source.drivetrain && snapshot(source);
    if (!same) doc = replaceBindings(doc, {}, Boolean(previous?.component_presets?.hub_rear));
    else {
      for (const slot of ["crankset", "cassette"]) {
        if (doc.component_presets?.[slot] && !config[slot]) {
          doc = {...doc, component_presets:{...doc.component_presets}};
          delete doc.component_presets[slot];
        }
      }
    }
    let result = await request("assembly.drivetrain", {document:doc, changes});
    for (const slot of ["crankset", "cassette", "front_derailleur", "rear_derailleur"]) {
      const desired = config[slot];
      if (!desired) continue;
      const binding = source.component_presets?.[slot];
      if (binding === desired && same && !(slot === "cassette" && type === "powershift" &&
          config.product !== stageId(source.drivetrain))) continue;
      const derailleur = slot.endsWith("_derailleur");
      const teeth = derailleur ? undefined : catalog.gearRows(result.document, slot, desired.parameters);
      result = await request("component.catalog_apply", {document:result.document, slot,
        snapshot:derailleur ? {id:desired} : desired, ...(teeth && {gear_rows:teeth})});
    }
    if (type === "derailleur" && (config.front_derailleur || config.rear_derailleur || drive.catalog)) {
      const {front_derailleur_id, rear_derailleur_id, front_derailleur_mount, rear_derailleur_mount, ...catalogState} =
        result.document.drivetrain.catalog ?? {};
      for (const side of ["front", "rear"]) {
        const key = side + "_derailleur";
        if (config[key]) catalogState[key + "_id"] = config[key];
        if (config[key + "_mount"]) catalogState[key + "_mount"] = config[key + "_mount"];
      }
      result = await request("assembly.drivetrain", {document:result.document,
        changes:{catalog:catalogState}});
    }
    if (type === "powershift") {
      const hub = catalog.choices("hub_rear").find(row => row.id === config.product);
      if (!hub?.parameters.hub_drive) throw new Error(text("driveWizard.unavailable"));
      result = await request("component.catalog_apply", {document:result.document, slot:"hub_rear", snapshot:hub});
      result = await request("assembly.drivetrain", {document:result.document,
        changes:{hub_drive:{...result.document.drivetrain.hub_drive, selected_ratio:Number(config.internalGear ?? 0)}}});
    }
    if (type === "schlumpf") {
      const row = products(type).find(row => row.id === config.product);
      const ratios = row?.drivetrain?.ratios ?? row?.interfaces?.internal_ratios?.split(",").map(Number);
      if (!ratios?.length) throw new Error(text("driveWizard.unavailable"));
      result = await request("assembly.drivetrain", {document:result.document,
        changes:{crank_drive:{system:systemOf(row), catalog_id:row.id, ratios,
          selected_ratio:Number(config.internalGear ?? 0)}}});
    }

    if (previous && JSON.stringify(snapshot(result.document)) !== JSON.stringify(previous)) {
      if (source.wheels.rear.axle_diameter_mm !== result.document.wheels.rear.axle_diameter_mm) {
        previous.rear_axle_diameter_mm = source.wheels.rear.axle_diameter_mm;
      }
      result.document.previous_drivetrain = previous;
    }
    return result;
  }

  function review(result) {
    const drive = result.document.drivetrain;
    const fit = result.drivetrain;
    const selected = fit.metrics.selected;
    const summary = element(fields, "dl");
    for (const [label, value] of [
      ["driveWizard.type", text("driveWizard.type." + draft.type)],
      ["drive.crank_length_mm", decimal(drive.crank_length_mm)],
      [draft.type === "belt" ? "driveWizard.beltFront" : "drive.chainrings", toothList(drive.chainrings)],
      [draft.type === "belt" ? "driveWizard.beltRear" : singleRear() ? "driveWizard.rearCog" : "drive.cassette", toothList(drive.cassette)],
      ["drive.ratio", selected ? decimal(selected.ratio, 2) : "—"],
    ]) {
      element(summary, "dt", label);
      element(summary, "dd").textContent = value;
    }
    for (const slot of ["crankset", "cassette", "front_derailleur", "rear_derailleur", "product"]) {
      const chosen = branch()[slot];
      const record = records.find(row => row.id === (chosen?.id ?? chosen));
      if (!record && !chosen) continue;
      element(fields, "p").textContent = productName(record ?? chosen);
      describeSource(record, fields);
    }
    const reports = [...Object.values(fit.catalog ?? {}), fit.hub_drive, fit.crank_drive].filter(value => value?.checks);
    const failures = reports.some(report => report.status === "incompatible" ||
      Object.values(report.checks).some(check => check.status === "incompatible"));
    const status = fit.metrics.sizing?.status;
    const failedSizing = ["not_coplanar", "overlapping_sprockets", "below_minimum"].includes(status);
    if (failures || failedSizing) {
      say("driveWizard.incompatible");
      for (const report of reports) {
        for (const [key, check] of Object.entries(report.checks)) {
          if (check.status === "incompatible") element(fields, "p").textContent = key.replaceAll("_", " ");
        }
      }
      return false;
    }
    say(reports.length && reports.every(report => report.status === "compatible")
      ? "driveWizard.compatible" : "driveWizard.fitUnknown");
    return true;
  }

  function enter(entry) {
    if (!ready || busy) return;
    const source = current();
    draft = {source, type:driveType(source.drivetrain), configs:new Map()};
    draft.configs.set(draft.type, initialConfig(source));
    preview = undefined;
    trigger = entry;
    step = 0;
    dialog.showModal();
    render();
  }

  async function advance() {
    if (busy) return;
    const stage = steps()[step];
    if (stage === "review") {
      if (!preview) return;
      busy = true;
      updateButtons();
      const done = await commit(draft.source, preview.document, showError);
      busy = false;
      if (done) {
        dialog.close("apply");
        focusGrid();
      } else {
        updateButtons();
        next.focus();
      }
      return;
    }
    const config = branch();
    if (stage === "front" || stage === "rear") {
      const front = stage === "front";
      const field = fields.querySelector(front ? '[data-drive-wizard="frontTeeth"]' : '[data-drive-wizard="rearTeeth"]');
      const length = fields.querySelector('[data-drive-wizard="length"]');
      const product = fields.querySelector('[data-drive-wizard="product"]');
      if (product && !product.value) {
        say("driveWizard.chooseProduct");
        if (!product.disabled) product.focus();
        return;
      }
      if (length && !length.reportValidity()) return;
      const counts = parseTeeth(field, (front ? singleFront() : singleRear()) ? 1 :
        PARTS[front ? "chainrings" : "cassette"].limit);
      if (!counts) return;
      config[front ? "frontCounts" : "rearCounts"] = counts;
    }
    if (stage === "fit" && ![...fields.querySelectorAll("input")].every(input => input.reportValidity())) return;
    step++;
    preview = undefined;
    render();
    if (steps()[step] !== "review") return;
    busy = true;
    updateButtons();
    say("project.updating");
    try {
      const result = await buildPreview();
      if (review(result)) preview = result;
    } catch (failure) {
      say(null);
      showError(failure);
    } finally {
      busy = false;
      updateButtons();
    }
  }

  attach.addEventListener("click", () => enter(attach));
  change.addEventListener("click", () => enter(change));
  next.addEventListener("click", advance);
  fields.addEventListener("keydown", event => {
    if (event.key === "Enter" && event.target instanceof HTMLInputElement) {
      event.preventDefault();
      advance();
    }
  });
  back.addEventListener("click", () => { step--; render(); });
  cancel.addEventListener("click", () => dialog.close("cancel"));
  dialog.addEventListener("cancel", event => {
    event.preventDefault();
    if (!busy) dialog.close("cancel");
  });
  dialog.addEventListener("close", () => {
    if (dialog.returnValue !== "apply") trigger?.focus();
    draft = preview = undefined;
  });
  restore.addEventListener("click", async () => {
    const source = current();
    if (!ready || busy || !source.previous_drivetrain) return;
    busy = true;
    const previous = source.previous_drivetrain;
    const active = snapshot(source);
    try {
      const prepared = replaceBindings(source, previous, Boolean(active.component_presets?.hub_rear));
      const changes = {...previous.drivetrain};
      for (const key of Object.keys(source.drivetrain)) {
        if (!Object.hasOwn(changes, key)) changes[key] = null;
      }
      const {document} = await request("assembly.drivetrain", {document:prepared, changes});
      if (previous.rear_axle_diameter_mm != null) {
        active.rear_axle_diameter_mm = source.wheels.rear.axle_diameter_mm;
        document.wheels.rear.axle_diameter_mm = previous.rear_axle_diameter_mm;
      }
      document.previous_drivetrain = active;
      if (await commit(source, document, failure => setError(failure.message))) focusGrid();
    } catch (failure) {
      setError(failure.message);
    } finally {
      busy = false;
    }
  });

  return {
    load(references) {
      records = references?.components ?? [];
      sources = new Map((references?.sources ?? []).map(row => [row.id, row]));
    },
    setReady(value) {
      ready = value;
      attach.disabled = change.disabled = restore.disabled = !ready;
    },
    sync(document, reset) {
      const mounted = Boolean(document.drivetrain);
      attach.hidden = !document || mounted;
      configuration.hidden = grid.hidden = !mounted;
      restore.hidden = !document.previous_drivetrain;
      if (!mounted || reset || !saved) grid.open = mounted;
      saved = mounted;
    },
  };
}
