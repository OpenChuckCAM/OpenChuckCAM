// SPDX-License-Identifier: AGPL-3.0-or-later
// mkpdf.js <html> <out.pdf> <config.json> [--markers]
// Renders an HTML document to PDF with keep-together rules, scale-to-fit for
// blocks taller than a page, and (with --markers) tiny text markers used to
// check that no kept block straddles a page.
const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const [,, file, out, cfgPath, flag] = process.argv;
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  const markers = flag === '--markers';
  const mm = v => v * 96 / 25.4;
  const [pw, ph] = cfg.landscape ? [297, 210] : [210, 297];
  const m = cfg.margin || { top: 12, bottom: 12, left: 12, right: 12 };
  const scale = cfg.scale || 1;
  const layoutW = Math.floor(mm(pw - m.left - m.right) / scale);
  const pageH = Math.floor(mm(ph - m.top - m.bottom) / scale) - 2;
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: layoutW, height: 900 }, colorScheme: 'light' });
  const errs = []; p.on('pageerror', e => errs.push(String(e)));
  await p.goto('file://' + file, { waitUntil: 'networkidle' });
  await p.emulateMedia({ media: 'print', colorScheme: 'light' });
  const css = (cfg.cssFile ? fs.readFileSync(require('path').resolve(require('path').dirname(cfgPath), cfg.cssFile), 'utf8') : '') + (cfg.css || '');
  if (css) await p.addStyleTag({ content: css });
  await p.evaluate(() => { document.querySelectorAll('details').forEach(d => d.open = true); return document.fonts.ready; });
  await p.waitForTimeout(300);
  const report = await p.evaluate(({ cfg, pageH, markers }) => {
    const log = { pageH, fitted: [], tall: [], kept: 0, ids: {} };
    const desc = e => e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + (typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\s+/).join('.') : '') + ' "' + (e.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 60) + '"';
    const H = e => e.getBoundingClientRect().height;
    const limit = pageH * (cfg.fill || 0.97);
    const nextSel = (cfg.keepNext || []).join(',');
    // height of the headings that must stay on the same page as e
    const lead = e => { let top = e.getBoundingClientRect().top, p = e.previousElementSibling, t = top;
      // a first child inherits the headings bound to its parent
      let q = e; while (!p && q.parentElement && q.parentElement !== document.body) { q = q.parentElement; p = q.previousElementSibling; if (p && !(nextSel && p.matches(nextSel))) break; }
      while (p && nextSel && p.matches(nextSel)) { if (H(p) > 0) t = p.getBoundingClientRect().top; p = p.previousElementSibling; }
      let trail = 0; const nx = e.nextElementSibling;
      if (nx && nextSel && e.matches(nextSel) && H(nx) < 140) trail = nx.getBoundingClientRect().bottom - e.getBoundingClientRect().bottom;
      return Math.max(0, top - t) + Math.max(0, trail); };
    // 1. scale-to-fit, outermost first
    const fitList = (cfg.fit || []).map(f => Array.isArray(f) ? f : [f, cfg.minZoom || 0.5]);
    const fitSel = fitList.map(f => f[0]).join(',');
    if (fitSel) for (const e of document.querySelectorAll(fitSel)) {
      const minZ = Math.max(...fitList.filter(f => e.matches(f[0])).map(f => f[1]));
      const h = H(e), lim = limit - lead(e); if (h <= lim) continue;
      if (lim / h < minZ) { log.fitted.push({ zoom: 1, from: Math.round(h), to: Math.round(h), lead: Math.round(lead(e)), el: 'NOFIT ' + desc(e) }); continue; }
      const w = e.getBoundingClientRect().width;
      e.style.width = w + 'px'; e.style.maxWidth = 'none'; e.style.boxSizing = 'border-box';
      let z = Math.max(minZ, lim / h); e.style.zoom = z;
      for (let i = 0; i < 6 && H(e) > lim && z > minZ; i++) { z *= 0.985; e.style.zoom = z; }
      log.fitted.push({ zoom: +z.toFixed(3), from: Math.round(h), to: Math.round(H(e)), lead: Math.round(lead(e)), el: desc(e) });
    }
    // 2. keep-together
    const keepList = (cfg.keep || []).map(f => Array.isArray(f) ? f : [f, 1]);
    const keepSel = keepList.map(f => f[0]).join(',');
    const kept = [];
    if (keepSel) for (const e of document.querySelectorAll(keepSel)) {
      const h = H(e); if (h === 0) continue;
      const frac = Math.max(...keepList.filter(f => e.matches(f[0])).map(f => f[1]));
      if (frac < 1 && h > pageH * frac) continue;
      if (h <= pageH - lead(e)) { e.style.breakInside = 'avoid'; kept.push(e); }
      else log.tall.push({ h: Math.round(h), lead: Math.round(lead(e)), el: desc(e) });
    }
    log.kept = kept.length;
    // 3. keep-with-next
    const pairs = [];
    if (nextSel) for (const e of document.querySelectorAll(nextSel)) {
      let n = e.nextElementSibling; while (n && H(n) === 0) n = n.nextElementSibling;
      if (!n) continue; e.style.breakAfter = 'avoid'; n.style.breakBefore = 'avoid'; pairs.push([e, n]);
    }
    // 4. markers
    const host = e => (e.tagName === 'TR' ? e.cells[0] : e);
    const prep = e => { const h = host(e); if (h && getComputedStyle(h).position === 'static') h.style.position = 'relative'; return h; };
    let n = 0;
    const mark = (h, txt, bottom) => { const s = document.createElement('span'); s.className = 'pm'; s.textContent = txt; s.style.cssText = 'position:absolute;left:0;' + (bottom ? 'bottom:0;' : 'top:0;') + 'font:2px/2px monospace;color:#fff;white-space:nowrap;pointer-events:none;z-index:9;letter-spacing:0;text-transform:none'; h.appendChild(s); };
    for (const e of kept) { const h = prep(e); if (!h || /^(svg|img|canvas)$/i.test(h.tagName)) continue; const id = ++n; log.ids[id] = 'keep ' + desc(e); if (markers) { mark(h, '[[S' + id + ']]', false); mark(h, '[[E' + id + ']]', true); } }
    for (const [a, c] of pairs) { const ha = prep(a), hc = prep(c); if (!ha || !hc || /^(svg|img|canvas)$/i.test(hc.tagName) || /^(svg|img)$/i.test(ha.tagName)) continue; const id = ++n; log.ids[id] = 'next ' + desc(a) + ' -> ' + desc(c).slice(0, 50); if (markers) { mark(ha, '[[S' + id + ']]', true); mark(hc, '[[E' + id + ']]', false); } }
    return log;
  }, { cfg, pageH, markers });
  await p.pdf({ path: out, format: 'A4', landscape: !!cfg.landscape, printBackground: true, scale,
    displayHeaderFooter: !!cfg.footer, headerTemplate: '<span></span>',
    footerTemplate: cfg.footer ? `<div style="width:100%;font:7pt 'IBM Plex Sans',Arial,sans-serif;color:#667;padding:0 ${m.left}mm;display:flex;justify-content:space-between"><span>${cfg.footer}</span><span><span class="pageNumber"></span> / <span class="totalPages"></span></span></div>` : '',
    margin: { top: m.top + 'mm', bottom: m.bottom + 'mm', left: m.left + 'mm', right: m.right + 'mm' } });
  fs.writeFileSync(out + '.json', JSON.stringify(report, null, 1));
  console.log('layoutW', layoutW, 'pageH', pageH, 'kept', report.kept, 'fitted', report.fitted.length, 'tall', report.tall.length, 'errors', errs.length);
  for (const f of report.fitted) console.log('  fit', f.zoom, f.from, '->', f.to, f.el.slice(0, 90));
  for (const t of report.tall) console.log('  TALL', t.h, 'lead', t.lead, t.el.slice(0, 90));
  await b.close();
})();
