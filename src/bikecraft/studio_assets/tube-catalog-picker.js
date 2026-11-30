import {bindMessage, localizedOption, number, text} from "./i18n.js";

const supplierNames = new Map([
  ["generic", "catalog.tubeGeneric"],
  ["columbus", "Columbus"],
  ["dedacciai", "Dedacciai"],
  ["reynolds", "Reynolds"],
]);

function dimensions(tube) {
  const walls = tube.thickness.every(wall => wall === tube.thickness[0])
    ? tube.thickness.slice(0, 1) : tube.thickness;
  return `Ø${number(tube.od)} × ${walls.map(wall => number(wall)).join("/")} × ${number(tube.length, 0)} mm`;
}

export function bindTubeCatalogPicker(field, roleLabel, code) {
  const filters = document.createElement("div");
  filters.className = "tube-catalog-filters";
  const supplier = document.createElement("select");
  const series = document.createElement("select");
  const search = document.createElement("input");
  search.type = "search";
  search.autocomplete = "off";
  for (const [control, key] of [[supplier, "Supplier"], [series, "Series"], [search, "Filter"]]) {
    const label = document.createElement("label");
    const caption = document.createElement("span");
    control.id = code.id + "-" + key.toLowerCase();
    caption.id = control.id + "-label";
    label.htmlFor = control.id;
    bindMessage(caption, "catalog.tube" + key);
    label.append(caption, control);
    filters.append(label);
    control.setAttribute("aria-labelledby", roleLabel.id + " " + caption.id);
  }
  field.insertBefore(filters, code);

  const codeLabel = document.createElement("label");
  codeLabel.id = code.id + "-choice";
  codeLabel.htmlFor = code.id;
  code.setAttribute("aria-labelledby", roleLabel.id + " " + codeLabel.id);
  field.insertBefore(codeLabel, code);

  const citation = document.createElement("small");
  const link = document.createElement("a");
  link.id = code.id + "-source";
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  const notice = document.createElement("span");
  notice.id = code.id + "-source-note";
  citation.setAttribute("aria-live", "polite");
  citation.append(link, notice);
  const empty = document.createElement("small");
  empty.className = "tube-catalog-empty";
  empty.setAttribute("role", "status");
  field.append(empty, citation);

  const byCode = new Map();
  const bySupplier = new Map();
  let documentCode;

  function updateSource() {
    const row = byCode.get(code.value);
    const source = row?.source;
    link.hidden = !source?.url?.startsWith("https://") || !row.tube.source_page;
    if (!link.hidden) {
      const url = new URL(source.url);
      url.hash = "page=" + row.tube.source_page;
      link.href = url.href;
      const year = String(source.catalog_year ?? "");
      const title = year && !source.title.includes(year) ? `${source.title} (${year})` : source.title;
      bindMessage(link, "catalog.sourcePage", {source:title, page:row.tube.source_page});
    } else {
      link.removeAttribute("href");
      bindMessage(link, null);
    }
    const note = row?.supplier === "generic" ? "catalog.tubeNominal"
      : source?.catalog_status === "archived" ? "catalog.tubeArchived" : null;
    bindMessage(notice, note);
    citation.hidden = link.hidden && !note;
    const descriptions = [link.hidden ? null : link.id, note ? notice.id : null].filter(Boolean);
    if (descriptions.length) code.setAttribute("aria-describedby", descriptions.join(" "));
    else code.removeAttribute("aria-describedby");
  }

  function codeOption(row, selectedOutsideFilters = false) {
    const {tube, supplier} = row;
    const values = () => ({
      tube: [supplier === "generic" ? null : tube.code, dimensions(tube)].filter(Boolean).join(" · "),
    });
    const message = selectedOutsideFilters ? "catalog.tubeSelected" : "catalog.tubeOption";
    const option = new Option("", tube.code);
    bindMessage(option, message, values);
    return option;
  }

  function updateChoices(selected = code.value) {
    const rows = bySupplier.get(supplier.value)?.get(series.value) ?? [];
    const query = search.value.trim().toLowerCase().replaceAll(",", ".");
    const matches = rows.filter(({tube}) =>
      `${tube.code} ${dimensions(tube)}`.toLowerCase().replaceAll(",", ".").includes(query));
    const options = matches.map(row => codeOption(row));
    if (byCode.has(selected) && !matches.some(({tube}) => tube.code === selected)) {
      options.unshift(codeOption(byCode.get(selected), true));
    }
    code.replaceChildren(...options);
    code.value = selected;
    empty.hidden = matches.length > 0;
    bindMessage(empty, empty.hidden ? null : "catalog.tubeNoMatches");
    bindMessage(codeLabel, supplier.value === "generic" ? "catalog.tubeSize" : "catalog.tubeCode");
    updateSource();
  }

  function updateSeries(selected) {
    const families = bySupplier.get(supplier.value);
    series.replaceChildren(...[...families.keys()].sort((a, b) => a.localeCompare(b, undefined, {numeric:true})).map(family =>
      supplier.value === "generic" ? localizedOption("catalog.tubeSeries." + family, family) : new Option(family, family)));
    if (families.has(selected)) series.value = selected;
  }

  supplier.addEventListener("change", () => {
    search.value = "";
    updateSeries();
    updateChoices();
  });
  series.addEventListener("change", () => {
    search.value = "";
    updateChoices();
  });
  search.addEventListener("input", () => updateChoices());
  code.addEventListener("input", updateSource);

  return {
    load(tubes, sources) {
      const byId = new Map(sources.map(source => [source.id, source]));
      for (const tube of tubes) {
        const source = byId.get(tube.source_id);
        const supplier = source?.tube_supplier ?? tube.source_id;
        const row = {tube, source, supplier};
        byCode.set(tube.code, row);
        if (!bySupplier.has(supplier)) bySupplier.set(supplier, new Map());
        const families = bySupplier.get(supplier);
        if (!families.has(tube.family)) families.set(tube.family, []);
        families.get(tube.family).push(row);
      }
      const order = new Set([...supplierNames.keys(), ...bySupplier.keys()]);
      for (const id of order) {
        if (!bySupplier.has(id)) continue;
        const name = supplierNames.get(id) ?? byId.get(id)?.title ?? id;
        supplier.add(id === "generic" ? localizedOption(name, id) : new Option(name, id));
      }
    },
    sync(selected, disabled) {
      for (const control of [supplier, series, search, code]) control.disabled = disabled;
      const row = byCode.get(selected);
      if (!row) return;
      if (documentCode !== selected && (supplier.value !== row.supplier || series.value !== row.tube.family)) {
        search.value = "";
        supplier.value = row.supplier;
        updateSeries(row.tube.family);
      }
      documentCode = selected;
      updateChoices(selected);
    },
    profileLabel(selected) {
      const row = byCode.get(selected);
      return row?.supplier === "generic" ? `${text("catalog.tubeGeneric")} · ${dimensions(row.tube)}` : selected;
    },
  };
}
