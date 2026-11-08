const pointLabels = {
  bb_center: "Centro movimento", bb_left: "Faccia BB sinistra", bb_drive: "Faccia BB trasmissione",
  rear_axle: "Centro asse posteriore", rear_left: "Battuta mozzo sinistra (nominale)",
  rear_drive: "Battuta mozzo trasmissione (nominale)",
  head_lower: "Centro faccia sterzo inferiore", head_upper: "Centro faccia sterzo superiore",
  head_lower_support: "Appoggio sterzo inferiore", head_upper_support: "Appoggio sterzo superiore",
  seat_top: "Sommità piantone", top_seat_joint: "Giunto orizzontale sul piantone",
  top_head_joint: "Giunto orizzontale sullo sterzo", dropout_left_reference: "Riferimento forcellino sinistro",
  dropout_drive_reference: "Riferimento forcellino trasmissione",
};

const settingLabels = {
  bb_drop_frame: "BB drop nel telaio", rear_horizontal_frame: "Carro orizzontale nel telaio",
  rear_old: "Battuta nominale mozzo", bb_width: "Larghezza scatola movimento",
  head_angle_frame: "Angolo sterzo nel telaio", seat_chord_frame: "Corda piantone nel telaio",
  seat_upper_tangent_frame: "Tangente superiore nel telaio", head_axis_fixture: "Asse sterzo nella dima",
  seat_chord_fixture: "Corda piantone nella dima", seat_upper_tangent_fixture: "Tangente superiore nella dima",
};

const memberLabels = {
  top_tube: "Orizzontale", down_tube: "Obliquo", seat_tube: "Piantone",
  head_tube: "Sterzo", bb_shell: "Scatola movimento", chainstay_left: "Fodero basso sinistro",
  chainstay_drive: "Fodero basso trasmissione", seatstay_left: "Fodero alto sinistro",
  seatstay_drive: "Fodero alto trasmissione", chain_bridge: "Ponticello foderi bassi",
  seat_bridge: "Ponticello foderi alti",
};

const basisLabels = {
  catalog_stock: "Grezzo di catalogo", custom_stock: "Grezzo personalizzato",
  study_geometry: "Geometria di studio", study_geometry_from_yoke: "Geometria di studio dal giogo",
  declared_dimension: "Dimensione dichiarata", declared_path: "Percorso dichiarato",
};

const jointLabels = {top_head:"Orizzontale → sterzo", top_seat:"Orizzontale → piantone", down_head:"Obliquo → sterzo", down_bb:"Obliquo → movimento", down_bb_seat:"Obliquo → movimento e piantone",
  seat_left_seat:"Fodero alto sinistro → piantone", seat_drive_seat:"Fodero alto destro → piantone",
  chain_left_bb:"Fodero basso sinistro → movimento", chain_drive_bb:"Fodero basso destro → movimento",
  seat_left_dropout:"Fodero alto sinistro → forcellino", seat_drive_dropout:"Fodero alto destro → forcellino",
  chain_left_dropout:"Fodero basso sinistro → forcellino", chain_drive_dropout:"Fodero basso destro → forcellino",
  chain_bridge_drive:"Ponticello basso → lato trasmissione", chain_bridge_left:"Ponticello basso → sinistra",
  seat_bridge_drive:"Ponticello alto → lato trasmissione", seat_bridge_left:"Ponticello alto → sinistra"};
const statusLabels = {
  lateral_contact: "Contatto laterale", target_end_contact: "Contatto al bordo",
  incomplete: "Profilo incompleto", unsupported_profile: "Sezione o curva fuori perimetro",
};
const flangeLabels = {
  outside_sector:"Profilo oltre il settore della flangia",
  axial_edge:"Impronta al limite laterale della flangia o oltre",
  unresolved_footprint:"Limiti dell’impronta non risolti",
};
const display = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2, useGrouping: false});
const number = value => Number.isFinite(value) ? display.format(value) : "—";
const length = value => value == null ? "—" : number(value) + " mm";
const range = values => values ? values.map(number).join("–") + " mm" : "—";

function tableRow(label, values) {
  const row = document.createElement("tr");
  const title = document.createElement("th");
  title.scope = "row";
  title.textContent = label;
  row.append(title);
  for (const value of values) {
    const cell = document.createElement("td");
    cell.textContent = value;
    row.append(cell);
  }
  return row;
}

function pairs(list, values) {
  const children = [];
  for (const [label, value] of values) {
    const term = document.createElement("dt");
    const data = document.createElement("dd");
    term.textContent = label;
    data.textContent = value;
    children.push(term, data);
  }
  list.replaceChildren(...children);
}

export function bindWorkshop({entry, dialog, document: activeDocument, request, download}) {
  const find = id => dialog.querySelector("#workshop-" + id);
  const form = find("setup-form");
  const origin = find("origin");
  const tilt = find("tilt");
  const lower = find("lower");
  const upper = find("upper");
  const member = find("member");
  const apply = find("apply");
  const exportButton = find("download");
  const loadStatus = find("load-status");
  const fixtureStatus = find("fixture-status");
  let view = "fixture";
  let report;
  let snapshot;
  let stale = false;
  let serial = 0;

  function syncExport() {
    exportButton.textContent = view === "fixture" ? "Scarica quote CSV" : "Scarica distinta CSV";
    exportButton.disabled = !report || (view === "fixture" && stale);
  }

  function show(viewName) {
    view = viewName;
    for (const key of ["fixture", "cutlist"]) {
      find(key).hidden = key !== view;
      find("show-" + key).setAttribute("aria-pressed", String(key === view));
    }
    syncExport();
  }

  function showMember() {
    const row = report?.cutlist.members.find(part => part.id === member.value);
    if (!row) return;
    const stock = row.stock;
    const entries = [
      ["Riferimento", basisLabels[row.basis]],
      ["Codice grezzo", stock.code ?? "—"],
      ["Fonte grezzo", stock.source ?? "—"],
      ["Grezzo invertito", stock.reversed == null ? "—" : stock.reversed ? "Sì" : "No"],
      ["Rifilo iniziale", length(stock.trim_start_mm)],
      ["Rifilo finale", length(stock.trim_end_mm)],
    ];
    for (const cut of row.cuts) {
      entries.push([jointLabels[cut.joint], flangeLabels[cut.flange_status] ?? statusLabels[cut.status]]);
      if (cut.outer_depth_mm) entries.push(["Profondità esterna", range(cut.outer_depth_mm)]);
      if (cut.inner_depth_mm) entries.push(["Profondità interna", range(cut.inner_depth_mm)]);
    }
    if (row.finished) {
      entries.push(["Distanza locale fra i tagli", range(row.finished.pointwise_span_mm)]);
      entries.push(["Ingombro assiale campionato", length(row.finished.axial_envelope_mm)]);
      entries.push(["Distanza sul bordo esterno alto", length(row.finished.outer_top_span_mm)]);
      entries.push(["Distanza sul bordo esterno basso", length(row.finished.outer_bottom_span_mm)]);
    } else {
      const curvedStay = row.basis === "declared_path" && row.developed_length_mm - row.center_to_center_mm > 1e-6;
      entries.push(["Lunghezza fra i tagli", curvedStay && row.cuts.length === 2
        ? row.id.endsWith("_bridge") ? "Per il ponticello curvo le profondità sono misurate separatamente lungo l’asse"
          : "Sui foderi curvi le due dime restano separate"
        : "Due profili utilizzabili non disponibili"]);
    }
    pairs(find("member-summary"), entries);
  }

  function render() {
    const {points, settings} = report.fixture;
    find("points").replaceChildren(...points.map(row =>
      tableRow(pointLabels[row.id] ?? row.id, row.point_mm.map(number))));
    pairs(find("settings"), settings.map(row =>
      [settingLabels[row.id] ?? row.id, number(row.value) + (row.unit === "deg" ? "°" : " mm")]));
    const previous = member.value;
    const rows = report.cutlist.members;
    find("members").replaceChildren(...rows.map(row =>
      tableRow(memberLabels[row.id] ?? row.id,
        [row.center_to_center_mm, row.developed_length_mm, row.stock.length_mm].map(number))));
    member.replaceChildren(...rows.map(row => new Option(memberLabels[row.id] ?? row.id, row.id)));
    member.value = rows.some(row => row.id === previous) ? previous : "down_tube";
    showMember();
    find("fixture-results").hidden = false;
    find("cutlist-results").hidden = false;
    syncExport();
  }

  async function calculate() {
    const revision = ++serial;
    stale = true;
    apply.disabled = true;
    syncExport();
    const status = report ? fixtureStatus : loadStatus;
    status.classList.remove("error");
    status.textContent = "Calcolo delle quote…";
    const setup = {origin:origin.value, tilt_deg:tilt.valueAsNumber,
      head_lower_extension_mm:lower.valueAsNumber, head_upper_extension_mm:upper.valueAsNumber};
    try {
      const result = await request({document:snapshot, setup});
      if (!dialog.open || revision !== serial) return;
      report = result;
      stale = false;
      status.textContent = "";
      fixtureStatus.textContent = "Quote aggiornate.";
      render();
    } catch (error) {
      if (!dialog.open || revision !== serial) return;
      const message = error.message === "Invalid fixture tilt, extension or support spacing"
        ? "Controlla inclinazione e prolunghe. I due appoggi devono rimanere in ordine."
        : error.message;
      loadStatus.textContent = "";
      fixtureStatus.classList.add("error");
      fixtureStatus.textContent = message;
      if (!report) show("fixture");
      find("setup").open = true;
    } finally {
      if (revision === serial) apply.disabled = false;
    }
  }

  entry.addEventListener("click", () => {
    report = undefined;
    snapshot = activeDocument();
    find("fixture-results").hidden = true;
    find("cutlist-results").hidden = true;
    fixtureStatus.textContent = "";
    fixtureStatus.classList.remove("error");
    find("setup").open = false;
    find("member-details").open = false;
    show("fixture");
    dialog.showModal();
    if (form.checkValidity()) calculate();
    else {
      find("setup").open = true;
      form.reportValidity();
    }
  });
  find("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    serial++;
    report = undefined;
    snapshot = undefined;
    loadStatus.textContent = "";
    apply.disabled = false;
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  for (const name of ["fixture", "cutlist"]) {
    find("show-" + name).addEventListener("click", () => show(name));
  }
  member.addEventListener("change", showMember);
  form.addEventListener("input", () => {
    serial++;
    stale = true;
    apply.disabled = false;
    loadStatus.textContent = "";
    fixtureStatus.classList.remove("error");
    fixtureStatus.textContent = "Quote da aggiornare.";
    syncExport();
  });
  find("reset").addEventListener("click", () => {
    form.reset();
    calculate();
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    calculate();
  });
  exportButton.addEventListener("click", () => {
    if (exportButton.disabled) return;
    if (view === "fixture") download(report.fixture_csv, "quote-attrezzaggio.csv");
    else download(report.cutlist_csv, "distinta-taglio.csv");
  });
  return {setReady: ready => {entry.disabled = !ready;}};
}
