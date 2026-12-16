// SPDX-License-Identifier: AGPL-3.0-or-later
// Wireframe kit for the OpenChuckCAM interface design system (design review, not product code).
// Builds the one frame every workspace shares, from small pieces of HTML.

const ICONS = {
  model: '<path d="M10 2.5 16.5 6v8L10 17.5 3.5 14V6z"/><path d="M3.5 6 10 9.5 16.5 6M10 9.5v8"/>',
  setup: '<circle cx="10" cy="10" r="7.5"/><circle cx="10" cy="10" r="2.4"/><path d="M10 2.5v3.6M3.5 13.75l3.1-1.8M16.5 13.75l-3.1-1.8"/>',
  ops: '<path d="M6.5 2.5h4v6.5h-4zM8.5 9v2.5"/><path d="M3 16c2.5-3 4.5 2.5 7.5 0s4-2 6.5-.5"/>',
  sim: '<circle cx="10" cy="10" r="7.5"/><path d="M8.3 6.8 13.2 10l-4.9 3.2z"/>',
  out: '<path d="M5 2.5h6.5L15 6v11.5H5z"/><path d="M11.5 2.5V6H15M7.5 10h5M7.5 13h5"/>',
  search: '<circle cx="9" cy="9" r="5.5"/><path d="M13.2 13.2 17 17"/>',
  undo: '<path d="M7 5 3.5 8.5 7 12"/><path d="M3.5 8.5H12a4 4 0 0 1 0 8H9.5"/>',
  redo: '<path d="M13 5l3.5 3.5L13 12"/><path d="M16.5 8.5H8a4 4 0 0 0 0 8h2.5"/>',
  history: '<circle cx="10" cy="10" r="7.5"/><path d="M10 5.8V10l2.8 1.8"/>',
  down: '<path d="M5.5 8 10 12.5 14.5 8"/>',
  right: '<path d="M8 5.5 12.5 10 8 14.5"/>',
  left2: '<path d="M10 5.5 5.5 10l4.5 4.5M15 5.5 10.5 10l4.5 4.5"/>',
  right2: '<path d="M10 5.5 14.5 10 10 14.5M5 5.5 9.5 10 5 14.5"/>',
  up: '<path d="M5.5 12 10 7.5l4.5 4.5"/>',
  plus: '<path d="M10 4.5v11M4.5 10h11"/>',
  eye: '<path d="M2 10s3-5.5 8-5.5S18 10 18 10s-3 5.5-8 5.5S2 10 2 10z"/><circle cx="10" cy="10" r="2.2"/>',
  shaded: '<circle cx="10" cy="10" r="7"/><path d="M10 3a7 7 0 0 0 0 14z" fill="currentColor" stroke="none"/>',
  wire: '<circle cx="10" cy="10" r="7"/><ellipse cx="10" cy="10" rx="3" ry="7"/><path d="M3 10h14"/>',
  edges: '<path d="M10 2.5 16.5 6v8L10 17.5 3.5 14V6z"/><path d="M3.5 6 10 9.5 16.5 6M10 9.5v8" stroke-width="2.2"/>',
  persp: '<path d="M3.5 5h13l-2.8 10.5H6.3z"/>',
  ortho: '<path d="M4.5 4.5h11v11h-11z"/>',
  cube: '<path d="M10 2.5 16.5 6v8L10 17.5 3.5 14V6z"/><path d="M3.5 6 10 9.5 16.5 6M10 9.5v8"/><path d="M5.2 8.6v3.4" stroke-width="2"/>',
  fit: '<path d="M3.5 7V3.5H7M13 3.5h3.5V7M16.5 13v3.5H13M7 16.5H3.5V13"/><path d="M7.5 7.5h5v5h-5z"/>',
  measure: '<path d="M3 13 13 3l4 4L7 17z"/><path d="M6.3 9.7 7.8 11.2M8.8 7.2l1.5 1.5M11.3 4.7l1.5 1.5"/>',
  section: '<path d="M10 2.5 16.5 6v8L10 17.5 3.5 14V6z"/><path d="M2 12.5 18 7.5" stroke-dasharray="2 2"/>',
  pick: '<path d="M5 3l9.5 6.5-4.2 1 2.6 5-1.8.9-2.6-5L5 14.5z"/>',
  turn: '<path d="M15.5 10a5.5 5.5 0 1 1-2-4.2"/><path d="M14 2.6v3.4h-3.4"/>',
  more: '<circle cx="4.5" cy="10" r=".9" fill="currentColor"/><circle cx="10" cy="10" r=".9" fill="currentColor"/><circle cx="15.5" cy="10" r=".9" fill="currentColor"/>',
  gear: '<circle cx="10" cy="10" r="2.6"/><path d="M10 2.5v2.2M10 15.3v2.2M2.5 10h2.2M15.3 10h2.2M4.7 4.7l1.6 1.6M13.7 13.7l1.6 1.6M4.7 15.3l1.6-1.6M13.7 6.3l1.6-1.6"/>',
  tool: '<path d="M7.5 2.5h5v6h-5zM8 8.5V15l2 2.5 2-2.5V8.5"/><path d="M8 11.5l4-1.5M8 14l4-1.5"/>',
  machine: '<path d="M3 16.5h14M5 16.5V8h6v8.5M11 10.5h4.5v6M7 5v3M9 5v3"/>',
  help: '<circle cx="10" cy="10" r="7.5"/><path d="M8 8a2 2 0 1 1 3 1.7c-.7.4-1 .9-1 1.6M10 13.9v.1"/>',
  play: '<path d="M6.5 4.5 15 10l-8.5 5.5z" fill="currentColor"/>',
  stepf: '<path d="M5 4.5 12.5 10 5 15.5z" fill="currentColor"/><path d="M15 4.5v11"/>',
  stepb: '<path d="M15 4.5 7.5 10l7.5 5.5z" fill="currentColor"/><path d="M5 4.5v11"/>',
  grip: '<circle cx="7.5" cy="5" r=".9" fill="currentColor"/><circle cx="12.5" cy="5" r=".9" fill="currentColor"/><circle cx="7.5" cy="10" r=".9" fill="currentColor"/><circle cx="12.5" cy="10" r=".9" fill="currentColor"/><circle cx="7.5" cy="15" r=".9" fill="currentColor"/><circle cx="12.5" cy="15" r=".9" fill="currentColor"/>',
  check: '<path d="M4.5 10.5 8.5 14.5 15.5 6"/>',
  x: '<path d="M5.5 5.5l9 9M14.5 5.5l-9 9"/>',
  folder: '<path d="M2.5 5h5l1.5 2h8.5v8.5h-15z"/>',
  newdoc: '<path d="M5 2.5h6.5L15 6v11.5H5z"/><path d="M10 8.5v5M7.5 11h5"/>',
  book: '<path d="M10 5.5v11M10 5.5C8.5 4.3 6.5 4 3.5 4v11c3 0 5 .3 6.5 1.5M10 5.5C11.5 4.3 13.5 4 16.5 4v11c-3 0-5 .3-6.5 1.5"/>',
  helix: '<path d="M2.5 7h15v6h-15z"/><path d="M4.5 13 6.5 7M8 13l2-6M11.5 13l2-6M15 13l1.5-4.5"/>',
  rough: '<path d="M2.5 5h15M2.5 15h15"/><path d="M2.5 8h11M2.5 11.5h7" stroke-width="2"/>',
  rings: '<path d="M2.5 7h15v6h-15z"/><path d="M6 7v6M9.5 7v6M13 7v6"/>',
  face: '<path d="M3 4.5v11"/><path d="M6 6h11M6 10h11M6 14h11"/>',
  drop: '<path d="M10 3v9M6.5 8.5 10 12l3.5-3.5"/><path d="M3.5 13.5v3h13v-3"/>',
  keep: '<path d="M10 2.5 12 8l5.5.3-4.3 3.5 1.5 5.4L10 14l-4.7 3.2 1.5-5.4L2.5 8.3 8 8z"/>',
};
const I = (n, cls = '') => `<svg class="ico ${cls}" viewBox="0 0 20 20">${ICONS[n] || ''}</svg>`;

// Status marks: the shape carries the state, the colour repeats it (ui-specification 6, UI-11).
const M = (s) => ({
  ok: '<svg class="m" viewBox="0 0 12 12"><circle cx="6" cy="6" r="4.2" fill="var(--ok)"/></svg>',
  stale: '<svg class="m" viewBox="0 0 12 12"><path d="M6 1 11 6 6 11 1 6z" fill="var(--warn)"/></svg>',
  run: '<svg class="m" viewBox="0 0 12 12"><path d="M10.3 6A4.3 4.3 0 1 1 6 1.7" fill="none" stroke="var(--info)" stroke-width="1.8"/></svg>',
  err: '<svg class="m" viewBox="0 0 12 12"><path d="M6 1.2 11.3 10.6H.7z" fill="var(--err)"/></svg>',
  warn: '<svg class="m" viewBox="0 0 12 12"><path d="M6 1.8 10.6 10H1.4z" fill="none" stroke="var(--warn)" stroke-width="1.4" stroke-linejoin="round"/></svg>',
  off: '<svg class="m" viewBox="0 0 12 12"><circle cx="6" cy="6" r="4" fill="none" stroke="var(--text-3)" stroke-width="1.4"/></svg>',
  fin: '<svg class="m" viewBox="0 0 12 12"><circle cx="6" cy="6" r="4" fill="none" stroke="var(--info)" stroke-width="1.4"/><path d="M6 2a4 4 0 0 0 0 8z" fill="var(--info)"/></svg>',
  info: '<svg class="m" viewBox="0 0 12 12"><circle cx="6" cy="6" r="4.6" fill="none" stroke="var(--info)" stroke-width="1.3"/><path d="M6 5.4v3.2M6 3.4v.3" stroke="var(--info)" stroke-width="1.4" stroke-linecap="round"/></svg>',
  none: '<svg class="m" viewBox="0 0 12 12"></svg>',
}[s] || '');

const MARK = '<svg class="mark" viewBox="0 0 512 512"><g transform="translate(256 256) scale(.94) translate(-256 -256)" fill="currentColor" stroke="currentColor"><rect x="224" y="128" width="64" height="40" rx="8"/><rect x="224" y="128" width="64" height="40" rx="8" transform="rotate(120 256 256)"/><rect x="224" y="128" width="64" height="40" rx="8" transform="rotate(240 256 256)"/><circle cx="256" cy="256" r="64"/><path d="M239.3 64.7A192 192 0 1 1 66.9 222.7" fill="none" stroke-width="64" stroke-linecap="round"/><polygon points="85.3,118.3 -0.9,214.8 133.4,238.4" stroke-width="10" stroke-linejoin="round"/></g></svg>';

const WS = [['model', 'Model'], ['setup', 'Setup'], ['ops', 'Operations'], ['sim', 'Simulate']];

function topBar({ ws, states = {}, project = 'baluster', saved = 'Edited, not saved', out = 'Not written', narrow = false, noproject = false }) {
  const tabs = WS.map(([k, name], i) => {
    const st = states[k] || 'none';
    const cls = k === ws ? 'on' : (st === 'na' ? 'off' : '');
    return `<div class="tab ${cls}"><span class="n">${i + 1}</span>${I(k)}<span>${name}</span><span class="st">${st === 'na' ? '' : M(st)}</span></div>`;
  }).join('');
  return `<div class="top">${MARK}
    <div class="menus">${narrow ? '<span>Menu</span>' : ['File', 'Edit', 'View', 'Project', 'Tools', 'Help'].map(m => `<span>${m}</span>`).join('')}</div>
    ${noproject ? '' : `<div class="proj"><span class="sb">${project}</span><span class="dot" style="${saved === 'Saved' ? 'background:var(--ok)' : ''}"></span><span class="t2">${saved}</span></div>`}
    <div class="ws">${tabs}<div class="out">${I('out')}<div><b>G-code</b><small>${out}</small></div></div></div>
    <div class="tools-r">
      <div class="search" style="${narrow ? 'width:150px' : ''}">${I('search', 's')}<span class="grow ell">${narrow ? 'Search' : 'Search commands and settings'}</span><span class="kbd">Ctrl K</span></div>
      <span class="ib ${noproject ? 'dis' : ''}">${I('undo')}</span><span class="ib dis">${I('redo')}</span><span class="ib ${noproject ? 'dis' : ''}">${I('history')}</span>
    </div></div>`;
}

function strip(ws, extra = '') {
  const nar = new URLSearchParams(location.search).has('narrow');
  const L = t => nar ? '' : t;
  if (nar) extra = extra.replace(/<\/svg>[^<]+<\/span>/g, '</svg></span>');
  return `<div class="strip">
    <div class="g"><span class="tb on">${I('shaded')}${L('Shaded')}</span><span class="tb">${I('wire')}${L('Wire')}</span><span class="tb">${I('edges')}${L('Edges')}</span></div>
    <div class="g"><span class="tb on">${I('persp')}${L('Perspective')}</span><span class="tb">${I('ortho')}${L('Flat')}</span></div>
    <div class="g"><span class="tb">${I('cube')}${L('Views')}${I('down', 's')}</span><span class="tb">${I('fit')}${L('Fit')}</span></div>
    <div class="g"><span class="tb">${I('eye')}${L('Show')}${I('down', 's')}</span></div>
    <div class="right">${extra}<span class="tb">${I('measure')}${L('Measure')}</span><span class="tb">${I('section')}${L('Section')}</span><span class="tb">${I('turn')}${L('Turn to A')}</span></div>
  </div>`;
}

function bottomBar({ job = 'Ready', pct = null, next = '', counts = [0, 0], actions = '', units = 'mm' }) {
  return `<div class="bot">
    <div class="job">${pct === null ? `${M('ok')}<span>${job}</span>` : `${M('run')}<span>${job}</span><span class="prog"><i style="width:${pct}%"></i></span><span class="num">${pct} %</span>`}</div>
    <div class="next ell">${next}</div>
    <div class="right">
      <span class="cnt">${M('err')}<span class="num">${counts[0]}</span></span><span class="cnt">${M('warn')}<span class="num">${counts[1]}</span></span>
      <span class="vline"></span>
      <span class="seg"><span class="${units === 'mm' ? 'on' : ''}">mm</span><span class="${units === 'in' ? 'on' : ''}">in</span></span>
      <span class="vline"></span>
      <span>Verify G-code before running it</span>
      <span class="vline"></span>${actions}
    </div></div>`;
}

// ---- the part in the view: a turned baluster along X, held in a chuck (front view) ----
const PROFILE = [[0, 9], [.05, 9], [.09, 6.2], [.15, 5.2], [.22, 6.5], [.32, 9.6], [.44, 11], [.56, 9.2], [.66, 5.6], [.74, 4.2], [.8, 4.4], [.85, 7.2], [.91, 7.6], [.96, 5.6], [1, 5]];
function rAt(t) {
  t = Math.max(0, Math.min(1, t));
  for (let i = 1; i < PROFILE.length; i++) {
    const [t0, r0] = PROFILE[i - 1], [t1, r1] = PROFILE[i];
    if (t <= t1) { const u = (t - t0) / (t1 - t0), s = (1 - Math.cos(u * Math.PI)) / 2; return r0 + (r1 - r0) * s; }
  }
  return 5;
}
/* opts: path 'helix'|'rough'|'sketch'|null, cut (0..1 of the path shown as cut), dims (Setup's chain),
   rule (X scale), tool (0..1 position), held, tabs, zero ('machine'|'free') */
function scene(o = {}) {
  const W = 1240, H = 760, s = 9.6, cy = o.cy || 350;
  const jaw = 356, out = 72, x1 = jaw + out * s, partL = 61, gap = 10, px0 = jaw + gap * s, px1 = px0 + partL * s;
  const stockR = 12 * s, head = jaw - 26 * s;
  const up = [], dn = [];
  for (let i = 0; i <= 120; i++) { const t = i / 120, x = px0 + t * partL * s, r = rAt(t) * s; up.push(`${x.toFixed(1)},${(cy - r).toFixed(1)}`); dn.push(`${x.toFixed(1)},${(cy + r).toFixed(1)}`); }
  const part = `M${up.join(' L')} L${dn.reverse().join(' L')} Z`;
  let g = `<defs>
    <linearGradient id="sh" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8d95a1"/><stop offset=".28" stop-color="#d5dae1"/><stop offset=".55" stop-color="#b3bbc6"/><stop offset="1" stop-color="#5c6470"/></linearGradient>
    <linearGradient id="mt" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a5058"/><stop offset=".3" stop-color="#6a717b"/><stop offset="1" stop-color="#30353c"/></linearGradient>
    <pattern id="hx" width="7" height="7" patternUnits="userSpaceOnUse"><path d="M0 7 7 0M0 0l7 7" stroke="#9d8df1" stroke-width="1"/></pattern>
    <pattern id="uh" width="9" height="9" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="9" height="9" fill="rgba(12,14,18,.10)"/><path d="M0 4.5H9" stroke="#fff" stroke-width="3.6"/><path d="M0 4.5H9" stroke="#0c0e12" stroke-width="1.6"/></pattern>
    <pattern id="av" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)"><path d="M0 3.5H7" stroke="#ff7b72" stroke-width="1.5"/></pattern>
    <clipPath id="pc"><path d="${part}"/></clipPath></defs>`;
  // headstock and chuck
  if (!o.bare) g += `<rect x="${head - 150}" y="${cy - 190}" width="150" height="380" fill="url(#mt)" stroke="#7d8591" opacity=".55"/>`;
  if (!o.bare) g += `<rect x="${head}" y="${cy - 165}" width="${jaw - head - 78}" height="330" fill="url(#mt)" stroke="#7d8591" opacity=".8"/>`;
  if (!o.bare) g += `<rect x="${jaw - 78}" y="${cy - stockR - 62}" width="78" height="60" fill="url(#mt)" stroke="#8b93a0"/><rect x="${jaw - 78}" y="${cy + stockR + 2}" width="78" height="60" fill="url(#mt)" stroke="#8b93a0"/>`;
  // stock outline (dashed) and held region (cross-hatched)
  if (!o.bare) g += `<rect x="${jaw - 78}" y="${cy - stockR}" width="${x1 - jaw + 78}" height="${stockR * 2}" fill="rgba(127,180,234,.05)" stroke="#7fb4ea" stroke-dasharray="7 5"/>`;
  if (o.held !== false && !o.bare) g += `<rect x="${jaw - 78}" y="${cy - stockR}" width="78" height="${stockR * 2}" fill="url(#hx)" opacity=".7" stroke="#9d8df1" stroke-width="1.5"/>`;
  // part
  g += `<path d="${part}" fill="url(#sh)" stroke="#e1e5ea" stroke-width="1"/>`;
  if (o.tabs) g += `<rect x="${px0 - gap * s}" y="${cy - 30}" width="${gap * s}" height="60" fill="#d8b98a" stroke="#15171a" stroke-width="1.5"/><rect x="${px1}" y="${cy - 22}" width="${x1 - px1}" height="44" fill="#d8b98a" stroke="#15171a" stroke-width="1.5"/>`;
  // toolpath
  if (o.path) {
    const n = o.path === 'rough' ? 40 : 112, cutTo = o.cut === undefined ? 1 : o.cut;
    let cutD = '', restD = '';
    for (let i = 0; i < n; i++) {
      const t = i / n, x = px0 + t * partL * s, dx = partL * s / n;
      if (o.spans && !o.spans.some(([a, b]) => t >= a && t <= b)) continue;
      const r0 = (o.path === 'rough' ? Math.max(rAt(t) + 1.2, 6) : rAt(t)) * s + 1.5, r1 = (o.path === 'rough' ? Math.max(rAt(t + 1 / n) + 1.2, 6) : rAt(t + 1 / n)) * s + 1.5;
      const seg = `M${x.toFixed(1)} ${(cy - r0).toFixed(1)} C${(x + dx * .9).toFixed(1)} ${(cy - r0 * .4).toFixed(1)} ${(x + dx * .1).toFixed(1)} ${(cy + r1 * .4).toFixed(1)} ${(x + dx).toFixed(1)} ${(cy + r1).toFixed(1)}`;
      if (t <= cutTo) cutD += seg; else restD += seg;
    }
    const dash = o.path === 'sketch' ? 'stroke-dasharray="5 4"' : '';
    g += `<path d="${cutD}" fill="none" stroke="#ffb454" stroke-width="1.15" ${dash} opacity="${o.path === 'sketch' ? .7 : .95}"/>`;
    if (restD) g += `<path d="${restD}" fill="none" stroke="#ffb454" stroke-width="1" opacity=".28"/>`;
    // entry, link and rapid
    if (!o.spans) g += `<path d="M${px1 + 6} ${cy - 5 * s} v${-9 * s}" stroke="#e8b6ff" stroke-width="1.4" fill="none"/><path d="M${px1 + 6} ${cy - 14 * s} H${px0 + 80} " stroke="#9aa6b5" stroke-width="1.2" stroke-dasharray="2 5" fill="none"/>`;
  }
  // marks on the surface: avoid (red single hatch) and unreachable areas (black lines in a white casing, numbered)
  const band = ([a, b]) => `x="${(px0 + a * partL * s).toFixed(1)}" y="${cy - 130}" width="${((b - a) * partL * s).toFixed(1)}" height="260"`;
  if (o.avoid) g += `<rect ${band(o.avoid)} fill="rgba(255,123,114,.10)" clip-path="url(#pc)"/><rect ${band(o.avoid)} fill="url(#av)" clip-path="url(#pc)"/>`;
  (o.unreached || []).forEach((u) => { g += `<rect ${band(u)} fill="url(#uh)" clip-path="url(#pc)"/>`; });
  // rotary axis (chain line) and A+ arc
  g += `<path d="M${head - 190} ${cy} H${x1 + 150}" stroke="#35d0e0" stroke-width="1.2" stroke-dasharray="18 5 3 5" fill="none"/>`;
  g += `<path d="M${x1 + 96} ${cy - 46} a16 46 0 0 1 0 92" fill="none" stroke="#35d0e0" stroke-width="1.3"/><path d="M${x1 + 96} ${cy + 46} l9 -3 l-3 -9" fill="none" stroke="#35d0e0" stroke-width="1.3"/><text x="${x1 + 118}" y="${cy - 30}" fill="#35d0e0" font-size="13" font-family="IBM Plex Mono">A+</text>`;
  // program zero: the datum mark and the work axes
  const zx = o.zero === 'free' ? x1 : o.bare ? px0 : head;
  g += `<g transform="translate(${zx} ${cy})"><circle r="7" fill="none" stroke="#fff" stroke-width="1.3"/><path d="M-11 0h22M0 -11v22" stroke="#fff" stroke-width="1.1"/><path d="M0 0h46" stroke="#ff7b72" stroke-width="2"/><path d="M0 0v-46" stroke="#6fb2ff" stroke-width="2"/><text x="50" y="-6" fill="#ff7b72" font-size="13" font-family="IBM Plex Mono">X</text><text x="6" y="-50" fill="#6fb2ff" font-size="13" font-family="IBM Plex Mono">Z</text></g>`;
  if (o.zeroLabel) g += `<text x="${zx + 10}" y="${cy + 26}" fill="#fff" font-size="12.5" font-family="IBM Plex Sans" font-weight="600">${o.zeroLabel}</text>`;
  // tool
  if (o.tool !== undefined) {
    const tx = px0 + o.tool * partL * s, ty = cy - rAt(o.tool) * s - 1;
    g += `<rect x="${tx - 16}" y="${ty - 190}" width="32" height="96" fill="#6a717b" stroke="#9aa6b5"/><rect x="${tx - 7}" y="${ty - 94}" width="14" height="86" fill="#aeb6c2" stroke="#d3d9e0"/><path d="M${tx - 7} ${ty - 8} a7 8 0 0 0 14 0z" fill="#e8b6ff" stroke="#e8b6ff"/>`;
  }
  if (o.a0) g += `<path d="M${x1 + 44} ${cy} v-58" stroke="#35d0e0" stroke-width="1.2"/><text x="${x1 + 50}" y="${cy - 48}" fill="#35d0e0" font-size="13" font-family="IBM Plex Mono">A0</text>`;
  if (o.tool !== undefined && o.toolLabel) { const tx = px0 + o.tool * partL * s, ty = cy - rAt(o.tool) * s - 1; g += `<text x="${tx + 24}" y="${ty - 150}" fill="#e4e7eb" font-size="12.5" font-family="IBM Plex Sans Condensed">${o.toolLabel}</text>`; }
  // numbered markers: one per area, in the order of its warning (a dark badge with a white ring)
  (o.unreached || []).forEach(([a, b], i) => {
    const t = (a + b) / 2, mx = px0 + t * partL * s, my = cy - rAt(t) * s * .45;
    if (o.pulse === i + 1) g += `<circle cx="${mx}" cy="${my}" r="19" fill="none" stroke="#fff" stroke-width="1.5" opacity=".55"/><circle cx="${mx}" cy="${my}" r="27" fill="none" stroke="#fff" stroke-width="1" opacity=".25"/>`;
    g += `<circle cx="${mx}" cy="${my}" r="9" fill="#0c0e12" stroke="#fff" stroke-width="2"/><text x="${mx}" y="${my + 4}" text-anchor="middle" fill="#fff" font-size="11.5" font-weight="600" font-family="IBM Plex Mono">${i + 1}</text>`;
  });
  // the X scale: a rule along the axis, zero at the program zero
  if (o.rule !== false) {
    const ry = cy + 232; let t = `<path d="M${head} ${ry} H${x1 + 40}" stroke="#8e98a6" stroke-width="1"/>`;
    for (let mm = 0; mm <= 102; mm++) { const x = head + mm * s, h = mm % 10 === 0 ? 11 : mm % 5 === 0 ? 7 : 4; t += `<path d="M${x.toFixed(1)} ${ry} v${-h}" stroke="#8e98a6" stroke-width="${mm % 10 === 0 ? 1.1 : .8}"/>`; if (mm % 10 === 0) t += `<text x="${x.toFixed(1)}" y="${ry + 15}" text-anchor="middle" fill="#8e98a6" font-size="11" font-family="IBM Plex Mono">${mm}</text>`; }
    g += t + `<text x="${x1 + 52}" y="${ry + 4}" fill="#8e98a6" font-size="11" font-family="IBM Plex Mono">mm from X0</text>`;
  }
  // Setup's chain of sizes and gaps, drawn as dimensions
  if (o.dims) {
    const dy = cy + 172; const dim = (a, b, label, hot) => { const c = hot ? '#93b3ff' : '#e4e7eb'; return `<g stroke="${c}" fill="${c}" stroke-width="1"><path d="M${a} ${dy - 34} V${dy + 7}M${b} ${dy - 34} V${dy + 7}" opacity=".6"/><path d="M${a} ${dy} H${b}"/><path d="M${a} ${dy} l7 -3 v6z M${b} ${dy} l-7 -3 v6z"/><rect x="${(a + b) / 2 - label.length * 4.2 - 7}" y="${dy - 11}" width="${label.length * 8.4 + 14}" height="22" fill="${hot ? '#1f2d4f' : '#1f2227'}" stroke="${hot ? '#93b3ff' : 'none'}"/><text x="${(a + b) / 2}" y="${dy + 4.5}" text-anchor="middle" stroke="none" font-size="13" font-family="IBM Plex Mono">${label}</text></g>`; };
    g += dim(head, jaw, '26.0') + dim(jaw, x1, '72.0 sticks out', true);
    const dy2 = dy; g += `<g transform="translate(0 -${172 + stockR + 44})">${''}</g>`;
    g += `<g stroke="#e4e7eb" fill="#e4e7eb" stroke-width="1" font-family="IBM Plex Mono" font-size="12"><path d="M${jaw} ${cy - stockR - 78} V${cy - stockR - 100}M${px0} ${cy - 96} V${cy - stockR - 100}M${px1} ${cy - 60} V${cy - stockR - 100}M${x1} ${cy - stockR - 8} V${cy - stockR - 100}" opacity=".5"/><path d="M${jaw} ${cy - stockR - 92} H${x1}"/><text x="${(jaw + px0) / 2}" y="${cy - stockR - 99}" text-anchor="middle" stroke="none">10.0</text><text x="${(px0 + px1) / 2}" y="${cy - stockR - 99}" text-anchor="middle" stroke="none">part 61.0</text><text x="${x1 + 8}" y="${cy - stockR - 88}" stroke="none">1.0</text></g>`;
    g += `<text x="${head - 8}" y="${cy - 200}" text-anchor="end" fill="#aab2be" font-size="12.5" font-family="IBM Plex Sans">Headstock</text><text x="${head + 10}" y="${cy - 174}" fill="#aab2be" font-size="12.5" font-family="IBM Plex Sans">Chuck · supplied 3-jaw</text><text x="${x1 - 4}" y="${cy + stockR + 20}" text-anchor="end" fill="#7fb4ea" font-size="12.5" font-family="IBM Plex Sans">Stock · Ø24 hardwood</text>`;
  }
  return `<svg class="scene" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid meet">${g}</svg>`;
}

const cubeSvg = '<svg width="58" height="58" viewBox="0 0 58 58" fill="none" stroke="#aab2be" stroke-width="1.1"><path d="M29 5 51 17v24L29 53 7 41V17z" fill="rgba(255,255,255,.04)"/><path d="M7 17 29 29l22-12M29 29v24"/><text x="16" y="38" font-size="7.5" fill="#aab2be" stroke="none" font-family="IBM Plex Sans Condensed" transform="skewY(28) translate(0 -9)">FRONT</text><text x="34" y="54" font-size="7.5" fill="#aab2be" stroke="none" font-family="IBM Plex Sans Condensed" transform="skewY(-28) translate(0 17)">RIGHT</text></svg>';
const dro = (x, y, z, a, cap) => `<div class="ov dro"><table><tr><td style="color:#ff7b72">X</td><td>${x}</td><td>mm</td></tr><tr><td style="color:#6fd3a8">Y</td><td>${y}</td><td>mm</td></tr><tr><td style="color:#6fb2ff">Z</td><td>${z}</td><td>mm</td></tr><tr><td style="color:#35d0e0">A</td><td>${a}</td><td>deg</td></tr></table><div class="cap">${cap}</div></div>`;
const SW = {
  held: '<i class="sw" style="border:1px solid #9d8df1;background:repeating-linear-gradient(45deg,#9d8df1 0 1px,transparent 1px 4px),repeating-linear-gradient(-45deg,#9d8df1 0 1px,transparent 1px 4px)"></i>',
  tab: '<i class="sw" style="border:1.5px solid #15171a;background:#d8b98a"></i>',
  avoid: '<i class="sw" style="border:1px solid #ff7b72;background:repeating-linear-gradient(-45deg,#ff7b72 0 1.3px,transparent 1.3px 5px)"></i>',
  sel: '<i class="sw" style="border:1px solid #3d8bff;background:rgba(61,139,255,.4)"></i>',
  unreach: '<i class="sw" style="border:1px solid #8e98a6;background:repeating-linear-gradient(45deg,transparent 0 3px,#fff 3px 4px,#0c0e12 4px 6px,#fff 6px 7px,transparent 7px 9px),#b7bfca"></i>',
  clear: '<i style="border-color:#4cc38a;border-top-style:dashed;border-top-width:1.5px"></i>',
  limit: '<i class="sw" style="border:1px solid #ff7b72;background:repeating-linear-gradient(45deg,#ff7b72 0 1.3px,transparent 1.3px 5px)"></i>',
};
const tk = (on = true) => `<b class="tk">${on ? '<svg viewBox="0 0 10 10"><path d="M2 5.2 4.2 7.4 8 2.8" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>' : ''}</b>`;
/* the legend in the view: kinds of move are tick boxes that show or hide them (decision 0693); roles follow, each drawn as it is drawn in the view */
const viewKey = ({ off = [], rows = [[SW.held, 'Held region']] } = {}) => `<div class="ov key">${[['Cut', '#ffb454', ''], ['Link', '#6fd3a8', 'border-top-width:1px'], ['Rapid', '#9aa6b5', 'border-top-style:dotted'], ['Entry and exit', '#e8b6ff', '']].map(([n, c, st]) => `<div class="${off.includes(n) ? 'offk' : ''}">${tk(!off.includes(n))}<i style="border-color:${c};${st}"></i>${n}</div>`).join('')}${rows.length ? '<div class="ksep"></div>' : ''}${rows.map(([sw, n]) => `<div><b class="tk none"></b>${sw}${n}</div>`).join('')}</div>`;
const pathKey = viewKey();
const axesGadget = '<svg class="gadget" width="56" height="56" viewBox="0 0 56 56" fill="none" font-family="IBM Plex Mono" font-size="11"><path d="M16 38 46 44" stroke="#ff7b72" stroke-width="1.8"/><path d="M16 38 36 24" stroke="#6fd3a8" stroke-width="1.8"/><path d="M16 38V8" stroke="#6fb2ff" stroke-width="1.8"/><text x="48" y="50" fill="#ff7b72">X</text><text x="39" y="23" fill="#6fd3a8">Y</text><text x="8" y="9" fill="#6fb2ff">Z</text></svg>';
const viewCube = (cap = 'Part') => `<div class="ov cube">${cubeSvg}</div><div class="ov cubecap">${cap}</div>`;

// a card: number, question, one-line answer; open cards take a body
function card(no, q, a, { open = false, mark = '', body = '' } = {}) {
  return `<div class="card ${open ? 'open' : ''}"><div class="q"><span class="no ${typeof no === 'number' ? '' : 'ic'}">${no}</span><div><div class="qt row">${q}${mark ? M(mark) : ''}</div>${open ? '' : `<div class="a">${a}</div>`}</div><span class="chev">${I(open ? 'down' : 'right', 's')}</span></div>${open ? `<div class="body">${body}</div>` : ''}</div>`;
}
const field = (label, val, unit, { src = '', dot = false, cls = '', hint = '' } = {}) => `<div class="fr"><label>${dot ? '<span class="dot"></span>' : ''}${label}</label><div class="in ${cls}"><span class="ell">${val}</span>${src ? `<span class="src">${src}</span>` : ''}${unit ? `<span class="u">${unit}</span>` : ''}</div>${hint ? `<div class="hint ${hint[0] === '!' ? 'warn' : ''}">${hint.replace(/^!/, '')}</div>` : ''}</div>`;
const pickf = (label, val, o = {}) => field(label, val, '', { ...o, cls: 'txt ' + (o.cls || '') }).replace('</span></div>', `</span><span class="u">${I('down', 's')}</span></div>`);
const choice = (label, opts, on, dot = false) => `<div class="fr"><label>${dot ? '<span class="dot"></span>' : ''}${label}</label><div><span class="seg">${opts.map((o, i) => `<span class="${i === on ? 'on' : ''}">${o}</span>`).join('')}</span></div></div>`;

function mount(html, cls = '') { document.body.className = cls; document.body.innerHTML = html; }
