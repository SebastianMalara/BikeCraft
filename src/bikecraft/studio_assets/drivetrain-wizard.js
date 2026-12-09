import {applyPreset, MAX_TEETH, MIN_TEETH, PARTS} from "./drivetrain-grid-model.js";
import {bindMessage, decimal, localizedOption, text} from "./i18n.js";

const TYPES = ["derailleur", "internal", "single_speed", "belt", "powershift", "schlumpf"];
const BINDINGS = ["crankset", "cassette", "front_derailleur", "rear_derailleur"];
const stageId = drive => drive?.catalog?.internal_drive?.id;
const productName = row => [row.brand, row.model ?? row.name, row.variant || row.sku].filter(Boolean).join(" ");
const toothList = rows => rows.map(row => row.teeth).join(" / ");
const productLine = row => row?.drivetrain?.product_line;
const partNumber = row => row?.sku ?? row?.model ?? row?.id;
const beltLine = line => line?.startsWith("CDX:") ? "CDX" : line;
const isClassified = row => /classified|powershift/i.test([row.brand, row.drivetrain?.family,
  row.interfaces?.drive_system, row.interfaces?.driver_interface, row.interfaces?.freehub].join(" "));

function driveType(drive, row) {
  if (row && isClassified(row)) return "powershift";
  if (row?.drivetrain?.system_type === "bottom_bracket") return "schlumpf";
  if (stageId(drive)) return "internal";
  return ["single_speed", "belt"].includes(drive?.sizing?.mode) ? drive.sizing.mode : "derailleur";
}

function snapshot(doc) {
  const component_presets = Object.fromEntries(BINDINGS.filter(slot => doc.component_presets?.[slot])
    .map(slot => [slot, doc.component_presets[slot]]));
  return {drivetrain:doc.drivetrain, ...(Object.keys(component_presets).length && {component_presets})};
}

function replaceBindings(doc, saved) {
  const presets = {...doc.component_presets};
  for (const slot of BINDINGS) delete presets[slot];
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
  const recordById = id => records.find(row => row.id === id);
  const selectedProduct = () => recordById(branch()?.product);
  const singleRear = () => singleFront() && (draft.type !== "powershift" ||
    selectedProduct()?.drivetrain?.fit?.single_sprocket_pair === true);
  const typeOf = drive => driveType(drive, recordById(stageId(drive)));
  const products = type => records.filter(row => row.kind === "internal_drive" &&
    driveType({catalog:{internal_drive:{id:row.id}}}, row) === type);
  const steps = () => ["type", "front", "rear",
    ...(["internal", "derailleur", "belt", "schlumpf", "powershift"].includes(draft.type) ? ["fit"] : []), "review"];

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
    input.append(localizedOption(placeholder, ""));
    const groups = new Map();
    for (const {id, name, group} of values) {
      if (!group) {
        input.append(new Option(name, id));
        continue;
      }
      if (!groups.has(group)) {
        const node = document.createElement("optgroup");
        node.label = group;
        groups.set(group, node);
        input.append(node);
      }
      groups.get(group).append(new Option(name, id));
    }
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
      const classified = isClassified(recordById(row.id) ?? row);
      if (draft.type === "powershift" && !front) return !single && classified;
      if (classified) return false;
      const teeth = row.parameters[front ? "chainring_teeth" : "cassette_teeth"];
      return draft.type !== "belt" && (!single || (front && teeth?.length === 1));
    });
    const toothKey = front ? "chainring_teeth" : "cassette_teeth";
    // Group by rear speeds, then sort by range so long catalog lists stay scannable.
    // A ring sold for several speeds ("10/11/12") groups under that printed range.
    const speedLabel = row => recordById(row.id)?.drivetrain?.rear_speeds ??
      (front ? recordById(row.id)?.interfaces?.speeds : row.parameters.cassette_teeth?.length);
    const speedsOf = row => {
      const label = speedLabel(row);
      return typeof label === "string" ? Math.max(...label.split("/").map(Number).filter(Number.isFinite), 0) || undefined : label;
    };
    const rangeKey = row => {
      const teeth = row.parameters[toothKey] ?? [];
      return front ? [-teeth.length, -(teeth[0] ?? 0), -(teeth.at(-1) ?? 0)] : [teeth[0] ?? 0, teeth.at(-1) ?? 0];
    };
    const compare = (a, b) => (speedsOf(b) ?? 0) - (speedsOf(a) ?? 0) ||
      String(speedLabel(a)).length - String(speedLabel(b)).length ||
      String(speedLabel(a)).localeCompare(String(speedLabel(b))) ||
      rangeKey(a).map((value, i) => value - rangeKey(b)[i]).find(Boolean) ||
      productName(a).localeCompare(productName(b), undefined, {numeric:true});
    const names = new Map([...choices].sort(compare).map((row, i) => [String(i), row]));
    const desired = config[slot];
    const value = [...names.entries()].find(([, row]) => row.id === desired?.id && row.variant === desired.variant)?.[0];
    const requiresCassette = !front && draft.type === "powershift" && !single;
    const groupOf = row => speedsOf(row) ? text("driveWizard.speedGroup", {speeds:speedLabel(row)}) : text("driveWizard.otherGroup");
    const picker = names.size ? options(slot + "Choice", "catalogPreset.title", [...names].map(([id, row]) =>
      ({id, name:productName(row), group:groupOf(row)})), requiresCassette ? "catalogPreset.choose" : "driveWizard.manual", selected => {
      config[slot] = names.get(selected);
      if (config[slot]?.parameters[toothKey]) config[key] = config[slot].parameters[toothKey].join(" / ");
      if (front && config[slot]?.parameters.crank_length_mm) config.length = config[slot].parameters.crank_length_mm;
      render(false);
      fields.querySelector(`[data-drive-wizard="${slot}Choice"]`)?.focus();
    }) : null;
    if (picker) picker.value = value ?? "";
    if (requiresCassette && !names.size) say("driveWizard.unavailable");
    if (draft.type === "belt") beltSprocket(front, key);
    const beltProduct = front ? config.beltFront : config.beltRear;
    const input = field(key, draft.type === "belt" ? (front ? "driveWizard.beltFront" : "driveWizard.beltRear")
      : front ? "drive.chainrings" : single ? "driveWizard.rearCog" : "drive.cassette");
    const integratedRing = front && draft.type === "schlumpf"
      ? selectedProduct()?.drivetrain?.fit?.chainring_teeth : undefined;
    if (integratedRing) config[key] = String(integratedRing);
    input.value = config[key];
    input.required = true;
    input.readOnly = Boolean(desired?.parameters[toothKey] || beltProduct || integratedRing);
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

  function observation(store, key, copy, values) {
    const node = options(key, copy, values, "driveWizard.unknown", value => {
      if (value) store[key] = value;
      else delete store[key];
    });
    node.value = store[key] ?? "";
  }

  function beltSprocket(front, teethKey) {
    const config = branch();
    const key = front ? "beltFront" : "beltRear";
    const rows = records.filter(row => row.kind === "belt_sprocket" &&
      [front ? "front" : "rear", "both", undefined].includes(row.interfaces?.position) &&
      Number.isInteger(row.drivetrain?.teeth));
    if (!rows.length) return;
    const node = options(key + "Choice", "catalogPreset.title", rows.map(row => ({id:row.id, name:productName(row)})),
      "driveWizard.manual", value => {
        config[key] = recordById(value);
        if (config[key]) config[teethKey] = String(config[key].drivetrain.teeth);
        config.belt = undefined;
        render(false);
        fields.querySelector(`[data-drive-wizard="${key}Choice"]`)?.focus();
      });
    node.value = config[key]?.id ?? "";
    describeSource(config[key], fields);
  }

  function productPicker(type) {
    const rows = products(type);
    const picker = options("product", "catalogPreset.model", rows.map(row => ({id:row.id, name:productName(row)})),
      "catalogPreset.choose", () => {
        branch().internalGear = undefined;
        if (type === "powershift" && singleRear()) {
          branch().cassette = undefined;
          branch().rearTeeth = branch().rearTeeth.split(/[/,]/)[0].trim();
        }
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
      const unofficial = row.unofficial_values?.["drivetrain.ratios"]?.note_only === false;
      const gear = options("internalGear", "driveWizard.gear", ratios.map((ratio, i) =>
        ({id:String(i), name:`${i + 1} · ${decimal(row.drivetrain?.ratio_convention === "input_over_output"
          ? 1 / Number(ratio) : Number(ratio), 3)}${unofficial ? " · " + text("catalogEvidence.unofficial") : ""}`})), "catalogPreset.choose");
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
    } else if (["internal", "powershift", "schlumpf"].includes(draft.type)) {
      const row = records.find(row => row.id === config.product);
      const specs = row?.drivetrain ?? {};
      for (const [key, values] of Object.entries({
        gearbox_mount:specs.fit?.gearbox_mount, rear_dropout:specs.fit?.rear_dropout,
        rear_axle:specs.fit?.rear_axle, rear_torque_reaction:specs.fit?.rear_torque_reaction,
        bb_shell_standard:specs.fit?.bb_shell_standard, bb_mount_mode:specs.fit?.bb_mount_modes,
        rear_sprocket_interface:draft.type === "powershift" && singleRear() ? ["9_spline"] : null,
      })) {
        if (!values?.length) continue;
        observation(config.frameFit, key,
          key === "rear_sprocket_interface" ? "driveWizard.rearCog" : "driveWizard." + key,
          [...values, "none"].map(id => ({id, name:id === "none" ? text("driveWizard.none") : id})));
      }
      if (draft.type === "internal") {
        for (const key of ["frontLine", "rearLine"]) {
          const input = field(key, "driveWizard." + key);
          Object.assign(input, {type:"number", min:"0", max:"149.999", step:"any", value:config[key]});
          input.addEventListener("input", () => { config[key] = input.value; });
        }
      }
    } else {
      const pitch = field("pitch", "sizing.pitch");
      Object.assign(pitch, {type:"number", required:true, min:"5.1", max:"29.9", step:"any", value:config.pitch});
      pitch.addEventListener("input", () => { config.pitch = pitch.value; });
      say("driveWizard.beltFit");
      beltFit();
    }
    if (!fields.childElementCount) say("driveWizard.fitUnknown");
  }

  function beltFit() {
    const config = branch();
    const line = productLine(config.beltFront) ?? productLine(config.beltRear) ?? config.gates?.product_line;
    if (!line) return;
    const candidates = records.filter(row => row.kind === "belt" && productLine(row) === beltLine(line) && partNumber(row));
    if (candidates.length) {
      const node = options("beltChoice", "driveWizard.beltProduct", candidates.map(row => ({id:row.id, name:productName(row)})),
        "driveWizard.unknown", id => { config.belt = recordById(id); });
      node.value = config.belt?.id ?? "";
    }
    config.gates ??= {};
    for (const [key, row] of [["front_mount", config.beltFront], ["rear_mount", config.beltRear]]) {
      const mount = row?.interfaces?.mount;
      if (mount) observation(config.gates, key, key === "front_mount" ? "driveWizard.beltFront" : "driveWizard.beltRear",
        [{id:mount, name:mount}]);
    }
    for (const [key, values] of [
      ["frame_opening", ["none", "frame_split", "splittable_stay", "elevated_chainstay"]],
      ["tensioner_kind", ["none", "sliding_dropout", "horizontal_dropout", "eccentric_bb", "eccentric_hub"]],
    ]) {
      const node = options(key, "driveWizard." + key, values.map(id => ({id, name:text("driveWizard." + id)})),
        "driveWizard.unknown", value => { config.gates = {...config.gates, [key]:value || undefined}; });
      node.value = config.gates?.[key] ?? "";
    }
  }

  function bindStepHeading(stage) {
    const current = step + 1;
    const total = steps().length;
    const title = stage === "review" ? "wizard.review" : "driveWizard." + stage;
    bindMessage(heading, "driveWizard.step", () => ({current, total, title:text(title)}));
  }

  function render(focus = true) {
    const stage = steps()[step];
    fields.replaceChildren();
    bindStepHeading(stage);
    say(null);
    showError();
    if (stage === "type") {
      const input = field("type", "driveWizard.type", "select");
      input.append(...TYPES.map(type => localizedOption("driveWizard.type." + type, type)));
      input.value = draft.type;
      input.addEventListener("change", () => {
        draft.type = input.value;
        if (!draft.configs.has(draft.type)) draft.configs.set(draft.type, initialConfig(draft.source));
        bindStepHeading(stage);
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
    const same = draft.type === typeOf(drive);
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
      frontLine:sourceFront[drive?.selected_chainring]?.chainline_mm ?? "",
      rearLine:sourceRear[drive?.selected_cog]?.chainline_mm ?? "",
      frameFit:same ? {...catalogBinding.frame_fit} : {},
    };
    if (same) Object.assign(config, {
      crankset:source.component_presets?.crankset,
      cassette:source.component_presets?.cassette ?? catalog.choices("cassette").find(row => row.id === catalogBinding.cassette_id),
      product:stageId(drive), internalGear:String(catalogBinding.internal_drive?.gear_index ?? 0),
      front_derailleur:catalogBinding.front_derailleur_id, rear_derailleur:catalogBinding.rear_derailleur_id,
      front_derailleur_mount:catalogBinding.front_derailleur_mount,
      rear_derailleur_mount:catalogBinding.rear_derailleur_mount,
      gates:{...drive?.sizing?.gates},
      beltFront:records.find(row => row.kind === "belt_sprocket" && partNumber(row) === drive?.sizing?.gates?.front_sprocket_part_number),
      beltRear:records.find(row => row.kind === "belt_sprocket" && partNumber(row) === drive?.sizing?.gates?.rear_sprocket_part_number),
      belt:records.find(row => row.kind === "belt" && partNumber(row) === drive?.sizing?.gates?.belt_part_number),
    });
    return config;
  }

  async function buildPreview() {
    const config = branch();
    const source = draft.source;
    const type = draft.type;
    const same = type === typeOf(source.drivetrain);
    let doc = source.drivetrain ? source : (await request("assembly.drivetrain", {document:source})).document;
    const drive = doc.drivetrain;
    const gearChanges = {};
    for (const [key, values] of [["chainrings", config.frontCounts], ["cassette", config.rearCounts]]) {
      const actual = drive[key].map(row => row.teeth);
      if (values.length !== actual.length || values.some((value, i) => value !== actual[i])) {
        Object.assign(gearChanges, applyPreset(drive, key, values));
      }
    }
    if (type === "belt" || type === "internal") {
      const front = (gearChanges.chainrings ?? drive.chainrings)[0];
      const rear = (gearChanges.cassette ?? drive.cassette)[0];
      if (type === "belt") {
        if (!same || !source.drivetrain) gearChanges.cassette = [{...rear, chainline_mm:front.chainline_mm}];
      } else {
        if (config.frontLine !== "") gearChanges.chainrings = [{...front, chainline_mm:Number(config.frontLine)}];
        if (config.rearLine !== "") gearChanges.cassette = [{...rear, chainline_mm:Number(config.rearLine)}];
      }
    }
    const sizingMode = type === "belt" ? "belt" : singleRear() ? "single_speed" : "derailleur";
    const sizing = same ? drive.sizing : undefined;
    const changes = {...gearChanges, crank_length_mm:Number(config.length)};
    if (sizing || sizingMode !== "derailleur") changes.sizing = {...sizing, mode:sizingMode, belt_pitch_mm:Number(config.pitch)};
    else if (!same) changes.sizing = null;
    if (!same && source.drivetrain) {
      for (const key of ["catalog", "rear_derailleur", "front_derailleur"]) {
        if (drive[key] != null) changes[key] = null;
      }
    }
    if (type === "belt") {
      const line = productLine(config.beltFront) ?? productLine(config.beltRear);
      if (line) {
        changes.sizing.belt_pitch_mm = config.beltFront?.drivetrain?.belt_pitch_mm ??
          config.beltRear?.drivetrain?.belt_pitch_mm ?? Number(config.pitch);
        changes.sizing.gates = {...config.gates, product_line:line,
          belt_part_number:partNumber(config.belt), front_sprocket_part_number:partNumber(config.beltFront),
          rear_sprocket_part_number:partNumber(config.beltRear)};
      }
      else if (changes.sizing.gates) delete changes.sizing.gates;
    }
    if (["internal", "powershift", "schlumpf"].includes(type)) {
      const gears = recordById(config.product)?.drivetrain?.ratios;
      changes.catalog = {...(same && drive.catalog), internal_drive:{id:config.product,
        ...(gears?.length && {gear_index:Number(config.internalGear ?? 0)})},
        frame_fit:{drive_line:"chain", ...Object.fromEntries(Object.entries(config.frameFit).filter(([, value]) => value !== ""))}};
      if (type === "powershift") {
        if (singleRear()) delete changes.catalog.cassette_id;
        else changes.catalog.cassette_id = config.cassette.id;
      }
    }
    const previous = source.drivetrain && snapshot(source);
    if (!same) doc = replaceBindings(doc, {});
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
    if (previous && JSON.stringify(snapshot(result.document)) !== JSON.stringify(previous)) {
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
      ["drive.ratio", selected ? decimal(selected.ratio, 2) + (selected.internal_ratio_provenance === "third_party"
        ? " · " + text("catalogEvidence.unofficial") : "") : "—"],
    ]) {
      element(summary, "dt", label);
      element(summary, "dd").textContent = value;
    }
    for (const slot of ["crankset", "cassette", "front_derailleur", "rear_derailleur", "product", "beltFront", "beltRear", "belt"]) {
      const chosen = branch()[slot];
      const record = records.find(row => row.id === (chosen?.id ?? chosen));
      if (!record && !chosen) continue;
      element(fields, "p").textContent = productName(record ?? chosen);
      describeSource(record, fields);
    }
    const sizing = fit.metrics.sizing;
    if (sizing && draft.type !== "derailleur") {
      const {travel} = sizing;
      bindMessage(element(fields, "p"), travel.kind === "slider" ? "sizing.slider" : "sizing.fixed", () =>
        ({current:decimal(sizing.center_distance_mm), min:decimal(travel.min_mm),
          max:decimal(travel.max_mm), offset:decimal(sizing.chainline_offset_mm)}));
    }
    const reports = [...Object.values(fit.catalog ?? {}), sizing?.gates].filter(value => value?.checks);
    const failures = reports.some(report => report.status === "incompatible" ||
      Object.values(report.checks).some(check => check.status === "incompatible"));
    const status = sizing?.status;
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
    say(reports.length && reports.every(report => ["compatible", "verified"].includes(report.status))
      ? "driveWizard.compatible" : "driveWizard.fitUnknown");
    return true;
  }

  function enter(entry) {
    if (!ready || busy) return;
    const source = current();
    draft = {source, type:typeOf(source.drivetrain), configs:new Map()};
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
      if (!front && draft.type === "powershift" && !singleRear() && !config.cassette) {
        say("driveWizard.chooseProduct");
        fields.querySelector('[data-drive-wizard="cassetteChoice"]')?.focus();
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
      const prepared = replaceBindings(source, previous);
      const changes = {...previous.drivetrain};
      for (const key of Object.keys(source.drivetrain)) {
        if (!Object.hasOwn(changes, key)) changes[key] = null;
      }
      const {document} = await request("assembly.drivetrain", {document:prepared, changes});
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
