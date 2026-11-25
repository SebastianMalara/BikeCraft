import {bindMessage} from "./i18n.js";

// Rider body profile shared by the bike wizard and the Ciclista section. Body measurements are the
// person's, taken with BikeCraft's own method (protocol v1, not yet validated against a published fit
// protocol). They are stored as given and never converted into avatar lengths, angles or geometry.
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

export const riderOf = document => document?.rider ?? null;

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
 * The rider configuration to save after editing the profile: every other saved field (avatar, foot,
 * torso angle, foot motion) is preserved; a new rider keeps the mannequin example, marked as such.
 */
export function withProfile(rider, body, posture) {
  const configuration = rider ? structuredClone(rider) : {avatar_basis: "example"};
  delete configuration.body_measurements;
  delete configuration.posture_preference;
  if (body) configuration.body_measurements = body;
  if (posture) configuration.posture_preference = posture;
  return configuration;
}

/**
 * The rider configuration to save from the posture study: its avatar values plus the saved profile.
 * The avatar counts as entered unless it is still the example it started from.
 */
export function withAvatar(rider, configuration) {
  if (configuration === null) {
    // Removing the avatar keeps a saved profile: the avatar returns to the example values.
    if (!rider?.body_measurements && !rider?.posture_preference) return null;
    return withProfile({avatar_basis: "example"}, rider.body_measurements, rider.posture_preference);
  }
  const example = rider ? rider.avatar_basis === "example" : true;
  const reference = {...AVATAR_EXAMPLE, ...rider};
  const unchanged = AVATAR_FIELDS.every(key => configuration[key] === reference[key]);
  const result = {...configuration, avatar_basis: example && unchanged ? "example" : "entered"};
  if (!rider?.avatar_basis && rider && unchanged) delete result.avatar_basis; // Older files stay as they were.
  if (rider?.body_measurements) result.body_measurements = rider.body_measurements;
  if (rider?.posture_preference) result.posture_preference = rider.posture_preference;
  return result;
}

const AVATAR_KEYS = {none: "riderProfile.avatar.none", example: "riderProfile.avatar.example",
  entered: "riderProfile.avatar.entered", unknown: "riderProfile.avatar.unknown"};

/** Line telling where the avatar lengths come from; example values are always called examples. */
export function avatarNotice(target, rider) {
  bindMessage(target, AVATAR_KEYS[profileOf(rider).avatarBasis]);
}

/**
 * The Ciclista section editor of the saved profile. Values are local until Salva profilo; Annulla
 * modifiche reloads the saved profile. Every other rider field is preserved on save.
 */
export function bindRiderProfile({root, current, save}) {
  const get = id => root.querySelector("#rider-profile-" + id);
  const form = document.getElementById("rider-profile-form");
  const body = bodyFieldset(get("fields"), "rider-profile-");
  for (const input of Object.values(body.inputs)) input.setAttribute("form", form.id);
  let ready = false, dirty = false, saving = false;

  function error(key = "") {
    if (key) bindMessage(get("error"), key); else get("error").textContent = "";
    get("error").hidden = !key;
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
      if (applied) { load(); bindMessage(get("status"), "riderProfile.saved"); }
    } finally {
      saving = false; controls();
    }
  });
  return {
    setReady(value) { ready = value; controls(); },
    // A replaced project always reloads; other document changes reload only when nothing is being edited.
    sync(reset) { if (reset || !dirty) load(); else avatarNotice(get("avatar"), riderOf(current())); },
  };
}
