// SPDX-License-Identifier: AGPL-3.0-or-later
// Pieces shared by several wireframes: the project panel in each workspace's focus, and the inspectors.

const grpClosed = (name, ans, mark = 'ok') => `<div class="grp closed"><div class="gh">${I('right', 's')}<div class="grow"><div class="row"><span class="nm">${name}</span></div><div class="ans">${ans}</div></div>${M(mark)}</div></div>`;
const MODEL_ANS = 'baluster.stl · 61.0 long, Ø22.0 · no mesh problems';
const SETUP_ANS = 'Makera Z1 · Ø24 hardwood, 72 sticks out · zero on the machine’s 4th-axis zero';
const OPS_ANS = '3 operations · 31 min programmed · 1 tool change';

function opRow(n, name, l2, tm, mark, glyph, sel = false, on = true) {
  return `<div class="op ${sel ? 'sel' : ''}"><span class="grip">${I('grip', 's')}</span><span class="cb">${on ? I('check', 's') : ''}</span><span class="glyph">${I(glyph, 's')}</span><span class="ell ${sel ? 'sb' : ''}">${n} ${name}</span><span class="tm">${tm}</span>${M(mark)}<span class="l2 ell">${l2}</span></div>`;
}
function opsGroup(sel = 2, marks = ['ok', 'stale', 'ok']) {
  return `<div class="grp"><div class="gh">${I('down', 's')}<span class="nm">Operations</span><span class="cnt" style="white-space:nowrap">3 · 31 min</span><span class="grow"></span><span class="ib">${I('eye')}</span><span class="btn sm">${I('plus', 's')}Add</span></div>
    <div class="sep">T104 · flat end 3.175</div>
    ${opRow(1, 'Rough', 'Rotary roughing · 1.6 deep, leaves 0.30', '14 min', marks[0], 'rough', sel === 1)}
    <div class="sep">tool change · T204 · ball end 3.175</div>
    ${opRow(2, 'Finish', 'Helical finishing · passes 0.45 apart', '12 min', marks[1], 'helix', sel === 2)}
    ${opRow(3, 'Face the free end', 'End facing · to the axis', '5 min', marks[2], 'face', sel === 3)}
    <div class="tr" style="margin-top:4px"><span class="t2 sb" style="font-size:12px">Selections</span><span class="cnt t3 num" style="font-size:11px">2</span><span class="grow"></span><span class="ib">${I('plus')}</span></div>
    <div class="tr sub" style="padding-left:var(--pad)"><span style="width:12px;height:12px;background:#e0a23a;border:1px solid #15171a"></span>Beads<span class="chip" style="margin-left:auto">214 tri</span></div>
    <div class="tr sub" style="padding-left:var(--pad)"><span style="width:12px;height:12px;background:#5cc8b8;border:1px solid #15171a"></span>Keep clear of the tenon<span class="chip" style="margin-left:auto">38 tri</span></div>
  </div>`;
}
const legend = (marks) => `<div class="legend">${marks.map(([m, t]) => `<span>${M(m)}${t}</span>`).join('')}<span class="grow"></span><span class="lnk">All marks</span></div>`;
const leftPanel = (body, tabs = ['Project', 'Guide']) => `<div class="panel"><div class="ph"><div class="tabs">${tabs.map((t, i) => `<span class="${i === 0 ? 'on' : ''}">${t}</span>`).join('')}</div><span class="grow"></span><span class="ib">${I('left2')}</span></div>${body}</div>`;

function opInspector({ open = 3, all = false } = {}) {
  const passes = `${choice('The part', ['Turns', 'Held at angles'], 0)}${choice('Shape', ['Spiral', 'Rings'], 0)}
    ${field('Stepover', '0.450', 'mm', { dot: true, cls: 'focus', hint: '14 % of the tool · the tool’s data gives 0.454' })}
    ${pickf('Direction', 'Towards the chuck')}
    <div class="more">+ 4 more settings <small>start angle, ring steps, limit tool load…</small></div>
    <div class="help"><div class="pic"><svg viewBox="0 0 96 56" width="96" height="56"><rect x="8" y="20" width="80" height="16" fill="none" stroke="var(--text-3)"/><path d="M20 20 28 36M36 20l8 16M52 20l8 16M68 20l8 16" stroke="var(--r-cut)" stroke-width="1.3"/><path d="M36 44h16M36 41v6M52 41v6" stroke="var(--text)" stroke-width="1"/></svg></div><p><b>Stepover</b>The distance between one pass and the next, along the part. Smaller is smoother and takes longer.</p></div>`;
  return `<div class="panel"><div class="ph"><h2>Operation</h2><span class="grow"></span><span class="ib">${I('right2')}</span></div><div class="scroll"><div class="ins">
    <div class="idrow"><span class="glyph">${I('helix', 's')}</span><span class="name">2 Finish</span><span class="ib">${I('more')}</span></div>
    <div class="kind"><span>Helical finishing</span><span class="lnk">Change…</span><span class="lnk">About this strategy</span></div>
    <div class="outcome warn">${M('stale')}<span><b class="sb">Stale</b> · stepover changed</span><span class="btn sm">Generate</span>
      <div class="figs"><span>Last run:</span><span><b>12 min</b></span><span><b>18,507</b> moves</span><span><b>1</b> A unwind</span></div></div>
    <div class="row"><span class="seg"><span class="${all ? '' : 'on'}">Basic</span><span class="${all ? 'on' : ''}">All</span></span><span class="find">${I('search', 's')}Search this operation’s settings</span></div>
    ${card(1, 'Where to cut', 'Whole part · stops 0.5 mm from the held end · keeps clear of 1 set', { open: open === 1 })}
    ${card(2, 'Tool and cutting data', 'T204 ball end 3.175 · hardwood · 12,000 rpm · 500 mm/min', { open: open === 2 })}
    ${card(3, 'Passes', 'Turning · spiral · passes 0.45 mm apart', { open: open === 3, body: passes })}
    ${card(4, 'Finish and accuracy', 'Cuts to size · within 0.01 mm', { open: open === 4 })}
    ${card(5, 'Entry and moves between passes', 'Ramp in at 3° · retract to the safe cylinder', { open: open === 5 })}
    ${card(6, 'Limits and checks', 'Gouge check on · warnings accepted: 1', { open: open === 6 })}
  </div></div></div>`;
}
const trayRail = (tabs, on = -1) => `<div class="tray"><div class="th">${tabs.map((t, i) => `<span class="${i === on ? 'on' : ''}">${t}</span>`).join('')}<span class="right ib">${I(on < 0 ? 'up' : 'down')}</span></div>`;
