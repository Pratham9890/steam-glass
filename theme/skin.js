// Steam makes most of its windows see-through, but not the friends list and
// chats. They are opened by the page that opened this one, where they get the
// same flag (Composited, 256) as the others. The function is made over there,
// as it has to outlive this window.
try {
  const home = window.opener;
  if (home && !home.__sgOpen) {
    home.__sgOpen = home.open;
    home.__sgClear = new home.WeakSet();
    home.open = new home.Function('url', '...rest', `
      const flags = /([?&]createflags=)(\\d+)/;
      const m = flags.exec(url);
      if (m && m[2] & 16 && !(m[2] & 256)) url = url.replace(flags, '$1' + (m[2] | 256));
      const w = window.__sgOpen.call(window, url, ...rest);
      if (w) window.__sgClear.add(w);
      return w;`);
    // Chats that Steam opens again as it starts may come before this. They are
    // closed and opened once more, in the way Steam itself remembers them.
    new home.Function(`
      const solid = p => /^(chat_|friendslist)/.test(p.m_strName) && p.m_popup && !window.__sgClear.has(p.m_popup);
      const all = () => [...window.g_PopupManager?.GetPopups() ?? []].filter(p => !p.m_popup?.closed && solid(p));
      const wait = (ok, n) => new Promise((yes, no) => { const t = setInterval(() => { if (ok()) { clearInterval(t); yes(); } else if (!n--) { clearInterval(t); no(); } }, 100); });
      const ui = () => window.g_FriendsUIApp?.m_UIStore;
      wait(() => ui()?.m_bRestoredPopupState && !ui().m_bRestoringPopups, 300).then(async () => {
        const old = all(), u = ui();
        if (!old.length) return;
        const at = u.GetPerContextChatData(window.g_FriendsUIApp.GetDefaultBrowserContext()), state = u.SerializePopupStateToObject(true);
        for (const p of old) p.Close();
        await wait(() => at.BIsEmpty(), 50);
        u.RestoreFromStateObject(state, false);
      }).catch(e => console.warn('Steam Glass', e));`)();
  }
} catch (e) { console.warn('Steam Glass', e); }
// Turns every box of every Steam window into a part of the glass sheet. Steam
// has hundreds of boxes with names that change, so each is judged by its own
// colour, size and use instead. skin.css says what the parts look like.
(() => {
window.__sgSkin?.stop();
const WEB = location.hostname === 'store.steampowered.com' && window.top === window;
const KINDS = ['sg-none', 'sg-p', 'sg-sel', 'sg-b', 'sg-in', 'sg-a', 'sg-ban', 'sg-head'], paint = new Map(), marked = new Map(), now = new WeakMap(), lit = new Set();
const own = e => [...e.classList].filter(c => !c.startsWith('sg-')).join('.');
// The colour a box is painted with: 0 none or a picture, 1 a grey or steel
// tone, or the accent colour itself.
function colour(e) {
  const inline = e.getAttribute('style')?.includes('background') ?? false, key = e.tagName + own(e) + '/' + own(e.parentElement);
  if (!inline && paint.has(key)) return paint.get(key);
  const had = [...e.classList].filter(c => c.startsWith('sg-'));
  had.length && e.classList.remove(...had);
  const c = getComputedStyle(e), image = c.backgroundImage;
  let out = 0;
  if (!image.includes('url(')) {
    const all = [...(image === 'none' ? '' : image).matchAll(/rgba?\(([^)]+)\)/g)].map(m => m[1].split(',').map(Number));
    all.push(c.backgroundColor.match(/[\d.]+/g).map(Number));
    const seen = all.filter(([, , , a = 1]) => a > .04), far = ([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b);
    if (seen.length) {
      const top = seen.reduce((a, b) => far(b) * (b[3] ?? 1) > far(a) * (a[3] ?? 1) ? b : a);
      if (far(top) * (top[3] ?? 1) > 78) {
        // One green and one blue for all of Steam.
        const [r, g, b] = top;
        out = g > r * 1.15 && g > b * 1.15 ? '79, 174, 54' : b > r * 1.3 ? '26, 134, 232' : [r, g, b].map(Math.round).join(', ');
      }
      else if (Math.max(...seen.map(s => Math.max(s[0], s[1], s[2]))) < 205) out = 1;
    }
  }
  had.length && e.classList.add(...had);
  if (!inline && !e.matches(':hover')) paint.set(key, out);
  return out;
}
function kind(e, W, H) {
  if (e.matches('.sg-menu')) return;
  const w = e.offsetWidth, h = e.offsetHeight, c = w > 15 && h > 11 && colour(e);
  if (!c) return;
  if (e.matches('input, textarea, select, .DialogInput, .DialogTextInputBase')) return 'sg-in';
  const button = e.matches('button, .DialogButton, [role=button], a');
  if (c !== 1) {
    if (w > W * .9 && h > 30 && h < 120) return 'sg-ban';
    // A coloured strip over the full width of a box is the head of it.
    if (h < 50 && w > 200 && w > e.parentElement.offsetWidth * .97 && now.get(e.parentElement) === 'sg-p') return e.style.setProperty('--c', c), 'sg-head';
    return h > 70 && w > 200 ? 'sg-p' : (e.style.setProperty('--c', c), 'sg-a');
  }
  const menu = e.closest('.sg-menu');
  if (menu && w * h > menu.offsetWidth * menu.offsetHeight * .5) return 'sg-none';
  if (button) return 'sg-b';
  let parent = e.parentElement;
  while (parent && !(now.get(parent) && now.get(parent) !== 'sg-none')) parent = parent.parentElement;
  if (w * h > W * H * .42 || w > W * .74 || h > H * .9) return 'sg-none';
  if (parent && w * h > parent.offsetWidth * parent.offsetHeight * .5) return 'sg-none';
  if (w < 54 && h < 54) return e.matches('.Focusable') ? 'sg-b' : undefined;
  return h < 42 && e.textContent.trim() ? 'sg-sel' : 'sg-p';
}
const greys = new Map();
function dull(e) {
  const key = own(e) + '/' + own(e.parentElement) + '/' + (e.parentElement.parentElement ? own(e.parentElement.parentElement) : '');
  if (!greys.has(key)) {
    // Its own colour can not be read while it has ours, as Steam lets colours fade.
    if (e.classList.contains('sg-text')) return true;
    const [r, g, b, a = 1] = getComputedStyle(e).color.match(/[\d.]+/g).map(Number), hi = Math.max(r, g, b);
    greys.set(key, hi - Math.min(r, g, b) < 45 && hi > 50 && (hi < 215 || a < .8));
  }
  return greys.get(key);
}
// Only looks at what changed. First reads everything, then writes.
function skin(parts) {
  // The store is a web page of its own. Community and profiles stay as they are.
  const root = document.querySelector('#popup_target') ?? (WEB ? document.body : null);
  if (!root) return;
  const main = document.title === 'Steam', W = innerWidth, H = innerHeight, skip = '.sg-back, .sg-top, .sg-foot, .sg-home, .sg-grid, .sg-drop, .sg-find, .contextMenuItem, #sg-defs, .sg-entry, .sg-main .ReactVirtualized__List';
  // Marks instead of :has() in the css, which makes each change in the page cost ten times as much.
  if (!document.body.classList.contains('sg-window')) { document.body.classList.add('sg-window'); document.body.classList.toggle('sg-main', main); document.documentElement.classList.add('sg-html'); }
  const all = new Set(), text = [];
  for (const p of parts ?? [root]) if (p.isConnected && root.contains(p) && !p.closest('.sg-back, #sg-defs')) { all.add(p); for (const e of p.querySelectorAll('*')) all.add(e); }
  const next = new Map();
  for (const e of all) {
    if (e instanceof SVGElement || e.tagName === 'IMG' || e.tagName === 'VIDEO') continue;
    let k;
    const not = e.closest(skip);
    if (!not || not.matches('.sg-find') && e.closest('.sg-pop')) {
      // A box under the pointer may only be lit up for now, so it is judged again
      // when the pointer has left.
      if (e.matches(':hover')) lit.add(e);
      if (e.style.getPropertyValue('--background') && !e.classList.contains('sg-bar')) e.classList.add('sg-bar');
      k = kind(e, W, H);
      if ((!main || e.closest('.sg-menu')) && e.firstChild && [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) text.push([e, dull(e)]);
    }
    if (marked.get(e) !== k || k && !e.classList.contains(k)) next.set(e, k);
    now.set(e, k);
  }
  for (const [e, k] of next) { const was = marked.get(e); was && e.classList.remove(was); if (k) { marked.set(e, k); e.classList.add(k); } else marked.delete(e); }
  for (const [e, on] of text) if (e.classList.contains('sg-text') !== on) e.classList.toggle('sg-text', on);
  if (marked.size > 3000) for (const e of marked.keys()) if (!e.isConnected) marked.delete(e);
}
const changed = new Set();
const left = () => { for (const e of lit) if (!e.isConnected) lit.delete(e); else if (!e.matches(':hover')) { lit.delete(e); changed.add(e); } changed.size && soon(); };
addEventListener('mouseout', () => { lit.size && setTimeout(left, 350); }, true);
let due = 0, whole = true;
const run = () => { due = 0; const p = whole ? undefined : [...changed]; whole = false; changed.clear(); try { skin(p); } catch (e) { console.warn('Steam Glass', e); } };
const soon = () => { due ||= setTimeout(run, 60); }, again = () => { whole = true; soon(); };
const seen = new MutationObserver(l => {
  for (const m of l) {
    if (m.type === 'childList') { for (const n of m.addedNodes) if (n.nodeType === 1 && !n.matches('.sg-back')) changed.add(n); }
    // Not for what this file or main.js marked itself.
    else if (own(m.target) !== (m.oldValue ?? '').split(/\s+/).filter(c => c && !c.startsWith('sg-')).join('.')) changed.add(m.target);
  }
  changed.size && soon();
});
seen.observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeOldValue: true, attributeFilter: ['class'] });
addEventListener('resize', again);
const later = [200, 800, 2500].map(t => setTimeout(again, t));
window.__sgSkin = { skin, stop() { seen.disconnect(); clearTimeout(due); later.forEach(clearTimeout); removeEventListener('resize', again); for (const [e, k] of marked) e.classList.remove(k); } };
soon();
})();
