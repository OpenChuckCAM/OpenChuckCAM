// SPDX-License-Identifier: AGPL-3.0-or-later
// Simulate boards for the Simulate review, drawn with the design system's wireframe kit (kit.js, parts.js, kit.css).
// Design review material, not product code. The job is the baluster example: 2 operations, 29,108 moves, 0:50:26 programmed.

Object.assign(ICONS, {
  first: '<path d="M4.5 4.5v11"/><path d="M15.5 4.5 7.5 10l8 5.5z" fill="currentColor"/>',
  last: '<path d="M15.5 4.5v11"/><path d="M4.5 4.5 12.5 10l-8 5.5z" fill="currentColor"/>',
  prevop: '<path d="M10 4.5 3.5 10l6.5 5.5zM17 4.5 10.5 10l6.5 5.5z" fill="currentColor"/>',
  nextop: '<path d="M10 4.5 16.5 10 10 15.5zM3 4.5 9.5 10 3 15.5z" fill="currentColor"/>',
  pause: '<path d="M6.5 4.5v11M13.5 4.5v11" stroke-width="2.6"/>',
  code: '<path d="M7 5.5 2.5 10 7 14.5M13 5.5l4.5 4.5-4.5 4.5M11.3 4 8.7 16"/>',
});

const TOTAL = 29108, TOTAL_S = 50 * 60 + 26, SPLIT = 0.343; // 1 Rough ends at 0:17:18 (illustrative split)
const fmtT = (s) => `${Math.floor(s / 3600)}:${String(Math.floor(s % 3600 / 60)).padStart(2, '0')}:${String(Math.round(s % 60)).padStart(2, '0')}`;
const nm = (n, cls = '') => `<span class="nmk ${cls}">${n}</span>`;

// ---------- project panel ----------
function simLeft(marks = ['ok', 'ok'], { legendMarks = [['ok', 'Up to date']], off2 = false } = {}) {
  const ops = `<div class="grp"><div class="gh">${I('down', 's')}<span class="nm">Operations</span><span class="cnt" style="white-space:nowrap">2 · 50 min</span><span class="grow"></span><span class="ib">${I('eye')}</span><span class="btn sm">${I('plus', 's')}Add</span></div>
    <div class="sep">T104 · flat end 3.175</div>
    ${opRow(1, 'Rough', 'Rotary roughing · 1.6 deep, leaves 0.30', '17 min', marks[0], 'rough')}
    <div class="sep">tool change · T204 · ball end 3.175</div>
    ${opRow(2, 'Finish', 'Helical finishing · passes 0.45 apart', '33 min', marks[1], 'helix', false, !off2)}
    <div class="tr" style="margin-top:4px"><span class="t2 sb" style="font-size:12px">Selections</span><span class="cnt t3 num" style="font-size:11px">2</span><span class="grow"></span><span class="ib">${I('plus')}</span></div>
    <div class="tr sub" style="padding-left:var(--pad)"><span style="width:12px;height:12px;background:#e0a23a;border:1px solid #15171a"></span>Beads<span class="chip" style="margin-left:auto">214 tri</span></div>
    <div class="tr sub" style="padding-left:var(--pad)"><span style="width:12px;height:12px;background:#5cc8b8;border:1px solid #15171a"></span>Keep clear of the tenon<span class="chip" style="margin-left:auto">38 tri</span></div></div>`;
  return leftPanel(`<div class="scroll">${grpClosed('Model', MODEL_ANS)}${grpClosed('Setup', SETUP_ANS)}${ops}</div>${legend(legendMarks)}`);
}

// ---------- the view: marks drawn over the kit's scene, in the same coordinates ----------
const SC = { s: 9.6, cy: 350, px0: 452, L: 585.6 };
const xAt = (t) => SC.px0 + t * SC.L;
function devOverlay({ bands = true, markers = [], pulse = 0, probe = null, dim = false, rapid = null } = {}) {
  let g = '';
  if (bands) {
    const band = (a, b, c, o = 1) => `<rect x="${xAt(a).toFixed(1)}" y="${SC.cy - 130}" width="${((b - a) * SC.L).toFixed(1)}" height="260" fill="${c}" opacity="${o}" clip-path="url(#pc)"/>`;
    g += band(0, 1, '#9aa0a8');
    g += band(.075, .2, '#c6f9ff') + band(.6, .83, '#c6f9ff') + band(.925, .975, '#c6f9ff');
    g += band(.7, .775, '#4bb7fc');
    g += `<defs><linearGradient id="shade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity=".30"/><stop offset=".3" stop-color="#fff" stop-opacity=".22"/><stop offset=".6" stop-color="#000" stop-opacity=".05"/><stop offset="1" stop-color="#000" stop-opacity=".48"/></linearGradient></defs>`;
    g += `<rect x="${xAt(0)}" y="${SC.cy - 130}" width="${SC.L}" height="260" fill="url(#shade)" clip-path="url(#pc)"/>`;
  }
  if (rapid) { // a rapid that passes through material: dotted, in the rapid colour, with the part it crosses in the overcut colour
    const [a, b] = rapid, y = SC.cy - rAt((a + b) / 2) * SC.s + 14;
    g += `<path d="M${xAt(a) - 70} ${y - 60} L${xAt(a)} ${y} L${xAt(b)} ${y} L${xAt(b) + 60} ${y - 52}" fill="none" stroke="#9aa6b5" stroke-width="1.6" stroke-dasharray="2 5"/>`;
  }
  if (dim) g += `<rect x="0" y="0" width="1240" height="760" fill="#1b1e23" opacity=".62"/>`;
  markers.forEach(({ n, t, f = .45, dy = 0 }) => {
    const mx = xAt(t), my = SC.cy - rAt(t) * SC.s * f + dy;
    if (pulse === n) g += `<circle cx="${mx}" cy="${my}" r="19" fill="none" stroke="#fff" stroke-width="1.5" opacity=".55"/><circle cx="${mx}" cy="${my}" r="27" fill="none" stroke="#fff" stroke-width="1" opacity=".25"/>`;
    g += `<circle cx="${mx}" cy="${my}" r="9" fill="#0c0e12" stroke="#fff" stroke-width="2"/><text x="${mx}" y="${my + 4}" text-anchor="middle" fill="#fff" font-size="11.5" font-weight="600" font-family="IBM Plex Mono">${n}</text>`;
  });
  if (probe) {
    const { t, f = .45, dy = 0, lines, w = 250, below = false } = probe, mx = xAt(t), my = SC.cy - rAt(t) * SC.s * f + dy, bx = mx + 26, by = below ? my + 26 : my - 30 - lines.length * 17;
    g += `<path d="M${mx + 7} ${my + (below ? 7 : -7)} L${bx + 10} ${below ? by + 2 : by + lines.length * 17 + 10}" stroke="#d3d9e0" stroke-width="1"/><rect x="${bx}" y="${by}" width="${w}" height="${lines.length * 17 + 12}" fill="rgba(18,19,21,.95)" stroke="#5a616c" rx="2"/>`;
    lines.forEach(([txt, kind], i) => { g += `<text x="${bx + 9}" y="${by + 18 + i * 17}" font-size="${kind === 'num' ? 12.5 : 12}" font-family="${kind === 'num' ? 'IBM Plex Mono' : 'IBM Plex Sans Condensed'}" fill="${kind === 'lnk' ? '#93b3ff' : kind === 't2' ? '#aab2be' : '#e4e7eb'}" font-weight="${kind === 'num' ? 500 : 400}">${txt}</text>`; });
  }
  return `<svg class="scene" viewBox="0 0 1240 760" preserveAspectRatio="xMidYMid meet">${g}</svg>`;
}
const SWB = (c) => `<i style="background:${c}"></i>`;
const SCALE_ROWS = {
  over: [SWB('#df5230'), 'Overcut'], tol: [SWB('#9aa0a8'), 'Within tolerance'], l1: [SWB('#c6f9ff'), 'Up to 0.25 mm left'], l2: [SWB('#4bb7fc'), '0.25 to 1 mm left'],
  l3: [SWB('#4e71ea'), 'More than 1 mm left'], none: [SWB('repeating-linear-gradient(45deg,#e3e7ec 0 1px,transparent 1px 4px),#5d6570'), 'Not measured'],
  held: [SW.held.replace('class="sw"', ''), 'Held region (kept)'],
};
const scaleBox = (title, rows = ['tol', 'l1', 'l2', 'held']) => `<div class="ov scale"><div class="st">${title}</div>${rows.map(r => `<div>${SCALE_ROWS[r][0]}${SCALE_ROWS[r][1]}</div>`).join('')}</div>`;
const droSim = (x, y, z, a, f, sp, cap) => `<div class="ov dro"><table><tr><td style="color:#ff7b72">X</td><td>${x}</td><td>mm</td></tr><tr><td style="color:#6fd3a8">Y</td><td>${y}</td><td>mm</td></tr><tr><td style="color:#6fb2ff">Z</td><td>${z}</td><td>mm</td></tr><tr><td style="color:#35d0e0">A</td><td>${a}</td><td>deg</td></tr><tr class="fs"><td>F</td><td>${f}</td><td>mm/min</td></tr><tr><td>S</td><td>${sp}</td><td>rpm</td></tr></table><div class="cap">${cap}</div></div>`;
const viewChip = (t) => `<span class="chip t warn" style="margin-right:6px">${t}</span>`;
const banner = (t, b) => `<div class="vbanner">${M('stale')}<span>${t}</span><span class="b">${b}</span></div>`;

// ---------- the tray ----------
/* o: tab, at (0..1 of programmed time), move, cut (0..1, the cut part's place), marks [{n,p}], ab [{l,p}], win [a,b],
   status, playing, speed, stop, stale, collapsed, h (height of the open list tabs), body (html of a list tab), narrow */
function simTabs(o) {
  const c = o.counts || [0, 0], tabs = ['Playback', `Messages <span class="num t3">${c[0]}</span>`, `Results <span class="num t3">${c[1]}</span>`, 'Jobs'];
  if (o.gcode) tabs.splice(1, 0, 'G-code');
  const names = ['Playback', ...(o.gcode ? ['G-code'] : []), 'Messages', 'Results', 'Jobs'];
  const on = o.collapsed ? -1 : names.indexOf(o.tab || 'Playback');
  const sec = o.at * TOTAL_S;
  const line = (on !== 0) ? `<span class="rail"><span class="ib sm2 ${o.stale ? 'dis' : ''}">${I(o.playing ? 'pause' : 'play', 's')}</span><span class="t2">Move</span><b class="num">${o.move}</b><span class="t3 num">of 29,108</span><span class="railbar"><i style="width:${(o.at * 100).toFixed(1)}%"></i>${(o.marks || []).map(m => `<u style="left:${(m.p * 100).toFixed(1)}%"></u>`).join('')}</span><span class="num">${fmtT(sec)}</span><span class="t3">of 0:50:26 programmed</span>${o.status ? `<span class="rs">${o.status}</span>` : ''}</span>` : '';
  return `<div class="th">${tabs.map((t, i) => `<span class="${i === on ? 'on' : ''}">${t}</span>`).join('')}${line}<span class="right ib">${I(on < 0 ? 'up' : 'down')}</span></div>`;
}
function ticksSvg() {
  let p = '';
  for (let m = 0; m <= 50; m++) { const x = m * 60 / TOTAL_S * 1000, h = m % 10 === 0 ? 10 : m % 5 === 0 ? 7 : 4; p += `<path d="M${x.toFixed(2)} 0V${h}" stroke="${m % 10 === 0 ? 'var(--text-2)' : 'var(--text-3)'}" vector-effect="non-scaling-stroke" stroke-width="1"/>`; }
  return `<svg class="tk2" viewBox="0 0 1000 10" preserveAspectRatio="none">${p}</svg>`;
}
function simRule(o) {
  const cut = o.cut === undefined ? o.at : o.cut, pc = (v) => (v * 100).toFixed(2) + '%';
  const fill = (a, b) => { if (o.stale) return ''; const f = Math.max(0, Math.min(1, (cut - a) / (b - a))) * 100; return f >= 100 ? '' : `background:linear-gradient(90deg, color-mix(in srgb, var(--r-cut) 26%, var(--raised)) ${f}%, var(--raised) ${f}%)`; };
  const labs = [0, 10, 20, 30, 40, 50].map(m => `<span style="left:${pc(m * 60 / TOTAL_S)};${m === 0 ? 'transform:none' : ''}">0:${String(m).padStart(2, '0')}</span>`).join('');
  return `<div class="rule sim ${o.stale ? 'stale' : ''}">
    ${o.win ? `<div class="win" style="left:${pc(o.win[0])};width:${pc(o.win[1] - o.win[0])}"></div>` : ''}
    <div class="segs"><div class="${cut > 0 && !o.stale ? 'done' : ''}" style="flex:${SPLIT};${fill(0, SPLIT)}">1 Rough · T104</div><div class="${cut > SPLIT && !o.stale ? 'done' : ''}" style="flex:${1 - SPLIT};${fill(SPLIT, 1)}">2 Finish · T204</div></div>
    <div class="tc" style="left:${pc(SPLIT)}"></div>
    <div class="mrow">${(o.marks || []).map(m => `<span class="nmk ${m.n === o.pulse ? 'hot' : ''}" style="left:${pc(m.p)}">${m.n}</span>`).join('')}${(o.ab || []).map(m => `<span class="abk" style="left:${pc(m.p)}">${m.l}</span>`).join('')}</div>
    ${ticksSvg()}<div class="labs">${labs}</div>
    <div class="at" style="left:${pc(o.at)};${o.stale ? 'opacity:.4' : ''}"></div></div>`;
}
function simTray(o) {
  const sec = o.at * TOTAL_S, tab = o.collapsed ? '' : (o.tab || 'Playback');
  let body = '';
  if (tab === 'Playback') {
    const d = o.stale ? 'dis' : '';
    body = `<div class="tb ${o.stale ? 'isstale' : ''}"><div class="pb">
      <span class="tp"><span class="ib ${d}">${I('first')}</span><span class="ib ${d}">${I('prevop')}</span><span class="ib kb ${d}">−1</span><span class="ib on ${d}">${I(o.playing ? 'pause' : 'play')}</span><span class="ib kb ${d}">+1</span><span class="ib ${d}">${I('nextop')}</span><span class="ib ${d}">${I('last')}</span></span>
      ${o.narrow ? '' : '<span class="t2">Speed</span>'}<span class="in txt pick" style="${o.narrow ? 'width:122px' : ''}">${o.speed || 'Whole in 60 s'}<span class="u">${I('down', 's')}</span></span>
      ${o.narrow ? '' : `<span class="row" style="gap:6px;white-space:nowrap"><span class="cb">${o.stop === false ? '' : I('check', 's')}</span><span class="t2">Stop at problems</span></span>`}
      ${o.status ? `<span class="pstat">${o.status}</span>` : ''}
      <span class="grow"></span><span class="t2">Move</span><span class="in" style="width:78px;height:24px">${o.move}</span>${o.narrow ? '' : '<span class="t3 num" style="white-space:nowrap">of 29,108</span>'}<span class="vline" style="width:1px;height:18px;background:var(--line)"></span><span class="num">${fmtT(sec)}</span><span class="t3" style="white-space:nowrap">of 0:50:26 programmed</span></div>
      ${simRule(o)}</div>`;
  } else if (tab) body = `<div class="tb list" style="height:${o.h || 170}px">${o.body || ''}</div>`;
  return `<div class="tray">${simTabs(o)}${body}</div>`;
}
const resRow = (n, mark, name, what, where, link = 'Show in view', sel = false) => `<div class="msg res ${sel ? 'sel' : ''}">${n ? nm(n) : '<span></span>'}${M(mark)}<span><b>${name}</b> · ${what}</span><span class="t2" style="font:400 12px var(--cond)">${where}</span><span class="lnk">${link}</span></div>`;

// ---------- the inspector ----------
const figs = (a) => `<div class="figs">${a.map(([v, t]) => `<span><b>${v}</b> ${t}</span>`).join('')}</div>`;
const finding = (n, label, val, where, link = true) => `<div class="fnd">${n ? nm(n) : '<span></span>'}<label>${label}</label><span class="num v">${val}</span>${link ? '<span class="lnk">Show in view</span>' : '<span></span>'}<span class="w">${where}</span></div>`;
const bandRow = (sw, name, pct, w, on = true) => `<div class="bnd">${`<span class="cb">${on ? I('check', 's') : ''}</span>`}${sw}<span class="ell">${name}</span><span class="bar"><i style="width:${w}%"></i></span><span class="num">${pct}</span></div>`;
const tick = (label, on = true) => `<div class="fr"><label>${label}</label><div class="row"><span class="cb">${on ? I('check', 's') : ''}</span></div></div>`;
/* state: 'end' | 'move' (at a move that is not measured) | 'pointA' | 'stale' | 'stopped' | 'skipped'; open: which card is open */
function simInspector({ state = 'end', open = 'dev', all = false, rapids = 0, reason = 'stepover changed in 2 Finish', markers = true } = {}) {
  const stale = state === 'stale';
  const strip = stale
    ? `<div class="outcome warn">${M('stale')}<span><b class="sb">Stale</b> · ${reason}</span><span></span>${figs([['', 'Last simulated 14:02, before the change']])}</div>`
    : `<div class="outcome ${rapids ? 'warn' : 'ok'}">${M(rapids ? 'warn' : 'ok')}<span><b class="sb">Up to date</b> · simulated 14:02</span><span></span>${figs([['0.049 mm', 'largest overcut'], ['+0.924 mm', 'most left']])}${figs([[rapids, rapids === 1 ? 'rapid in material' : 'rapids in material'], ['91.6 %', 'within ±0.100 mm']])}</div>`;
  const at = state === 'pointA' ? 1 : 0;
  const where = (state === 'move' || state === 'stopped') ? `<div class="hint2">The view is at move ${state === 'stopped' ? '19,077' : '5,107'}. These figures are for the end of the program.<span class="row" style="margin-top:5px"><span class="btn sm">Measure here</span><span class="lnk">Show the end of the program</span></span></div>` : '';
  const m = markers && !stale;
  const rap = rapids ? [3, 4].slice(0, rapids).map((n, i) => finding(m ? n : '', 'Rapid in material', i ? '0.18 mm' : '0.42 mm', i ? 'move 20,311 · 2 Finish' : 'move 19,077 · 2 Finish')).join('') : '';
  const dev = `<div class="fr"><label>Measured at</label><div class="row"><span class="seg"><span class="${at === 0 ? 'on' : ''}">End of program</span><span class="${at === 1 ? 'on' : ''}">A</span><span>B</span></span></div></div>${where}
    ${finding(m ? 1 : '', 'Largest overcut', state === 'pointA' ? '0.000 mm' : '0.049 mm', state === 'pointA' ? 'none found' : 'within tolerance · 2 Finish', state !== 'pointA')}
    ${finding(m ? 2 : '', 'Most left', state === 'pointA' ? '+1.612 mm' : '+0.924 mm', state === 'pointA' ? 'X 31.0 · A 204° · 1 Rough' : 'X 44.8 · A 118° · 2 Finish')}${rap}
    <div class="dist">${state === 'pointA'
      ? bandRow(SWB('#9aa0a8'), 'Within tolerance', '12.4 %', 12.4) + bandRow(SWB('#c6f9ff'), 'Up to 0.25 mm left', '9.8 %', 9.8) + bandRow(SWB('#4bb7fc'), '0.25 to 1 mm left', '48.9 %', 48.9) + bandRow(SWB('#4e71ea'), 'More than 1 mm left', '28.9 %', 28.9)
      : bandRow(SWB('#9aa0a8'), 'Within tolerance', '91.6 %', 91.6) + bandRow(SWB('#c6f9ff'), 'Up to 0.25 mm left', '4.6 %', 4.6) + bandRow(SWB('#4bb7fc'), '0.25 to 1 mm left', '3.7 %', 3.7)}</div>
    <div class="more">+ 3 more settings <small>colour by, tolerance, range shown</small></div>`;
  const shown = `${pickf('Toolpaths', 'Tail: the last moves')}${choice('Cut part', ['Solid', 'Translucent', 'Off'], 0)}${choice('The view follows', ['The machine', 'The part'], 0)}<div class="bh">The machine: the part turns under the tool, as it will on the Z1.</div>${tick('Tool')}${tick('Material left and overcut')}
    <div class="pref">Kept on this computer, not in the project.</div>`;
  const acc = `${field('Cell size', '0.100', 'mm', { hint: 'Figures are good to about one cell.' })}${choice('Stock', ['Simulated', 'Skipped'], 0)}<div class="bh">Skipped: toolpaths only, no cut part, and export asks you to confirm.</div>
    <div class="pref">Saved in the project. A change here makes the simulation stale and can be undone.</div>`;
  const cls = stale ? 'stalecards' : '';
  return `<div class="panel"><div class="ph"><h2>Simulation</h2><span class="grow"></span><span class="ib">${I('right2')}</span></div><div class="scroll"><div class="ins">
    <div class="idrow"><span class="glyph">${I('sim', 's')}</span><span class="name">The cut, as simulated</span><span class="ib">${I('more')}</span></div>
    <div class="kind"><span>2 operations · 29,108 moves · 0:50:26 programmed</span></div>
    ${strip}
    <div class="row"><span class="seg"><span class="${all ? '' : 'on'}">Basic</span><span class="${all ? 'on' : ''}">All</span></span><span class="find">${I('search', 's')}Search simulation settings</span></div>
    ${stale ? '<div class="t2" style="font:400 12.5px var(--cond)">Results of the out-of-date simulation:</div>' : ''}
    <div class="${cls}" style="display:grid;gap:8px">
    ${card(I('measure', 's'), 'Material left and overcut', state === 'pointA' ? 'Point A · most left +1.612 mm · no overcut' : 'Most left +0.924 mm · overcut 0.049 mm, within tolerance', { open: open === 'dev', body: dev, mark: rapids ? 'warn' : '' })}
    ${card(I('eye', 's'), 'What is shown', 'Cut part · toolpath tail · tool · the part turns', { open: open === 'shown', body: shown })}
    ${card(I('tool', 's'), 'Tool load', 'Highest removal rate 1,158 mm³/min, in 1 Rough')}
    ${card(I('gear', 's'), 'Accuracy of the simulation', 'Cells 0.100 mm · stock simulated', { open: open === 'acc', body: acc })}
    </div>
    <div class="note"><h4>Not checked</h4>The holder, the chuck, the tailstock and the machine’s travel are not in this simulation. It runs the toolpaths, not the G-code file that will be written. Verify the G-code before running it.</div>
  </div></div></div>`;
}

const simTop = (st = {}) => topBar({ ws: 'sim', states: { model: 'ok', setup: 'ok', ops: 'ok', sim: 'ok', ...st }, saved: st.saved || 'Saved', out: st.out || 'Not written', narrow: new URLSearchParams(location.search).has('narrow') });
const simActions = (stale = false) => stale ? '<span class="btn pri">Run simulation</span><span class="btn">Post and export…</span>' : '<span class="btn dis">Run simulation</span><span class="btn pri">Post and export…</span>';
function pinAt(n, x, y) { return `<span class="pin" style="left:${x}px;top:${y}px">${n}</span>`; }
