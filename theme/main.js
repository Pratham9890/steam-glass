// Finds the parts of Steam's window by how they are built, not by their
// names, and gives the buttons at the bottom glass that bends the page.
(() => {
if (/(^|\.)(steampowered|steamcommunity)\.com$/.test(location.hostname)) return;
window.__sg?.stop();
const $ = (s, r = document) => r.querySelector(s);
// Marks of this round. What was marked before and is not any more, is cleaned.
let now = new Map(), before = new Map();
const add = (e, ...c) => { if (!e) return; if (!now.has(e)) now.set(e, new Set()); for (const n of c) { now.get(e).add(n); if (!e.classList.contains(n)) e.classList.add(n); } };
const only = (e, c, on) => { if (on) add(e, c); };

// ---- Glass. Formulas of rust-glass (MIT / Apache-2.0), its bar material.
const BAR = { bend: 32, edge: 20, ob: 4, oe: 4, disp: 0, blur: 6, lo: .03, hi: .66, sat: 1.3, rim: .9, rw: .9, glow: .16, ins: .05, dark: .22, base: .34 };
// Menus: the same clear glass, only thicker and blurred, as text lies on text.
const MENU = { ...BAR, round: 16, bend: 40, edge: 26, oe: 5, disp: .112, blur: 13, lo: 0, hi: .74, sat: 1.7, glow: .05, ins: 0 };
const ROOM = 48, made = new Map();
function defs() {
  let d = $('#sg-defs');
  if (!d) { document.body.insertAdjacentHTML('beforeend', '<svg id="sg-defs" width="0" height="0" style="position:absolute"></svg>'); d = $('#sg-defs'); made.clear(); }
  return d;
}
function edge(w, h, G) {
  const Q = 2, half = Math.min(w, h) / 2, hf = Math.min(G.round ?? half, half), room = Math.min(half * .98 / G.edge, 1), E = G.edge * room, OE = G.oe * room, B = G.bend * Math.max(room, .35), OB = G.ob * room;
  const bevel = x => { const u = 1 - Math.min(Math.max(x, 0), 1); return 1 - Math.sqrt(Math.max(1 - u * u, 0)); }, ga = x => Math.exp(-x * x);
  const ss = (a, b, x) => { x = Math.min(Math.max((x - a) / (b - a), 0), 1); return x * x * (3 - 2 * x); };
  const mk = () => { const c = document.createElement('canvas'); c.width = w * Q; c.height = h * Q; return c; };
  const A = mk(), F = mk(), a = A.getContext('2d'), f = F.getContext('2d'), ai = a.createImageData(w * Q, h * Q), fi = f.createImageData(w * Q, h * Q);
  for (let j = 0; j < h * Q; j++) for (let i = 0; i < w * Q; i++) {
    const px = (i + .5) / Q - w / 2, py = (j + .5) / Q - h / 2, ex = Math.abs(px) - w / 2 + hf, ey = Math.abs(py) - h / 2 + hf, qx = Math.max(ex, 0), qy = Math.max(ey, 0);
    const flat = ex <= 0 && ey <= 0, l = flat ? 1 : Math.hypot(qx, qy) || 1, d = flat ? Math.max(ex, ey) - hf : l - hf, nx = Math.sign(px) * (flat ? +(ex > ey) : qx / l), ny = Math.sign(py) * (flat ? +(ey >= ex) : qy / l), z = Math.max(-d, 0), o = (j * w * Q + i) * 4;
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
  return { A, F, B };
}
function lens(id, w, h, A, B, G) {
  // Two bends and one colour step: with a third bend, three of these on a page
  // no longer keep up with a fast screen. Green lies between red and blue.
  const bend = (n, s, v) => `<feDisplacementMap in="b" in2="m" scale="${2 * B * s}" xChannelSelector="R" yChannelSelector="G" result="d${n}"/><feColorMatrix in="d${n}" values="${v}" result="c${n}"/>`;
  const L = [.213, .715, .072], colour = [0, 1, 2].map(r => L.map((l, c) => (G.hi - G.lo) * (l * (1 - G.sat) + (r === c ? G.sat : 0))).join(' ') + ` 0 ${G.lo}`).join(' ') + ' 0 0 0 1 0';
  // Without a colour fringe one bend is enough, which is twice as fast. The long
  // bar needs that, as the page scrolls below it.
  const bends = G.disp ? `${bend(1, 1 + G.disp, '1 0 0 0 0 0 .5 0 0 0 0 0 0 0 0 0 0 0 1 0')}${bend(2, 1 - G.disp, '0 0 0 0 0 0 .5 0 0 0 0 0 1 0 0 0 0 0 1 0')}<feComposite in="c1" in2="c2" operator="arithmetic" k2="1" k3="1"/>` : `<feDisplacementMap in="b" in2="m" scale="${2 * B}" xChannelSelector="R" yChannelSelector="G"/>`;
  return `<filter id="${id}" x="0" y="0" width="${w}" height="${h}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${A.toDataURL()}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="m"/><feGaussianBlur in="SourceGraphic" stdDeviation="${G.blur * .6}" result="b"/>${bends}<feColorMatrix values="${colour}"/></filter>`;
}
// The edge of a menu is the same for all sizes: corners, and sides to stretch.
let tile = null;
const C = 42;
function stretch(t, w, h, Q) {
  const c = document.createElement('canvas'), x = c.getContext('2d'), W = c.width = w * Q, H = c.height = h * Q, k = C * Q;
  x.imageSmoothingEnabled = false;
  for (const [sx, sw, dx, dw] of [[0, k, 0, k], [k, 1, k, W - 2 * k], [k + Q, k, W - k, k]]) for (const [sy, sh, dy, dh] of [[0, k, 0, k], [k, 1, k, H - 2 * k], [k + Q, k, H - k, k]]) if (dw > 0 && dh > 0) x.drawImage(t, sx, sy, sw, sh, dx, dy, dw, dh);
  return c;
}
function glass(w, h, G) {
  const d0 = defs(), key = (G.round ? 'm' : 'b') + w + 'x' + h;
  if (made.has(key)) return made.get(key);
  if (made.size > 24) { const k = made.keys().next().value; $('#sg-' + k)?.remove(); made.delete(k); }
  const big = G.round && Math.min(w, h) >= 2 * C;
  let A, F, B;
  if (big) { tile ??= edge(2 * C + 1, 2 * C + 1, G); B = tile.B; A = stretch(tile.A, w, h, 2); F = stretch(tile.F, w, h, 2); }
  else ({ A, F, B } = edge(w, h, G));
  d0.insertAdjacentHTML('beforeend', lens('sg-' + key, w, h, A, B, G));
  if (G.round) {
    // A menu bends a copy of the page that is larger than itself by ROOM.
    const f = d0.lastElementChild, i = f.querySelector('feImage');
    f.setAttribute('width', w + 2 * ROOM); f.setAttribute('height', h + 2 * ROOM); i.setAttribute('x', ROOM); i.setAttribute('y', ROOM);
  }
  const r = { filter: `url("#sg-${key}")`, face: `url(${F.toDataURL()})` };
  made.set(key, r);
  return r;
}
function dress(b) {
  const w = Math.round(b.offsetWidth), h = Math.round(b.offsetHeight), key = 'b' + w + 'x' + h;
  if (!w || !h || b.__sg === key && made.has(key)) return;
  b.__sg = key;
  const g = glass(w, h, BAR);
  b.style.setProperty('background-image', g.face, 'important');
}
const undress = b => { if (b.__sg) { b.__sg = ''; b.style.removeProperty('background-image'); } };
const sizes = new ResizeObserver(l => l.forEach(e => e.target.classList.contains('sg-menu') ? lay() : e.target.__sg && dress(e.target)));

// ---- The page ends below the bar, and below the strip with the game's name. A
// blur on top would leave the sharp text visible in this clear window, and to
// blur the page itself takes ten times as long to draw. The engine bends and
// blurs the desktop there, so it is the same glass as a menu.
let under = null, underKey = '';
const shows = e => { const t = getComputedStyle(e); return t.position === 'absolute' && t.opacity > .4 && t.visibility !== 'hidden'; };
function beneath() {
  // The copy of the page in an open menu has the same names.
  const real = q => [...document.querySelectorAll(q)].find(e => !e.closest('.sg-back')), foot = real('.sg-lib .sg-foot'), page = real('.sg-page'), roll = page && [...page.querySelectorAll('.sg-scroll')].find(e => e.offsetWidth > page.offsetWidth * .8 && e.offsetHeight > 200);
  if (under !== roll) { under?.style.removeProperty('clip-path'); underKey = ''; }
  under = foot && roll;
  if (!under) return;
  const r = roll.getBoundingClientRect(), f = foot.getBoundingClientRect(), W = roll.offsetWidth, H = roll.offsetHeight;
  let top = 0;
  for (let e = roll; e && e !== page; e = e.parentElement) for (const c of e.parentElement.children) if (c !== e && c.offsetHeight > 24 && c.offsetHeight < 90 && c.offsetWidth > W * .8) {
    const b = c.getBoundingClientRect();
    if (b.y < r.y + 20 && b.bottom > r.y + 8 && shows(c)) top = Math.max(top, Math.round(b.bottom - r.y));
  }
  const x = f.x - r.x, y = f.y - r.y, w = f.width, h = f.height, R = h / 2, key = [W, H, x, y, w, h, top].join();
  if (key === underKey && under.style.clipPath) return;
  underKey = key;
  under.style.setProperty('clip-path', `path("M0 ${top}H${W}V${y + R}H${x + w}A${R} ${R} 0 0 0 ${x + w - R} ${y}H${x + R}A${R} ${R} 0 0 0 ${x} ${y + R}H0z")`);
}
let beneathDue = 0;
const beneathSoon = l => { if (!beneathDue && l.some(m => !under?.contains(m.target) && !m.target.closest?.('.sg-back'))) beneathDue = requestAnimationFrame(() => { beneathDue = 0; beneath(); }); };

// ---- Menus. Right-click menus, submenus and lists are boxes in the page that
// come and go, and get their glass before they are first painted.
// Without room below, Steam opens them upwards and places them by their bottom.
const OPENS = '[tabindex][style*="visibility"]:is([style*="top:"], [style*="bottom:"])';
function menus(n) {
  if (n.nodeType !== 1 || n.matches('.sg-back')) return;
  const at = new Set();
  if (n.matches(OPENS)) at.add(n);
  for (const i of [...(n.matches('.contextMenuItem') ? [n] : []), ...n.querySelectorAll('.contextMenuItem, ' + OPENS)]) at.add(i.closest('[tabindex][style*="visibility"]') ?? i);
  for (const m of at) if (!m.closest('.sg-back') && getComputedStyle(m).position === 'absolute') { m.classList.add('sg-menu'); sizes.observe(m); }
}
// This window is clear, so what is blurred on top of a text would still show
// the sharp text through it. So the page gets a hole where a menu is, and the
// menu bends a copy of that part. The engine does the same to the desktop.
// A panel inside the page (the library filters) is a menu too: then all around
// it gets the hole, and the copy leaves it out.
let laid = '', cut = [], again = 0;
const isOpen = m => m.offsetWidth && (m.classList.contains('sg-pop') ? getComputedStyle(m).pointerEvents !== 'none' : m.classList.contains('visible') && m.style.visibility !== 'hidden');
// Only what lies below the menu is copied. All else keeps its place, but empty.
function copy(e, but, area, moved) {
  const c = e.cloneNode(false);
  if (e.style?.clipPath) c.style.removeProperty('clip-path');
  if (e.scrollTop || e.scrollLeft) { c.__at = [e.scrollLeft, e.scrollTop]; moved.push(c); }
  if (e.tagName === 'DIV' && e.getElementsByTagName('*').length > 30) {
    const r = e.getBoundingClientRect();
    if (r.width && r.height && (r.right < area[0] || r.x > area[2] || r.bottom < area[1] || r.y > area[3])) {
      for (const [k, v] of [['width', e.offsetWidth + 'px'], ['height', e.offsetHeight + 'px'], ['min-width', 0], ['min-height', 0], ['box-sizing', 'border-box'], ['flex', 'none']]) c.style.setProperty(k, v, 'important');
      return c;
    }
  }
  for (const n of e.childNodes) if (n !== but) c.append(n.nodeType === 1 && !(n instanceof SVGElement) ? copy(n, but, area, moved) : n.cloneNode(true));
  return c;
}
// The engine may start later than Steam, so it is told again now and then.
let told = '';
const tell = () => { told && fetch('http://127.0.0.1:47811/', { method: 'POST', mode: 'no-cors', body: told }).catch(() => {}); };
const telling = setInterval(() => { untold && tellLook(); if (document.visibilityState === 'visible' && /\d$/.test(told)) tell(); }, 3000);
function lay(fresh) {
  const found = [...document.querySelectorAll('.sg-menu')].filter(m => !m.closest('.sg-back')), all = found.filter(isOpen);
  const at = all.map(m => { const r = m.getBoundingClientRect(); return [r.x, r.y, m.offsetWidth, m.offsetHeight]; }), bar = [...document.querySelectorAll('.sg-lib .sg-foot, .sg-entry')].find(e => !e.closest('.sg-back')), b = bar?.getBoundingClientRect();
  const spots = b?.width ? [[b.x, b.y, b.width, b.height, b.height / 2], ...at] : at, key = spots.join();
  if (key === laid && !fresh) return;
  laid = key;
  for (const e of cut) e.style.removeProperty('clip-path');
  cut = [];
  for (const m of found) if (!all.includes(m)) m.querySelector(':scope > .sg-back')?.remove();
  const k = devicePixelRatio;
  told = `menus ${document.title}\n` + spots.map(([x, y, w, h, R = MENU.round]) => [x * k, y * k, w * k, h * k, Math.min(R, w / 2, h / 2) * k].map(Math.round).join(' ')).join(' ');
  tell();
  if (!all.length) return;
  const pop = all.find(m => m.classList.contains('sg-pop')), over = all.find(m => m !== pop);
  let base = pop;
  for (let e = pop; e && e.id !== 'popup_target'; e = e.parentElement) if (e.offsetWidth > innerWidth * .9 && e.offsetHeight > innerHeight * .9) base = e;
  const page = over ? [...over.parentElement.children].filter(e => !e.matches('.sg-menu') && e.offsetWidth > 200 && e.offsetHeight > 20) : [base];
  all.forEach((m, i) => {
    const [x, y, w, h] = at[i], size = [x, y, w, h].join(), old = m.querySelector(':scope > .sg-back');
    if (old?.dataset.at === size && !(fresh && m === pop)) return;
    const g = glass(w, h, MENU), back = document.createElement('div'), lens = document.createElement('div'), face = document.createElement('div');
    back.className = 'sg-back'; back.dataset.at = size; back.inert = true;
    lens.style.cssText = `position:absolute;left:${-ROOM}px;top:${-ROOM}px;width:${w + 2 * ROOM}px;height:${h + 2 * ROOM}px;overflow:hidden;filter:${g.filter}`;
    face.style.cssText = `position:absolute;inset:0;background:${g.face} 0 0/100% 100% no-repeat`;
    const moved = [];
    for (const e of page) {
      const r = e.getBoundingClientRect(), box = document.createElement('div'), c = copy(e, m, [x - ROOM, y - ROOM, x + w + ROOM, y + h + ROOM], moved);
      box.style.cssText = `position:absolute;left:${ROOM - x + r.x}px;top:${ROOM - y + r.y}px;width:${r.width}px;height:${r.height}px;display:flex;flex-direction:column`;
      box.append(c); lens.append(box);
    }
    back.append(lens, face); old?.remove(); m.prepend(back);
    for (const e of moved) [e.scrollLeft, e.scrollTop] = e.__at;
  });
  const R = MENU.round, hole = ([x, y, w, h], r) => `M${x - r.x + R} ${y - r.y}h${w - 2 * R}a${R} ${R} 0 0 1 ${R} ${R}v${h - 2 * R}a${R} ${R} 0 0 1 ${-R} ${R}h${2 * R - w}a${R} ${R} 0 0 1 ${-R} ${-R}v${2 * R - h}a${R} ${R} 0 0 1 ${R} ${-R}z`;
  const pierce = e => {
    if (!e.offsetWidth || !e.offsetHeight) { if (pop && e.contains(pop)) for (const c of e.children) pierce(c); return; }
    if (pop && e !== pop && e.contains(pop)) { for (const c of e.children) pierce(c); return; }
    const r = e.getBoundingClientRect(), holes = at.filter((a, i) => all[i] !== e && a[0] < r.right && a[0] + a[2] > r.x && a[1] < r.bottom && a[1] + a[3] > r.y);
    if (!holes.length) return;
    // The page below the filters already ends at the bar. It keeps that, and
    // what is in it gets the hole.
    if (e === under) { for (const c of e.children) pierce(c); return; }
    cut.push(e);
    e.style.setProperty('clip-path', `path(evenodd, "M-99 -99h${r.width + 198}v${r.height + 198}h${-r.width - 198}z${holes.map(a => hole(a, r)).join('')}")`);
  };
  page.forEach(pierce);
}
// A filter changes the list behind its own panel.
function behind(l) {
  if (!document.querySelector('.sg-pop > .sg-back')) return;
  if (l.some(m => m.type === 'childList' && !m.target.closest?.('.sg-menu'))) { clearTimeout(again); again = setTimeout(() => lay(true), 250); }
}
// Steam opens its top menus in windows of their own, where the glass can not
// see the page below. In the library they can be drawn in the page like the
// others. Store pages lie above everything in this window, so not there.
// Steam keeps them made and hidden by their window. In the page they would all
// be seen, so there each is only made when it opens.
let inPage = null;
const hosts = window.__sgHosts ??= new Set();
function topMenus(on) {
  const el = $('#popup_target')?.firstElementChild, k = el && Object.keys(el).find(k => k.startsWith('__reactFiber'));
  if (!k || inPage === on && hosts.size) return;
  let f = el[k];
  while (f.return) f = f.return;
  for (const todo = [f]; todo.length;) {
    const x = todo.pop(), i = x.memoizedProps?.instance;
    if (i?.options?.bCreateHidden && i.m_ContextMenuManager) hosts.add(i);
    if (x.sibling) todo.push(x.sibling);
    if (x.child) todo.push(x.child);
  }
  if (!hosts.size) return;
  let m;
  for (const i of hosts) {
    m = i.m_ContextMenuManager;
    if (i.m_bVisible) i.Hide();
    m.m_setHiddenMenus.delete(i);
  }
  m.OnMenusChanged.Dispatch();
  for (const i of hosts) {
    i.options.bForcePopup = i.options.bRetainOnHide = !on;
    if (!on) m.m_setHiddenMenus.add(i);
  }
  if (!on) setTimeout(() => m.OnMenusChanged.Dispatch(), 50);
  inPage = on;
}
// In a window of its own a menu closes when that loses the focus.
const away = e => { if (inPage && !e.target.closest?.('.sg-menu, .sg-menus, .sg-tab, .sg-row1')) for (const i of hosts) if (i.m_bVisible) i.Hide(); };
addEventListener('mousedown', away, true);

// ---- How the glass looks. Kept here and told to the engine, which keeps it too.
const USUAL = { bend: 100, blur: 35, dark: 38, rim: 90, start: 1 };
const look = () => { try { return { ...USUAL, ...JSON.parse(localStorage.getItem('steam-glass')) }; } catch { return { ...USUAL }; } };
let untold = !!localStorage.getItem('steam-glass'), shots = 0;
function tellLook() {
  const l = look();
  untold = false;
  fetch('http://127.0.0.1:47811/', { method: 'POST', mode: 'no-cors', body: `glass ${l.bend} ${l.blur} ${l.dark} ${l.rim} ${l.start} ${shots}` }).catch(() => { untold = true; });
}
function button() {
  const row = [...document.querySelectorAll('.sg-row1')][0], next = row && [...row.querySelectorAll('.tool-tip-source')].find(e => e.offsetWidth);
  if (!row) return;
  let b = $('#sg-open');
  if (!b) {
    b = document.createElement('button'); b.id = 'sg-open'; b.title = 'Glass settings'; b.setAttribute('aria-label', 'Glass settings');
    b.innerHTML = '<svg width="18" height="18" viewBox="0 0 16 16" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round"><path d="M2 4.500h6M12 4.500h2M2 11.500h2M8 11.500h6"/><circle cx="10" cy="4.500" r="1.800"/><circle cx="6" cy="11.500" r="1.800"/></svg>';
    b.onclick = settings;
    document.body.append(b);
  }
  const r = next?.getBoundingClientRect();
  if (r) b.style.cssText = `left:${Math.round(r.x - 46)}px;top:${Math.round(r.y + r.height / 2 - 16)}px`;
}
// A window of its own, as store pages lie above everything in this one.
function settings() {
  const home = window.opener ?? window, old = home.__sgPanel;
  if (old && !old.closed) { old.focus(); return; }
  const w = 420, h = 590, x = Math.round(screenX + (outerWidth - w) / 2), y = Math.round(screenY + (outerHeight - h) / 2);
  const p = home.__sgPanel = (home.__sgOpen ?? home.open).call(home, 'about:blank?createflags=256', 'steam-glass-settings', `width=${w},height=${h},left=${x},top=${y},resizable=no,status=0,toolbar=0,menubar=0,location=0`);
  if (!p) return;
  const d = p.document, now = look();
  const row = ([k, n]) => `<div class="row"><label for="${k}">${n}<output>${now[k]}%</output></label><input type="range" id="${k}" min="0" max="100" value="${now[k]}" style="--v:${now[k]}%"></div>`;
  const flip = (id, on, n, more = '') => `<button class="sw" role="switch" id="${id}" aria-checked="${!!on}"><span>${n}${more && `<small>${more}</small>`}</span><i></i></button>`;
  d.title = 'Glass settings';
  // Steam's own font, which a new window does not know yet.
  const font = [...document.styleSheets].flatMap(s => { try { return [...s.cssRules].filter(r => r instanceof CSSFontFaceRule && /Motiva/.test(r.cssText)).map(r => r.cssText.replace(/url\("?([^")]+)"?\)/g, (_, u) => `url("${new URL(u, s.href ?? location.href)}")`)); } catch { return []; } }).join('');
  d.body.innerHTML = `<style>${font}
*{box-sizing:border-box;margin:0}html,body{height:100%;background:transparent!important;overflow:hidden}body{color:#fff;font:400 15px "Motiva Sans",sans-serif;text-shadow:0 1px 3px #000a;user-select:none}
button,input{font:inherit;color:inherit;background:none;border:0;padding:0;text-align:left;text-shadow:inherit}:focus-visible{outline:2px solid #fff;outline-offset:3px;border-radius:12px}
header{height:52px;display:flex;align-items:center;justify-content:space-between;padding:0 12px 0 24px;-webkit-app-region:drag}header b{font-size:16px;font-weight:700}header button{width:36px;height:32px;display:grid;place-items:center;border-radius:12px;-webkit-app-region:no-drag}header button:hover{background:#ffffff2e}
main{padding:10px 24px}.row{margin-bottom:20px}.row label{display:flex;justify-content:space-between;font-weight:500;margin-bottom:10px}output{opacity:.75;font-weight:400}
input{-webkit-appearance:none;width:100%;height:24px;display:block}input::-webkit-slider-runnable-track{height:6px;border-radius:3px;background:linear-gradient(90deg,#fff 0 var(--v),#ffffff38 var(--v))}input::-webkit-slider-thumb{-webkit-appearance:none;width:34px;height:22px;margin-top:-8px;border-radius:11px;background:#fff;box-shadow:0 2px 7px #0007}
.sw{display:flex;align-items:center;justify-content:space-between;width:100%;padding:11px 0;font-weight:500}.sw small{display:block;font-size:13px;font-weight:400;opacity:.8;margin-top:2px;max-width:34ch;line-height:1.35}.sw i{width:50px;height:28px;border-radius:14px;background:#ffffff33;position:relative;flex:none;transition:background .15s}.sw i::after{content:"";position:absolute;left:3px;top:3px;width:28px;height:22px;border-radius:11px;background:#fff;transition:left .15s}.sw[aria-checked=true] i{background:#1a86e8}.sw[aria-checked=true] i::after{left:19px}
.rs{margin-top:14px;padding:10px 20px;border-radius:20px;background:#ffffff26;font-weight:500}.rs:hover{background:#ffffff3d}@media(prefers-reduced-motion:reduce){*{transition:none!important}}</style>
<header><b>Glass</b><button id="x" aria-label="Close"><svg width="16" height="16" viewBox="0 0 16 16" stroke="#fff" stroke-width="1.5" stroke-linecap="round"><path d="m4 4 8 8M12 4l-8 8"/></svg></button></header>
<main>${[['bend', 'Bend'], ['blur', 'Blur'], ['dark', 'Darkness'], ['rim', 'Edge light']].map(row).join('')}${flip('start', now.start, 'Start with Steam')}${flip('shots', shots, 'Show Steam in screenshots', 'The desktop behind Steam stops moving while this is on.')}<button class="rs">Reset to default</button></main>`;
  let wait = 0;
  const save = () => { localStorage.setItem('steam-glass', JSON.stringify(now)); wait ||= setTimeout(() => { wait = 0; tellLook(); }, 30); };
  const show = i => { i.value = now[i.id]; i.style.setProperty('--v', now[i.id] + '%'); i.previousElementSibling.lastChild.textContent = now[i.id] + '%'; };
  d.body.oninput = e => { now[e.target.id] = +e.target.value; show(e.target); save(); };
  d.body.onclick = e => {
    const s = e.target.closest('.sw');
    if (s) { const on = s.getAttribute('aria-checked') !== 'true'; s.setAttribute('aria-checked', on); if (s.id === 'shots') shots = +on; else now[s.id] = +on; save(); }
    if (e.target.closest('.rs')) { const { start } = now; Object.assign(now, USUAL, { start }); d.querySelectorAll('input').forEach(show); save(); }
    if (e.target.closest('#x')) p.close();
  };
  d.onkeydown = e => { if (e.key === 'Escape') p.close(); };
}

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
    // Its own colour can not be read while it has ours, as Steam lets colours fade.
    if (e.classList.contains('sg-text')) return true;
    const [r, g, b, a = 1] = getComputedStyle(e).color.match(/[\d.]+/g).map(Number), hi = Math.max(r, g, b), lo = Math.min(r, g, b);
    greys.set(key, (hi - lo) < 45 && hi > 70 && (hi < 215 || a < .8));
  }
  return greys.get(key);
}
// Covers, and Steam's greys: they are made for a dark page and get lighter here.
function marks(n) {
  for (const i of n.matches('img') ? [n] : n.querySelectorAll('img')) if (i.offsetWidth > 90 && i.offsetWidth < 480 && i.offsetHeight > 90) { add(i.parentElement, 'sg-art'); if (i.parentElement.parentElement?.matches('.Panel')) add(i.parentElement.parentElement, 'sg-artbox'); }
}
function greysOf(n) {
  for (const e of n.querySelectorAll('div, span, label, button')) if (e.firstChild && [...e.childNodes].some(c => c.nodeType === 3 && c.data.trim()) && dull(e)) add(e, 'sg-text');
}
function mark() {
  before = now; now = new Map();
  find();
  for (const [e, old] of before) for (const c of old) if (!now.get(e)?.has(c)) { e.classList.remove(c); if (c === 'sg-foot') undress(e); }
}
function find() {
  // Other windows only need the glass for their menus, and a chat for the bar
  // to write in.
  if (document.title !== 'Steam') {
    const entry = [...document.querySelectorAll('.chatWindow .chatEntry')].find(e => e.offsetWidth && !e.closest('.sg-back'));
    if (entry) { add(entry, 'sg-entry'); dress(entry); sizes.observe(entry); lay(); const t = $('textarea', entry); if (t && !t.placeholder) t.placeholder = 'Message'; }
    return;
  }
  button();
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
  for (const e of row1.querySelectorAll('.tool-tip-source div')) if (e.offsetWidth > 90 && e.offsetHeight < 30 && !/, 0\)$/.test(getComputedStyle(e).backgroundColor)) add(e, 'sg-acct');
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
    add(links[0], 'sg-home'); for (const e of links[0]?.children ?? []) if (e.nextElementSibling && e.querySelector(':scope > svg')) add(e, 'sg-gone'); add(links[1], 'sg-grid');
    let box = side.querySelector('input');
    while (box && box.parentElement.offsetHeight < 200) box = box.parentElement;
    add(box, 'sg-find');
    for (const e of box?.querySelectorAll('[style*="max-height"]') ?? []) if (getComputedStyle(e).position === 'absolute') { add(e, 'sg-menu', 'sg-pop'); sizes.observe(e); }
    add(box?.previousElementSibling?.firstElementChild?.firstElementChild, 'sg-drop');
    marks(page);
  }
  for (const e of root.querySelectorAll('.sg-side, .sg-page, .sg-row1')) greysOf(e);
  for (const e of root.querySelectorAll('[style*="--percent"]')) if (e.offsetHeight < 16) add(e, 'sg-fill');
  topMenus(lib);
  parts.forEach((p, i) => {
    only(p, 'sg-first', i === 0); only(p, 'sg-last', i === parts.length - 1);
    // The middle is a wide strip with a button in it, or the running download.
    const mid = i > 0 && i < parts.length - 1, b = mid && p.children.length === 1 ? p.firstElementChild : p;
    add(b, 'sg-btn');
    only(b, 'sg-load', mid && !!b.querySelector('[style*="--percent"]'));
  });
  if (lib) { dress(foot); sizes.observe(foot); } else undress(foot);
  beneath(); lay();
  // Steam's own button to go back up would lie below the bar.
  for (const e of wrap.parentElement.querySelectorAll(':scope > div > div > div, :scope > div > div')) if (e.offsetHeight < 44 && e.offsetHeight > 20 && e.offsetWidth > innerWidth * .9 && getComputedStyle(e).position === 'absolute' && !e.contains(foot)) add(e, 'sg-up');
}
// While the page scrolls only what is new gets its marks, all else can wait.
let due = 0, rolled = 0;
const roll = () => { rolled = performance.now(); };
addEventListener('scroll', roll, { capture: true, passive: true });
const fresh = n => { if (n.nodeType === 1 && n.isConnected && n.closest('.sg-page, .sg-side') && !n.closest('.sg-back')) { marks(n); greysOf(n); } };
const soon = () => { due ||= setTimeout(() => { due = 0; if ($('.sg-back')) return; if (performance.now() - rolled < 200) return soon(); try { mark(); } catch (e) { console.warn('Steam Glass', e); } }, 120); };
const seen = new MutationObserver(l => { for (const m of l) for (const n of m.addedNodes) { menus(n); if (performance.now() - rolled < 200) fresh(n); } lay(); beneathSoon(l); behind(l); soon(); });
seen.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style'] });
addEventListener('resize', soon);
// Steam builds its window in steps, and not every step is a change in the page.
const later = [500, 1500, 4000, 9000].map(t => setTimeout(soon, t));
menus(document.body); lay();
window.__sg = { stop() { $('#sg-open')?.remove(); seen.disconnect(); sizes.disconnect(); clearTimeout(due); clearInterval(telling); clearTimeout(again); later.forEach(clearTimeout); removeEventListener('resize', soon); removeEventListener('scroll', roll, true); removeEventListener('mousedown', away, true); topMenus(false); undress($('.sg-foot') ?? {}); cancelAnimationFrame(beneathDue); under?.style.removeProperty('clip-path'); document.querySelectorAll('.sg-back').forEach(e => e.remove()); for (const e of cut) e.style.removeProperty('clip-path'); } };
mark();
})();
