// Finds the parts of Steam's window by how they are built, not by their
// names, and gives the buttons at the bottom glass that bends the page.
(() => {
window.__sg?.stop();
const $ = (s, r = document) => r.querySelector(s);
// Marks of this round. What was marked before and is not any more, is cleaned.
let now = new Map(), before = new Map();
const add = (e, ...c) => { if (!e) return; if (!now.has(e)) now.set(e, new Set()); for (const n of c) { now.get(e).add(n); if (!e.classList.contains(n)) e.classList.add(n); } };
const only = (e, c, on) => { if (on) add(e, c); };

// ---- Glass. Formulas of rust-glass (MIT / Apache-2.0), its bar material.
const G = { bend: 32, edge: 20, ob: 4, oe: 4, disp: .16, blur: 1.4, lo: .03, hi: .66, sat: 1.3, rim: .9, rw: .9, glow: .16, ins: .05, dark: .22, base: .34 };
const made = new Map();
function defs() {
  let d = $('#sg-defs');
  if (!d) { document.body.insertAdjacentHTML('beforeend', '<svg id="sg-defs" width="0" height="0" style="position:absolute"></svg>'); d = $('#sg-defs'); made.clear(); }
  return d;
}
function glass(w, h) {
  const d0 = defs(), key = w + 'x' + h;
  if (made.has(key)) return made.get(key);
  if (made.size > 24) { const k = made.keys().next().value; $('#sg-' + k)?.remove(); made.delete(k); }
  const Q = 2, hf = Math.min(w, h) / 2, room = Math.min(hf * .98 / G.edge, 1), E = G.edge * room, OE = G.oe * room, B = G.bend * Math.max(room, .35), OB = G.ob * room;
  const bevel = x => { const u = 1 - Math.min(Math.max(x, 0), 1); return 1 - Math.sqrt(Math.max(1 - u * u, 0)); }, ga = x => Math.exp(-x * x);
  const ss = (a, b, x) => { x = Math.min(Math.max((x - a) / (b - a), 0), 1); return x * x * (3 - 2 * x); };
  const mk = () => { const c = document.createElement('canvas'); c.width = w * Q; c.height = h * Q; return c; };
  const A = mk(), F = mk(), a = A.getContext('2d'), f = F.getContext('2d'), ai = a.createImageData(w * Q, h * Q), fi = f.createImageData(w * Q, h * Q);
  for (let j = 0; j < h * Q; j++) for (let i = 0; i < w * Q; i++) {
    const px = (i + .5) / Q - w / 2, py = (j + .5) / Q - h / 2, qx = Math.max(Math.abs(px) - w / 2 + hf, 0), qy = Math.max(Math.abs(py) - h / 2 + hf, 0);
    const l = Math.max(Math.hypot(qx, qy), 1e-4), d = l - hf, nx = Math.sign(px) * qx / l, ny = Math.sign(py) * qy / l, z = Math.max(-d, 0), o = (j * w * Q + i) * 4;
    const s = (OB * bevel(z / Math.max(OE, .5)) - B * bevel(z / Math.max(E, .5))) / B;
    ai.data[o] = 127.5 + nx * s * 127.5; ai.data[o + 1] = 127.5 + ny * s * 127.5; ai.data[o + 2] = 128; ai.data[o + 3] = 255;
    const cov = ss(.72, -.72, d * Q); if (!cov) continue;
    let c = 0, al = 0; const over = (v, t) => { c = c * (1 - t) + v * t; al = al * (1 - t) + t; };
    const fc = -(nx * .5026 + ny * .8645), ne = Math.max(fc, 0), fa = Math.max(-fc, 0), q = 1 - ss(0, Math.max(Math.min(hf * .95, 34), 1), z);
    over(0, G.ins * q * q * ne); over(1, G.glow * q * q * fa); over(0, .5 * G.dark * ga(Math.max(z - .18, 0) / .5) * (1 - .92 * ss(.1, .8, fa)));
    const pf = .55 * ga((z - G.rw * .55) / (G.rw * .68)) + .225 * Math.exp(-z / (G.rw * 3.2)), halo = Math.exp(-z / 2) * .384 * ss(0, .5, fa);
    const dir = (1 - .9 * G.dark) * ne ** 1.6 + fa ** 1.2, k = G.base + (1 - G.base) * Math.min(dir, 1);
    over(.93, Math.min(G.rim * (k * pf + dir * halo), 1));
    fi.data[o] = fi.data[o + 1] = fi.data[o + 2] = 255 * c / al; fi.data[o + 3] = 255 * al * cov;
  }
  a.putImageData(ai, 0, 0); f.putImageData(fi, 0, 0);
  // Two bends and one colour step: with a third bend, three of these on a page
  // no longer keep up with a fast screen. Green lies between red and blue.
  const bend = (n, s, v) => `<feDisplacementMap in="b" in2="m" scale="${2 * B * s}" xChannelSelector="R" yChannelSelector="G" result="d${n}"/><feColorMatrix in="d${n}" values="${v}" result="c${n}"/>`;
  const L = [.213, .715, .072], colour = [0, 1, 2].map(r => L.map((l, c) => (G.hi - G.lo) * (l * (1 - G.sat) + (r === c ? G.sat : 0))).join(' ') + ` 0 ${G.lo}`).join(' ') + ' 0 0 0 1 0';
  d0.insertAdjacentHTML('beforeend', `<filter id="sg-${key}" x="0" y="0" width="${w}" height="${h}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${A.toDataURL()}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="m"/><feGaussianBlur in="SourceGraphic" stdDeviation="${G.blur * .6}" result="b"/>${bend(1, 1 + G.disp, '1 0 0 0 0 0 .5 0 0 0 0 0 0 0 0 0 0 0 1 0')}${bend(2, 1 - G.disp, '0 0 0 0 0 0 .5 0 0 0 0 0 1 0 0 0 0 0 1 0')}<feComposite in="c1" in2="c2" operator="arithmetic" k2="1" k3="1"/><feColorMatrix values="${colour}"/></filter>`);
  const r = { filter: `url("#sg-${key}")`, face: `url(${F.toDataURL()})` };
  made.set(key, r);
  return r;
}
function dress(b) {
  const w = Math.round(b.offsetWidth), h = Math.round(b.offsetHeight), key = w + 'x' + h;
  if (!w || !h || b.__sg === key && made.has(key)) return;
  b.__sg = key;
  const g = glass(w, h);
  b.style.setProperty('backdrop-filter', g.filter);
  b.style.setProperty('background-image', g.face, 'important');
}
const undress = b => { if (b.__sg) { b.__sg = ''; b.style.removeProperty('backdrop-filter'); b.style.removeProperty('background-image'); } };
const sizes = new ResizeObserver(l => l.forEach(e => e.target.__sg && dress(e.target)));

// ---- The parts of the window.
function clearAll(e, wide, deep) {
  if (!e || deep < 0) return;
  add(e, 'sg-clear');
  for (const c of e.children) if (c.offsetWidth >= wide) {
    const o = getComputedStyle(c).overflowY;
    if ((o === 'auto' || o === 'scroll') && !c.closest('.ReactVirtualized__Grid')) add(c, 'sg-scroll');
    clearAll(c, wide, deep - 1);
  }
}
const greys = new Map();
function dull(e) {
  const key = [...e.classList].filter(c => !c.startsWith('sg-')).join() + '/' + e.parentElement.className.replace(/ ?sg-\S+/g, '') + '/' + e.parentElement.parentElement?.className.replace(/ ?sg-\S+/g, '');
  if (!greys.has(key)) {
    const had = e.classList.contains('sg-text'); if (had) e.classList.remove('sg-text');
    const [r, g, b, a = 1] = getComputedStyle(e).color.match(/[\d.]+/g).map(Number), hi = Math.max(r, g, b), lo = Math.min(r, g, b);
    greys.set(key, (hi - lo) < 45 && hi > 70 && (hi < 215 || a < .8));
    if (had) e.classList.add('sg-text');
  }
  return greys.get(key);
}
function mark() {
  before = now; now = new Map();
  find();
  for (const [e, old] of before) for (const c of old) if (!now.get(e)?.has(c)) { e.classList.remove(c); if (c === 'sg-btn') undress(e); }
}
function find() {
  const root = $('#popup_target'), title = [...document.querySelectorAll('.TitleBar')].find(e => e.offsetWidth && e.offsetTop < 60);
  if (!root || !title) return;
  add(root, 'sg-root');
  only(root, 'sg-max', outerWidth >= screen.availWidth - 4 && outerHeight >= screen.availHeight - 4);
  // Top bar: the menus with the window buttons, and below them the tabs.
  let row1 = title;
  while (row1.parentElement.offsetHeight < 46 || row1.offsetWidth < innerWidth * .8) row1 = row1.parentElement;
  const top = row1.parentElement, row2 = row1.nextElementSibling;
  add(row1, 'sg-row1'); add(top, 'sg-top', 'sg-clear'); add(row1.firstElementChild, 'sg-menus');
  for (let e = top.parentElement; e && e !== document.body; e = e.parentElement) add(e, 'sg-clear');
  for (const e of row1.querySelectorAll('.tool-tip-source div')) if (e.offsetWidth > 40 && e.offsetWidth < 62 && e.offsetHeight > 18 && e.offsetHeight < 30) add(e, 'sg-chip');
  if (row2) {
    add(row2, 'sg-row2', 'sg-clear');
    const tabs = [...(row2.firstElementChild?.children ?? [])].filter(e => e.textContent.trim());
    const n = tabs.map(t => [...t.classList].filter(c => !c.startsWith('sg-')).length), most = Math.max(...n), one = n.filter(v => v === most).length === 1;
    tabs.forEach((t, i) => { add(t, 'sg-tab'); only(t, 'sg-on', one && n[i] === most); });
  }
  // Bottom bar.
  const wrap = top.parentElement.lastElementChild, foot = wrap.lastElementChild;
  if (!foot || wrap === top) return;
  const parts = [...foot.children].filter(e => !e.classList.contains('window_resize_grip'));
  add(foot, 'sg-foot'); add(wrap, 'sg-wrap');
  // Library: the list on the left, and the page right of it.
  const list = $('.ReactVirtualized__List');
  let side = list;
  const beside = e => { while ((e = e.nextElementSibling)) if (e.offsetWidth > innerWidth * .4) return e; };
  while (side && side !== root && !beside(side)) side = side.parentElement;
  const lib = !!side && side !== root && side.offsetWidth > 0;
  only(root, 'sg-lib', lib);
  if (lib) {
    const page = beside(side);
    add(side, 'sg-side'); add(page, 'sg-page'); add(list, 'sg-list');
    root.style.setProperty('--side', side.offsetWidth + 'px');
    for (let e = side.parentElement; e && e !== root; e = e.parentElement) { add(e, 'sg-clear'); for (const s of e.children) if (s.offsetHeight < 16 && !s.contains(foot)) add(s, 'sg-clear'); }
    for (const s of side.parentElement.children) if (s !== side && s !== page && s.offsetWidth < 16) add(s, 'sg-clear');
    clearAll(side, side.offsetWidth * .95, 3);
    clearAll(page, page.offsetWidth * .9, 8);
    const links = side.querySelectorAll('a');
    add(links[0], 'sg-home'); add(links[1], 'sg-grid');
    let box = side.querySelector('input');
    while (box && box.parentElement.offsetHeight < 200) box = box.parentElement;
    add(box, 'sg-find');
    add(box?.previousElementSibling?.firstElementChild?.firstElementChild, 'sg-drop');
    for (const i of page.querySelectorAll('img')) if (i.offsetWidth > 90 && i.offsetWidth < 480 && i.offsetHeight > 90) add(i.parentElement, 'sg-art');
  }
  // Steam's greys are made for a dark page. On glass they get lighter.
  for (const e of root.querySelectorAll(':is(.sg-side, .sg-page, .sg-row1) :is(div, span, label, button)')) if (e.firstChild && [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim()) && dull(e)) add(e, 'sg-text');
  parts.forEach((p, i) => {
    only(p, 'sg-first', i === 0); only(p, 'sg-last', i === parts.length - 1);
    // The middle is a wide strip with a button in it, or the running download.
    const mid = i > 0 && i < parts.length - 1, b = mid && p.children.length === 1 ? p.firstElementChild : p;
    add(b, 'sg-btn');
    if (lib) { dress(b); sizes.observe(b); } else undress(b);
  });
}
let due = 0;
const soon = () => { due ||= setTimeout(() => { due = 0; try { mark(); } catch (e) { console.warn('Steam Glass', e); } }, 120); };
const seen = new MutationObserver(soon);
seen.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
addEventListener('resize', soon);
// Steam builds its window in steps, and not every step is a change in the page.
const later = [500, 1500, 4000, 9000].map(t => setTimeout(soon, t));
window.__sg = { stop() { seen.disconnect(); sizes.disconnect(); clearTimeout(due); later.forEach(clearTimeout); removeEventListener('resize', soon); } };
mark();
})();
