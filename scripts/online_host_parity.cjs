#!/usr/bin/env node
/*
 * Compare the BikeCraft Online and Self-hosted implementations.
 *
 * The online edition answers Studio's host contract inside the page
 * (static_demo/adapter.js with the WebAssembly core). This check sends the
 * same requests to the reference host (the self-hosted Python service with
 * the native core) and to the online bundle in a real browser, and compares
 * the JSON answers: wizard, new/preview/front-end, CSV and BCAD import, and
 * the tandem, long-john, power-unit and beam study documents, including
 * refusals.
 *
 * Usage (from the repository root, with the bundle and the native core built):
 *   NODE_PATH=/path/to/node_modules BIKECRAFT_PYTHON=.venv/bin/python \
 *     node scripts/online_host_parity.cjs --bundle dist/bikecraft-static
 *
 * BIKECRAFT_PYTHON must be able to import bikecraft (set PYTHONPATH=src for a
 * checkout without an editable install).
 */
"use strict";

const assert = require("node:assert/strict");
const { spawn, spawnSync } = require("node:child_process");
const { createServer } = require("node:net");
const { existsSync, mkdirSync, readFileSync } = require("node:fs");
const { join, resolve } = require("node:path");

const root = resolve(__dirname, "..");
function argument(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  return index === -1 ? fallback : process.argv[index + 1];
}
const bundle = resolve(argument("bundle", join(root, "dist", "bikecraft-static")));
const [width, height] = argument("viewport", "1366x768").split("x").map(Number);
const python = process.env.BIKECRAFT_PYTHON || "python3";
const metalStarters = require("../src/bikecraft/data/metal_starters.json").families.flatMap(family => family.sizes);
const example = (name) => JSON.parse(readFileSync(join(root, "examples", name), "utf8"));
const text = (...parts) => readFileSync(join(root, ...parts), "utf8");

function playwright() {
  for (const candidate of [process.env.PLAYWRIGHT_MODULE, "playwright"].filter(Boolean)) {
    try {
      return require(candidate);
    } catch {
      // Try the next candidate.
    }
  }
  console.error("Playwright is required. Run with NODE_PATH pointing at a node_modules containing playwright.");
  process.exit(2);
}

function freePort() {
  return new Promise((resolvePort, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolvePort(port));
    });
  });
}

function start(command, args, url, options = {}) {
  const child = spawn(command, args, { stdio: ["ignore", "pipe", "pipe"], cwd: root, ...options });
  const ready = new Promise((resolveReady, reject) => {
    let output = "";
    const timer = setTimeout(() => reject(new Error(`${command} did not start in time.\n${output}`)), 30000);
    const onData = (chunk) => {
      output += chunk.toString();
      if (output.includes(url)) {
        clearTimeout(timer);
        resolveReady();
      }
    };
    child.stdout.on("data", onData);
    child.stderr.on("data", onData);
    child.once("exit", (code) => {
      clearTimeout(timer);
      reject(new Error(`${command} exited with ${code}.\n${output}`));
    });
  });
  return { child, ready };
}

// --- Requests ---------------------------------------------------------------

const frame = example("tandem-reference-frame.json");
const assembly = example("gravel-seating.json");
const longtail = example("longtail-wizard-project.json");
const longtailAssembly = structuredClone(assembly);
longtailAssembly.frame = structuredClone(longtail);
longtailAssembly.wheels.rear.hub_old_mm = longtail.geometry.rear_old;
for (const side of ["front", "rear"]) {
  longtailAssembly.wheels[side].tire_bsd_mm = longtail.geometry[side + "_bsd"];
  longtailAssembly.wheels[side].rim_bsd_mm = longtail.geometry[side + "_bsd"];
  longtailAssembly.wheels[side].tire_height_mm = longtail.geometry[side + "_tire_height"];
}
const tabularPreset = example("import-presets/geometry-table-v1.json");
const verticalPreset = example("import-presets/vertical-export-it.json");
const table = text("examples", "geometry-table.csv");
const tableMulti = text("examples", "geometry-table-multi.csv");
const vertical = text("examples", "import-presets", "vertical-export-it-numeric.csv");
const bcad = text("tests", "fixtures", "core_contract", "v1", "bcad_geometry.bcad");
const tandemStudy = example("tandem-study-document.json");
const bakfietsStudy = example("bakfiets-study-document.json");
const powerStudy = example("power-unit-study-document.json");
const beamStudy = example("explicit-beam-study.json");
const beamRear = example("beam-rear-support-study.json");
// The four long-john wizard topologies used by the Studio cargo drawing.
const topologyVariants = JSON.parse(readFileSync(join(root, "tests", "fixtures", "bakfiets-topology", "variants.json"), "utf8"));

// Units, a decimal comma, a name column, quoting and stray whitespace in one
// table: the evidence notes quote the raw cells, so this pins the text rules.
const mixedPreset = {
  schema_version: 1,
  name: "Parità: unità miste",
  delimiter: ";",
  decimal_mark: ",",
  seat_angle_reference: "bb_to_seat_top_chord",
  name_column: "Modello",
  columns: {
    Reach: { field: "reach", unit: "cm" },
    Stack: { field: "stack", unit: "in" },
    HA: { field: "head_angle", unit: "rad" },
    HT: { field: "head_length", unit: "mm" },
    SA: { field: "seat_angle", unit: "deg" },
    ST: { field: "seat_length", unit: "m" },
    CS: { field: "chainstay", unit: "mm" },
    Drop: { field: "bb_drop", unit: "mm" },
  },
};
const mixed = "﻿Modello;Reach;Stack;HA;HT;SA;ST;CS;Drop;Note\r\n"
  + "\r\n"
  + "\"Telaio \"\"A\"\"\";38,2;23,6; 1,2130 ;155;74;0,5;\t420;85;\"riga\ncon a capo\"\r\n"
  + " Gravel d'acciaio ;39,0;23,6;1,2130;150;73,5;0,52;425;72;x\r\n";

function bcadFile(entries) {
  return "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<properties>\n<comment>parity</comment>\n"
    + entries.map(([key, value]) => `  <entry key="${key}">${value}</entry>`).join("\n") + "\n</properties>\n";
}

// A level BikeCAD bike, then what each way of reading its fork must answer.
const levelBike = {
  "Version": "20.1", "Head angle": 72, "Top tube front center measure style": 3, "FCD textfield": 380, "Stack": 571,
  "BB measure style": 0, "BB textfield": 72, "CS measure style": 0, "CS textfield": 415,
  "Head tube length textfield": 150, "Lower stack height": 10, "Fork type": 0, "ForkLengthMeasurement0": 1,
  "FORK0L": 380, "FORK0R": 47, "Wheel diameter front": 680, "Wheel diameter rear": 680,
};
const frontCentre = { "Top tube front center measure style": 1, "FCD textfield": 595.93, "Stack": null };
const bcadForkCases = [
  ["level fork", {}],
  ["front centre", frontCentre],
  ["front centre, bb height", { ...frontCentre, "BB measure style": 1, "BB textfield": 268 }],
  ["front centre, unequal wheels", { ...frontCentre, "Wheel diameter front": 700 }],
  ["front centre, no fork type", { ...frontCentre, "Fork type": null }],
  ["front centre, no drop", { ...frontCentre, "BB textfield": null }],
  ["front centre, short head tube", { ...frontCentre, "Head tube length textfield": 55 }],
  ["top tube mode with a fork", { "Top tube front center measure style": 0, "FCD textfield": 540, "Top tube angle textfield": 5, "Stack": null }],
  ["no fork type", { "Fork type": null }],
  ["unknown fork type", { "Fork type": 9 }],
  ["other length measurement", { "ForkLengthMeasurement0": 2 }],
  ["only fork length", { "FORK0R": null }],
  ["only fork rake", { "FORK0L": null }],
  ["suspension fork", { "Fork type": 1, "ForkLengthMeasurement1": 1, "FORK1L": 500, "FORK1R": 44 }],
  ["fork type 2", { "Fork type": 2, "ForkLengthMeasurement2": 1, "FORK2L": 500, "FORK2R": 44 }],
  ["short fork", { "FORK0L": 150 }],
  ["long offset", { "FORK0R": 110 }],
  ["negative fork length", { "FORK0L": -380 }],
  ["fork length not a number", { "FORK0L": "n/a" }],
  ["tall lower stack", { "Lower stack height": 60 }],
  ["short head tube", { "Head tube length textfield": 55 }],
  ["no offset", { "FORK0R": 0 }],
  ["front centre, no fork type, unequal wheels", { ...frontCentre, "Fork type": null, "Wheel diameter front": 700 }],
  ["front centre shorter than the drop", { ...frontCentre, "FCD textfield": 130, "Head angle": 89,
    "Head tube length textfield": 65, "FORK0L": 210, "FORK0R": 0, "BB textfield": 150 }],
  ["front centre, stack over the limit", { ...frontCentre, "Head tube length textfield": 399,
    "Lower stack height": 49, "FORK0L": 690, "FORK0R": 0, "BB textfield": 70 }],
  ["negative offset", { "FORK0R": -5 }],
  ["negative lower stack", { "Lower stack height": -1 }],
  ["over long fork", { "FORK0L": 720 }],
];

// [label, path, payload, options]. A case is expected to succeed unless its
// options say the host must refuse it: { refused: true } compares the status,
// { message: true } also the error text (the messages Studio translates).
const labStudy = {hub:"s7001_belt", shifter:"equal", drum:"4", overrides:{fixing_mm:184, note:"Documented correction"}};
const alfine = [52.9,47.8,42.6,37.8,32.5,27.7,21.1,15.8,11.1,5.9,0];
const detents = {shifter:"equal", drum:"5", overrides:{
  detent_deg:alfine.map(value => (value + 0.5) * 180 / (12 * Math.PI)),
  engagement_min_mm:alfine.map(value => value - 0.15), engagement_max_mm:alfine.map(value => value + 0.15),
  uncertainty_mm:0.1, offset_mm:-0.5}};
const cases = [
  ["Alfine sufficient travel, unknown indexing", "/api/drivetrain-lab/analyze", {study:{shifter:"equal",drum:"5"}}],
  ["Alfine matching detents with unused travel", "/api/drivetrain-lab/analyze", {study:detents}],
  ["Alfine detent export", "/api/drivetrain-lab/export", {study:detents,format:"csv"}],
  ["Alfine reference", "/api/drivetrain-lab/analyze", {}],
  ["Alfine belt scenario", "/api/drivetrain-lab/analyze", {study:labStudy}],
  ["Alfine stock derailleur plate listing", "/api/drivetrain-lab/analyze", {study:{...labStudy,plate:"002"}}],
  ["Alfine invalid target", "/api/drivetrain-lab/analyze", {study:{overrides:{target_mm:Array(11).fill(0)}}}, {message:true}],
  ["Alfine save", "/api/drivetrain-lab/save", {document:assembly,study:labStudy}],
  ["Alfine export", "/api/drivetrain-lab/export", {study:labStudy,format:"csv"}],
  ["new road", "/api/new", { preset: "road", name: "Parità", view: "side" }],
  ["new Gravel, lowered seatstays", "/api/new", { preset: "gravel", view: "side" }],
  ["lowered seatstay plane", "/api/preview", { document: frame, changes: { seat_stay_drop: 75 }, view: "seat_plan" }],
  ["negative seatstay drop", "/api/preview", { document: frame, changes: { seat_stay_drop: -1 } }, { message: true }],
  ["new blank, seatstay plane", "/api/new", { preset: "blank", view: "seat_plan" }],
  ["rear brake and seatstay plane", "/api/preview", { document: {...require("../tests/fixtures/rear_clearance_assumed_29.json"), brakes:{rear:{}}}, view:"seat_plan" }],
  ["new blank, top view", "/api/new", { preset: "blank", view: "top" }],
  ["new unknown preset", "/api/new", { preset: "nope" }, { refused: true }],
  ["dimension layout in an assembly", "/api/preview", {
    document: {...assembly, frame:{...assembly.frame, dimension_layout:{reach:-3, wheelbase:2}}}, view:"side",
  }],
  ["preview edit", "/api/preview", { document: frame, changes: { reach: 401.5, chainstay: 430 }, view: "side" }],
  ["preview invalid edit", "/api/preview", { document: frame, changes: { reach: -1 }, view: "side" }, { refused: true }],
  ["longtail: general valid edit", "/api/preview", { document: longtail, changes: { reach: 420, rear_tire_height: 42 } }],
  ["longtail: general wheel clearance refusal", "/api/preview", { document: longtail, changes: { rear_bsd: 622 } }, { message: true, error: "rear tyre clearance" }],
  ["longtail: general geometry refusal", "/api/preview", { document: longtail, changes: { chainstay: 480 } }, { message: true, error: "ahead of the bottom bracket" }],
  ["longtail: mounted valid tyre edit", "/api/preview", { document: longtailAssembly, wheel_changes: { rear: { tire_height_mm: 42 } } }],
  ["longtail: mounted tyre clearance refusal", "/api/preview", { document: longtailAssembly, wheel_changes: { rear: { tire_height_mm: 70 } } }, { message: true, error: "rear tyre clearance" }],
  ["longtail: mounted wheel clearance refusal", "/api/preview", { document: longtailAssembly, wheel_changes: { rear: { tire_bsd_mm: 622, rim_bsd_mm: 622 } } }, { message: true, error: "rear tyre clearance" }],
  ...["406", "451"].map(wheel => ["minivelo preset " + wheel, "/api/new", {preset: "minivelo_" + wheel}]),
  ["front end", "/api/front-end", { document: frame, view: "cockpit" }],

  ["csv tabular", "/api/import-csv", { csv_text: table, preset: tabularPreset, row: 0, view: "side" }],
  ["csv tabular second row", "/api/import-csv", { csv_text: tableMulti, preset: tabularPreset, row: 1, view: "top" }],
  ["csv vertical", "/api/import-csv", { csv_text: vertical, preset: verticalPreset, row: 0, view: "side" }],
  ["csv mixed units, quoted name", "/api/import-csv", { csv_text: mixed, preset: mixedPreset, row: 0, view: "side" }],
  ["csv mixed units, plain name", "/api/import-csv", { csv_text: mixed, preset: mixedPreset, row: 1, view: "side" }],
  ["csv missing row", "/api/import-csv", { csv_text: table, preset: tabularPreset, row: 4 }, { message: true }],
  ["csv negative row", "/api/import-csv", { csv_text: table, preset: tabularPreset, row: -1 }, { message: true }],
  ["csv vertical row 1", "/api/import-csv", { csv_text: vertical, preset: verticalPreset, row: 1 }, { message: true }],
  ["csv absent column", "/api/import-csv", { csv_text: table.replace("Reach", "Portata"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv duplicate column", "/api/import-csv", { csv_text: table.replace("Stack", "Reach"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv unit suffix", "/api/import-csv", { csv_text: table.replace("382", "382mm"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv short row", "/api/import-csv", { csv_text: table.replace(",85", ""), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv long row", "/api/import-csv", { csv_text: table.replace(",85", ",85,1"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv bad quoting", "/api/import-csv", { csv_text: table.replace("382", "\"382\"x"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv open quote", "/api/import-csv", { csv_text: table.replace("382", "\"382"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv bare carriage return", "/api/import-csv", { csv_text: table.replace(/\n/g, "\r"), preset: tabularPreset, row: 0 }, { message: true }],
  // NUL is an ordinary character for the reference reader: it must neither end
  // a line nor vanish from a cell.
  ["csv NUL inside a quoted number", "/api/import-csv", { csv_text: table.replace("382", "\"3\u000082\""), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv NUL inside a bare number", "/api/import-csv", { csv_text: table.replace("382", "38\u00002"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv NUL after a number", "/api/import-csv", { csv_text: table.replace(",85", ",85\u0000"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv NUL after a closing quote", "/api/import-csv", { csv_text: table.replace("382", "\"382\"\u0000"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv NUL in a mapped header", "/api/import-csv", { csv_text: table.replace("Reach", "Reach\u0000"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv NUL in an unmapped column", "/api/import-csv", { csv_text: table.replace("Drop\n", "Drop,Note\n").replace(",85", ",85,a\u0000b"), preset: tabularPreset, row: 0 }],
  ["csv NUL-only line selected as a row", "/api/import-csv", { csv_text: tableMulti.replace("382,", "\u0000\n382,"), preset: tabularPreset, row: 0 }, { message: true }],
  ["csv NUL-only line counted before the row", "/api/import-csv", { csv_text: tableMulti.replace("382,", "\u0000\n382,"), preset: tabularPreset, row: 1 }],
  ["csv NUL-only line after the row", "/api/import-csv", { csv_text: tableMulti.replace("\n402", "\n\u0000\n402"), preset: tabularPreset, row: 0 }],
  ["csv NUL in a vertical value", "/api/import-csv", { csv_text: vertical.replace(",392,", ",39\u00002,"), preset: verticalPreset, row: 0 }, { message: true }],
  ["csv out-of-range geometry", "/api/import-csv", { csv_text: table.replace("382", "3"), preset: tabularPreset, row: 0 }, { refused: true }],
  ["csv not text", "/api/import-csv", { csv_text: 5, preset: tabularPreset, row: 0 }, { message: true }],
  ["csv preset without seat reference", "/api/import-csv", { csv_text: table, preset: { ...tabularPreset, seat_angle_reference: undefined }, row: 0 }, { refused: true }],
  ["csv preset wrong unit", "/api/import-csv", { csv_text: table, preset: { ...tabularPreset, columns: { ...tabularPreset.columns, HA: { field: "head_angle", unit: "mm" } } }, row: 0 }, { refused: true }],
  ["csv preset missing mapping", "/api/import-csv", { csv_text: table, preset: { ...tabularPreset, columns: { Reach: tabularPreset.columns.Reach } }, row: 0 }, { refused: true }],

  ["bcad road", "/api/import-bcad", { bcad_text: bcad, preset: "road", view: "side" }],
  ["bcad gravel", "/api/import-bcad", { bcad_text: bcad, preset: "gravel", view: "side" }],
  ["bcad top tube mode, bb height, wheels", "/api/import-bcad", {
    bcad_text: bcadFile([["Version", "20.1"], ["Head angle", "71.5"], ["Top tube front center measure style", "0"],
      ["FCD textfield", "560"], ["Top tube angle textfield", "6.5"], ["BB measure style", "1"], ["BB textfield", "275"],
      ["CS measure style", "0"], ["CS textfield", "430"], ["ST measure style", "1"], ["Seat tube length", "500"],
      ["Seat angle", "73"], ["Wheel diameter front", "700"], ["Wheel diameter rear", "700"], ["Wheel width rear", "40"],
      ["Paint", "rosso &amp; blu"]]),
    preset: "gravel", view: "side",
  }],
  ["bcad front centre mode, unconverted modes", "/api/import-bcad", {
    bcad_text: bcadFile([["Version", "x"], ["Head angle", "72"], ["Top tube front center measure style", "1"],
      ["FCD textfield", "600"], ["Head tube length textfield", "150"], ["BB measure style", "2"], ["BB textfield", "70"],
      ["CS measure style", "1"], ["CS textfield", "430"], ["ST measure style", "0"], ["Seat tube length", "500"]]),
    preset: "road", view: "side",
  }],
  ["bcad incomplete front pair", "/api/import-bcad", {
    bcad_text: bcadFile([["Head angle", "72"], ["Top tube front center measure style", "3"], ["FCD textfield", "390"]]),
    preset: "road", view: "side",
  }],
  ...bcadForkCases.map(([label, changed]) => ["bcad " + label, "/api/import-bcad", {
    bcad_text: bcadFile(Object.entries({ ...levelBike, ...changed }).filter(([, value]) => value !== null)),
    preset: "road", view: "side",
  }]),
  ["bcad invalid xml", "/api/import-bcad", { bcad_text: "<properties>", preset: "road" }, { message: true }],
  ["bcad foreign doctype", "/api/import-bcad", { bcad_text: "<!DOCTYPE x [<!ENTITY a \"b\">]><properties/>", preset: "road" }, { message: true }],
  ["bcad wrong root", "/api/import-bcad", { bcad_text: "<settings><entry key=\"a\">1</entry></settings>", preset: "road" }, { message: true }],
  ["bcad nested entry", "/api/import-bcad", { bcad_text: "<properties><entry key=\"a\"><b/></entry></properties>", preset: "road" }, { message: true }],
  ["bcad stray text", "/api/import-bcad", { bcad_text: "<properties><entry key=\"Head angle\">72</entry>x</properties>", preset: "road" }, { message: true }],
  ["bcad duplicate key", "/api/import-bcad", { bcad_text: bcadFile([["Head angle", "72"], ["Head angle", "73"]]), preset: "road" }, { message: true }],
  ["bcad no geometry", "/api/import-bcad", { bcad_text: bcadFile([["Paint", "blu"]]), preset: "road" }, { message: true }],
  ["bcad not a number", "/api/import-bcad", { bcad_text: bcadFile([["Head angle", "72 deg"]]), preset: "road" }, { message: true }],
  ["bcad wrong encoding", "/api/import-bcad", { bcad_text: "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><properties/>", preset: "road" }, { message: true }],
  ["bcad empty", "/api/import-bcad", { bcad_text: "", preset: "road" }, { message: true }],
  ["bcad without preset", "/api/import-bcad", { bcad_text: bcad }, { message: true }],
  ["bcad unknown preset", "/api/import-bcad", { bcad_text: bcad, preset: "nope" }, { refused: true }],

  ["tandem load", "/api/tandem-document", { study: tandemStudy }],
  ["tandem load step-through", "/api/tandem-document", { study: example("tandem-step-through-study-document.json") }],
  ["tandem load rear bb", "/api/tandem-document", { study: example("tandem-rear-bb-study.json") }],
  ["tandem create", "/api/tandem-document", { document: frame, configuration: example("tandem-two-station-study.json") }],
  ["tandem create defaults", "/api/tandem-document", { document: frame, configuration: null }],
  ["tandem create from assembly", "/api/tandem-document", { document: assembly, configuration: null }, { message: true }],
  ["tandem incomplete configuration", "/api/tandem-document", { study: { ...tandemStudy, configuration: { boom_x_mm: tandemStudy.configuration.boom_x_mm } } }, { message: true }],
  ["tandem wrong version", "/api/tandem-document", { study: { ...tandemStudy, study_document_version: 2 } }, { refused: true }],
  ["tandem profile without rear bb", "/api/tandem-document", { study: { ...tandemStudy, cad_profile: "nominal-planar-tandem-rear-bb-v1" } }, { refused: true }],
  ["tandem extra field", "/api/tandem-document", { study: { ...tandemStudy, note: "x" } }, { refused: true }],
  ["tandem wrong request", "/api/tandem-document", { configuration: {} }, { message: true }],

  ["long john load", "/api/bakfiets-document", { study: bakfietsStudy }],
  ["long john load bucket", "/api/bakfiets-document", { study: example("bakfiets-bucket-study-document.json") }],
  ["long john load tie interfaces", "/api/bakfiets-document", { study: example("bakfiets-tie-interface-study.json") }],
  ["long john load steered tie interfaces", "/api/bakfiets-document", { study: example("bakfiets-tie-interface-steered-study.json") }],
  ["long john create", "/api/bakfiets-document", { document: bakfietsStudy.document, configuration: example("bakfiets-long-john-study.json"), handlebar_deg: 12 }],
  ["long john create with bucket", "/api/bakfiets-document", { document: bakfietsStudy.document, configuration: bakfietsStudy.configuration, handlebar_deg: 0, bucket_wall_mm: 3 }],
  ["long john thick bucket wall", "/api/bakfiets-document", { document: bakfietsStudy.document, configuration: bakfietsStudy.configuration, handlebar_deg: 0, bucket_wall_mm: 30 }],
  ["long john handlebar out of range", "/api/bakfiets-document", { document: bakfietsStudy.document, configuration: bakfietsStudy.configuration, handlebar_deg: 170 }, { refused: true }],
  ["long john from assembly", "/api/bakfiets-document", { document: assembly, configuration: null, handlebar_deg: 0 }, { message: true }],
  ["long john profile without wall", "/api/bakfiets-document", { study: { ...bakfietsStudy, cad_profile: "nominal-long-john-bucket-v1" } }, { refused: true }],
  ["long john wrong request", "/api/bakfiets-document", { document: frame }, { message: true }],
  ["long john diamond topology", "/api/bakfiets-document", { document: topologyVariants.diamond.document, configuration: null, handlebar_deg: 0 }],
  ["long john step-through topology", "/api/bakfiets-document", { document: topologyVariants["step-through"].document, configuration: null, handlebar_deg: 0 }],
  ["long john mixte topology", "/api/bakfiets-document", { document: topologyVariants.mixte.document, configuration: null, handlebar_deg: 0 }],
  ["long john branched topology", "/api/bakfiets-document", { document: topologyVariants.branched.document, configuration: null, handlebar_deg: 0 }],

  ["power unit load", "/api/power-unit-document", { study: powerStudy }],
  ["power unit load mount interface", "/api/power-unit-document", { study: example("power-unit-mount-interface-study.json") }],
  ["power unit create on frame", "/api/power-unit-document", { document: powerStudy.document, configuration: powerStudy.configuration }],
  ["power unit create on assembly", "/api/power-unit-document", { document: assembly, configuration: example("power-unit-study.json") }],
  ["power unit incomplete configuration", "/api/power-unit-document", { study: { ...powerStudy, configuration: { kind: powerStudy.configuration.kind } } }, { message: true }],
  ["power unit wrong kind", "/api/power-unit-document", { study: { ...powerStudy, kind: "tandem" } }, { refused: true }],
  ["power unit wrong request", "/api/power-unit-document", { configuration: {} }, { message: true }],

  ["beam load", "/api/beam-document", { study: beamStudy }],
  ["beam load rear support", "/api/beam-document", { study: beamRear }],
  ["beam load hosted joint", "/api/beam-document", { study: example("beam-hosted-joint-study.json") }],
  ["beam load plate path", "/api/beam-document", { study: example("beam-plate-path-study.json") }],
  ["beam load seatless export", "/api/beam-document", { study: example("beam-seatless-export-study.json") }],
  ["beam wrong version", "/api/beam-document", { study: { ...beamStudy, study_document_version: 2 } }, { refused: true }],
  ["beam profile without rear support", "/api/beam-document", { study: { ...beamStudy, cad_profile: "explicit-tube-graph-rear-v1" } }, { refused: true }],
  ["beam frame instead of assembly", "/api/beam-document", { study: { ...beamStudy, reference_assembly: frame } }, { refused: true }],
  ["beam mounted drivetrain", "/api/beam-document", { study: { ...beamStudy, reference_assembly: example("gravel-drivetrain.json") } }, { refused: true }],
  ["beam standard frame", "/api/beam-document", { study: { ...beamStudy, reference_assembly: assembly } }, { message: true }],
  ["beam axle without clearance", "/api/beam-document", { study: { ...beamRear, rear_support: { ...beamRear.rear_support, axle_diameter_mm: 11.95 } } }, { message: true }],
  ["beam short axle", "/api/beam-document", { study: { ...beamRear, rear_support: { ...beamRear.rear_support, axle_length_mm: 120 } } }, { message: true }],
  ["beam plates off the rear spacing", "/api/beam-document", { study: { ...beamRear, rear_support: { ...beamRear.rear_support, dropouts: { ...beamRear.rear_support.dropouts, left_reference_y_mm: 70 } } } }, { message: true }],
  ["beam repeated connection", "/api/beam-document", { study: { ...beamRear, rear_support: { ...beamRear.rear_support, connections: [beamRear.rear_support.connections[0], beamRear.rear_support.connections[0], ...beamRear.rear_support.connections.slice(2)] } } }, { message: true }],
  ["beam one-sided connections", "/api/beam-document", { study: { ...beamRear, rear_support: { ...beamRear.rear_support, connections: beamRear.rear_support.connections.slice(0, 2) } } }, { message: true }],
  ["beam hole larger than plate", "/api/beam-document", { study: { ...beamRear, rear_support: { ...beamRear.rear_support, dropouts: { ...beamRear.rear_support.dropouts, plate_height_mm: 10 } } } }, { refused: true }],
  ["beam wrong request", "/api/beam-document", { document: frame }, { message: true }],
];

// The wizard is stateless: each step sends the previous draft back.
const wizards = [
  ["classic wizard", [
    { action: "start" },
    { action: "update", answers: { preset: "gravel", name: "Classico" }, move: "next" },
    { action: "update", answers: { wheel_format: "650b" }, move: "next" },
    { action: "update", answers: { reach_mm: 395, stack_mm: 580 }, move: "next" },
    { action: "resume" },
    { action: "confirm" },
  ]],
  ["bike wizard: road, mixte, measured rider", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "road", name: "Mixte misurata" }, move: "next" },
    { action: "update", answers: { topology: "mixte" }, move: "next" },
    { action: "update", answers: { body_height_mm: 1780, body_inseam_mm: 830, body_torso_mm: 610, body_arm_mm: 620, body_foot_mm: 265, body_provenance: "fitter" }, move: "next" },
    { action: "update", answers: { posture: "endurance" }, move: "next" },
    { action: "confirm" },
  ]],
  ["bike wizard: equipped road, ANSUR II prefill with manual override", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "road", road_setup: "equipped", name: "Strada precompilata" }, move: "next" },
    { action: "update", move: "next" },
    { action: "update", answers: { body_height_mm: 1680, body_inseam_mm: 825, body_torso_mm: 562, body_arm_mm: 626, body_foot_mm: 253, body_provenance: "self_measured", body_reference_group: "female", body_prefill_method: "ansur2-height-quantile-p50-v1", body_estimated_fields: ["torso_mm", "arm_mm", "foot_mm"] }, move: "next" },
    { action: "update", answers: { posture: "sport" }, move: "next" },
    { action: "confirm" },
  ]],
  ["bike wizard: equipped road", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "road", road_setup: "equipped" }, move: "next" },
    { action: "update", move: "next" },
    { action: "update", move: "next" },
    { action: "update", move: "next" },
    { action: "confirm" },
  ]],
  ["bike wizard: city with its original stays", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "city" }, move: "next" },
    { action: "update", move: "next" },
    { action: "update", move: "next" },
    { action: "update", move: "next" },
    { action: "confirm" },
  ]],
  ...["406", "451"].flatMap(wheel => ["diamond", "step-through", "mixte", "branched"].map(topology => ["minivelo default sweep " + wheel + " " + topology, [
    {action: "start", version: 2},
    {action: "update", answers: {use: "minivelo", wheel_format: wheel}, move: "next"},
    {action: "update", answers: {topology}, move: "next"},
    {action: "update", move: "next"},
    {action: "update", move: "next"},
    {action: "confirm"},
  ]])),
  ...["406", "451"].map(wheel => ["minivelo V1 default and clearance recovery " + wheel, [
    {action: "start", version: 1},
    {action: "update", answers: {preset: "minivelo_" + wheel}, move: "next"},
    {action: "update", move: "next"},
    {action: "update", answers: {stack_mm: 800}, refused: true},
    {action: "update", answers: {stack_mm: 560}, move: "next"},
    {action: "confirm"},
  ]]),
  ["bike wizard: minivelo 451, branched, avatar", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "minivelo", wheel_format: "451" }, move: "next" },
    { action: "update", answers: { topology: "branched" }, move: "next" },
    { action: "update", answers: { thigh_mm: 420, shank_mm: 430, torso_mm: 520, upper_arm_mm: 300, forearm_mm: 280 }, move: "next" },
    { action: "update", move: "next" },
    { action: "confirm" },
  ]],
  ["bike wizard: City step-through default", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "city" }, move: "next" },
    { action: "update", move: "next" },
    { action: "update", answers: { thigh_mm: 420, shank_mm: 430, torso_mm: 520, upper_arm_mm: 300, forearm_mm: 280 }, move: "next" },
    { action: "update", move: "next" },
    { action: "confirm" },
  ]],
  ["bike wizard: tandem study", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "tandem", name: "Tandem" }, move: "next" },
    { action: "update", move: "next" },
    { action: "confirm" },
  ]],
  ...["step-through", "mixte", "branched"].map((topology) => [`bike wizard: tandem ${topology}`, [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "tandem", name: `Tandem ${topology}` }, move: "next" },
    { action: "update", answers: { topology }, move: "next" },
    { action: "confirm" },
  ]]),
  ["bike wizard: long john study", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "long_john" }, move: "next" },
    { action: "update", answers: { topology: "step-through" }, move: "back" },
    { action: "update", move: "next" },
    { action: "update", move: "next" },
    { action: "confirm" },
  ]],
  ...["diamond", "step-through", "mixte", "branched"].map((topology) => ["bike wizard: longtail " + topology, [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "longtail", name: "Longtail parity", longtail: { deck_length_mm: 900, deck_top_from_axle_mm: 330, rear_bsd: 451 } }, move: "next" },
    { action: "update", answers: { topology }, move: "next" },
    { action: "update", move: "next" },
    { action: "update", answers: { posture: "upright" }, move: "next" },
    { action: "resume" },
    { action: "confirm" },
  ]]),
  ["bike wizard: longtail recovery", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "longtail", longtail: { deck_top_from_axle_mm: 150 } }, refused: true },
    { action: "update", answers: { use: "longtail", longtail: { unknown_field: 1 } }, refused: true },
    { action: "update", answers: { use: "longtail", longtail: { deck_length_mm: true } }, refused: true },
    { action: "update", answers: { use: "longtail", longtail: { deck_top_from_axle_mm: 330, load_height_mm: 400, load_width_mm: 150 } }, move: "next" },
    { action: "update", answers: { use: "road" }, move: "back" },
  ]],
  ["bike wizard: refusals", [
    { action: "start", version: 2 },
    { action: "update", answers: { use: "folding" }, refused: true },
  ]],
  ["bike wizard: confirm before review", [
    { action: "start", version: 2 },
    { action: "confirm", refused: true },
  ]],
];

// --- Comparison -------------------------------------------------------------

// Both hosts run the same core, compiled for two targets. Two differences are
// expected: the engine id, and the last bits of a few floating-point results
// (native libm against the WebAssembly one). Numbers therefore compare within
// one part in 10^9; drawings are text and must still be identical.
const TOLERANCE = 1e-9;
function comparable(value) {
  return JSON.parse(JSON.stringify(value).replaceAll("rust-wasm", "rust-native"));
}

function difference(left, right, path = "$") {
  if (Object.is(left, right)) return null;
  if (typeof left === "number" && typeof right === "number"
      && Math.abs(left - right) <= TOLERANCE * Math.max(1, Math.abs(left), Math.abs(right))) return null;
  if (typeof left !== typeof right || left === null || right === null || typeof left !== "object"
      || Array.isArray(left) !== Array.isArray(right)) {
    return `${path}: reference ${JSON.stringify(left)?.slice(0, 160)} != online ${JSON.stringify(right)?.slice(0, 160)}`;
  }
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  for (const key of keys) {
    if (!(key in left)) return `${path}.${key}: only in the online answer`;
    if (!(key in right)) return `${path}.${key}: missing from the online answer`;
    const nested = difference(left[key], right[key], `${path}.${key}`);
    if (nested) return nested;
  }
  return null;
}

async function main() {
  assert.ok(Number.isInteger(width) && width > 0 && Number.isInteger(height) && height > 0, "Use --viewport WIDTHxHEIGHT");
  if (!existsSync(join(bundle, "index.html"))) throw new Error(`Bundle not found: ${bundle}`);
  const [referencePort, onlinePort] = [await freePort(), await freePort()];
  const referenceUrl = `http://127.0.0.1:${referencePort}`;
  const onlineUrl = `http://127.0.0.1:${onlinePort}/`;
  const reference = start(python, ["-m", "bikecraft.cli", "studio", "--port", String(referencePort)], referenceUrl);
  const online = start(process.execPath, [join(bundle, "serve-static.mjs"), "--root", bundle, "--port", String(onlinePort)], onlineUrl);
  let browser;
  try {
    await Promise.all([reference.ready, online.ready]);
    const { chromium } = playwright();
    try {
      browser = await chromium.launch();
    } catch {
      browser = await chromium.launch({ channel: "chrome" });
    }
    const options = { viewport: { width, height }, deviceScaleFactor: Math.ceil(Math.max(1650 / width, 962 / height)), hasTouch: width < 900 };
    const page = await browser.newPage(options);
    const referencePage = await browser.newPage(options);
    const hostRequests = [];
    page.on("request", (request) => {
      if (new URL(request.url()).pathname.startsWith("/api/")) hostRequests.push(request.url());
    });
    await Promise.all([[page, onlineUrl], [referencePage, referenceUrl]].map(async ([tab, url]) => {
      await tab.goto(url, { waitUntil: "domcontentloaded" });
      await tab.waitForSelector("#save:not([disabled])", { timeout: 120000 });
    }));
    if (process.env.BIKECRAFT_UX_ARTIFACTS) {
      const directory = process.env.BIKECRAFT_UX_ARTIFACTS;
      mkdirSync(directory, { recursive: true });
      await page.screenshot({path: join(directory, `host-parity-online-${width}x${height}.png`)});
      await referencePage.screenshot({path: join(directory, `host-parity-selfhost-${width}x${height}.png`)});
    }
    const ask = (tab, path, payload, token) => tab.evaluate(async ([target, body, knownToken]) => {
      const token = knownToken ?? (await (await fetch("/api/project")).json()).token;
      const response = await fetch(target, {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-BikeCraft-Token": token },
        body: JSON.stringify(body),
      });
      return { status: response.status, body: await response.json() };
    }, [path, payload, token]);
    const bootstrap = await referencePage.evaluate(async () => (await fetch("/api/project")).json());
    const askReference = (path, payload) => ask(referencePage, path, payload, bootstrap.token);
    const askOnline = (path, payload) => ask(page, path, payload);

    const failures = [];
    let compared = 0;
    const compare = async (label, path, payload, options = {}) => {
      const [expected, actual] = [await askReference(path, payload), await askOnline(path, payload)];
      compared += 1;
      if (process.argv.includes("--verbose")) console.log(`${expected.status} ${actual.status} ${label}${expected.status === 200 ? "" : `: ${String(expected.body.error).split("\n")[0]}`}`);
      const wanted = options.refused || options.message ? 422 : 200;
      if (options.error && !String(expected.body.error).includes(options.error)) {
      failures.push(`${label}: unexpected refusal: ${expected.body.error}`);
      return expected;
    }
    if (expected.status !== wanted) {
        failures.push(`${label}: the reference host answered ${expected.status}, the case expects ${wanted} (${JSON.stringify(expected.body).slice(0, 200)})`);
        return expected;
      }
      if (expected.status !== actual.status) {
        failures.push(`${label}: status ${expected.status} (${JSON.stringify(expected.body).slice(0, 200)}) != online ${actual.status} (${JSON.stringify(actual.body).slice(0, 200)})`);
        return expected;
      }
      if (expected.status !== 200) {
        // Refusals: the status always; the text when the host words it itself.
        if (options.message && expected.body.error !== actual.body.error) {
          failures.push(`${label}: error "${expected.body.error}" != online "${actual.body.error}"`);
        }
        return expected;
      }
      const delta = difference(comparable(expected.body), comparable(actual.body));
      if (delta) failures.push(`${label}: ${delta}`);
      return expected;
    };
    const compareTandemGeometry = async (label, document, configuration) => {
      const request = { contract_version: 1, operation: "project.tandem", payload: { document, configuration } };
      const native = spawnSync(python, ["-c",
        "import json,sys; from bikecraft.native_runtime import execute; print(json.dumps(execute(json.load(sys.stdin))))"],
      { cwd: root, input: JSON.stringify(request), encoding: "utf8", timeout: 30000 });
      assert.equal(native.status, 0, native.stderr);
      const expected = JSON.parse(native.stdout);
      const actual = await page.evaluate(async ([request, resources]) => {
        if (!window.tandemParityEngine) {
          const studio = document.querySelector('script[src$="/studio.js"]').src;
          const { default: init, Engine } = await import(new URL("wasm/bikecraft_wasm.js", studio));
          await init();
          window.tandemParityEngine = new Engine(resources);
        }
        return JSON.parse(window.tandemParityEngine.execute(JSON.stringify(request)));
      }, [request, bootstrap.core_resources_json]);
      compared += 1;
      const delta = difference(expected.result, actual.result);
      if (delta) failures.push(`${label} native/WASM geometry: ${delta}`);
      assert.equal(expected.ok, true, `${label} must solve`);
      assert.equal(actual.ok, true, `${label} must solve in WASM`);
      assert.ok(expected.result.frame_connectivity, `${label} must have validated connectivity`);
    };

    const routeFixture = JSON.parse(text("tests", "fixtures", "cable-routing.json"));
    const cableDoc = {...JSON.parse(text("tests", "fixtures", "core_contract", "v1", "assembly_flat.json")), cables:routeFixture};
    const catalogDoc = require("../tests/fixtures/core_contract/v1/bridge_miters.json");
    const spatialStay = require("../tests/fixtures/catalog_two_plane_pair_axis.json");
    const dedacciai = bootstrap.bent_stays.records.find(row => row.code === "MPV160B207");
    assert.ok(dedacciai && dedacciai.length_mm == null);
    const seatTube = {code:dedacciai.code, source:`${dedacciai.source_id} p. ${dedacciai.bend_page}`,
      stock_length_mm:null, pair_axis:dedacciai.pair_axis};
    const catalogStays = catalogDoc.geometry.rear_triangle.stays;
    for (const side of ["left", "drive"]) {
      Object.assign(catalogStays[`chain_${side}`], {bends:[], catalog_tube:spatialStay});
      Object.assign(catalogStays[`seat_${side}`], {bends:[], catalog_tube:seatTube});
    }
    for (const view of ["side", "top", "seat_plan"]) {
      const fitted = await compare(`pair-axis stays ${view}`, "/api/preview", {document:catalogDoc, view});
      const stay = fitted.body.rear_triangle.stays.chain_left;
      assert.equal(stay.catalog_tube.tip_cut_range_mm, null);
      assert.equal(stay.catalog_tube.far_cut_mm, null);
      assert.equal(stay.segments.filter(segment => segment.kind === "arc").length, 2);
    }
    // The same Dedacciai rows with different stays per side (#136/#137): each
    // seat stay has its own partial row and rotation, the chain stays differ.
    const perSideDoc = JSON.parse(JSON.stringify(catalogDoc));
    const perSideRear = perSideDoc.geometry.rear_triangle;
    Object.assign(perSideRear, {chain_stays_per_side:true, seat_stays_per_side:true});
    const otherSeat = bootstrap.bent_stays.records.find(row => row.code === "MPV160B206");
    Object.assign(perSideRear.stays.seat_left, {diameter_mm:otherSeat.od_mm, wall_mm:otherSeat.wall_mm, catalog_tube:{
      code:otherSeat.code, source:`${otherSeat.source_id} p. ${otherSeat.bend_page}`, stock_length_mm:null,
      pair_axis:otherSeat.pair_axis}});
    perSideRear.stays.seat_drive.catalog_tube = {...seatTube, plane_deg:90};
    Object.assign(perSideRear.stays.chain_drive, {
      bends:[{fraction:.45, offset_y_mm:-9, offset_z_mm:2, radius_mm:90}]});
    delete perSideRear.stays.chain_drive.catalog_tube;
    for (const view of ["side", "top", "seat_plan"]) {
      const fitted = await compare(`per-side pair-axis stays ${view}`, "/api/preview", {document:perSideDoc, view});
      const stays = fitted.body.rear_triangle.stays;
      assert.equal(fitted.body.stay_sides.seat.per_side, true);
      assert.equal(stays.seat_left.catalog_tube.code, "MPV160B206");
      assert.equal(stays.seat_drive.catalog_tube.plane_deg, 90);
      assert.equal(stays.chain_drive.catalog_tube, undefined);
      assert.notEqual(stays.seat_left.length_mm, stays.seat_drive.length_mm);
    }
    const cablePreview = await compare("classified cable routes, clip and drilling schedule", "/api/preview", {document:cableDoc, view:"side"});
    assert.equal(cablePreview.status, 200);
    assert.ok(cablePreview.body.svg.includes('data-cable-schedule'));
    assert.ok(cablePreview.body.mass_properties.inventory.some(row => row.id === 'cable_clip:support'));
    const clipOnDoc = structuredClone(cableDoc);
    clipOnDoc.cables.routes[2].routing = "clip_on";
    const clipOnPreview = await compare("clip-on line, legend and classified-lines table", "/api/preview", {document:clipOnDoc, view:"side"});
    assert.equal(clipOnPreview.status, 200);
    assert.ok(clipOnPreview.body.svg.includes('data-routing="clip_on"'));
    assert.equal(clipOnPreview.body.mass_properties.inventory.find(row => row.id === "cable_route:line-a").routing, "clip_on");
    // Archive revisions (#162): the note and the changed-dimension summary
    // against the previous same-name revision match. Content fingerprints and
    // times differ by design (number formatting, clock), so they are left out.
    const archiveDocument = JSON.parse(text("tests", "fixtures", "core_contract", "v1", "road.json"));
    archiveDocument.geometry.name = `Archive parity ${Date.now()}`;
    const archiveEdited = structuredClone(archiveDocument);
    archiveEdited.geometry.reach += 12;
    archiveEdited.geometry.head_angle += 0.5;
    archiveEdited.geometry.top_tube.trim_start += 5;
    const stable = ({entry, created}) => ({created, entry:{...entry, revision:undefined, archived_at:undefined,
      changes:entry.changes && {...entry.changes, against:undefined}}});
    for (const [label, payload] of [
      ["archive first revision with a note", {document:archiveDocument, note:"  First fit  "}],
      ["archive same-name revision with changed dimensions", {document:archiveEdited}],
    ]) {
      const [expected, actual] = [await askReference("/api/archive/save", payload), await askOnline("/api/archive/save", payload)];
      compared += 1;
      if (expected.status !== 200 || actual.status !== 200) {
        failures.push(`${label}: status ${expected.status} != online ${actual.status}`);
        continue;
      }
      const delta = difference(JSON.parse(JSON.stringify(stable(expected.body))), JSON.parse(JSON.stringify(stable(actual.body))));
      if (delta) failures.push(`${label}: ${delta}`);
    }
    for (const note of ["x".repeat(121), "line\nbreak", 42]) {
      const [expected, actual] = [await askReference("/api/archive/save", {document:archiveDocument, note}),
        await askOnline("/api/archive/save", {document:archiveDocument, note})];
      compared += 1;
      if (expected.status !== 422 || actual.status !== 422) failures.push(`archive note ${JSON.stringify(note).slice(0, 20)}: ${expected.status} / ${actual.status}`);
    }
    // The bootstrap: same catalog, presets, first document and engine identity.
    const onlineBootstrap = await page.evaluate(async () => (await fetch("/api/project")).json());
    for (const key of ["tubes", "tube_sources", "catalog_references", "presets", "document", "core", "core_resources_json",
      "core_resources_sha256", "catalog_sha256", "shared_archive_enabled"]) {
      compared += 1;
      const delta = difference(comparable(bootstrap[key]), comparable(onlineBootstrap[key]), `$.${key}`);
      if (delta) failures.push(`bootstrap: ${delta}`);
    }
    assert.equal(bootstrap.capabilities, undefined, "the reference host declares no capability limits");
    assert.deepEqual(onlineBootstrap.capabilities, { cad: false, study_documents: true });

    await compare("shared special catalog", "/api/special-frame-catalog", {});
    const specialCatalog=JSON.parse(readFileSync(join(root,"src/bikecraft/data/special_frames.json"),"utf8"));
    for(const family of specialCatalog.families) {
      if(!family.apply) {
        await compare(`${family.id} study-only refusal`,"/api/special-frame",{family:family.id},{message:true});
        const start=await compare(family.id+" wizard start","/api/project-wizard",{action:"start",version:2});
        await compare(family.id+" wizard refusal","/api/project-wizard",{action:"update",draft:start.body.draft,answers:{use:family.id},move:"next"},{refused:true});
        continue;
      }
      for(const variant of family.variants) {
        const label=`special ${family.id}/${variant}`;
        const applied=await compare(label,"/api/special-frame",{document:frame,family:family.id,variant});
        assert.equal(applied.status,200,label);
        let draft;
        let confirmed;
        for(const step of [{action:"start",version:2},{action:"update",move:"next",answers:{use:family.id}},
          {action:"update",move:"next",answers:{topology:variant}},
          ...(family.capabilities.supports_rider?[{action:"update",move:"next"},{action:"update",move:"next"}]:[]),{action:"confirm"}]) {
          confirmed=await compare(label+" wizard "+step.action,"/api/project-wizard",step.action==="start"?step:{...step,draft});
          assert.equal(confirmed.status,200,label+" wizard");draft=confirmed.body.draft;
        }
        assert.deepEqual(confirmed.body.document,applied.body.document,label+" Wizard/Topology document");
        await compare(label+" save/reopen", "/api/preview",{document:JSON.parse(JSON.stringify(applied.body.document)),changes:{},view:"side"});
        if(family.id==="tandem") {
          const moved=await compare(label+" frame edit","/api/preview",{document:applied.body.document,changes:{reach:applied.body.document.geometry.reach+12}});
          assert.equal(moved.status,200);
          const top=await compare(label+" plan view","/api/preview",{document:applied.body.document,view:"top"});
          assert.equal(top.status,200);
        }
      }
    }
    for(const [family,configuration,geometry]of[
      ["tandem",{boom_x_mm:805,stoker_bb_z_mm:27},{}],
      ["long_john",{front_offset_x_mm:800,bucket_width_mm:520},{}],
      ["longtail",{deck_top_from_axle_mm:330,deck_length_mm:900},{rear_bsd:451}]]) {
      const applied=await compare(family+" custom applied project","/api/special-frame",{family,variant:"mixte",configuration,geometry});
      assert.equal(applied.status,200);
      await compare(family+" custom project reopen","/api/preview",{document:applied.body.document,view:"side"});
    }
    for(const family of ["tandem","long_john","wheel_deck","longtail"]) {
      for(const constraints of [{frame_locked:true},{locked_fields:["reach"]}]) {
        const locked=structuredClone(frame);locked.constraints={...locked.constraints,...constraints};
        await compare(family+" locked refusal","/api/special-frame",{document:locked,family},{message:true});
      }
      await compare(family+" assembly refusal","/api/special-frame",{document:assembly,family},{message:true});
      await compare(family+" unknown variant refusal","/api/special-frame",{family,variant:"missing"},{message:true});
    }
    for(const payload of [{family:"missing"},{family:"tandem",configuration:{boom_x_mm:0}},
      {family:"long_john",configuration:{unknown:1}},{family:"longtail",configuration:{deck_top_from_axle_mm:100}},
      {family:"long_john",geometry:{reach:"400"}},{family:"tandem",unexpected:1}])
      await compare("special malformed refusal", "/api/special-frame",payload,{message:true});

    for (const [label, path, payload, options] of cases) await compare(label, path, payload, options);
    for (const {id: preset} of metalStarters) {
      const created = await compare(preset, "/api/new", {preset, view: "side"});
      const saved = JSON.parse(JSON.stringify(created.body.document));
      const reopened = await compare(preset + " save/reopen", "/api/preview", {document: saved, view: "side"});
      assert.deepEqual(reopened.body.document, saved);
    }
    for (const [label, steps] of wizards) {
      let draft;
      for (const [index, step] of steps.entries()) {
        const { refused, ...request } = step;
        const payload = request.action === "start" ? request : { ...request, draft };
        const expected = await compare(`${label} step ${index + 1} (${step.action})`, "/api/project-wizard", payload, { refused });
        if (expected.status !== 200) break;
        draft = expected.body.draft;
        if (request.action === "confirm" && expected.body.summary?.tandem) {
          // The editable two-station project and the independent chain study have separate documents.
          const document = structuredClone(tandemStudy.document);
          const variant = expected.body.document.geometry.tandem_variant;
          const top = specialCatalog.families.find(f=>f.id==="tandem").topology_overrides[variant];
          if(top) document.geometry.topology=structuredClone(top);else delete document.geometry.topology;
          for (const configuration of [null, { boom_x_mm: 805, stoker_bb_z_mm: 27 }]) {
            const saved = await compare(`${label} save ${configuration ? "shifted" : "default"}`,
              "/api/tandem-document", { document, configuration });
            if (saved.status === 200) {
              await compare(`${label} reopen ${configuration ? "shifted" : "default"}`,
                "/api/tandem-document", { study: saved.body.study });
              await compareTandemGeometry(label, document, saved.body.study.configuration);
            }
          }
          if (document.geometry.topology?.extra_tubes?.length) {
            const duplicate = structuredClone(document);
            const tube = structuredClone(duplicate.geometry.topology.extra_tubes[0]);
            tube.id = "duplicate-member";
            duplicate.geometry.topology.extra_tubes.push(tube);
            await compare(`${label} refuses duplicate member`, "/api/tandem-document",
              { document: duplicate, configuration: null }, { message: true });
          }
        }
      }
    }

    assert.deepEqual(hostRequests, [], "the online bundle must not send host API requests to the network");
    if (failures.length) throw new Error(`${failures.length} of ${compared} comparisons differ:\n${failures.join("\n")}`);
    console.log(`OK online host parity: ${compared} answers identical to the self-hosted reference`);
  } finally {
    if (browser) await browser.close().catch(() => {});
    reference.child.kill("SIGTERM");
    online.child.kill("SIGTERM");
  }
}

main().catch((error) => {
  console.error(`FAIL: ${error.stack || error}`);
  process.exit(1);
});
