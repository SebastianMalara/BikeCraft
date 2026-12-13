// Run from the repository root with a local Self-hosted URL and an OCP Python environment.
const { chromium } = require('playwright');
const { execFileSync } = require('node:child_process');
const assert = require('node:assert/strict');

(async () => {
  const browser = await chromium.launch({ args: ['--enable-gpu', '--ignore-gpu-blocklist'] });
  try {
    const page = await browser.newPage({ viewport: { width: 1650, height: 962 } });
    const lang = process.argv[3] || 'en';
    const shot = async name => {
      await page.waitForTimeout(500);
      if (process.env.SHOTS) await page.screenshot({path: process.env.SHOTS + '/' + lang + '-' + name + '.png'});
    };
    await page.goto(process.argv[2] + '/?lang=' + lang);
    await page.waitForFunction(() => window.bikecraftFirstFrame);
    await shot('start');
    const picker = page.waitForEvent('filechooser');
    await page.mouse.click(48, 143);
    await (await picker).setFiles('examples/albarda-custom-m.json');
    await shot('project');
    await page.mouse.click(60, 120);
    await page.waitForTimeout(1500);
    await shot('3d');
    await page.mouse.click(250, 54);
    await shot('view');
    await page.mouse.click(168, 87);
    await shot('orbit');
    await page.mouse.click(27, 288);
    await shot('head');
    await page.mouse.click(27, 313);
    const files = [];
    for (const state of ['off', 'on', 'reset']) {
      if (files.length) await page.mouse.click(1615, 216);
      await page.waitForTimeout(900);
      await shot(state);
      await page.locator('#server-tools summary').click();
      await shot(state + '-tools');
      const download = page.waitForEvent('download');
      await page.locator('#server-step').click();
      const file = await download;
      console.log(state, file.suggestedFilename());
      assert.equal(file.suggestedFilename(), state === "on" ? "model-coped.step" : "model.step");
      files.push(await file.path());
      await page.locator('#server-tools summary').click();
    }
    execFileSync(process.env.PYTHON || 'python', ['-c', `
import json, sys
from bikecraft import native_runtime, step_ocp
doc = json.load(open("examples/albarda-custom-m.json"))
bodies = native_runtime.run("project.cad_plan", {"document": doc, "cope_tube_ends": True})["bodies"]
names = [body["name"] for body in bodies]
ocp = step_ocp._load_ocp()
rows = [step_ocp._read_step(ocp, path, precise=True) for path in sys.argv[1:]]
assert all(len(row) == len(names) == 9 for row in rows)
for tube in ("top_tube", "down_tube"):
    plain, cut, reset = [row[names.index(tube)]["volume_mm3"] for row in rows]
    print(tube, plain, cut, reset)
    assert cut < plain - 1 and abs(reset - plain) < 0.001
    assert abs(cut - bodies[names.index(tube)]["volume_mm3"]) < 0.01
`, ...files], {stdio: 'inherit'});
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
