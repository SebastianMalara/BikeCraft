// Serve web-dist and run NODE_PATH=<node_modules> node tools/accessibility.cjs URL [screenshots-dir].
// The proxy layer ignores physical pointer hits. Dispatch DOM activation as
// an assistive technology would, and independently inspect Chromium's AXTree.
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function check(browser, lang, theme) {
  const page = await browser.newPage({ viewport: { width: 1650, height: 962 } });
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  const ax = await page.context().newCDPSession(page);
  const local = require("../app/assets/i18n/studio." + lang + ".json");
  const shell = { ...require("../app/assets/i18n/shell.json"), ...require("../app/assets/i18n/shell-archivio.json") };
  const t = key => local[key] ?? shell[key][lang];
  const by = (role, key) => page.getByRole(role, { name: t(key), exact: true });
  const activate = locator => locator.evaluate(el => el.click());
  const press = key => activate(by("button", key));
  const snap = async name => {
    if (process.argv[3]) {
      await page.screenshot({path: path.join(process.argv[3], `306-${lang}-${theme}-${name}.png`)});
    }
  };
  async function inspect(name) {
    await snap(name);
    const { nodes } = await ax.send("Accessibility.getFullAXTree");
    const visible = nodes.filter(n => !n.ignored);
    const find = (role, key) => {
      const match = visible.find(n => n.role.value === role && (!key || n.name.value === t(key)));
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
  const property = (n, key) => n.properties.find(p => p.name === key)?.value.value;
  async function open(panel) {
    const url = new URL(process.argv[2]);
    url.search = new URLSearchParams({ lang, theme, screen: "work", panel });
    await page.goto(url.href);
    await page.waitForFunction(() => window.bikecraftFirstFrame && !document.getElementById("loading"));
    assert.equal(await page.locator("html").getAttribute("lang"), lang);
  }
  await open("");
  await by("button", "template_project_menu").waitFor();
  await inspect("work");
  const shortcut = (key, letter) => page.getByRole("button", { name: t(key) + " (Ctrl+" + letter + ")", exact: true });
  assert.ok(await shortcut("open", "O").isEnabled());
  assert.ok(await shortcut("save", "S").isEnabled());
  assert.ok(await shortcut("undo", "Z").isDisabled());
  await press("template_project_menu");
  await by("button", "template_save_menu").waitFor();
  await snap("menu");
  await press("template_save_menu");
  await by("combobox", "template.kind").waitFor();
  let find = await inspect("templates");
  assert.equal(property(find("dialog", "template.title"), "modal"), true);
  assert.equal(property(find("button", "template.apply"), "disabled"), true);
  assert.equal(property(find("combobox", "template.kind"), "expanded"), false);
  assert.equal(await by("button", "template_project_menu").count(), 0);
  await activate(by("combobox", "template.kind"));
  const geometry = by("option", "template.kind.geometry");
  await geometry.waitFor();
  find = await inspect("choices");
  assert.equal(property(find("combobox", "template.kind"), "expanded"), true);
  await activate(geometry);
  await page.waitForFunction(name => document.querySelector('[aria-modal=true] [role=combobox]')?.textContent === name, t("template.kind.geometry"));
  await snap("geometry");
  const [file] = await Promise.all([page.waitForEvent("download"), press("template.download")]);
  const data = JSON.parse(fs.readFileSync(await file.path(), "utf8"));
  data.data.geometry.reach += 10;
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), press("template.open")]);
  await chooser.setFiles({ name: "geometry.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(data)) });
  await page.waitForFunction(() => document.querySelector('[role=status][aria-live=polite]').textContent.includes("geometry.json"));
  assert.ok(await by("button", "template.apply").isEnabled());
  await snap("loaded");
  await press("template.apply");
  await page.waitForFunction(() => document.querySelector('[role=status][aria-live=polite]').textContent.includes("Ctrl+Z"));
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
  await snap("applied");
  await activate(undo);
  await page.waitForFunction(name => document.querySelector('[role=status][aria-live=polite]').textContent === name, t("undo"));
  await snap("undo");
  await activate(by("combobox", "language_menu"));
  const next = lang === "en" ? "Italiano" : "English";
  await page.getByRole("option", {name: next, exact: true}).waitFor();
  await snap("languages");
  await activate(page.getByRole("option", {name: next, exact: true}));
  await page.waitForFunction(code => document.documentElement.lang === code, lang === "en" ? "it" : "en");
  await snap("switched");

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
  await press("miter.pack.download");
  // The group is structural. Its children have screen bounds, it may not.
  await page.waitForSelector('[aria-busy=true]', { state: "attached" });
  const busy = await ax.send("Accessibility.getFullAXTree");
  assert.ok(busy.nodes.some(n => !n.ignored && n.role.value === "group" && property(n, "busy")));
  assert.ok(await page.locator("[role=status][aria-live=polite]").textContent());
  await snap("busy");
  await activate(page.getByRole("button", {name: t("miter.pack.cancel") + " — " + t("miter.pack.download"), exact: true}));
  await page.waitForFunction(status => document.querySelector('[role=status][aria-live=polite]').textContent === status, t("miter.pack.cancelled"));
  await snap("cancelled");
  const [pack] = await Promise.all([page.waitForEvent("download", {timeout: 90000}), press("miter.pack.download")]);
  assert.equal(await pack.failure(), null);
  await page.waitForFunction(status => document.querySelector('[role=status][aria-live=polite]').textContent === status, t("miter.pack.exported"));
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
