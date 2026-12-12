import {bindMessage, fileName, number as localizedNumber, text} from "./i18n.js";

const pointLabels = {
  bb_center: "shop.pointLabels.bb_center", bb_left: "shop.pointLabels.bb_left", bb_drive: "shop.pointLabels.bb_drive",
  rear_axle: "shop.pointLabels.rear_axle", rear_left: "shop.pointLabels.rear_left",
  rear_drive: "shop.pointLabels.rear_drive",
  head_lower: "shop.pointLabels.head_lower", head_upper: "shop.pointLabels.head_upper",
  head_lower_support: "shop.pointLabels.head_lower_support", head_upper_support: "shop.pointLabels.head_upper_support",
  seat_top: "shop.pointLabels.seat_top", top_seat_joint: "shop.pointLabels.top_seat_joint",
  top_head_joint: "shop.pointLabels.top_head_joint", dropout_left_reference: "shop.pointLabels.dropout_left_reference",
  dropout_drive_reference: "shop.pointLabels.dropout_drive_reference",
};

const settingLabels = {
  bb_drop_frame: "shop.settingLabels.bb_drop_frame", rear_horizontal_frame: "shop.settingLabels.rear_horizontal_frame",
  rear_old: "shop.settingLabels.rear_old", bb_width: "shop.settingLabels.bb_width",
  head_angle_frame: "shop.settingLabels.head_angle_frame", seat_chord_frame: "shop.settingLabels.seat_chord_frame",
  seat_upper_tangent_frame: "shop.settingLabels.seat_upper_tangent_frame", head_axis_fixture: "shop.settingLabels.head_axis_fixture",
  seat_chord_fixture: "shop.settingLabels.seat_chord_fixture", seat_upper_tangent_fixture: "shop.settingLabels.seat_upper_tangent_fixture",
};

const memberLabels = {
  top_tube: "shop.memberLabels.top_tube", down_tube: "shop.memberLabels.down_tube", seat_tube: "shop.memberLabels.seat_tube",
  head_tube: "shop.memberLabels.head_tube", bb_shell: "shop.memberLabels.bb_shell", chainstay_left: "shop.memberLabels.chainstay_left",
  chainstay_drive: "shop.memberLabels.chainstay_drive", seatstay_left: "shop.memberLabels.seatstay_left",
  seatstay_drive: "shop.memberLabels.seatstay_drive", chain_bridge: "shop.memberLabels.chain_bridge",
  seat_bridge: "shop.memberLabels.seat_bridge",
};

const basisLabels = {
  catalog_stock: "shop.basisLabels.catalog_stock", custom_stock: "shop.basisLabels.custom_stock",
  study_geometry: "shop.basisLabels.study_geometry", study_geometry_from_yoke: "shop.basisLabels.study_geometry_from_yoke",
  declared_dimension: "shop.basisLabels.declared_dimension", declared_path: "shop.basisLabels.declared_path",
};

const jointLabels = {seat_bb: "shop.jointLabels.seat_bb", top_head: "shop.jointLabels.top_head", top_seat: "shop.jointLabels.top_seat", down_head: "shop.jointLabels.down_head", down_bb: "shop.jointLabels.down_bb", down_bb_seat: "shop.jointLabels.down_bb_seat",
  seat_left_seat: "shop.jointLabels.seat_left_seat", seat_drive_seat: "shop.jointLabels.seat_drive_seat",
  chain_left_bb: "shop.jointLabels.chain_left_bb", chain_drive_bb: "shop.jointLabels.chain_drive_bb",
  seat_left_dropout: "shop.jointLabels.seat_left_dropout", seat_drive_dropout: "shop.jointLabels.seat_drive_dropout",
  chain_left_dropout: "shop.jointLabels.chain_left_dropout", chain_drive_dropout: "shop.jointLabels.chain_drive_dropout",
  chain_bridge_drive: "shop.jointLabels.chain_bridge_drive", chain_bridge_left: "shop.jointLabels.chain_bridge_left",
  seat_bridge_drive: "shop.jointLabels.seat_bridge_drive", seat_bridge_left: "shop.jointLabels.seat_bridge_left"};
const statusLabels = {
  lateral_contact: "shop.statusLabels.lateral_contact", target_end_contact: "shop.statusLabels.target_end_contact",
  incomplete: "shop.statusLabels.incomplete", unsupported_profile: "shop.statusLabels.unsupported_profile",
};
const flangeLabels = {
  outside_sector: "shop.flangeLabels.outside_sector",
  axial_edge: "shop.flangeLabels.axial_edge",
  unresolved_footprint: "shop.flangeLabels.unresolved_footprint",
};
const number = value => Number.isFinite(value) ? localizedNumber(value, 2) : "—";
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
    bindMessage(exportButton, view === "fixture" ? "shop.downloadFixture" : "shop.downloadCutlist");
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
      [text("shop.label0"), text(basisLabels[row.basis])],
      [text("shop.label1"), stock.code ?? "—"],
      [text("shop.label2"), stock.source ?? "—"],
      [text("shop.label3"), stock.reversed == null ? "—" : stock.reversed ? text("shop.label4") : text("shop.label5")],
      [text("shop.label6"), length(stock.trim_start_mm)],
      [text("shop.label7"), length(stock.trim_end_mm)],
    ];
    for (const cut of row.cuts) {
      entries.push([(cut.joint.startsWith("extra:") ? text("cables.guide."+cut.joint.split(":")[2]) : text(jointLabels[cut.joint])), text(flangeLabels[cut.flange_status] ?? statusLabels[cut.status])]);
      if (cut.outer_depth_mm) entries.push([text("shop.label8"), range(cut.outer_depth_mm)]);
      if (cut.inner_depth_mm) entries.push([text("shop.label9"), range(cut.inner_depth_mm)]);
    }
    if (row.finished) {
      entries.push([text("shop.label10"), range(row.finished.pointwise_span_mm)]);
      entries.push([text("shop.label11"), length(row.finished.axial_envelope_mm)]);
      entries.push([text("shop.label12"), length(row.finished.outer_top_span_mm)]);
      entries.push([text("shop.label13"), length(row.finished.outer_bottom_span_mm)]);
    } else {
      const curvedStay = row.basis === "declared_path" && row.developed_length_mm - row.center_to_center_mm > 1e-6;
      entries.push([text("shop.label14"), curvedStay && row.cuts.length === 2
        ? row.id.endsWith("_bridge") ? text("shop.label15")
          : text("shop.label16")
        : text("shop.label17")]);
    }
    pairs(find("member-summary"), entries);
  }

  function render() {
    const {points, settings} = report.fixture;
    find("points").replaceChildren(...points.map(row =>
      tableRow(pointLabels[row.id] ? text(pointLabels[row.id]) : row.id, row.point_mm.map(number))));
    pairs(find("settings"), settings.map(row =>
      [settingLabels[row.id] ? text(settingLabels[row.id]) : row.id, number(row.value) + (row.unit === "deg" ? "°" : " mm")]));
    const previous = member.value;
    const rows = report.cutlist.members;
    find("members").replaceChildren(...rows.map(row =>
      tableRow(memberLabels[row.id] ? text(memberLabels[row.id]) : row.id,
        [row.center_to_center_mm, row.developed_length_mm, row.stock.length_mm].map(number))));
    member.replaceChildren(...rows.map(row => new Option(memberLabels[row.id] ? text(memberLabels[row.id]) : row.id, row.id)));
    member.value = rows.some(row => row.id === previous) ? previous : (rows.find(row => row.id === "down_tube")?.id ?? rows[0]?.id ?? "");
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
    bindMessage(status, "shop.calculating");
    const setup = {origin:origin.value, tilt_deg:tilt.valueAsNumber,
      head_lower_extension_mm:lower.valueAsNumber, head_upper_extension_mm:upper.valueAsNumber};
    try {
      const result = await request({document:snapshot, setup});
      if (!dialog.open || revision !== serial) return;
      report = result;
      stale = false;
      bindMessage(status, "");
      bindMessage(fixtureStatus, "shop.updated");
      render();
    } catch (error) {
      if (!dialog.open || revision !== serial) return;
      const message = error.message === "Invalid fixture tilt, extension or support spacing" ? "shop.invalidFixture" : "shop.failure";
      bindMessage(loadStatus, "");
      fixtureStatus.classList.add("error");
      bindMessage(fixtureStatus, message);
      if (!report) show("fixture");
      find("setup").open = true;
    } finally {
      if (revision === serial) apply.disabled = false;
    }
  }

  entry.addEventListener("click", () => {
    // A previous close event may still be queued when this dialog reopens.
    // Invalidate its pending calculation before creating the new snapshot.
    serial++;
    report = undefined;
    snapshot = activeDocument();
    find("fixture-results").hidden = true;
    find("cutlist-results").hidden = true;
    bindMessage(fixtureStatus, "");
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
    // close events are queued; an older event must not clear a reopened dialog.
    if (dialog.open) return;
    serial++;
    report = undefined;
    snapshot = undefined;
    bindMessage(loadStatus, "");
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
    bindMessage(loadStatus, "");
    fixtureStatus.classList.remove("error");
    bindMessage(fixtureStatus, "shop.stale");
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
    if (view === "fixture") download(report.fixture_csv, fileName("file.fixture", {}, "csv"));
    else download(report.cutlist_csv, fileName("file.cutlist", {}, "csv"));
  });
  new MutationObserver(() => { if (dialog.open && report) render(); }).observe(document.documentElement, {attributes:true, attributeFilter:["lang"]});
  return {setReady: ready => {entry.disabled = !ready;}};
}
