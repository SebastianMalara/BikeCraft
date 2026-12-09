const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const {createHash} = require("node:crypto");
const path = require("node:path");
const {setStudioLanguage} = require("./studio_smoke_input.cjs");

const fixture = path.join(__dirname, "../tests/fixtures/core_contract/v1/assembly_drop.json");

async function downloaded(page, selector) {
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator(selector).press("Enter")]);
  return {bytes:await fs.readFile(await file.path()), name:file.suggestedFilename()};
}

async function audit(page, root, axePath) {
  if (!await page.evaluate(() => Boolean(window.axe))) await page.evaluate(await fs.readFile(axePath, "utf8"));
  const result = await page.evaluate(async selector => (await axe.run(selector)).violations
    .map(({id, nodes}) => [id, nodes.map(node => node.target)]), root);
  assert.deepEqual(result, []);
}

async function exerciseComponentExports(browser, {url, artifacts, online, observePreview, openStudio}) {
  const edition = online ? "online" : "selfhost";
  const axe = process.env.BIKECRAFT_AXE_PATH || require.resolve("axe-core/axe.min.js");
  for (const [width, height] of [[1366, 768], [844, 390], [390, 844]]) {
    const phone = width < 900;
    const context = await browser.newContext({
      hasTouch:phone, isMobile:phone, viewport:{width, height},
      deviceScaleFactor:Math.ceil(Math.max(1650 / width, 962 / height)),
    });
    try {
      const page = await context.newPage();
      const errors = [];
      page.on("pageerror", error => errors.push(error.message));
      page.setDefaultTimeout(30000);
      const stem = `175-${edition}-${width}x${height}`;
      const shot = state => page.screenshot({path:path.join(artifacts, `${stem}-${state}.png`)});
      await page.addInitScript(() => {
        const fetchMesh = window.fetch;
        window.fetch = async (...args) => {
          const response = await fetchMesh(...args);
          if (response.ok && /\/download\/[^/]+\/mesh$/.test(response.url)) {
            window.__meshDigest = response.clone().arrayBuffer()
              .then(bytes => crypto.subtle.digest("SHA-256", bytes))
              .then(bytes => Array.from(new Uint8Array(bytes), value => value.toString(16).padStart(2, "0")).join(""));
          }
          return response;
        };
      });
      const assertViewerBytes = async bytes => {
        assert.equal(createHash("sha256").update(bytes).digest("hex"), await page.evaluate(() => window.__meshDigest));
      };
      await observePreview(page);
      if (width < height) {
        await page.goto(url.href);
        await page.locator("#studio-rotate-device[open]").waitFor();
        await shot("rotate");
        await page.setViewportSize({width:844, height:390});
        await page.locator("#studio-rotate-device").waitFor({state:"hidden"});
        assert.deepEqual(errors, []);
        console.log(`PASS ${edition} ${width}x${height} portrait gate and rotation`);
        continue;
      }
      await openStudio(page);
      await page.locator("#file").setInputFiles(fixture);
      await page.locator("#drawing svg [data-component=stem]").first().waitFor({state:"attached"});
      const original = await page.evaluate(() => window.__lastPreview.document);
      await setStudioLanguage(page, "en");
      const dialog = page.locator("#drawing-export-dialog");
      await page.locator("#open-drawing-export").press("Enter");
      const whole = (await downloaded(page, "#export-svg")).bytes.toString();
      assert.match(whole, /data-tube=/);
      assert.match(whole, /data-component="stem"/);
      await shot("whole");
      await dialog.locator("[data-export-only]").press("Space");
      assert.equal(await dialog.locator("#export-svg").isDisabled(), true);
      assert.equal(await dialog.locator("[data-component-bom]").isDisabled(), true);
      assert.match(await dialog.locator("[data-export-parts] [role=status]").innerText(), /select at least one/i);
      await shot("empty");
      await dialog.locator('input[value="stem"]').press("Space");
      await page.waitForSelector("#export-svg:not(:disabled)");
      await audit(page, "#drawing-export-dialog [data-component-export]", axe);
      const bom = (await downloaded(page, "#drawing-export-dialog [data-component-bom]")).bytes.toString();
      assert.deepEqual(bom.trim().split(/\r?\n/).slice(1).map(row => row.split(",")[1]), ['"stem"']);
      assert.match(bom, /"Stem","bike","","1"/);
      const svg = (await downloaded(page, "#export-svg")).bytes.toString();
      assert.match(svg, /data-component="stem"/);
      assert.doesNotMatch(svg, /data-wheel=|data-component="fork"|data-tube=|data-view-part="dimensions"/);
      assert.equal(svg.match(/viewBox="([^"]+)"/)[1], whole.match(/viewBox="([^"]+)"/)[1]);
      await fs.writeFile(path.join(artifacts, stem + "-one.csv"), bom);
      await fs.writeFile(path.join(artifacts, stem + "-one.svg"), svg);
      await shot("one");
      await dialog.locator('input[value="group:wheels"]').press("Space");
      await dialog.locator('input[value="group:front"]').press("Space");
      await page.waitForSelector("#export-svg:not(:disabled)");
      const groups = (await downloaded(page, "#drawing-export-dialog [data-component-bom]")).bytes.toString();
      const rows = groups.trim().split(/\r?\n/).slice(1).map(row => row.split(",")[1].replaceAll('"', ""));
      assert.equal(rows.filter(id => id === "stem").length, 1);
      assert.ok(["front_wheel", "rear_wheel", "fork", "handlebar"].every(id => rows.includes(id)));
      assert.ok(!rows.includes("frame") && !rows.includes("crankset"));
      const multi = (await downloaded(page, "#export-svg")).bytes.toString();
      assert.match(multi, /data-wheel="wheel.front"/);
      assert.doesNotMatch(multi, /data-tube=|data-view-part="dimensions"/);
      await dialog.locator("[data-export-only]").focus();
      await dialog.evaluate(element => {
        element.scrollTop = 0;
        element.querySelector(".drawing-part-groups").scrollTop = 0;
      });
      await shot("selection");
      await dialog.locator("#drawing-export-dxf > summary").press("Enter");
      const dxf = (await downloaded(page, "#export-dxf")).bytes.toString();
      assert.match(dxf, /\$INSUNITS\n70\n4/);
      await dialog.locator("#drawing-export-raster > summary").press("Enter");
      assert.equal((await downloaded(page, "#drawing-export-save")).bytes.subarray(1, 4).toString(), "PNG");
      await fs.writeFile(path.join(artifacts, stem + "-groups.csv"), groups);
      await fs.writeFile(path.join(artifacts, stem + "-groups.svg"), multi);
      await shot("groups");
      await page.locator("#export-open-sheet").press("Enter");
      assert.equal(await page.locator("#sheet-dialog [data-export-only]").isChecked(), true);
      await page.locator("#sheet-scale").fill("12");
      await page.locator("#sheet-units").selectOption("in");
      await audit(page, "#sheet-dialog [data-component-export]", axe);
      await page.locator("#sheet-calculate").press("Enter");
      await page.waitForSelector("#sheet-download:not(:disabled)");
      const sheet = (await downloaded(page, "#sheet-download")).bytes.toString();
      assert.match(sheet, /&quot;scale&quot;:12/);
      assert.match(sheet, /&quot;units&quot;:&quot;in&quot;/);
      assert.match(sheet, /data-wheel="wheel.rear"/);
      assert.doesNotMatch(sheet, /data-tube=|data-view-part="dimensions"/);
      assert.match((await downloaded(page, "#sheet-download-pdf")).bytes.toString("ascii", 0, 5), /%PDF-/);
      await fs.writeFile(path.join(artifacts, stem + "-sheet.svg"), sheet);
      await shot("sheet");
      await page.locator("#sheet-close").press("Enter");
      assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original);
      assert.equal(await page.locator("#build-body-exports").isVisible(), false);
      assert.equal(await page.locator("#cad-preview-download").isVisible(), false);
      async function build() {
        await page.locator("#build").press("Enter");
        await page.locator("#build-solidcraft").press("Enter");
        await page.waitForFunction(() => {
          const status = document.querySelector("#build-status");
          return status.classList.contains("error") || (!document.querySelector("#open-cad-preview").hidden
            && document.querySelector("#build-artifact-state").dataset.stale === "false");
        }, undefined, {timeout:300000});
        assert.equal(await page.locator("#build-status.error").count(), 0, await page.locator("#build-status").innerText());
        await page.locator("#review-build").press("Enter");
        await page.locator("#downloads").waitFor();
      }
      if (!online) {
        // Keep the 3D browser witness small enough for the preview mesh timeout
        // under parallel gate load. The CAD integration uses the equipped assembly.
        const frame = JSON.parse(await fs.readFile(fixture, "utf8")).frame;
        frame.geometry.name = "Component export CAD witness";
        const openFrame = async document => {
          await page.locator("#file").setInputFiles({
            name:"cad-witness.json", mimeType:"application/json", buffer:Buffer.from(JSON.stringify(document)),
          });
          await page.waitForFunction(name => window.__lastPreview.document.geometry?.name === name, document.geometry.name);
        };
        await openFrame(frame);
        await build();
        await page.locator("#build-body-exports > summary").press("Enter");
        await page.locator("#build-body").selectOption({label:"BB_shell_PROXY"});
        await audit(page, "#build-body-exports", axe);
        const step = await downloaded(page, "#build-body-download");
        assert.match(step.name, /BB_shell_PROXY\.step$/);
        assert.match(step.bytes.toString(), /ISO-10303-21/);
        await shot("body");
        const response = page.waitForResponse(resp => /\/download\/[^/]+\/mesh$/.test(resp.url()));
        await page.locator("#open-cad-preview").press("Enter");
        const mesh = await response;
        assert.equal(mesh.status(), 200, "The real preview mesh request must succeed.");
        await page.locator("#cad-preview-download").waitFor();
        await audit(page, "#cad-preview-download", axe);
        const obj = await downloaded(page, "#cad-preview-download");
        await assertViewerBytes(obj.bytes);
        assert.match(await page.locator("#cad-preview-revision").innerText(), new RegExp(obj.name.slice(-16, -4)));
        await fs.writeFile(path.join(artifacts, stem + "-preview.obj"), obj.bytes);
        await shot("mesh");
        await page.locator("#cad-preview-close").press("Enter");
        await page.route("**/download/*/mesh", route => route.fulfill({status:503}));
        await page.locator("#open-cad-preview").press("Enter");
        await page.locator("#cad-preview-retry").waitFor();
        assert.equal(await page.locator("#cad-preview-download").isVisible(), false);
        await shot("mesh-failed");
        await page.unroute("**/download/*/mesh");
        await page.locator("#cad-preview-retry").press("Enter");
        await page.locator("#cad-preview-download").waitFor();
        if (width === 1366) {
          await page.locator("#cad-preview-close").press("Enter");
          const revised = structuredClone(frame);
          revised.geometry.name = "Component export revision two";
          revised.geometry.reach += 5;
          await openFrame(revised);
          await page.waitForSelector('#build-artifact-state[data-stale="true"]');
          await page.locator("#open-cad-preview").press("Enter");
          await page.locator("#cad-preview-download").waitFor();
          assert.equal((await downloaded(page, "#cad-preview-download")).name, obj.name);
          assert.ok(await page.locator("#cad-preview-stale").innerText());
          await shot("stale-preview");
          await page.locator("#cad-preview-close").press("Enter");
          await build();
          const response = page.waitForResponse(resp => /\/download\/[^/]+\/mesh$/.test(resp.url()));
          await page.locator("#open-cad-preview").press("Enter");
          await page.locator("#cad-preview-download").waitFor();
          const newer = await downloaded(page, "#cad-preview-download");
          assert.notEqual(newer.name, obj.name);
          assert.notDeepEqual(newer.bytes, obj.bytes);
          assert.equal((await response).status(), 200);
          await assertViewerBytes(newer.bytes);
          await shot("revised-preview");
        }
      }
      assert.deepEqual(errors, []);
      console.log(`PASS ${edition} ${width}x${height} component exports and axe`);
    } finally {
      await context.close();
    }
  }
}

module.exports = {exerciseComponentExports};
