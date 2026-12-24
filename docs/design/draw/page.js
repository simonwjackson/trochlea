// The first page. Everything it needs to know comes from layout/page.mjs and layout/words.mjs; nothing is placed by hand.
const SPILL = .55, SINK = .16, GONE = .40, POOL = .22 // light over an edge, how far the rest sinks, what is left of a watched picture, light on bare ground
function firstPage(view, lay, day, says, { start = 0, clock = '07:10', scrolled = 0, notice, back, into, at: y00 = 0, dark, over } = {}) {
  const T = lay.type, W = lay.w, P = lay.h, R = lay.rows.length, { panels, tops, line, open, H } = lay, cut = y => lay.cut.x + CUT * (y - lay.cut.y), g = T.gut / 2, y0 = lay.lone ? tops[1] - open - 4 : 0
  const scroll = into ?? add(view, '<div class="scroll" tabindex="-1"></div>', { top: T.top, width: W, height: lay.window })
  const root = add(scroll, '<div class="page still"></div>', { height: P, top: y00 }), under = add(root, '<div class="side"></div>')
  const said = [0, 1].map(() => add(root, '<div class="words"></div>', { height: open })) // under the pictures, so that a row that slides uncovers its words
  // Two sheets. Each is clipped once, by the cut, and never again. The rows slide past it.
  const whole = add(root, '<div class="side"></div>')
  const left = put(add(root, '<div class="side"></div>'), { clipPath: poly([[0, y0], [cut(y0) - g, y0], [cut(P) - g, P], [0, P]]) })
  const right = put(add(root, '<div class="side"></div>'), { clipPath: poly([[cut(y0) + g, y0], [W, y0], [W, P], [cut(P) + g, P]]) })
  const moves = r => r > 0 && r < R - 1, over = CUT * (Math.max(...line) + 8)
  const at = panels.map(p => { const d = CUT * p.h / 2, s = moves(p.row) ? CUT * open : 0, x = p.sl ? p.x - d - s : p.x, r = p.x + p.w + (p.sr ? d + over : 0); return { x, w: r - x, s, foot: p.x + (p.sl ? d : 0) + T.pad } })
  const pic = (p, i, c, moved) => `translate(${p.x + (moved && p.sl ? -at[i].s : 0) + c.left - at[i].x}px,${c.top}px) scale(${c.W / day[i].size[0]})`
  panels.forEach((p, i) => {
    const v = day[i], gone = v.state === 'watched' || v.state === 'refused', left_ = v.state === 'refused' ? .13 : GONE, a = at[i], img = (dir, cls) => add(p.el, `<img class="${cls}" src="ROOT/${dir}/${v.id}.jpg" width="${v.size[0]}" height="${v.size[1]}" alt="">`)
    p.el = add(p.sl ? right : p.sr ? left : p.w > W * .95 ? whole : p.x > cut(p.y) ? right : left, '<div class="panel"></div>', { left: a.x, top: p.y, width: a.w, height: p.h })
    p.el.dataset.mid = p.x + p.w / 2; p.night = img('night', 'night'); p.night.style.opacity = gone ? left_ : 1 - T.shade
    p.spills = gone ? [] : [img('lit', 'spill'), img('lit', 'spill')]; p.spills.forEach(s => s.style.opacity = 0)
    p.shade = add(p.el, '<div class="shade"></div>', { opacity: 0 }); p.lit = img(gone ? 'night' : 'lit', 'lit'); if (v.state === 'refused') p.lit.style.filter = 'opacity(.13)'
    p.name = text(root, p.title.lines, { y: 0, size: T.title.size, lead: T.title.lead, kind: `short ${p.title.font === 'tight' ? 'tight' : ''} ${gone ? 'gone' : ''}`, top: 0 }); if (v.state === 'browser') p.name.innerHTML = p.name.innerHTML.replace(/\u00a0↗/, `<span class="away">${icon('away', T.title.size * .92, 1.5)}</span>`) })
  // the end: the only place where the cut is drawn, and nothing stands behind it
  if (!over) add(root, '<div class="abs line" style="inset:0;background:var(--bone);opacity:.5"></div>', { clipPath: poly([[cut(lay.end.from) - .75, lay.end.from], [cut(lay.end.from) + .75, lay.end.from], [cut(P) + .75, P], [cut(P) - .75, P]]), pointerEvents: 'none' })
  const glows = [add(under, '<div class="glow"></div>'), add(under, '<div class="glow"></div>')]
  // How the light gets over an edge: the lit picture of the neighbour, with the falloff in its alpha. Prepared once for each pair.
  const box = i => { const p = panels[i], up = p.row > 0 ? open : 0; return [p.x, p.y - up, p.x + p.w, p.y - up + p.h] }, masks = new Map() // the rows as they stand without the open line
  function mask(from, to) { const key = from + ',' + to; if (masks.has(key)) return masks.get(key)
    const a = box(from), b = box(to), q = 6; a[3] += panels[from].restLit.grow
    const c = Object.assign(document.createElement('canvas'), { width: Math.ceil(at[to].w / q) + 1, height: Math.ceil((panels[to].h + line[panels[to].row]) / q) + 1 }), x = c.getContext('2d'), im = x.createImageData(c.width, c.height); let any = false
    for (let j = 0, k = 3; j < c.height; j++) for (let i = 0; i < c.width; i++, k += 4) { const px = at[to].x + i * q, py = b[1] + j * q, v = Math.max(0, 1 - Math.hypot(Math.max(a[0] - px, 0, px - a[2]), Math.max(a[1] - py, 0, py - a[3])) / T.reach); im.data[k] = 255 * v * v; if (v) any = true }
    x.putImageData(im, 0, 0); masks.set(key, any && { url: `url(${c.toDataURL()})`, w: c.width * q, h: c.height * q }); return masks.get(key) }

  let lit = -1, gap = 0, later = 0
  function say(n, from, now) { const v = day[n], words = said.reverse()[0], old = said[1]; old.classList.remove('on')
    put(words, { transition: 'none', opacity: 0, top: tops[gap] - (moves(gap) ? open : 0) + H[gap] + line[gap], transform: `translateY(${from}px)` }); words.classList.add('on'), s = says[n], { title, facts, plate, no } = s, slant = plate.h * CUT; words.innerHTML = ''
    text(words, title.lines, { x: s.x, y: title.y, size: title.size, lead: title.lead, kind: 'strong title' })
    text(words, s.say.channel, { x: s.x, y: facts.y, size: facts.size, kind: 'channel', color: 'var(--second)', width: facts.channel, overflow: 'hidden', textOverflow: 'ellipsis' })
    text(words, s.say.why, { x: s.x + facts.channel + facts.gap, y: facts.y, size: facts.size, color: 'var(--third)' })
    globalThis.plate(words, { ...plate, text: s.say.plate, size: plate.text, slant: T.beside ? 'right' : 'left', mark: v.state === 'refused' ? '' : v.state === 'browser' ? 'away' : undefined })
    if (s.say.no) add(words, `<div class="no" role="button" data-hit="Not for me" style="font-size:${facts.size}px;gap:9px">${icon('shut', no.eye)}<span>Not for me</span></div>`, { left: no.x, top: no.y, height: no.h })
    if (now) put(words, { transform: 'none', opacity: '' }); else { words.offsetHeight; put(words, { transition: '', transform: 'none', opacity: '' }) } }
  function place() { panels.forEach((p, i) => { const up = moves(p.row) && gap >= p.row, on = i === lit, c = p[(up ? 'slid' : 'rest') + (on ? 'Lit' : '')], drop = p.y + p.h + slotAbove - caps(T.title.size, T.title.lead) - (up ? open : 0)
    put(p.el, { transform: `translateY(${up ? -open : 0}px)`, height: p.h + (on ? c.grow : 0) }); for (const m of [p.night, p.lit, ...p.spills]) m.style.transform = pic(p, i, c, up)
    put(p.name, { transform: `translate(${at[i].foot - (up && p.sl ? at[i].s : 0)}px,${drop}px)`, opacity: on ? 0 : 1 }); p.name.style.transitionDelay = on ? '0ms' : '0ms, 120ms' }) }
  const slotAbove = Math.max(10, CAP * T.title.size) + .085 * T.title.size + .75
  function pool() { // the light on bare ground: one soft picture in the size of the panel
    const p = panels[lit], up = moves(p.row) && gap >= p.row, c = up ? p.slidLit : p.restLit, w = p.w, h = p.h + c.grow, e = T.reach * .8, q = 4, k = Object.assign(document.createElement('canvas'), { width: Math.ceil((w + 2 * e) / q), height: Math.ceil((h + 2 * e) / q) }), x = k.getContext('2d'), im = x.createImageData(k.width, k.height)
    for (let j = 0, n = 0; j < k.height; j++) for (let i = 0; i < k.width; i++, n += 4) { const v = Math.max(0, 1 - Math.hypot(Math.max(e - i * q, 0, i * q - e - w), Math.max(e - j * q, 0, j * q - e - h)) / e); im.data.set([244, 226, 196, 255 * POOL * (day[lit].state === 'watched' ? .35 : 1) * v * v + Math.random()], n) }
    x.putImageData(im, 0, 0); glows.reverse(); glows[1].classList.remove('on'); glows[0].classList.add('on')
    put(glows[0], { left: p.x - e, top: p.y - (up ? open : 0) - e, width: w + 2 * e, height: h + 2 * e, background: `url(${k.toDataURL()}) 0 0/100% 100%` }) }
  // the mask lies in the panel, not in the picture, so it is written back into picture pixels
  const fit = (img, p, i, m) => { const c = p.rest, k = c.W / day[i].size[0], x = p.x + c.left - at[i].x; put(img, { webkitMaskImage: m.url, webkitMaskRepeat: 'no-repeat', webkitMaskSize: `${m.w / k}px ${m.h / k}px`, webkitMaskPosition: `${-x / k}px ${-c.top / k}px` }) }
  const calm = matchMedia('(prefers-reduced-motion: reduce)')
  function look(n) { if (n === lit || n < 0) return
    const now = lit < 0 || calm.matches; lit = n; const r = panels[n].row, to = Math.max(0, Math.min(R - 2, Math.min(r, Math.max(r - 1, gap)))), same = to === gap // openAt() in layout/page.mjs
    panels.forEach((p, i) => { p.el.classList.toggle('on', i === n); const near = i !== n && day[n].state !== 'watched' && Math.abs(p.row - r) <= 1 && mask(n, i), across = p.row !== r && Math.min(p.row, r) === to
      if (p.spills.length) { p.spills.reverse(); const [a, b] = p.spills; b.style.opacity = 0; b.classList.remove('on'); if (near) { fit(a, p, i, near); a.style.opacity = SPILL * (across ? .4 : 1); a.classList.add('on') } }
      p.shade.style.opacity = i === n || near ? 0 : SINK })
    // The words never arrive later than their row. When the open line moves down, they ride up with the row above them, out from under
    // the next pictures; when it moves up, they stand still and the row below uncovers them; when it stays, one set follows the other.
    clearTimeout(later); if (!now) said[0].classList.remove('on')
    const shift = () => { const from = to > gap ? open : 0; gap = to; say(n, from, now); place(); pool(); see() }
    if (now) shift(); else later = setTimeout(shift, same ? 40 : 60) }
  function see() { if (P <= lay.window) return; const p = panels[lit], up = moves(p.row) && gap >= p.row, a = p.y - (up ? open : 0), w = parseFloat(said[0].style.top), top = Math.min(a, w) - 8, foot = Math.max(a + p.h, w + open) + 8, s = scroll.scrollTop
    const to = top < s ? top : foot > s + lay.window ? foot - lay.window : s; if (to !== s) scroll.scrollTo({ top: to, behavior: root.classList.contains('still') || calm.matches ? 'auto' : 'smooth' }) }

  // Only a hand moves the light: a row that slides under a resting pointer does not.
  let seen = ''; const which = e => panels.findIndex(p => p.el.contains(e.target) || p.name === e.target)
  root.addEventListener('pointermove', e => { const here = e.clientX + ',' + e.clientY, n = which(e); if (e.pointerType === 'mouse' && here !== seen && n >= 0) look(n); seen = here })
  root.addEventListener('click', e => { const n = which(e); if (n >= 0) look(n) }) // a second click or tap plays; this drawing does not
  addEventListener('keydown', e => { const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; if (!d) return; e.preventDefault(); const p = panels[lit]
    if (d[0]) return look(Math.max(0, Math.min(11, lit + d[0]))); const x = p.x + p.w / 2, near = panels.map((q, i) => [q.row === p.row + d[1] ? Math.abs(q.x + q.w / 2 - x) : 1e9, i]).sort((a, b) => a[0] - b[0])[0]; if (near[0] < 1e9) look(near[1]) })

  if (dark) { place(); return { P } }
  if (over) { const lines_ = ['No more', 'today'], size = T.fact.size + 1, lead = size * 1.25, y = lay.end.from + H[R - 1] / 2, x = cut(y) + T.pad + 6; lines_.forEach((t, i) => text(root, t, { x: x + CUT * lead * (i - .5), y: y - (CAP * size + lead) / 2 + i * lead, size, color: 'var(--second)' })) }
  // the four ways out: in the end, or at the edge of the window when the page is longer than the window
  if (notice) { const size = T.fact.size, y = T.top - 22 - (T.beside ? 0 : 1); text(view, notice.text, { x: T.pad, y: y - CAP * size / 2, size, color: notice.act ? 'var(--bone)' : 'var(--second)' }); if (notice.more) text(view, notice.more, { x: T.pad + notice.wide + .9 * size, y: y - CAP * size / 2, size, color: 'var(--third)' }); if (notice.act) press(view, notice.act, { x: T.pad + notice.wide + 1.6 * size, mid: y, size, kind: 'strong' }) }
  const tool = k => `<i role="button" data-hit="${k}">${icon(k, T.icon)}</i>`, all = ['search', 'fresh', 'history', 'settings'].map(tool).join(''), n = lay.across, t = T.touch
  if (back) { const ey = (lay.end.from + P) / 2, x = cut(ey) + T.pad - 6, size = T.fact.size, wide = W - x - T.pad - 8; key(root, 'back', { x: x + 13, y: ey - 26 }); text(root, back.lines, { x: x + 1, y: ey + 4, size, lead: size * 1.2, color: 'var(--second)' }) }
  else if (!lay.long) { const down = 4 / n * t, ey = (lay.end.from + P) / 2, ex = (cut(ey) + W) / 2; add(root, `<div class="icons">${all}</div>`, { gridTemplateColumns: `repeat(${n},auto)`, left: Math.round(ex - n * t / 2), top: Math.round(ey - down / 2) }) }
  else if (lay.long === 'side') add(view, `<div class="icons">${all}</div>`, { left: W + Math.round((T.w - W - t) / 2), top: T.pad - 13 })
  else add(view, `<div class="icons">${all}</div>`, { gridTemplateColumns: 'repeat(4,1fr)', justifyItems: 'center', left: 0, width: W, top: T.top + lay.window + 2 })
  if (lay.long) { const fade = add(view, '<div class="abs fade"></div>', { left: 0, width: W, top: T.top + lay.window - 40, height: 40, background: 'linear-gradient(#0000, #000)', pointerEvents: 'none' }), tell = () => fade.style.opacity = Math.min(1, Math.max(0, (P - lay.window - scroll.scrollTop) / 40)); scroll.addEventListener('scroll', tell); tell() }
  if (T.clock) text(view, clock, { x: T.pad, y: 10.5, size: 13, kind: 'clock' })
  look(start); if (scrolled) scroll.scrollTop = scrolled
  requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove('still')))
  return { look, scroll } }
