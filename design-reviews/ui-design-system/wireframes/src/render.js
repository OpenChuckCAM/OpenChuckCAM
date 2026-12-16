// SPDX-License-Identifier: AGPL-3.0-or-later
// Renders the wireframe pages to PNG with the pre-installed Chromium: node render.js [name ...]
const { chromium } = require('playwright');
const path = require('path');
const SHOTS = {
  'operations': ['ops.html', 1920, 1080],
  'operations-light-compact': ['ops.html?theme=light&density=compact', 1920, 1080],
  'operations-1366': ['ops.html?narrow=1', 1366, 768],
  'frame-anatomy': ['ops.html?pins=1', 1920, 1080],
  'home': ['home.html', 1920, 1080],
  'model': ['model.html', 1920, 1080],
  'setup': ['setup.html', 1920, 1080],
  'simulate': ['simulate.html', 1920, 1080],
  'export-sheet': ['simulate.html?sheet=1', 1920, 1080],
  'search-and-history': ['ops.html?pops=1', 1920, 1080],
  'view-marks': ['marks.html', 1920, 1080],
  'tokens': ['tokens.html', 1920, 1236],
  'components': ['components.html', 1920, 1270],
  'today-annotated': ['today.html', 1920, 1080],
  'workflows': ['flows.html', 1920, 870],
};
(async () => {
  const want = process.argv.slice(2);
  const scale = Number(process.env.SCALE || 1);
  const browser = await chromium.launch();
  for (const [name, [file, w, h]] of Object.entries(SHOTS)) {
    if (want.length && !want.includes(name)) continue;
    const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: scale });
    await page.goto('file://' + path.join(__dirname, file.split('?')[0]) + (file.includes('?') ? '?' + file.split('?')[1] : ''));
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: path.join(__dirname, '..', name + '.png') });
    await page.close();
    console.log('rendered', name);
  }
  await browser.close();
})();
