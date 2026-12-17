// SPDX-License-Identifier: AGPL-3.0-or-later
// Renders the Simulate boards to PNG: node render.js [name ...]   (SCALE=2 for twice the pixel density)
const { chromium } = require('playwright');
const path = require('path');
const SHOTS = {
  's1-result': ['sim.html?state=result', 1920, 1080],
  's4-problem': ['sim.html?state=problem', 1920, 1080],
  's5-stale': ['sim.html?state=stale', 1920, 1080],
  's2-tray': ['tray.html', 1920, 1010],
  'check-paper-compact': ['sim.html?state=result&theme=light&density=compact', 1920, 1080],
  'check-1366': ['sim.html?state=result&narrow=1', 1366, 768],
  's3-inspector': ['inspector.html', 1920, 1080],
};
(async () => {
  const want = process.argv.slice(2), scale = Number(process.env.SCALE || 1);
  const browser = await chromium.launch();
  for (const [name, [file, w, h]] of Object.entries(SHOTS)) {
    if (want.length && !want.includes(name)) continue;
    const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: scale });
    const errs = []; page.on('pageerror', e => errs.push(String(e))); page.on('console', m => { if (m.type() === 'error') errs.push(m.text()); });
    await page.goto('file://' + path.join(__dirname, file));
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: path.join(__dirname, 'out', name + (scale > 1 ? '' : '-1x') + '.png') });
    await page.close();
    console.log('rendered', name, errs.length ? errs : '');
  }
  await browser.close();
})();
