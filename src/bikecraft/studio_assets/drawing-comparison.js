const anchorNames = {
  bb: "Movimento centrale",
  rear_axle: "Asse posteriore",
  front_axle: "Asse anteriore",
  head_top: "Sommità dello sterzo",
};
const svgNs = "http://www.w3.org/2000/svg";
const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 3});
const signed = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 3, signDisplay: "exceptZero"});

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
  legend.textContent = "Punto " + point;
  const x = inputField(point + " · X (px)", 0);
  const y = inputField(point + " · Y (px)", 0);
  const pixels = document.createElement("div");
  pixels.className = "input-grid";
  pixels.append(x.label, y.label);
  const targetLabel = document.createElement("label");
  targetLabel.textContent = "Corrispondenza di " + point;
  const target = document.createElement("select");
  target.id = "comparison-target-" + point.toLowerCase();
  targetLabel.htmlFor = target.id;
  for (const [id, label] of [...Object.entries(anchorNames), ["manual", "Coordinate note"]]) {
    target.append(new Option(label, id, false, id === defaultAnchor));
  }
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
  if (file.size > 12_000_000) throw new Error("La foto supera 12 MB.");
  const bytes = new Uint8Array(await file.slice(0, 12).arrayBuffer());
  const ascii = (start, end) => String.fromCharCode(...bytes.slice(start, end));
  let type;
  if (bytes[0] === 255 && bytes[1] === 216 && bytes[2] === 255) type = "image/jpeg";
  if (ascii(0, 8) === "\x89PNG\r\n\x1a\n") type = "image/png";
  if (ascii(0, 4) === "RIFF" && ascii(8, 12) === "WEBP") type = "image/webp";
  if (!type) throw new Error("Scegli una foto JPG, PNG o WebP.");
  const url = URL.createObjectURL(file.slice(0, file.size, type));
  try {
    const image = new Image();
    image.src = url;
    try {
      await image.decode();
    } catch {
      throw new Error("La foto non è leggibile.");
    }
    const width = image.naturalWidth;
    const height = image.naturalHeight;
    if (!width || !height || width > 16000 || height > 16000 || width * height > 40_000_000) {
      throw new Error("La foto supera 16.000 pixel per lato o 40 megapixel.");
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
          : typeof point.datum === "string" && Object.hasOwn(anchorNames, point.datum) && point.xz_mm === undefined))) {
    throw new Error("Template di calibrazione non valido.");
  }
  return data;
}

function photoDigest(photo) {
  if (!globalThis.crypto?.subtle) throw new Error("Apri Studio in locale per usare i template di calibrazione.");
  photo.sha256 ??= photo.file.arrayBuffer()
    .then(buffer => crypto.subtle.digest("SHA-256", buffer))
    .then(hash => Array.from(new Uint8Array(hash), byte => byte.toString(16).padStart(2, "0")).join(""));
  return photo.sha256;
}

export function bindDrawingComparison({entry, dialog, current, request, download, onCoreError}) {
  const $ = selector => dialog.querySelector(selector);
  const mode = $("#comparison-mode");
  const revisionPanel = $("#comparison-revision");
  const photoPanel = $("#comparison-photo");
  const anchor = $("#comparison-anchor");
  const jsonFile = $("#comparison-json");
  const imageFile = $("#comparison-image");
  const capture = $("#comparison-capture");
  const clearReference = $("#comparison-clear-reference");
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
  let photo;
  let result;
  let pending = false;
  let opening = 0;

  const isPhoto = () => mode.value === "photo";
  const controls = [mode, anchor, jsonFile, imageFile, capture, pickPoint,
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
    const activeLabel = rendered ? "Corrente · " + rendered.project + " · " + rendered.revision.slice(0, 12) : "";
    legend.textContent = activeLabel + (other ? " | Riferimento · " + other.project + " · " + other.revision.slice(0, 12)
      : alignedPhoto ? " | Foto · " + photo.name + " · " + number.format(alignedPhoto.scale_mm_per_px) + " mm/px" : "");
    $("#comparison-opacity-row").hidden = !other && !alignedPhoto;
    differences.hidden = !other;
    deltas.replaceChildren();
    if (other) for (const row of result.deltas) {
      const label = document.createElement("dt");
      const value = document.createElement("dd");
      label.textContent = row.label;
      value.textContent = number.format(row.reference) + " → " + number.format(row.current)
        + " " + row.unit + " (" + signed.format(row.delta) + ")";
      deltas.append(label, value);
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
    if (pending) return;
    const ticket = opening;
    const active = () => dialog.open && opening === ticket;
    pending = true;
    status.textContent = "Preparazione del confronto…";
    sync();
    try {
      await work(active);
    } catch (error) {
      if (active()) status.textContent = error.message;
      onCoreError(error);
    } finally {
      pending = false;
      sync();
      if (active() && trigger && (document.activeElement === document.body || document.activeElement === dialog)) trigger.focus();
      if (!active() && dialog.open) refresh();
    }
  }

  function refresh(candidate = reference, success = "", trigger, replace = false) {
    perform(async active => {
      const payload = {current:current(), anchor:anchor.value};
      if (!isPhoto() && candidate) payload.reference = candidate;
      const response = await request("studio.compare", payload);
      if (!active()) return;
      result = response;
      if (replace) {
        reference = candidate;
        morphStatus.textContent = "";
      }
      paint();
      status.textContent = success || (isPhoto() || reference ? "" : "Fissa una revisione, poi modifica il progetto e riapri il confronto.");
    }, trigger);
  }

  entry.addEventListener("click", () => {
    result = undefined;
    $("#comparison-revision-options").open = false;
    templatePanel.open = false;
    differences.open = false;
    morph.open = false;
    morphStatus.textContent = "";
    paint();
    dialog.showModal();
    refresh(reference, "", mode);
  });
  $("#comparison-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => { opening++; entry.focus(); });
  mode.addEventListener("change", () => {
    morphStatus.textContent = "";
    result = undefined;
    paint();
    refresh(reference, "", mode);
  });
  anchor.addEventListener("change", () => refresh(reference, "", anchor));
  capture.addEventListener("click", () => refresh(structuredClone(current()),
    "Revisione fissata in questa scheda.", capture, true));
  clearReference.addEventListener("click", () => refresh(null, "Revisione rimossa.", capture, true));
  jsonFile.addEventListener("change", () => {
    const [file] = jsonFile.files;
    jsonFile.value = "";
    if (!file) return;
    perform(async active => {
      if (file.size > 512_000) throw new Error("Il progetto supera 512 kB.");
      let candidate;
      try {
        candidate = JSON.parse(await file.text());
      } catch {
        throw new Error("Il file JSON non è leggibile.");
      }
      if (!active()) return;
      const response = await request("studio.compare", {current:current(), reference:candidate, anchor:anchor.value});
      if (!active()) return;
      reference = candidate;
      morphStatus.textContent = "";
      result = response;
      paint();
      status.textContent = "Riferimento aperto · " + file.name;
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
      status.textContent = "Foto aperta. Indica due punti per allinearla.";
    }, imageFile);
  });
  clearPhoto.addEventListener("click", () => {
    URL.revokeObjectURL(photo.url);
    photo = undefined;
    $("#comparison-photo-name").textContent = "";
    paintPicker();
    paint();
    status.textContent = "Foto rimossa.";
    imageFile.focus();
  });
  function pointsChanged() {
    paintPicker();
    if (photo?.calibration) status.textContent = "La vista mostra l’allineamento precedente. Applica la calibrazione per aggiornarlo.";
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
      throw new Error("Compila le coordinate di entrambi i punti.");
    }
    return request("studio.calibrate_photo", {
      image_size_px:[photo.width,photo.height], source_points_px:source, target_points_mm:target,
    });
  }

  function showCalibration(calibration, recipe) {
    photo.calibration = calibration;
    photo.recipe = recipe;
    paint();
    status.textContent = "Foto allineata · " + number.format(calibration.rotation_svg_deg) + "° nella vista.";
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
      status.textContent = "Template di calibrazione pronto. Conserva anche il file della foto.";
    }, saveTemplate);
  });

  templateFile.addEventListener("change", () => {
    const [file] = templateFile.files;
    templateFile.value = "";
    if (!file || templateFile.disabled) return;
    perform(async active => {
      if (file.size > 16_384) throw new Error("Il template di calibrazione supera 16 kB.");
      let value;
      try {
        value = JSON.parse(await file.text());
      } catch {
        throw new Error("Il template di calibrazione non è un JSON leggibile.");
      }
      if (!active()) return;
      const data = readPhotoTemplate(value);
      if (data.image_size_px[0] !== photo.width || data.image_size_px[1] !== photo.height ||
          data.sha256 !== await photoDigest(photo)) {
        throw new Error("Il template appartiene a un’altra foto. Apri il file originale.");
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
      status.textContent = "Template applicato. " + status.textContent;
    }, templateFile);
  });

  morphForm.addEventListener("input", () => { morphStatus.textContent = ""; });
  morphForm.addEventListener("submit", event => {
    event.preventDefault();
    if (pending || isPhoto() || !reference || !result?.reference) return;
    const payload = {
      from:reference, to:current(), frame_count:$("#morph-frames").valueAsNumber,
      alignment:$("#morph-alignment").value,
    };
    const settings = {
      width_px:$("#morph-width").valueAsNumber, delay_ms:$("#morph-delay").valueAsNumber,
      repeat:$("#morph-repeat").checked, boomerang:$("#morph-boomerang").checked,
    };
    perform(async active => {
      morphStatus.textContent = "Calcolo dei fotogrammi…";
      try {
        const animation = await request("studio.morph", payload);
        if (!active()) return;
        morphStatus.textContent = "Codifica del GIF…";
        const gif = await request("studio.gif", {frames:animation.frames, settings});
        if (!active()) return;
        download(gif, "image/gif", "morph-bikecraft.gif");
        morphStatus.textContent = "GIF pronto.";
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
  return {setReady(ready) { entry.disabled = !ready; }};
}
