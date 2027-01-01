// The store. Community and profiles stay as Steam makes them. skin.js gives their boxes the glass, and
// this cuts the page out below what opens on top of it, so no text lies on text.
(() => {
if (location.hostname !== 'store.steampowered.com' || window.top !== window) return;
window.__sgWeb?.stop();
document.body.classList.add('sg-web'); document.documentElement.classList.add('sg-webhtml');
const page = () => document.querySelector('#responsive_page_template_content, .responsive_page_template_content');
function nav() {
  const first = page()?.parentElement?.firstElementChild;
  if (!first || first === page()) return null;
  for (const e of first.querySelectorAll(':scope > div, :scope > div > div, :scope > div > div > div, :scope > div > div > div > div')) {
    const c = getComputedStyle(e);
    if (c.position === 'sticky') e.classList.add('sg-nav');
    if (c.backdropFilter !== 'none' && e.offsetWidth > innerWidth * .8) e.classList.add('sg-navbar');
  }
  return first;
}
const shown = e => e.offsetWidth > 120 && e.offsetHeight > 50 && e.offsetWidth < innerWidth * .97 && e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
// What lies on top: lists of the bar, cards beside a game or a person, messages.
function tops(first) {
  const all = [], bar = [...first?.querySelectorAll('.sg-navbar') ?? []].sort((a, b) => b.offsetHeight - a.offsetHeight)[0], tall = bar?.offsetHeight > 90;
  // For its big menus the whole bar grows.
  if (bar) { bar.classList.toggle('sg-tall', tall); if (tall) all.push(bar); }
  const box = e => { for (const c of e.children) { if (shown(c)) { all.push(c); continue; } box(c); } };
  if (!tall) for (const e of first?.querySelectorAll('.sg-nav *') ?? []) if (['absolute', 'fixed'].includes(getComputedStyle(e).position) && shown(e)) all.push(e);
  for (const e of document.querySelectorAll('#global_hover, .miniprofile_hover, body > .newmodal, body > .popup_block_new, body > .FullModalOverlay')) { if (shown(e)) all.push(e); else if (getComputedStyle(e).display !== 'none') box(e); }
  return all.filter((e, i) => !all.some((o, j) => j !== i && o.contains(e) && o !== e));
}
let last = '', old = [];
function cut() {
  const p = page(); if (!p) return;
  const r = p.getBoundingClientRect(), on = tops(nav());
  for (const e of old) if (!on.includes(e)) e.classList.remove('sg-over');
  for (const e of on) if (!e.matches('.sg-navbar')) e.classList.add('sg-over');
  old = on;
  const holes = on.map(e => { const b = e.getBoundingClientRect(); return [...[b.x - r.x, b.y - r.y, b.width, b.height].map(Math.round), e.matches('.sg-navbar') ? 0 : 16]; }), key = holes.join() + p.offsetHeight;
  if (key === last) return;
  last = key;
  if (!holes.length) { p.style.removeProperty('clip-path'); return; }
  p.style.setProperty('clip-path', `path(evenodd, "M-99 -999h${p.offsetWidth + 198}v${p.offsetHeight + 1998}h${-p.offsetWidth - 198}z${holes.map(([x, y, w, h, R]) => `M${x + R} ${y}h${w - 2 * R}a${R} ${R} 0 0 1 ${R} ${R}v${h - 2 * R}a${R} ${R} 0 0 1 ${-R} ${R}h${2 * R - w}a${R} ${R} 0 0 1 ${-R} ${-R}v${2 * R - h}a${R} ${R} 0 0 1 ${R} ${-R}z`).join('')}")`);
}
let due = 0, until = 0;
const run = () => { due = 0; try { cut(); } catch (e) { console.warn('Steam Glass', e); } if (performance.now() < until) due = requestAnimationFrame(run); };
// What opens may fade or move for a moment.
const soon = () => { until = performance.now() + 450; due ||= requestAnimationFrame(run); };
const acts = ['click', 'keyup', 'focusin'];
for (const a of acts) addEventListener(a, soon, { capture: true, passive: true });
// The pointer goes over much, so there a few looks have to do.
let over = 0;
const look = () => { due ||= requestAnimationFrame(run); };
const moved = () => { over ||= setTimeout(() => { over = 0; look(); }, 120); };
addEventListener('mouseover', moved, { capture: true, passive: true });
const sized = new ResizeObserver(look);
const seen = new MutationObserver(soon);
seen.observe(document.body, { childList: true });
for (const e of document.querySelectorAll('#global_hover, .miniprofile_hover')) seen.observe(e, { attributes: true, childList: true, attributeFilter: ['style', 'class'] });
nav(); for (const e of document.querySelectorAll('.sg-navbar')) sized.observe(e);
soon();
window.__sgWeb = { stop() { seen.disconnect(); sized.disconnect(); clearTimeout(over); removeEventListener('mouseover', moved, true); for (const a of acts) removeEventListener(a, soon, true); cancelAnimationFrame(due); page()?.style.removeProperty('clip-path'); } };
})();
