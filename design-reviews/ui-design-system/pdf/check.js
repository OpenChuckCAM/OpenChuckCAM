// SPDX-License-Identifier: AGPL-3.0-or-later
// check.js <marked.pdf> [final.pdf]
// Reads the markers that `mkpdf.js --markers` wrote and reports every kept
// block whose two ends are on different pages. With a second PDF, also checks
// that the final render has the same text on every page as the checked one.
// Needs pdftotext (poppler-utils).
const { execFileSync } = require('child_process');
const fs = require('fs');
const pages = f => execFileSync('pdftotext', ['-raw', f, '-'], { maxBuffer: 1 << 28 }).toString().split('\f').slice(0, -1);
const [,, marked, final] = process.argv;
const ids = JSON.parse(fs.readFileSync(marked + '.json', 'utf8')).ids;
const S = {}, E = {};
const pm = pages(marked);
pm.forEach((t, i) => { for (const m of t.matchAll(/\[\[([SE])(\d+)\]\]/g)) ((m[1] === 'S' ? S : E)[m[2]] ||= new Set()).add(i + 1); });
let split = 0, missing = 0;
for (const [n, d] of Object.entries(ids)) {
  if (!S[n] || !E[n]) { missing++; console.log('  MISSING', n, d.slice(0, 100)); continue; }
  // a marker exactly on a page edge is written on both pages; a block is whole if one page holds both ends
  if (![...S[n]].some(p => E[n].has(p))) { split++; console.log(`  SPLIT p${[...S[n]]}-${[...E[n]]}`, d.slice(0, 120)); }
}
console.log(`${marked}: ${pm.length} pages, ${Object.keys(ids).length} blocks checked, ${split} split, ${missing} missing`);
let differ = 0;
if (final) {
  const pf = pages(final), norm = t => [...t.replace(/\[\[[SE]\d+\]\]|\s/g, '')].sort().join(''); // the same characters, whatever order pdftotext reads them in
  if (pf.length !== pm.length) differ = -1;
  else pf.forEach((t, i) => { if (norm(t) !== norm(pm[i])) differ++; });
  const left = pf.join('').match(/\[\[[SE]\d+\]\]/g);
  console.log(`${final}: ${pf.length} pages, ${differ === 0 ? 'same characters on every page as the checked render' : 'DIFFERS from the checked render'}, ${left ? left.length : 0} markers left`);
  if (left) differ++;
}
process.exit(split || missing || differ ? 1 : 0);
