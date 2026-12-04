import {bindMessage, text} from "./i18n.js";
import {AVATAR_ESTIMATE_FIELDS, estimateAvatarFromBody} from "./rider-anthropometry.js";

// Rider body profile shared by the bike wizard and the Ciclista section. Body measurements are the
// person's, taken with BikeCraft's own method (protocol v1). When no explicit avatar joint-centre
// lengths were entered, saving a body profile derives documented ANSUR II (NATICK/TR-15/007, 2014)
// avatar segment estimates (`avatar_basis: "profile_estimated"`) so the side drawing reflects the
// saved profile. Directly entered or legacy avatar lengths are never silently replaced.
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

/** Builds labelled inputs with their measuring method. Returns {inputs, read, write}. */
export function bodyFieldset(container, prefix) {
  const inputs = {};
  for (const [key, min, max] of BODY_FIELDS) {
    const row = document.createElement("div");
    row.className = "body-field";
    const label = document.createElement("label");
    const input = document.createElement("input");
    Object.assign(input, {type: "number", step: "any", min, max, id: prefix + key, inputMode: "decimal"});
    label.htmlFor = input.id;
    bindMessage(label, "riderProfile.field." + key);
    const method = document.createElement("small");
    method.id = input.id + "-method";
    bindMessage(method, "riderProfile.method." + key);
    input.setAttribute("aria-describedby", method.id);
    row.append(label, input, method);
    container.append(row);
    inputs[key] = input;
  }
  return {
    inputs,
    read: () => Object.fromEntries(BODY_FIELDS.map(([key]) => [key, inputs[key].value === "" ? null : inputs[key].valueAsNumber])),
    write: body => { for (const [key] of BODY_FIELDS) inputs[key].value = body?.[key] ?? ""; },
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
export function bodyMeasurements(values, provenance) {
  const given = Object.fromEntries(Object.entries(values).filter(([, value]) => value !== null));
  return Object.keys(given).length ? {protocol: BODY_PROTOCOL, provenance, ...given} : null;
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
    const sources = [...new Set(Object.values(estimate.derived_fields))]
      .map(key => text("riderProfile.field." + key));
    if (sources.length) {
      const key = estimate.example_fields.length
        ? "riderProfile.avatar.profileEstimatedPartial"
        : "riderProfile.avatar.profileEstimated";
      bindMessage(target, key, () => ({
        sources: [...new Set(Object.values(estimate.derived_fields))]
          .map(field => text("riderProfile.field." + field)).join(", "),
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
  const body = bodyFieldset(get("fields"), "rider-profile-");
  for (const input of Object.values(body.inputs)) input.setAttribute("form", form.id);
  let ready = false, dirty = false, saving = false;

  function error(key = "") {
    if (key) bindMessage(get("error"), key); else get("error").textContent = "";
    get("error").hidden = !key;
  }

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
    const canOffer = hasMappableBody && ["entered", "unknown", "example"].includes(profile.avatarBasis);
    button.hidden = !canOffer;
    button.disabled = !ready || saving || dirty || !canOffer;
  }

  function controls() {
    const editable = ready && !saving;
    for (const input of [...Object.values(body.inputs), get("provenance"), get("posture")]) input.disabled = !editable;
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

  function edited() {
    dirty = true;
    get("status").textContent = "";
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
    const measurements = bodyMeasurements(body.read(), get("provenance").value);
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
