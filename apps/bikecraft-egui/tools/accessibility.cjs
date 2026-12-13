// Serve web-dist and run NODE_PATH=<node_modules> node tools/accessibility.cjs URL [screenshots-dir].
// The proxy layer ignores physical pointer hits. Dispatch DOM activation as
// an assistive technology would, and independently inspect Chromium's AXTree.
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function check(browser, lang, theme) {
  const page = await browser.newPage({ viewport: { width: 1650, height: 962 } });
  const mac = await page.evaluate(() => /Mac/.test(navigator.userAgent) && !/like Mac/.test(navigator.userAgent));
  const command = mac ? "Meta" : "Control";
  const prefix = mac ? "⌘" : "Ctrl+";
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  const ax = await page.context().newCDPSession(page);
  const local = require("../app/assets/i18n/studio." + lang + ".json");
  const shell = Object.assign({}, ...["shell", "shell-archivio", "shell-import", "shell-esporta"]
    .map(file => require("../app/assets/i18n/" + file + ".json")));
  const t = key => local[key] ?? shell[key][lang];
  const by = (role, key) => page.getByRole(role, { name: t(key), exact: true });
  const activate = locator => locator.evaluate(el => el.click());
  const press = key => activate(by("button", key));
  const active = () => page.locator("canvas").getAttribute("aria-activedescendant");
  const property = (n, key) => n.properties.find(p => p.name === key)?.value.value;
  async function status(expected) {
    await page.waitForFunction(text => document.querySelector('[role=status][aria-live=polite]').textContent === text, expected);
    const { nodes } = await ax.send("Accessibility.getFullAXTree");
    const region = nodes.find(n => n.role.value === "status" && property(n, "live") === "polite");
    assert.ok(nodes.some(n => n.parentId === region.nodeId && n.name.value === expected), expected);
  }
  const snap = async name => {
    if (process.argv[3]) {
      await page.screenshot({path: path.join(process.argv[3], `306-${lang}-${theme}-${name}.png`)});
    }
  };
  async function inspect(name) {
    await snap(name);
    const { nodes } = await ax.send("Accessibility.getFullAXTree");
    const visible = nodes.filter(n => !n.ignored);
    const find = (role, key, matchName = name => !key || name === t(key)) => {
      const match = visible.find(n => n.role.value === role && matchName(n.name.value));
      assert.ok(match, `${name}: missing ${role} ${key || ""}`);
      return match;
    };
    for (const n of visible) {
      if (["button", "textbox", "checkbox", "combobox", "radio", "tab", "option"].includes(n.role.value)) {
        assert.ok(n.name.value.trim(), `${name}: unnamed ${n.role.value}`);
      }
    }
    for (const [role, priority] of [["alert", "assertive"], ["status", "polite"]]) {
      assert.equal(property(find(role), "live"), priority);
    }
    console.log(lang, theme, name, visible.length, "AX nodes");
    return find;
  }
  // Cross the last/first boundary. Every stop must resolve to a named AX
  // control inside the dialog, including eframe's focused text agent.
  async function tabCycle(name) {
    const { root } = await ax.send("DOM.getDocument");
    const next = last => page.waitForFunction(previous => {
      const id = document.querySelector("canvas").getAttribute("aria-activedescendant");
      return id !== previous && !!document.getElementById(id)?.closest('[role=dialog]');
    }, last, {timeout: 5000});
    await next(null);
    const start = await active();
    let previous = start;
    for (let step = 1; step <= 32; ++step) {
      await page.keyboard.press("Tab");
      await next(previous);
      previous = await active();
      const selector = await page.evaluate(id => document.activeElement.matches("input") ? "input:focus" : "#" + id, previous);
      const { nodeId } = await ax.send("DOM.querySelector", { nodeId: root.nodeId, selector });
      const { nodes } = await ax.send("Accessibility.getPartialAXTree", { nodeId, fetchRelatives: false });
      assert.ok(!nodes[0].ignored && nodes[0].name.value.trim(), name + " silent Tab " + step);
      await snap(name + "-tab-" + step);
      if (previous === start) return;
    }
    assert.fail(name + " did not return to its first control");
  }
  async function open(panel, screen = "work") {
    const url = new URL(process.argv[2]);
    url.search = new URLSearchParams({ lang, theme, screen, ...(panel && { panel }) });
    await page.goto(url.href);
    await page.waitForFunction(() => window.bikecraftFirstFrame && !document.getElementById("loading"));
    assert.equal(await page.locator("html").getAttribute("lang"), lang);
  }
  await open("", "home");
  let find = await inspect("home");
  assert.equal(property(find("heading", "start"), "level"), 1);
  assert.equal(property(find("heading", "new_section"), "level"), 2);
  await activate(page.getByRole("button", { name: t("import").replace(/…$/, ""), exact: true }).last());
  await by("button", "import_csv").waitFor();
  await snap("import");
  const [csv] = await Promise.all([page.waitForEvent("filechooser"), press("import_csv")]);
  await csv.setFiles(path.resolve(__dirname, "../../../examples/geometry-table-multi.csv"));
  await by("checkbox", "import.csvAll").waitFor();
  find = await inspect("csv");
  for (const i of [0, 1]) find("checkbox", "import.rowLabel", name => name === t("import.rowLabel") + " " + i);

  await open("");
  await by("button", "template_project_menu").waitFor();
  find = await inspect("work");
  for (const key of ["geometry", "dimensions", "tubes"]) assert.equal(property(find("button", key), "expanded"), true);
  for (const [key, number] of [["reach", 375.3], ["stack", 604.2]]) {
    const reading = find("slider", key, name => name.startsWith(t("geometry.field." + key) + " "));
    assert.ok(Math.abs(reading.value.value - number) < 0.1);
    assert.ok(property(reading, "valuemin") < number && property(reading, "valuemax") > number);
  }
  find("button", "wheelbase", name => name.startsWith(t("drawing.standardDimensions.wheelbase") + " "));
  assert.equal(await page.getByRole("slider", { name: new RegExp("^" + t("drawing.standardDimensions.wheelbase")) }).count(), 0);
  await press("geometry");
  await by("button", "geometry").and(page.locator('[aria-expanded=false]')).waitFor();
  find = await inspect("collapsed");
  assert.equal(property(find("button", "geometry"), "expanded"), false);
  await press("geometry");
  await by("button", "geometry").and(page.locator('[aria-expanded=true]')).waitFor();
  const toolsTop = () => page.locator("#server-tools").evaluateAll(([panel]) => panel?.getBoundingClientRect().top);
  const initialTop = await toolsTop();
  const shortcut = (key, letter) => page.getByRole("button", { name: t(key) + " (" + prefix + letter + ")", exact: true });
  assert.ok(await shortcut("open", "O").isEnabled());
  assert.ok(await shortcut("save", "S").isEnabled());
  assert.ok(await shortcut("undo", "Z").isDisabled());
  await press("template_project_menu");
  await by("button", "template_save_menu").waitFor();
  await snap("menu");
  await press("template_save_menu");
  await by("combobox", "template.kind").waitFor();
  find = await inspect("templates");
  find("dialog", "template.title");
  assert.equal(await page.locator("#studio-tree [aria-modal]").count(), 0);
  assert.equal(property(find("button", "template.apply"), "disabled"), true);
  assert.equal(property(find("combobox", "template.kind"), "expanded"), false);
  assert.equal(await by("button", "template_project_menu").count(), 0);
  await activate(by("combobox", "template.kind"));
  const geometry = by("option", "template.kind.geometry");
  await geometry.waitFor();
  find = await inspect("choices");
  assert.equal(property(find("combobox", "template.kind"), "expanded"), true);
  assert.equal(find("combobox", "template.kind").value.value, t("template.kind.project"));
  await activate(geometry);
  await page.waitForFunction(name => document.querySelector('[role=dialog] [role=combobox]')?.textContent === name, t("template.kind.geometry"));
  await by("combobox", "template.kind").and(page.locator('[aria-expanded=false]')).waitFor();
  await geometry.waitFor({state: "detached"});
  await snap("geometry");
  const [file] = await Promise.all([page.waitForEvent("download"), press("template.download")]);
  const data = JSON.parse(fs.readFileSync(await file.path(), "utf8"));
  data.data.geometry.reach += 10;
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), press("template.open")]);
  await chooser.setFiles({ name: "geometry.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(data)) });
  await status(t("template_loaded").replace("{file}", "geometry.json"));
  assert.ok(await by("button", "template.apply").isEnabled());
  await snap("loaded");
  await press("template.apply");
  await page.waitForFunction(key => document.querySelector('[role=status][aria-live=polite]').textContent.includes(key),
    mac ? "Command+Z" : "Ctrl+Z");
  assert.ok(await shortcut("undo", "Z").isEnabled());
  const undo = by("button", "undo");
  await undo.focus();
  await page.waitForFunction(id => document.querySelector("canvas").getAttribute("aria-activedescendant") === id, await undo.getAttribute("id"));
  assert.ok(await undo.evaluate(el => {
    const tools = document.getElementById("server-tools");
    if (!tools || tools.hidden) return true;
    const a = el.getBoundingClientRect(), b = tools.getBoundingClientRect();
    return a.top >= b.bottom || a.right <= b.left || a.bottom <= b.top || a.left >= b.right;
  }), "Self-hosted tools cover Undo");
  assert.equal(await toolsTop(), initialTop, "Self-hosted tools moved when Undo appeared");
  await snap("applied");
  await press("cmd.primary");
  const primaryRegion = by("region", "cmd.primary");
  const primaryHasFocus = async () => {
    await page.waitForFunction(id => document.querySelector("canvas").getAttribute("aria-activedescendant") === id, await primaryRegion.getAttribute("id"));
    assert.equal(await page.locator("input:focus").count(), 0);
  };
  await primaryHasFocus();
  await page.keyboard.press(command + "+z");
  await status(t("undo"));
  await snap("undo");
  await activate(by("combobox", "language_menu"));
  const next = lang === "en" ? "Italiano" : "English";
  const language = page.getByRole("option", {name: next, exact: true});
  await language.focus();
  await page.waitForFunction(id => document.querySelector("canvas").getAttribute("aria-activedescendant") === id, await language.getAttribute("id"));
  await snap("languages");
  await page.keyboard.press("Enter");
  await page.waitForFunction(code => document.documentElement.lang === code, lang === "en" ? "it" : "en");
  await language.waitFor({state: "detached"});
  assert.equal(await page.locator('#studio-tree [role=combobox][aria-expanded=true]').count(), 0);
  await snap("switched");

  await open("");
  await activate(shortcut("settings", ","));
  await by("dialog", "settings").waitFor({state: "attached"});
  find = await inspect("settings");
  find("dialog", "settings");
  find("heading", "settings");
  find("textbox", "settings.search");
  assert.equal(await by("button", "template_project_menu").count(), 0);
  await tabCycle("settings");

  await open("cut_list");
  await page.getByRole("table").first().waitFor({state: "attached"});
  await inspect("cut-list");
  await tabCycle("cut-list");

  async function invalidDimension(key, tag) {
    await page.keyboard.press(command + "+a");
    await page.keyboard.type("abc");
    await page.waitForFunction(() => document.activeElement.getAttribute("aria-invalid") === "true" && document.activeElement.value === "abc");
    const field = (await inspect(tag))("textbox", key);
    assert.equal(property(field, "invalid"), "true");
    assert.equal(field.value.value, "abc");
    assert.equal(field.description.value, t("field_invalid").replace("{field}", t(key)).replace("{text}", "abc"));
  }

  await open("");
  await activate(page.getByRole("slider", { name: new RegExp("^" + t("geometry.field.fork_offset") + " ") }));
  await by("textbox", "geometry.field.fork_offset").waitFor();
  await page.waitForFunction(() => document.activeElement.matches("input:focus"));
  await snap("reading");
  await invalidDimension("geometry.field.fork_offset", "reading-invalid");

  await open("");
  await press("cmd.primary");
  await primaryHasFocus();
  assert.equal(await primaryRegion.getAttribute("tabindex"), "-1");
  find = await inspect("primary");
  find("region", "cmd.primary");
  find("radiogroup", "geometry.reference.entry");
  find("radiogroup", "view");
  await page.keyboard.press("Tab");
  await page.waitForFunction(id => {
    const focused = document.querySelector("canvas").getAttribute("aria-activedescendant");
    return focused !== id && document.getElementById(id).contains(document.getElementById(focused));
  }, await primaryRegion.getAttribute("id"));
  const reach = by("textbox", "field.reach").and(page.locator("#studio-tree input"));
  const reachId = await reach.getAttribute("id");
  const rect = await reach.boundingBox();
  await page.mouse.click(rect.x + 8, rect.y + 8);
  find = await inspect("reach");
  const focused = find("textbox", "field.reach");
  assert.equal(property(focused, "focused"), true);
  assert.equal(focused.value.value, "375.3");
  await page.keyboard.press("End");
  await page.keyboard.press("1");
  await page.waitForFunction(id => document.getElementById(id).value === "375.31" && document.activeElement.value === "375.31", await active());
  await snap("reach-appended");
  await invalidDimension("field.reach", "reach-invalid");

  // Commit an edit with Enter on the proxy itself, before focus returns to the canvas.
  assert.ok(await shortcut("undo", "Z").isDisabled());
  const proxy = page.locator("#" + reachId);
  await proxy.fill("411");
  await page.waitForFunction(id => !document.getElementById(id).hasAttribute("aria-invalid"), reachId);
  await proxy.press(command + "+z");
  await page.waitForFunction(id => document.getElementById(id).value === "abc" && document.getElementById(id).hasAttribute("aria-invalid"), reachId);
  assert.ok(await shortcut("undo", "Z").isDisabled());
  await snap("field-undo");
  await proxy.press(command + "+Shift+z");
  await page.waitForFunction(id => document.getElementById(id).value === "411" && !document.getElementById(id).hasAttribute("aria-invalid"), reachId);
  await snap("reach-edited");
  await proxy.press("Enter");
  await shortcut("undo", "Z").and(page.locator(":enabled")).waitFor();
  await status(t("primary_applied"));
  await snap("reach-applied");
  await proxy.press(command + "+z");
  await status(t("undo"));
  await page.waitForFunction(id => document.getElementById(id).value === "375.3", reachId);
  await snap("document-undo");

  // The text agent is the ordinary keyboard/mouse path in eframe.
  async function clickEditor(locator) {
    const box = await locator.boundingBox();
    await page.mouse.click(box.x + 8, box.y + 8);
    await page.waitForFunction(() => document.activeElement === document.querySelector("canvas").nextElementSibling);
  }
  async function agentValue(expected) {
    await page.waitForFunction(value => {
      const agent = document.querySelector("canvas").nextElementSibling;
      return document.activeElement === agent && Number(agent.value.replace(",", ".")) === value;
    }, expected);
  }
  async function typeValue(value) {
    await page.keyboard.press(command + "+a");
    await page.keyboard.type(value);
    await agentValue(Number(value));
  }

  await clickEditor(proxy);
  await typeValue("411");
  await page.keyboard.press("Enter");
  await status(t("primary_applied"));
  await clickEditor(proxy);
  await typeValue("425");
  await page.keyboard.press(command + "+z");
  await agentValue(411);
  assert.ok(await shortcut("undo", "Z").isEnabled());
  await page.keyboard.press(command + "+Shift+z");
  await agentValue(425);
  await page.keyboard.press(command + "+z");
  await agentValue(411);
  await snap("text-agent-undo");

  await activate(shortcut("settings", ","));
  const settingsSearch = by("textbox", "settings.search").and(page.locator("#studio-tree input"));
  await settingsSearch.press(command + "+z");
  await snap("modal-undo");
  await page.keyboard.press("Escape");
  await by("dialog", "settings").waitFor({state: "detached"});
  await page.waitForFunction(id => Number(document.getElementById(id).value.replace(",", ".")) === 411, reachId);
  assert.ok(await shortcut("undo", "Z").isEnabled());

  await clickEditor(by("textbox", "field.stack").and(page.locator("#studio-tree input")));
  await page.keyboard.press(command + "+z");
  await status(t("undo"));
  await page.waitForFunction(id => document.getElementById(id).value === "375.3", reachId);
  await snap("text-agent-document-undo");

  for (const [format, key] of [["pdf", "sheet.downloadPdf"], ["svg", "sheet.downloadSvg"], ["dxf", "export.dxf"], ["png", "export.downloadImage"]]) {
    await open("export_" + format);
    await by("button", key).and(page.locator(":enabled")).waitFor();
    await snap(format + "-download");
    const [download] = await Promise.all([page.waitForEvent("download", {timeout: 90000}), press(key)]);
    assert.equal(await download.failure(), null);
    await status(t("export.worker.done").replace("{file}", download.suggestedFilename()));
    await snap(format + "-downloaded");
  }

  await open("export_pdf");
  const standards = by("checkbox", "export.standardInclude");
  await standards.waitFor();
  find = await inspect("pdf");
  find("button", "sheet.downloadPdf");
  find("button", "apply");
  find("button", "cancel");
  const before = property(find("checkbox", "export.standardInclude"), "checked");
  await activate(standards);
  await page.waitForFunction(was => document.querySelector('input[type=checkbox]').checked !== was, before === "true");
  find = await inspect("toggle");
  assert.notEqual(property(find("checkbox", "export.standardInclude"), "checked"), before);

  await open("export_png");
  const dpi = by("textbox", "sheet.dpi");
  await dpi.waitFor();
  find = await inspect("image");
  find("combobox", "export.scope");
  assert.equal(find("textbox", "sheet.dpi").value.value, "150");
  await dpi.fill("bad");
  await page.waitForSelector('[aria-invalid=true]');
  assert.equal(await dpi.getAttribute("aria-invalid"), "true");
  assert.ok(await dpi.getAttribute("aria-describedby"));
  find = await inspect("invalid");
  assert.equal(property(find("textbox", "sheet.dpi"), "invalid"), "true");
  await press("export.downloadImage");
  await page.waitForFunction(error => document.querySelector('[role=alert]').textContent === error, t("sheet.dpiLimit"));
  await snap("error");

  await open("export_miter_pack");
  await by("button", "miter.pack.download").waitFor();
  find = await inspect("pack");
  find("combobox", "miter.joint");
  find("button", "miter.pack.download");
  await tabCycle("pack");
  await press("miter.pack.download");
  // The group is structural. Its children have screen bounds, it may not.
  await page.waitForSelector('[aria-busy=true]', { state: "attached" });
  const busy = await ax.send("Accessibility.getFullAXTree");
  assert.ok(busy.nodes.some(n => !n.ignored && n.role.value === "group" && property(n, "busy")));
  assert.ok(await page.locator("[role=status][aria-live=polite]").textContent());
  await snap("busy");
  await activate(page.getByRole("button", {name: t("miter.pack.cancel") + " — " + t("miter.pack.download"), exact: true}));
  await status(t("miter.pack.cancelled"));
  await snap("cancelled");
  const [pack] = await Promise.all([page.waitForEvent("download", {timeout: 90000}), press("miter.pack.download")]);
  assert.equal(await pack.failure(), null);
  await status(t("miter.pack.exported"));
  await snap("ready");
  assert.equal(await page.locator("[aria-busy=true]").count(), 0);

  // The default bike has proxy stays even when the main tubes are omitted.
  // Simulate unavailable joints at the worker boundary to exercise the real
  // empty-pack refusal, separately from the real PDF export above.
  await page.route("**/export-worker.js", route => route.fulfill({
    contentType: "application/javascript",
    body: 'self.onmessage = ({ data: { id } }) => self.postMessage({ id, ok: false, error: "Unavailable joint" });',
  }));
  await open("export_miter_pack");
  await press("miter.pack.download");
  // Like the real export, the refusal still needs a worker round trip per joint.
  await page.waitForFunction(error => document.querySelector('[role=alert]').textContent === error, t("miter.pack.none"), { timeout: 90000 });
  assert.equal(await page.locator("[aria-busy=true]").count(), 0);
  await inspect("empty-pack");
  // Defer the same worker failure until the export form has closed.
  await page.route("**/export-worker.js", async route => {
    await by("button", "sheet.downloadPdf").waitFor({ state: "detached" });
    await route.fallback();
  });
  await open("export_pdf");
  const pdf = by("button", "sheet.downloadPdf");
  await activate(pdf);
  await pdf.and(page.locator(":disabled")).waitFor();
  const pending = await page.locator("[role=status][aria-live=polite]").textContent();
  assert.ok(pending.startsWith(t("export.worker.encoding").split("{file}")[0]) && pending.includes(".pdf"));
  await status(pending);
  assert.equal(await by("button", "cancel").count(), 1, "The worker and form must have distinct cancel actions");
  await snap("pdf-pending");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => document.querySelector("[role=alert]").textContent.includes("Unavailable joint"));
  const message = await page.getByRole("alert").textContent();
  assert.equal(await page.locator("#studio-tree").getByText(message, { exact: true }).count(), 1);
  await snap("pdf-failed");
  assert.deepEqual(errors, []);
  await page.close();
}

(async () => {
  const browser = await chromium.launch({executablePath: process.env.CHROME, args: ["--enable-unsafe-swiftshader"]});
  try {
    for (const lang of ["en", "it"]) {
      for (const theme of ["light", "dark"]) await check(browser, lang, theme);
    }
  } finally {
    await browser.close();
  }
})().catch(e => { console.error(e); process.exitCode = 1; });
