import {bindMessage, localizedOption, number, text} from "./i18n.js";
import {
  AVATAR_ESTIMATE_FIELDS,
  PREFILL_METHOD,
  PREFILL_TARGET_FIELDS,
  RIDER_ANTHROPOMETRY,
  estimateAvatarFromBody,
  estimateBodyFromHeight,
} from "./rider-anthropometry.js";

// Rider body profile shared by the bike wizard and the Ciclista section. Body measurements are the
// person's, taken with BikeCraft's own method (protocol v1) or optionally prefilled from stature
// and ANSUR II M/F reference group (method `ansur2-height-quantile-p50-v1`, NATICK/TR-15/007, Dec 2014).
// When no explicit avatar joint-centre lengths were entered, saving a body profile derives
// documented ANSUR II avatar segment estimates (`avatar_basis: "profile_estimated"`) so the side
// drawing reflects the saved profile. Directly entered or legacy avatar lengths are never silently
// replaced, and manually edited body fields are preserved across reopen and recalculation.
export const ASSISTED_FIELDS = ["thigh_mm", "shank_mm", "shoulder_width_mm", "leg_provenance", "shoulder_provenance"];
export const BODY_PROTOCOL = "bikecraft-body-v1";
export const BODY_FIELDS = [
  ["height_mm", 900, 2300],
  ["inseam_mm", 450, 1100],
  ["torso_mm", 350, 850],
  ["arm_mm", 450, 950],
  ["foot_mm", 150, 350],
];
export const PROVENANCES = ["self_measured", "assisted", "fitter"];
export const POSTURES = ["aero", "sport", "endurance", "upright"];
// Avatar joint-centre lengths of the posture study and the mannequin example values.
export const AVATAR_FIELDS = ["thigh_mm", "shank_mm", "torso_mm", "upper_arm_mm", "forearm_mm"];
export const AVATAR_EXAMPLE = {thigh_mm: 450, shank_mm: 430, torso_mm: 490, upper_arm_mm: 310, forearm_mm: 295};
export const AVATAR_ESTIMATE_DEFAULTS = {
  ...AVATAR_EXAMPLE,
  nominal_foot_mm: 270,
  nominal_heel_to_pedal_mm: 170,
  ankle_above_sole_mm: 65,
};
export const RIDER_CONTACT_PARTS = ["seating", "front_end", "drivetrain"];

export const riderOf = document => document?.rider ?? null;

/** Missing contact components preventing a side-view rider pose on this project. */
export function missingRiderParts(documentState) {
  if (!documentState) return [...RIDER_CONTACT_PARTS];
  if (!documentState.assembly_version) return [...RIDER_CONTACT_PARTS];
  return RIDER_CONTACT_PARTS.filter(part => !documentState[part]);
}

function groupCode(group) {
  if (group === "male") return "M";
  if (group === "female") return "F";
  return "";
}

/**
 * Builds labelled body inputs with measuring methods, per-field estimate/entered badges, and
 * optional ANSUR II height + M/F prefill controls. Returns {inputs, read, readMeta, write, setDisabled}.
 */
export function bodyFieldset(container, prefix, {prefillContainer, formId, onEdit} = {}) {
  const inputs = {};
  let assisted = {};
  const badges = {};
  let estimatedFields = new Set();
  let estimateGroup = null;
  let referenceGroupSelect = null;
  let prefillButton = null;
  let replaceButton = null;
  let prefillStatus = null;

  function syncBadges() {
    const code = groupCode(estimateGroup);
    for (const key of PREFILL_TARGET_FIELDS) {
      const badge = badges[key];
      const hasValue = inputs[key].value !== "";
      if (!hasValue) {
        badge.hidden = true;
        badge.removeAttribute("data-value-source");
        bindMessage(badge, "");
      } else if (estimatedFields.has(key) && code) {
        badge.hidden = false;
        badge.dataset.valueSource = "estimated";
        bindMessage(badge, "riderProfile.badge.estimated", () => ({code}));
      } else {
        badge.hidden = false;
        badge.dataset.valueSource = "manual";
        bindMessage(badge, "riderProfile.badge.manual");
      }
    }
  }

  for (const [key, min, max] of BODY_FIELDS) {
    const row = document.createElement("div");
    row.className = "body-field";
    const label = document.createElement("label");
    const input = document.createElement("input");
    Object.assign(input, {type: "number", step: "any", min, max, id: prefix + key, inputMode: "decimal"});
    if (formId) input.setAttribute("form", formId);
    label.htmlFor = input.id;
    bindMessage(label, "riderProfile.field." + key);
    const method = document.createElement("small");
    method.id = input.id + "-method";
    bindMessage(method, "riderProfile.method." + key);
    const describedBy = [method.id];
    row.append(label, input);
    if (PREFILL_TARGET_FIELDS.includes(key)) {
      const badge = document.createElement("span");
      badge.className = "body-field-badge";
      badge.id = input.id + "-badge";
      badge.hidden = true;
      describedBy.push(badge.id);
      row.append(badge);
      badges[key] = badge;
      input.addEventListener("input", () => {
        // Any direct edit to an estimated field promotes it to a manual override.
        estimatedFields.delete(key);
        if (replaceButton) replaceButton.hidden = true;
        syncExistingEstimates();
      });
    }
    input.setAttribute("aria-describedby", describedBy.join(" "));
    row.append(method);
    container.append(row);
    inputs[key] = input;
  }

  const estimate = () => estimateBodyFromHeight(inputs.height_mm.valueAsNumber, referenceGroupSelect?.value);

  function clearPrefillStatus() {
    if (!prefillStatus) return;
    bindMessage(prefillStatus, "");
    delete prefillStatus.dataset.state;
  }

  function showPrefillError(result) {
    const outOfRange = result.reason === "out_of_range";
    const key = outOfRange ? "riderProfile.prefill.outOfRange" : "riderProfile.prefill.needInputs";
    const values = outOfRange ? {code: result.code, min: result.range[0], max: result.range[1]} : undefined;
    prefillStatus.dataset.state = "error";
    bindMessage(prefillStatus, key, values);
    return text(key, values);
  }

  function syncExistingEstimates() {
    clearPrefillStatus();
    inputs.height_mm.setCustomValidity("");
    const result = estimate();
    if (estimatedFields.size && result.ok) {
      for (const key of estimatedFields) inputs[key].value = String(result.values[key]);
      estimateGroup = result.reference_group;
    } else if (estimatedFields.size) {
      inputs.height_mm.setCustomValidity(showPrefillError(result));
    }
    syncBadges();
  }

  function applyPrefill({replaceManual = false} = {}) {
    const result = estimate();
    if (!result.ok) {
      showPrefillError(result);
      (Number.isFinite(inputs.height_mm.valueAsNumber) && result.reason === "missing_group"
        ? referenceGroupSelect : inputs.height_mm).focus();
      return;
    }
    let filled = 0;
    let preserved = 0;
    for (const key of PREFILL_TARGET_FIELDS) {
      const isManual = inputs[key].value !== "" && !estimatedFields.has(key);
      if (isManual && !replaceManual) {
        preserved++;
        continue;
      }
      inputs[key].value = String(result.values[key]);
      estimatedFields.add(key);
      filled++;
    }
    estimateGroup = result.reference_group;
    inputs.height_mm.setCustomValidity("");
    if (replaceManual) prefillButton.focus();
    replaceButton.hidden = preserved === 0;
    syncBadges();
    if (prefillStatus) {
      prefillStatus.dataset.state = "ok";
      const code = groupCode(result.reference_group);
      if (filled > 0 && preserved > 0) {
        bindMessage(prefillStatus, "riderProfile.prefill.appliedPreserved", () => ({filled, preserved, code}));
      } else if (filled > 0) {
        bindMessage(prefillStatus, "riderProfile.prefill.applied", () => ({filled, code}));
      } else {
        bindMessage(prefillStatus, "riderProfile.prefill.preservedOnly", () => ({preserved}));
      }
    }
    if (filled > 0) onEdit?.();
  }

  if (prefillContainer) {
    const groupLabel = document.createElement("label");
    groupLabel.htmlFor = prefix + "reference_group";
    bindMessage(groupLabel, "riderProfile.prefill.group");

    referenceGroupSelect = document.createElement("select");
    referenceGroupSelect.id = prefix + "reference_group";
    if (formId) referenceGroupSelect.setAttribute("form", formId);
    referenceGroupSelect.append(
      localizedOption("riderProfile.prefill.groupNone", ""),
      localizedOption("riderProfile.prefill.groupMale", "male"),
      localizedOption("riderProfile.prefill.groupFemale", "female"),
    );
    referenceGroupSelect.addEventListener("change", () => {
      if (!referenceGroupSelect.value) {
        for (const key of estimatedFields) inputs[key].value = "";
        estimatedFields.clear();
        estimateGroup = null;
      }
      replaceButton.hidden = true;
      syncExistingEstimates();
    });
    inputs.height_mm.addEventListener("input", () => {
      replaceButton.hidden = true;
      syncExistingEstimates();
    });

    prefillButton = document.createElement("button");
    prefillButton.type = "button";
    prefillButton.id = prefix + "prefill";
    bindMessage(prefillButton, "riderProfile.prefill.apply");
    prefillButton.addEventListener("click", () => applyPrefill({replaceManual: false}));

    replaceButton = document.createElement("button");
    replaceButton.type = "button";
    replaceButton.id = prefix + "prefill-replace";
    replaceButton.hidden = true;
    bindMessage(replaceButton, "riderProfile.prefill.replaceAll");
    replaceButton.addEventListener("click", () => applyPrefill({replaceManual: true}));

    const row = document.createElement("div");
    row.className = "body-prefill-row";
    row.append(groupLabel, referenceGroupSelect, prefillButton, replaceButton);

    prefillStatus = document.createElement("p");
    prefillStatus.id = prefix + "prefill-status";
    prefillStatus.className = "body-prefill-status";
    prefillStatus.setAttribute("role", "status");

    const details = document.createElement("details");
    details.className = "body-prefill-source";
    const summary = document.createElement("summary");
    bindMessage(summary, "riderProfile.prefill.sourceSummary");
    const note = document.createElement("p");
    bindMessage(note, "riderProfile.prefill.sourceBody");
    const link = document.createElement("a");
    link.href = RIDER_ANTHROPOMETRY.source.landing_url;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    bindMessage(link, "riderProfile.prefill.sourceLink");
    details.append(summary, note, link);

    prefillContainer.append(row, prefillStatus, details);
  }

  return {
    inputs,
    read: () => ({...assisted, ...Object.fromEntries(BODY_FIELDS.map(([key]) => [key, inputs[key].value === "" ? null : inputs[key].valueAsNumber]))}),
    readMeta: () => {
      const group = referenceGroupSelect?.value || null;
      const activeEstimated = PREFILL_TARGET_FIELDS.filter(key => estimatedFields.has(key));
      return {
        reference_group: group,
        prefill_method: activeEstimated.length ? PREFILL_METHOD : null,
        estimated_fields: activeEstimated.length ? activeEstimated : null,
      };
    },
    write: body => {
      assisted = Object.fromEntries(ASSISTED_FIELDS.filter(key => body?.[key] != null).map(key => [key, body[key]]));
      for (const [key] of BODY_FIELDS) inputs[key].value = body?.[key] ?? "";
      if (referenceGroupSelect) referenceGroupSelect.value = body?.reference_group ?? "";
      estimatedFields = new Set(Array.isArray(body?.estimated_fields) ? body.estimated_fields : []);
      estimateGroup = body?.reference_group;
      if (replaceButton) replaceButton.hidden = true;
      inputs.height_mm.setCustomValidity("");
      clearPrefillStatus();
      syncBadges();
    },
    setDisabled: disabled => {
      for (const input of Object.values(inputs)) input.disabled = disabled;
      if (referenceGroupSelect) referenceGroupSelect.disabled = disabled;
      if (prefillButton) prefillButton.disabled = disabled;
      if (replaceButton) replaceButton.disabled = disabled;
    },
  };
}

/** Profile values the Ciclista section and the wizard edit, read from a saved rider (or empty). */
export function profileOf(rider) {
  return {
    body: rider?.body_measurements ?? null,
    provenance: rider?.body_measurements?.provenance ?? null,
    posture: rider?.posture_preference ?? null,
    avatarBasis: rider ? (rider.avatar_basis ?? "unknown") : "none",
  };
}

/** Body measurements object for the schema, or null when no value is given. */
export function bodyMeasurements(values, provenance, meta = null) {
  const given = Object.fromEntries(Object.entries(values).filter(([, value]) => value !== null));
  if (!Object.keys(given).length) return null;
  const protocol = ASSISTED_FIELDS.some(key => key in given) ? "bikecraft-body-v2" : BODY_PROTOCOL;
  const result = {protocol, provenance, ...given};
  if (meta?.reference_group) result.reference_group = meta.reference_group;
  if (meta?.prefill_method) result.prefill_method = meta.prefill_method;
  if (Array.isArray(meta?.estimated_fields) && meta.estimated_fields.length) {
    result.estimated_fields = [...meta.estimated_fields];
  }
  return result;
}

/**
 * The rider configuration to save after editing the profile: every other saved field (foot motion,
 * torso angle, hip offsets) is preserved. When the avatar has no directly entered or legacy lengths
 * (or when `applyEstimates` is explicitly requested), documented ANSUR II estimates are applied from
 * the saved body measurements and marked `avatar_basis: "profile_estimated"`. Directly entered and
 * legacy avatar lengths are never silently replaced.
 */
export function withProfile(rider, body, posture, {applyEstimates = false} = {}) {
  const basis = profileOf(rider).avatarBasis;
  const configuration = rider ? structuredClone(rider) : {avatar_basis: "example"};
  delete configuration.body_measurements;
  delete configuration.posture_preference;
  if (body) configuration.body_measurements = body;
  if (posture) configuration.posture_preference = posture;

  const canDerive = applyEstimates || basis === "none" || basis === "example" || basis === "profile_estimated";
  if (body && canDerive) {
    const estimate = estimateAvatarFromBody(body);
    if (Object.keys(estimate.values).length) {
      for (const field of AVATAR_ESTIMATE_FIELDS) {
        configuration[field] = estimate.values[field] ?? AVATAR_ESTIMATE_DEFAULTS[field];
      }
      configuration.avatar_basis = "profile_estimated";
    } else if (basis === "profile_estimated") {
      for (const field of AVATAR_ESTIMATE_FIELDS) configuration[field] = AVATAR_ESTIMATE_DEFAULTS[field];
      configuration.avatar_basis = "example";
    }
  } else if (!body && basis === "profile_estimated") {
    for (const field of AVATAR_ESTIMATE_FIELDS) configuration[field] = AVATAR_ESTIMATE_DEFAULTS[field];
    configuration.avatar_basis = "example";
  }
  return configuration;
}

/**
 * The rider configuration to save from the posture study: its avatar values plus the saved profile.
 * Directly edited avatar lengths become `"entered"` and are protected from future profile saves.
 */
export function withAvatar(rider, configuration) {
  if (configuration === null) {
    // Removing explicit avatar edits keeps a saved profile: return to profile-derived estimates
    // when body measurements exist, otherwise to the mannequin example.
    if (!rider?.body_measurements && !rider?.posture_preference) return null;
    return withProfile({avatar_basis: "example"}, rider.body_measurements ?? null, rider.posture_preference ?? null);
  }
  const basis = profileOf(rider).avatarBasis;
  const reference = {...AVATAR_EXAMPLE, ...rider};
  const unchanged = AVATAR_FIELDS.every(key => configuration[key] === reference[key]);
  let nextBasis;
  if (!unchanged) nextBasis = "entered";
  else if (basis === "none") nextBasis = "example";
  else if (basis === "unknown") nextBasis = undefined;
  else nextBasis = basis;
  const result = {...configuration};
  if (nextBasis) result.avatar_basis = nextBasis;
  else delete result.avatar_basis;
  if (rider?.body_measurements) result.body_measurements = rider.body_measurements;
  if (rider?.posture_preference) result.posture_preference = rider.posture_preference;
  return result;
}

const AVATAR_KEYS = {
  none: "riderProfile.avatar.none",
  example: "riderProfile.avatar.example",
  profile_estimated: "riderProfile.avatar.profileEstimated",
  entered: "riderProfile.avatar.entered",
  unknown: "riderProfile.avatar.unknown",
};

/** Line telling where the avatar lengths come from; estimates and examples are clearly labelled. */
export function avatarNotice(target, rider) {
  const profile = profileOf(rider);
  if (profile.avatarBasis === "profile_estimated" && profile.body) {
    const estimate = estimateAvatarFromBody(profile.body);
    if (estimate.derived_fields.thigh_mm === "thigh_mm") {
      bindMessage(target, "import.pair", () => ({
        label: text("library.basis.measured"),
        value: ["thigh_mm", "shank_mm"].map(key =>
          text("fit.axis." + key) + " " + number(profile.body[key]) + " mm").join(" · "),
      }));
      return;
    }
    const sources = [...new Set(Object.values(estimate.derived_fields))];
    if (sources.length) {
      const key = estimate.example_fields.length
        ? "riderProfile.avatar.profileEstimatedPartial"
        : "riderProfile.avatar.profileEstimated";
      bindMessage(target, key, () => ({
        sources: sources.map(field => text("riderProfile.field." + field)).join(", "),
      }));
      return;
    }
  }
  bindMessage(target, AVATAR_KEYS[profile.avatarBasis] ?? AVATAR_KEYS.unknown);
}

/**
 * The Ciclista section editor of the saved profile. Values are local until Salva profilo; Annulla
 * modifiche reloads the saved profile. Every other rider field is preserved on save.
 */
export function bindRiderProfile({
  root, current, save, currentView, switchToSide, isRiderHidden, showRiderLayer, openComponent, onSaved,
}) {
  const get = id => root.querySelector("#rider-profile-" + id);
  const form = document.getElementById("rider-profile-form");
  let ready = false, dirty = false, saving = false;

  function error(key = "") {
    if (key) bindMessage(get("error"), key); else get("error").textContent = "";
    get("error").hidden = !key;
  }

  function edited() {
    dirty = true;
    get("status").textContent = "";
    error();
    controls();
  }

  const body = bodyFieldset(get("fields"), "rider-profile-", {
    prefillContainer: get("prefill-box"),
    formId: form.id,
    onEdit: edited,
  });

  function renderDrawingGuide() {
    const guide = get("drawing-guide");
    const guideText = get("drawing-status");
    const actions = get("drawing-actions");
    if (!guide || !guideText || !actions) return;
    actions.replaceChildren();
    const documentState = current();
    const rider = riderOf(documentState);
    const missing = missingRiderParts(documentState);
    const view = currentView ? currentView() : "side";
    const hidden = isRiderHidden ? isRiderHidden() : false;

    if (missing.length) {
      bindMessage(guideText, "riderProfile.drawing.missing", () => ({
        parts: missing.map(id => text("rider.part." + id)).join(", "),
      }));
      for (const part of missing) {
        const button = document.createElement("button");
        button.type = "button";
        button.dataset.riderRoute = part;
        button.disabled = !ready || saving;
        bindMessage(button, "riderProfile.drawing.openPart." + part);
        button.addEventListener("click", () => openComponent?.(part));
        actions.append(button);
      }
      return;
    }
    if (!rider) {
      bindMessage(guideText, "riderProfile.drawing.unsaved");
      return;
    }
    if (view !== "side") {
      bindMessage(guideText, "riderProfile.drawing.sideOnly");
      const button = document.createElement("button");
      button.type = "button";
      button.id = "rider-profile-switch-side";
      button.disabled = !ready || saving;
      bindMessage(button, "riderProfile.drawing.switchSide");
      button.addEventListener("click", () => switchToSide?.());
      actions.append(button);
      return;
    }
    if (hidden) {
      bindMessage(guideText, "riderProfile.drawing.hiddenLayer");
      const button = document.createElement("button");
      button.type = "button";
      button.id = "rider-profile-show-layer";
      button.disabled = !ready || saving;
      bindMessage(button, "riderProfile.drawing.showLayer");
      button.addEventListener("click", () => {
        showRiderLayer?.();
        renderDrawingGuide();
      });
      actions.append(button);
      return;
    }
    bindMessage(guideText, "riderProfile.drawing.visible");
  }

  function syncApplyEstimates() {
    const button = get("apply-estimates");
    if (!button) return;
    const rider = riderOf(current());
    const profile = profileOf(rider);
    const hasMappableBody = Boolean(profile.body && Object.keys(estimateAvatarFromBody(profile.body).values).length);
    bindMessage(button, profile.body?.thigh_mm != null ? "tube.apply" : "riderProfile.applyEstimates");
    const canOffer = hasMappableBody && ["entered", "unknown", "example"].includes(profile.avatarBasis);
    button.hidden = !canOffer;
    button.disabled = !ready || saving || dirty || !canOffer;
  }

  function controls() {
    const editable = ready && !saving;
    body.setDisabled(!editable);
    for (const input of [get("provenance"), get("posture")]) input.disabled = !editable;
    get("save").disabled = !editable || !dirty;
    get("revert").disabled = !editable || !dirty;
    get("changes-hint").hidden = dirty;
    for (const button of [get("save"), get("revert")]) {
      if (dirty) button.removeAttribute("aria-describedby");
      else button.setAttribute("aria-describedby", "rider-profile-changes-hint");
    }
    syncApplyEstimates();
    renderDrawingGuide();
  }

  function load() {
    const documentState = current();
    const rider = riderOf(documentState);
    const profile = profileOf(rider);
    body.write(profile.body);
    get("provenance").value = profile.provenance ?? "self_measured";
    get("posture").value = profile.posture ?? "";
    avatarNotice(get("avatar"), rider);
    get("frame-note").hidden = !documentState || Boolean(documentState.assembly_version);
    dirty = false;
    error();
    controls();
  }

  root.addEventListener("input", event => { if (event.target.closest("#rider-profile")) edited(); });
  root.addEventListener("change", event => { if (event.target.closest("#rider-profile")) edited(); });
  get("revert").addEventListener("click", () => { load(); bindMessage(get("status"), "riderProfile.reverted"); get("save").focus(); });

  const applyButton = get("apply-estimates");
  if (applyButton) {
    applyButton.addEventListener("click", async () => {
      if (!ready || saving || dirty) return;
      const rider = riderOf(current());
      const profile = profileOf(rider);
      if (!profile.body) return;
      saving = true;
      controls();
      try {
        const applied = await save(withProfile(rider, profile.body, profile.posture, {applyEstimates: true}), failure => {
          get("error").textContent = failure.message;
          get("error").hidden = false;
          get("error").focus();
        });
        if (applied) {
          load();
          bindMessage(get("status"), "riderProfile.estimatesApplied");
          onSaved?.();
        }
      } finally {
        saving = false;
        controls();
      }
    });
  }

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!dirty || saving) return;
    const invalid = Object.values(body.inputs).find(input => !input.validity.valid);
    if (invalid) { error("riderProfile.invalid"); invalid.focus(); return; }
    const rider = riderOf(current());
    const measurements = bodyMeasurements(body.read(), get("provenance").value, body.readMeta());
    const posture = get("posture").value || null;
    if (!rider && !measurements && !posture) { load(); return; }
    saving = true; controls();
    try {
      const applied = await save(withProfile(rider, measurements, posture), failure => {
        get("error").textContent = failure.message; get("error").hidden = false; get("error").focus();
      });
      if (applied) {
        load();
        bindMessage(get("status"), "riderProfile.saved");
        onSaved?.();
      }
    } finally {
      saving = false; controls();
    }
  });
  return {
    setReady(value) { ready = value; controls(); },
    // A replaced project always reloads; other document changes reload only when nothing is being edited.
    sync(reset) {
      if (reset || !dirty) load();
      else {
        avatarNotice(get("avatar"), riderOf(current()));
        syncApplyEstimates();
        renderDrawingGuide();
      }
    },
  };
}
