import {bindMessage, localizedOption, number, signedDecimal, text} from "./i18n.js";

const anchorIds = ["bb", "rear_axle", "front_axle", "head_top"];
const svgNs = "http://www.w3.org/2000/svg";

function svgElement(tag, attributes) {
  const element = document.createElementNS(svgNs, tag);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  return element;
}

function inputField(name, min) {
  const label = document.createElement("label");
  label.textContent = name;
  const input = document.createElement("input");
  input.type = "number";
  input.step = "any";
  if (min !== undefined) input.min = min;
  label.append(input);
  return {label, input};
}

function pointFields(point, defaultAnchor) {
  const field = document.createElement("fieldset");
  const legend = document.createElement("legend");
  bindMessage(legend, "comparison.point", {point});
  const x = inputField(point + " · X (px)", 0);
  const y = inputField(point + " · Y (px)", 0);
  const pixels = document.createElement("div");
  pixels.className = "input-grid";
  pixels.append(x.label, y.label);
  const targetLabel = document.createElement("label");
  bindMessage(targetLabel, "comparison.pointMatch", {point});
  const target = document.createElement("select");
  target.id = "comparison-target-" + point.toLowerCase();
  targetLabel.htmlFor = target.id;
  target.append(...[...anchorIds, "manual"].map(id => localizedOption("comparison.anchor." + id, id)));
  target.value = defaultAnchor;
  const manual = document.createElement("div");
  manual.className = "input-grid";
  manual.hidden = true;
  const mx = inputField(point + " · X (mm)");
  const mz = inputField(point + " · Z (mm)");
  manual.append(mx.label, mz.label);
  target.addEventListener("change", () => { manual.hidden = target.value !== "manual"; });
  field.append(legend, pixels, targetLabel, target, manual);
  return {field, x:x.input, y:y.input, target, mx:mx.input, mz:mz.input};
}

async function openPhoto(file) {
  if (file.size > 12_000_000) throw new Error(text("comparison.photoTooBig"));
  const bytes = new Uint8Array(await file.slice(0, 12).arrayBuffer());
  const ascii = (start, end) => String.fromCharCode(...bytes.slice(start, end));
  let type;
  if (bytes[0] === 255 && bytes[1] === 216 && bytes[2] === 255) type = "image/jpeg";
  if (ascii(0, 8) === "\x89PNG\r\n\x1a\n") type = "image/png";
  if (ascii(0, 4) === "RIFF" && ascii(8, 12) === "WEBP") type = "image/webp";
  if (!type) throw new Error(text("comparison.photoFormat"));
  const url = URL.createObjectURL(file.slice(0, file.size, type));
  try {
    const image = new Image();
    image.src = url;
    try {
      await image.decode();
    } catch {
      throw new Error(text("comparison.photoUnreadable"));
    }
    const width = image.naturalWidth;
    const height = image.naturalHeight;
    if (!width || !height || width > 16000 || height > 16000 || width * height > 40_000_000) {
      throw new Error(text("comparison.photoSize"));
    }
    return {url, width, height, name:file.name, file};
  } catch (error) {
    URL.revokeObjectURL(url);
    throw error;
  }
}

function pointPair(value) {
  return Array.isArray(value) && value.length === 2 && value.every(Number.isFinite);
}

function readPhotoTemplate(value) {
  const data = value?.data;
  if (value?.template_version !== 1 || value?.kind !== "photo_calibration" ||
      typeof data?.sha256 !== "string" || !/^[a-f0-9]{64}$/.test(data.sha256) ||
      !pointPair(data.image_size_px) || !data.image_size_px.every(size => Number.isInteger(size) && size > 0) ||
      !Number.isInteger(data.opacity) || data.opacity < 0 || data.opacity > 100 ||
      !Array.isArray(data.points) || data.points.length !== 2 ||
      !data.points.every(point => pointPair(point?.pixel) &&
        (point.datum === undefined ? pointPair(point.xz_mm)
          : typeof point.datum === "string" && anchorIds.includes(point.datum) && point.xz_mm === undefined))) {
    throw new Error(text("comparison.invalidTemplate"));
  }
  return data;
}

function photoDigest(photo) {
  if (!globalThis.crypto?.subtle) throw new Error(text("comparison.templateLocal"));
  photo.sha256 ??= photo.file.arrayBuffer()
    .then(buffer => crypto.subtle.digest("SHA-256", buffer))
    .then(hash => Array.from(new Uint8Array(hash), byte => byte.toString(16).padStart(2, "0")).join(""));
  return photo.sha256;
}

export function bindDrawingComparison({entry, dialog, current, history, language, fieldLabel, request, download, onCoreError}) {
  const $ = selector => dialog.querySelector(selector);
  const mode = $("#comparison-mode");
  const revisionPanel = $("#comparison-revision");
  const photoPanel = $("#comparison-photo");
  const anchor = $("#comparison-anchor");
  const jsonFile = $("#comparison-json");
  const imageFile = $("#comparison-image");
  const capture = $("#comparison-capture");
  const clearReference = $("#comparison-clear-reference");
  const historyPanel = $("#comparison-session-history");
  const historyIndex = $("#comparison-history-index");
  const useHistory = $("#comparison-use-history");
  const clearPhoto = $("#comparison-clear-photo");
  const calibrate = $("#comparison-calibrate");
  const pointPanel = $("#comparison-points");
  const templatePanel = $("#comparison-photo-templates");
  const templateFile = $("#comparison-photo-template-file");
  const saveTemplate = $("#comparison-photo-template-save");
  const picker = $("#comparison-photo-picker");
  const pickPoint = $("#comparison-pick-point");
  const preview = $("#comparison-preview");
  const legend = $("#comparison-legend");
  const opacity = $("#comparison-opacity");
  const status = $("#comparison-status");
  const differences = $("#comparison-differences");
  const evidence = $("#comparison-evidence");
  const evidenceList = $("#comparison-evidence-list");
  const deltas = $("#comparison-delta-list");
  const saveDeltas = $("#comparison-delta-download");
  const save = $("#comparison-download");
  const morph = $("#comparison-morph");
  const morphForm = $("#comparison-morph-form");
  const morphStatus = $("#morph-status");
  const morphSave = $("#morph-download");
  const points = [pointFields("A", "rear_axle"), pointFields("B", "front_axle")];
  $("#comparison-point-fields").append(...points.map(point => point.field));
  let reference;
  let referenceOrigin;
  let historyDocuments = [];
  let photo;
  let result;
  let pending = false;
  let queued;
  let opening = 0;
  let returnToArchive;

  const isPhoto = () => mode.value === "photo";
  const controls = [mode, anchor, jsonFile, imageFile, capture, historyIndex, useHistory, pickPoint,
    ...points.flatMap(({x,y,target,mx,mz}) => [x,y,target,mx,mz]),
    ...morphForm.querySelectorAll("input, select, button")];
  function sync() {
    for (const control of controls) control.disabled = pending;
    clearReference.disabled = pending || !reference;
    clearReference.hidden = !reference;
    clearPhoto.disabled = pending || !photo;
    calibrate.disabled = pending || !photo || !result;
    templateFile.disabled = calibrate.disabled;
    saveTemplate.disabled = pending || !photo?.recipe;
    save.disabled = pending || isPhoto() || !result?.reference;
    saveDeltas.disabled = save.disabled || !result?.csv;
    save.hidden = isPhoto();
    morph.hidden = isPhoto() || !result?.reference;
    morphStatus.hidden = morph.hidden;
    revisionPanel.hidden = isPhoto();
    photoPanel.hidden = !isPhoto();
    $("#comparison-calibration").hidden = !photo;
  }

  function updateOpacity() {
    preview.querySelector("[data-comparison-layer=reference]")?.setAttribute("opacity", opacity.valueAsNumber / 100);
  }

  function referenceLabel(origin) {
    if (origin?.revision) return text("comparison.archiveReference", {revision:origin.revision.slice(0, 12)});
    return origin ? text("comparison.historyReference") : "";
  }

  function paint() {
    const rendered = result?.current;
    const other = !isPhoto() && result?.reference;
    const alignedPhoto = isPhoto() && photo?.calibration;
    preview.innerHTML = rendered ? (other ? result.svg : rendered.svg) : ""; // Generated SVG from the shared renderer.
    if (alignedPhoto && rendered) {
      const image = svgElement("image", {
        href:photo.url, width:photo.width, height:photo.height,
        transform:"matrix(" + alignedPhoto.matrix_svg.join(" ") + ")",
        "data-comparison-layer":"reference",
      });
      preview.firstElementChild.prepend(image);
    }
    const layerLabel = (key, layer) => text("comparison." + key, {
      project:layer.project, revision:layer.revision.slice(0, 12),
    });
    const labels = rendered ? [layerLabel("legendCurrent", rendered)] : [];
    if (other) {
      labels.push(layerLabel("legendReference", other));
      if (referenceOrigin) labels.push(referenceLabel(referenceOrigin));
    }
    if (alignedPhoto) labels.push(text("comparison.legendPhoto", {
      file:photo.name, scale:number(alignedPhoto.scale_mm_per_px, 3),
    }));
    legend.textContent = labels.join(" | ");
    $("#comparison-opacity-row").hidden = !other && !alignedPhoto;
    differences.hidden = !other;
    deltas.replaceChildren();
    if (other) for (const row of result.deltas) {
      const label = document.createElement("dt");
      const value = document.createElement("dd");
      label.textContent = row.label;
      value.textContent = number(row.reference, 3) + " → " + number(row.current, 3)
        + " " + row.unit + " (" + signedDecimal(row.delta) + ")";
      deltas.append(label, value);
    }
    const changes = other && Array.isArray(result.evidence_changes) ? result.evidence_changes : [];
    evidence.hidden = changes.length === 0;
    evidenceList.replaceChildren();
    const basisNames = new Set(["assumed", "declared", "imported", "measured", "catalog"]);
    const evidenceText = value => {
      if (!value) return text("comparison.evidenceNone");
      const basis = basisNames.has(value.basis) ? text("comparison.evidenceBasis." + value.basis) : String(value.basis ?? "");
      return [basis, value.reference, value.note].filter(Boolean).join(" · ");
    };
    for (const row of changes) {
      const item = document.createElement("li");
      const title = document.createElement("strong");
      title.textContent = fieldLabel(row.field) ?? row.field;
      const values = document.createElement("dl");
      for (const [key, value] of [["reference", row.before], ["current", row.after]]) {
        const label = document.createElement("dt");
        label.textContent = text("comparison.evidence." + key);
        const content = document.createElement("dd");
        content.textContent = evidenceText(value);
        values.append(label, content);
      }
      item.append(title, values);
      evidenceList.append(item);
    }
    updateOpacity();
    sync();
  }

  function paintPicker() {
    picker.replaceChildren();
    if (!photo) return;
    picker.setAttribute("viewBox", "0 0 " + photo.width + " " + photo.height);
    picker.append(svgElement("image", {href:photo.url, width:photo.width, height:photo.height}));
    const radius = Math.min(photo.width, photo.height) / 33;
    for (const [index, {x,y}] of points.entries()) {
      if (!Number.isFinite(x.valueAsNumber) || !Number.isFinite(y.valueAsNumber)) continue;
      const cx = x.valueAsNumber;
      const cy = y.valueAsNumber;
      picker.append(svgElement("circle", {cx, cy, r:radius, fill:"#24533d", stroke:"white", "stroke-width":radius/8}));
      const text = svgElement("text", {x:cx, y:cy+radius/3, "text-anchor":"middle", "font-size":radius, fill:"white"});
      text.textContent = index === 0 ? "A" : "B";
      picker.append(text);
    }
  }

  async function perform(work, trigger) {
    if (pending) {
      queued = {work, trigger, ticket:opening};
      return;
    }
    const ticket = opening;
    const active = () => dialog.open && opening === ticket;
    pending = true;
    status.textContent = text("comparison.preparing");
    sync();
    try {
      await work(active);
    } catch (error) {
      if (active()) {
        status.textContent = error.message;
        onCoreError(error);
      }
    } finally {
      pending = false;
      const next = queued;
      queued = undefined;
      if (next && dialog.open && next.ticket === opening) {
        perform(next.work, next.trigger);
      } else if (opening === ticket) {
        sync();
        if (active() && trigger && (document.activeElement === document.body || document.activeElement === dialog)) trigger.focus();
      }
    }
  }

  function refresh(candidate = reference, success = "", trigger, replace = false, origin = null) {
    perform(async active => {
      const payload = {current:current(), anchor:anchor.value, language:language()};
      if (!isPhoto() && candidate) payload.reference = candidate;
      const response = await request("studio.compare", payload);
      if (!active()) return;
      result = response;
      if (replace) {
        reference = candidate;
        referenceOrigin = origin;
        morphStatus.textContent = "";
      }
      paint();
      status.textContent = success || (isPhoto() || reference ? "" : text("comparison.captureHelp"));
    }, trigger);
  }

  function open(candidate = reference, archivedRevision = null, returnFocus = null) {
    opening++;
    queued = undefined;
    result = undefined;
    returnToArchive = returnFocus;
    if (archivedRevision) mode.value = "revision";
    historyDocuments = history();
    historyPanel.hidden = historyDocuments.length === 0;
    historyPanel.open = false;
    historyIndex.replaceChildren(...historyDocuments.map((_, index) =>
      localizedOption(index === 0 ? "comparison.historyLatest" : "comparison.historyEarlier",
        String(index), {count:number(index + 1)})));
    $("#comparison-revision-options").open = false;
    templatePanel.open = false;
    // Comparing an archived revision is about its dimensions: show them open (#162).
    differences.open = Boolean(archivedRevision);
    evidence.open = false;
    morph.open = false;
    morphStatus.textContent = "";
    paint();
    dialog.showModal();
    const origin = archivedRevision ? {revision:archivedRevision} : null;
    refresh(candidate, referenceLabel(origin), mode, Boolean(origin), origin);
  }
  entry.addEventListener("click", () => open());
  $("#comparison-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    opening++;
    queued = undefined;
    const restore = returnToArchive;
    returnToArchive = null;
    historyDocuments = [];
    if (restore) restore();
    // Native modal dismissal already restores the opener. The queued close
    // event must not steal focus from a control the user has since reached.
    else if (document.activeElement === document.body || dialog.contains(document.activeElement)) {
      entry.focus();
    }
  });
  mode.addEventListener("change", () => {
    morphStatus.textContent = "";
    result = undefined;
    paint();
    refresh(reference, "", mode);
  });
  anchor.addEventListener("change", () => refresh(reference, "", anchor));
  capture.addEventListener("click", () => refresh(structuredClone(current()),
    text("comparison.captured"), capture, true));
  useHistory.addEventListener("click", () => {
    const candidate = historyDocuments[historyIndex.selectedIndex];
    if (candidate) refresh(candidate, text("comparison.historyReference"), useHistory, true, {kind:"history"});
  });
  clearReference.addEventListener("click", () => refresh(null, text("comparison.revisionRemoved"), capture, true));
  jsonFile.addEventListener("change", () => {
    const [file] = jsonFile.files;
    jsonFile.value = "";
    if (!file) return;
    perform(async active => {
      if (file.size > 512_000) throw new Error(text("comparison.projectTooBig"));
      let candidate;
      try {
        candidate = JSON.parse(await file.text());
      } catch {
        throw new Error(text("comparison.unreadableJson"));
      }
      if (!active()) return;
      const response = await request("studio.compare", {current:current(), reference:candidate, anchor:anchor.value, language:language()});
      if (!active()) return;
      reference = candidate;
      referenceOrigin = null;
      morphStatus.textContent = "";
      result = response;
      paint();
      status.textContent = text("comparison.referenceOpened", {file:file.name});
    }, jsonFile);
  });
  imageFile.addEventListener("change", () => {
    const [file] = imageFile.files;
    imageFile.value = "";
    if (!file) return;
    perform(async active => {
      const candidate = await openPhoto(file);
      if (!active()) {
        URL.revokeObjectURL(candidate.url);
        return;
      }
      if (photo) URL.revokeObjectURL(photo.url);
      photo = candidate;
      for (const {x,y} of points) {
        x.value = y.value = "";
        x.max = photo.width;
        y.max = photo.height;
      }
      pickPoint.value = "0";
      $("#comparison-photo-name").textContent = photo.name;
      pointPanel.open = true;
      paintPicker();
      paint();
      status.textContent = text("comparison.photoOpened");
    }, imageFile);
  });
  clearPhoto.addEventListener("click", () => {
    URL.revokeObjectURL(photo.url);
    photo = undefined;
    $("#comparison-photo-name").textContent = "";
    paintPicker();
    paint();
    status.textContent = text("comparison.photoRemoved");
    imageFile.focus();
  });
  function pointsChanged() {
    paintPicker();
    if (photo?.calibration) status.textContent = text("comparison.staleCalibration");
  }
  $("#comparison-point-fields").addEventListener("input", pointsChanged);
  picker.addEventListener("click", event => {
    if (!photo || pending) return;
    const matrix = picker.getScreenCTM();
    if (!matrix) return;
    const {x,y} = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    if (x < 0 || y < 0 || x > photo.width || y > photo.height) return;
    const index = Number(pickPoint.value);
    points[index].x.value = x.toFixed(2);
    points[index].y.value = y.toFixed(2);
    pickPoint.value = String(1-index);
    pointsChanged();
  });
  async function fitPhoto(recipe) {
    const source = recipe.map(point => point.pixel);
    const target = recipe.map(point => point.xz_mm ?? result.current.datums_mm[point.datum]);
    if (![...source, ...target].every(pointPair)) {
      throw new Error(text("comparison.fillPoints"));
    }
    return request("studio.calibrate_photo", {
      image_size_px:[photo.width,photo.height], source_points_px:source, target_points_mm:target, language:language(),
    });
  }

  function showCalibration(calibration, recipe) {
    photo.calibration = calibration;
    photo.recipe = recipe;
    paint();
    status.textContent = text("comparison.aligned", {angle:number(calibration.rotation_svg_deg, 3)});
  }

  calibrate.addEventListener("click", () => {
    if (calibrate.disabled) return;
    perform(async active => {
      const recipe = points.map(({x,y,target,mx,mz}) => {
        const pixel = [x.valueAsNumber,y.valueAsNumber];
        return target.value === "manual" ? {pixel, xz_mm:[mx.valueAsNumber,mz.valueAsNumber]}
          : {pixel, datum:target.value};
      });
      const calibration = await fitPhoto(recipe);
      if (!active()) return;
      showCalibration(calibration, recipe);
      pointPanel.open = false;
      pointPanel.querySelector("summary").focus();
    }, calibrate);
  });

  saveTemplate.addEventListener("click", () => {
    if (saveTemplate.disabled) return;
    perform(async active => {
      const sha256 = await photoDigest(photo);
      if (!active()) return;
      const data = {sha256, image_size_px:[photo.width,photo.height],
        points:photo.recipe, opacity:opacity.valueAsNumber};
      const template = {template_version:1, kind:"photo_calibration", data};
      download(JSON.stringify(template, null, 2) + "\n", "application/json", "bikecraft-foto.template.json");
      status.textContent = text("comparison.templateReady");
    }, saveTemplate);
  });

  templateFile.addEventListener("change", () => {
    const [file] = templateFile.files;
    templateFile.value = "";
    if (!file || templateFile.disabled) return;
    perform(async active => {
      if (file.size > 16_384) throw new Error(text("comparison.templateTooBig"));
      let value;
      try {
        value = JSON.parse(await file.text());
      } catch {
        throw new Error(text("comparison.templateJson"));
      }
      if (!active()) return;
      const data = readPhotoTemplate(value);
      if (data.image_size_px[0] !== photo.width || data.image_size_px[1] !== photo.height ||
          data.sha256 !== await photoDigest(photo)) {
        throw new Error(text("comparison.templateOtherPhoto"));
      }
      if (!active()) return;
      const calibration = await fitPhoto(data.points);
      if (!active()) return;
      for (const [index, point] of data.points.entries()) {
        const {x,y,target,mx,mz} = points[index];
        [x.value,y.value] = point.pixel;
        target.value = point.datum ?? "manual";
        [mx.value,mz.value] = point.xz_mm ?? ["",""];
        target.dispatchEvent(new Event("change"));
      }
      opacity.value = data.opacity;
      paintPicker();
      showCalibration(calibration, data.points);
      status.textContent = text("comparison.templateApplied", {status:status.textContent});
    }, templateFile);
  });

  morphForm.addEventListener("input", () => { morphStatus.textContent = ""; });
  morphForm.addEventListener("submit", event => {
    event.preventDefault();
    if (pending || isPhoto() || !reference || !result?.reference) return;
    const payload = {
      from:reference, to:current(), frame_count:$("#morph-frames").valueAsNumber,
      alignment:$("#morph-alignment").value, language:language(),
    };
    const settings = {
      width_px:$("#morph-width").valueAsNumber, delay_ms:$("#morph-delay").valueAsNumber,
      repeat:$("#morph-repeat").checked, boomerang:$("#morph-boomerang").checked,
    };
    perform(async active => {
      morphStatus.textContent = text("comparison.calculating");
      try {
        const animation = await request("studio.morph", payload);
        if (!active()) return;
        morphStatus.textContent = text("comparison.encoding");
        const gif = await request("studio.gif", {frames:animation.frames, settings});
        if (!active()) return;
        download(gif, "image/gif", "morph-bikecraft.gif");
        morphStatus.textContent = text("comparison.gifReady");
        status.textContent = "";
      } catch (error) {
        if (active()) {
          morphStatus.textContent = error.message;
          status.textContent = "";
        }
        onCoreError(error);
      }
    }, morphSave);
  });
  opacity.addEventListener("input", updateOpacity);
  save.addEventListener("click", () => {
    if (!save.disabled) download(preview.firstElementChild.outerHTML, "image/svg+xml", "confronto-bikecraft.svg");
  });
  saveDeltas.addEventListener("click", () => {
    if (!saveDeltas.disabled) download(result.csv, "text/csv;charset=utf-8", "differenze-revisioni.csv");
  });
  return {openArchive: (document, revision, restore) => open(document, revision, restore),
    setReady(ready) { entry.disabled = !ready; }};
}
