import {bindMessage, localizedOption, number, text} from "./i18n.js";

const defaults = {mode: "derailleur", extra_pairs: null, belt_pitch_mm: 11, belt_teeth: []};

export function bindDriveSizing(parent, anchor) {
  const panel = document.createElement("details");
  panel.id = "drive-sizing";
  panel.className = "advanced-controls";
  const summary = document.createElement("summary");
  bindMessage(summary, "sizing.title");
  const grid = document.createElement("div");
  grid.className = "input-grid";
  function field(key, labelText, input) {
    input.id = `drive-sizing-${key}`;
    const label = document.createElement("label");
    const title = document.createElement("span");
    title.id = `${input.id}-label`;
    bindMessage(title, labelText);
    input.setAttribute("aria-labelledby", title.id);
    label.append(title, input);
    grid.append(label);
    return input;
  }
  const mode = field("mode", "sizing.mode", document.createElement("select"));
  mode.parentElement.className = "wide";
  for (const [value, label] of [
    ["derailleur", "sizing.derailleur"], ["single_speed", "sizing.single"], ["belt", "sizing.belt"],
  ]) mode.add(localizedOption(label, value));

  const extra = field("extra", "sizing.extra", document.createElement("input"));
  extra.type = "number";
  extra.min = "-10";
  extra.max = "10";
  extra.step = "1";

  const pitch = field("pitch", "sizing.pitch", document.createElement("input"));
  pitch.type = "number";
  pitch.step = "any";
  pitch.required = true;
  const beltDiagram = document.createElement("div");
  beltDiagram.id = "belt-pitch-diagram";
  const counts = field("teeth", "sizing.counts", document.createElement("input"));
  counts.setAttribute("data-l10n-placeholder", "sizing.countsHint");
  counts.placeholder = text("sizing.countsHint");
  counts.parentElement.className = "wide";

  const output = document.createElement("p");
  output.id = "drive-sizing-result";
  const travel = document.createElement("p");
  travel.id = "drive-sizing-travel";
  const fits = document.createElement("ul");
  fits.id = "drive-sizing-candidates";
  const help = document.createElement("p");
  bindMessage(help, "sizing.help");
  panel.append(summary, beltDiagram, grid, output, travel, fits, help);
  parent.insertBefore(panel, anchor);

  function readCounts() {
    const tokens = counts.value.trim().split(/[\s,;]+/).filter(Boolean);
    return tokens.map((token) => /^\d+$/.test(token) ? Number(token) : NaN);
  }

  function validateCounts() {
    const values = readCounts();
    const valid = values.length <= 30 && new Set(values).size === values.length
      && values.every((value) => value >= 8 && value <= 1000);
    counts.setCustomValidity(valid ? "" : text("sizing.invalidCounts"));
  }
  counts.addEventListener("input", validateCounts);
  pitch.addEventListener("input", validatePitch);
  function validatePitch() {
    const value = pitch.valueAsNumber;
    pitch.setCustomValidity(value > 5 && value < 30 ? "" : text("sizing.invalidPitch"));
  }

  let mounted = false;
  let branded = false;
  function availability() {
    const belt = mode.value === "belt";
    mode.disabled = !mounted;
    beltDiagram.hidden = !mounted || !belt;
    for (const input of [extra, pitch, counts]) {
      const active = mounted && (input === extra ? !belt : belt && !branded);
      input.parentElement.hidden = !active;
      input.disabled = !active;
    }
    extra.placeholder = mode.value === "derailleur" ? "1" : "0";
  }
  mode.addEventListener("input", availability);

  function fitText(fit, travelKind) {
    if (!Number.isFinite(fit.center_distance_mm)) return text("sizing.unresolved");
    const range = travelKind === "fixed"
      ? fit.within_travel ? "sizing.matchesFixed" : "sizing.requiresDifferent"
      : fit.within_travel ? "sizing.withinTravel" : "sizing.outsideTravel";
    return text("sizing.fit", {distance:number(fit.center_distance_mm), range:text(range)});
  }

  function render(result) {
    fits.replaceChildren();
    if (!result) {
      bindMessage(output);
      bindMessage(travel);
      return;
    }
    const pair = () => text("sizing.pair", {front:result.front_teeth, rear:result.rear_teeth});
    if (result.candidate_basis === "gates_catalog") {
      const status = () => text(`sizing.gates.${result.status}`);
      bindMessage(output, "sizing.gates.summary", () => ({
        pair:pair(), line:result.gates.product_line, status:status(),
      }));
      for (const candidate of result.candidates) {
        const row = document.createElement("li");
        const range = candidate.tensioning_range_ok === true ? "verified"
          : candidate.tensioning_range_ok === false ? "incompatible" : "unknown";
        bindMessage(row, "sizing.gates.candidate", () => ({
          part:candidate.part_number, length:number(candidate.length_mm),
          fit:Number.isFinite(candidate.center_distance_mm)
            ? text("sizing.fit", {distance:number(candidate.center_distance_mm), range:text(`sizing.gates.${range}`)})
            : text("sizing.unresolved"),
        }));
        fits.append(row);
      }
    } else if (result.status === "not_coplanar") {
      bindMessage(output, "sizing.notCoplanar", () => ({pair:pair()}));
    } else if (result.status === "overlapping_sprockets") {
      bindMessage(output, "sizing.overlap", () => ({pair:pair()}));
    } else if (result.mode === "belt") {
      const basis = result.candidate_basis === "theoretical" ? "sizing.theoretical" : "sizing.entered";
      bindMessage(output, "sizing.nominal", () => ({pair:pair(), value:number(result.nominal_teeth), basis:text(basis)}));
      for (const candidate of result.candidates) {
        const row = document.createElement("li");
        bindMessage(row, "sizing.candidate", () => ({
          count:candidate.teeth, length:number(candidate.length_mm), fit:fitText(candidate, result.travel.kind),
        }));
        fits.append(row);
      }
    } else {
      bindMessage(output, "sizing.chain", () => ({
        pair:pair(), count:result.links, minimum:result.minimum_links,
        warning:result.status === "below_minimum" ? text("sizing.below") : "",
      }));
      if (result.mode === "single_speed") {
        const row = document.createElement("li");
        const fit = result.fixed_chain_fit;
        bindMessage(row, fit ? "sizing.singleFit" : "sizing.align",
          () => ({fit:fit ? fitText(fit, result.travel.kind) : ""}));
        fits.append(row);
      }
    }
    if (result.candidate_basis === "gates_catalog" && result.travel.kind === "fixed") {
      bindMessage(travel);
      return;
    }
    bindMessage(travel, result.travel.kind === "slider" ? "sizing.slider" : "sizing.fixed", () => ({
      current:number(result.center_distance_mm), min:number(result.travel.min_mm),
      max:number(result.travel.max_mm), offset:number(result.chainline_offset_mm),
    }));
  }

  return {
    sync(drivetrain, result) {
      mounted = Boolean(drivetrain);
      const settings = drivetrain?.sizing ?? defaults;
      branded = Boolean(settings.gates);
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
