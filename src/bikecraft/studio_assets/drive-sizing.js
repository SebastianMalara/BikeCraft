const defaults = {mode: "derailleur", extra_pairs: null, belt_pitch_mm: 11, belt_teeth: []};
const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

export function bindDriveSizing(parent, anchor) {
  const panel = document.createElement("details");
  panel.id = "drive-sizing";
  panel.className = "advanced-controls";
  const summary = document.createElement("summary");
  summary.textContent = "Catena e cinghia";
  const grid = document.createElement("div");
  grid.className = "input-grid";
  function field(key, labelText, input) {
    input.id = `drive-sizing-${key}`;
    const label = document.createElement("label");
    const title = document.createElement("span");
    title.id = `${input.id}-label`;
    title.textContent = labelText;
    input.setAttribute("aria-labelledby", title.id);
    label.append(title, input);
    grid.append(label);
    return input;
  }
  const mode = field("mode", "Tipo di trasmissione per il calcolo", document.createElement("select"));
  mode.parentElement.className = "wide";
  for (const [value, label] of [
    ["derailleur", "Catena con deragliatore"], ["single_speed", "Catena monomarcia"], ["belt", "Cinghia"],
  ]) mode.add(new Option(label, value));

  const extra = field("extra", "Coppie di maglie aggiuntive", document.createElement("input"));
  extra.type = "number";
  extra.min = "-10";
  extra.max = "10";
  extra.step = "1";

  const pitch = field("pitch", "Passo cinghia (mm)", document.createElement("input"));
  pitch.type = "number";
  pitch.step = "any";
  pitch.required = true;
  const counts = field("teeth", "Lunghezze disponibili (denti, separate da virgole)", document.createElement("input"));
  counts.placeholder = "Lascia vuoto per la stima teorica";
  counts.parentElement.className = "wide";

  const output = document.createElement("p");
  output.id = "drive-sizing-result";
  const travel = document.createElement("p");
  travel.id = "drive-sizing-travel";
  const fits = document.createElement("ul");
  fits.id = "drive-sizing-candidates";
  const help = document.createElement("p");
  help.textContent = "Stima per due ruote dentate. Verifica il montaggio e la tensione con i componenti reali.";
  panel.append(summary, grid, output, travel, fits, help);
  parent.insertBefore(panel, anchor);

  function readCounts() {
    const tokens = counts.value.trim().split(/[\s,;]+/).filter(Boolean);
    return tokens.map((token) => /^\d+$/.test(token) ? Number(token) : NaN);
  }

  function validateCounts() {
    const values = readCounts();
    const valid = values.length <= 30 && new Set(values).size === values.length
      && values.every((value) => value >= 8 && value <= 1000);
    counts.setCustomValidity(valid ? "" : "Inserisci fino a 30 numeri interi distinti tra 8 e 1000.");
  }
  counts.addEventListener("input", validateCounts);
  pitch.addEventListener("input", validatePitch);
  function validatePitch() {
    const value = pitch.valueAsNumber;
    pitch.setCustomValidity(value > 5 && value < 30 ? "" : "Inserisci un passo maggiore di 5 e minore di 30 mm.");
  }

  let mounted = false;
  function availability() {
    const belt = mode.value === "belt";
    mode.disabled = !mounted;
    for (const input of [extra, pitch, counts]) {
      const active = mounted && (input === extra ? !belt : belt);
      input.parentElement.hidden = !active;
      input.disabled = !active;
    }
    extra.placeholder = mode.value === "derailleur" ? "1" : "0";
  }
  mode.addEventListener("input", availability);

  function fitText(fit, travelKind) {
    if (!Number.isFinite(fit.center_distance_mm)) return "interasse non risolvibile";
    const range = travelKind === "fixed"
      ? fit.within_travel ? "coincide con l’interasse fisso" : "richiede un altro interasse"
      : fit.within_travel ? "entro la corsa" : "fuori dalla corsa";
    return `interasse ${mm.format(fit.center_distance_mm)} mm · ${range}`;
  }

  function render(result) {
    fits.replaceChildren();
    if (!result) return;
    const pair = `${result.front_teeth} × ${result.rear_teeth} denti`;
    if (result.status === "not_coplanar") {
      output.textContent = `${pair} · Allinea le linee della corona e del pignone selezionati per calcolare la cinghia.`;
    } else if (result.status === "overlapping_sprockets") {
      output.textContent = `${pair} · Le circonferenze primitive si sovrappongono.`;
    } else if (result.mode === "belt") {
      const basis = result.candidate_basis === "theoretical" ? "Denti teorici" : "Lunghezze inserite";
      output.textContent = `${pair} · Stima ${mm.format(result.nominal_teeth)} denti · ${basis}`;
      for (const candidate of result.candidates) {
        const row = document.createElement("li");
        row.textContent = `${candidate.teeth} denti · ${mm.format(candidate.length_mm)} mm · ${fitText(candidate, result.travel.kind)}`;
        fits.append(row);
      }
    } else {
      const warning = result.status === "below_minimum" ? " · sotto il minimo stimato" : "";
      output.textContent = `${pair} · ${result.links} maglie · minimo ${result.minimum_links}${warning}`;
      if (result.mode === "single_speed") {
        const row = document.createElement("li");
        row.textContent = result.fixed_chain_fit ? fitText(result.fixed_chain_fit, result.travel.kind)
          : "Allinea le linee per calcolare l’interasse monomarcia.";
        fits.append(row);
      }
    }
    const center = result.travel.kind === "slider"
      ? `Interasse attuale ${mm.format(result.center_distance_mm)} mm · slider da ${mm.format(result.travel.min_mm)} a ${mm.format(result.travel.max_mm)} mm`
      : `Interasse fisso ${mm.format(result.center_distance_mm)} mm`;
    travel.textContent = center + ` · scarto linea della coppia ${mm.format(result.chainline_offset_mm)} mm`;
  }

  return {
    sync(drivetrain, result) {
      mounted = Boolean(drivetrain);
      const settings = drivetrain?.sizing ?? defaults;
      mode.value = settings.mode;
      extra.value = settings.extra_pairs ?? "";
      pitch.value = settings.belt_pitch_mm;
      counts.value = settings.belt_teeth.join(", ");
      availability();
      validateCounts();
      validatePitch();
      render(result);
    },
    changes(saved) {
      const current = saved ?? defaults;
      const next = {
        mode: mode.value,
        extra_pairs: extra.disabled ? current.extra_pairs : extra.value === "" ? null : extra.valueAsNumber,
        belt_pitch_mm: pitch.disabled ? current.belt_pitch_mm : pitch.valueAsNumber,
        belt_teeth: counts.disabled ? current.belt_teeth : readCounts(),
      };
      if (Object.keys(next).some((key) => JSON.stringify(next[key]) !== JSON.stringify(current[key]))) return next;
      return undefined;
    },
  };
}
