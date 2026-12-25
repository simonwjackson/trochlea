// The first page. It knows nothing about places: every state of the page comes finished from stand() in layout/page.mjs, and this file
// only moves the parts from one state to the next. stands[i].below and stands[i].above are the page with the light on video i.
const FILM = .30, SINK = .10 // the light that lies on the neighbours of the lit picture; how far the pictures sink that it does not reach
function firstPage(view, P, day, stands, { start = 0, clock = '07:10', scrolled = 0, notice, back, after = [], last, head, here, no = 'Not for me' } = {}) {
  const T = P.type, W = P.w, tail = endless(null, T, after, last), LONG = Math.max(...stands.map(s => s.below.length)) + tail, long = LONG > P.window + 1, still = matchMedia('(prefers-reduced-motion: reduce)'), px = v => v.toFixed(2) + 'px'
  const scroll = add(view, '<div class="scroll" tabindex="-1"></div>', { top: T.top, width: W, height: P.window }), root = add(scroll, '<div class="page still"></div>', { height: P.window })
  const under = add(root, '<div class="side"></div>'), said = [0, 1].map(() => add(root, '<div class="words"></div>')), sheet = add(root, '<div class="side"></div>'), names = add(root, '<div class="side names"></div>'), cutLayer = add(root, '<div class="side"></div>')
  // a panel as a polygon in the px of the page: it is cut by the same line as everything else, also while the line moves
  const edge = (p, y) => CUT * (y - p.y - p.h / 2), shape = p => [[p.x + (p.sl ? edge(p, p.y) : 0), p.y], [p.x + p.w + (p.sr ? edge(p, p.y) : 0), p.y], [p.x + p.w + (p.sr ? edge(p, p.y + p.h) : 0), p.y + p.h], [p.x + (p.sl ? edge(p, p.y + p.h) : 0), p.y + p.h]]
  const shown = (p, [w, h]) => { const x = Math.max(p.x, p.x + p.crop.left), y = Math.max(p.y, p.y + p.crop.top); return { x, y, w: Math.min(p.x + p.w, p.x + p.crop.left + p.crop.W) - x, h: Math.min(p.y + p.h, p.y + p.crop.top + p.crop.W * h / w) - y } } // the light comes from the picture, which may be smaller than its panel
  const image = (p, i) => `translate(${px(p.x + p.crop.left)},${px(p.y + p.crop.top)}) scale(${p.crop.W / day[i].size[0]})`
  const panels = day.map((v, i) => { const gone = v.state === 'watched', out = v.state === 'refused', el = add(sheet, '<div class="panel"></div>'), img = (dir, to = el) => add(to, `<img src="ROOT/${dir}/${v.id}.jpg" width="${v.size[0]}" height="${v.size[1]}" alt="">`)
    const waits = img(gone ? 'gone' : 'night'), shade = add(el, '<div class="shade"></div>'), film = add(el, '<div class="film"></div>'), sweep = gone ? null : add(el, '<div class="sweep"></div>'), lit = gone ? img('night') : img('lit', sweep); if (gone) lit.className = 'spent'; if (out) { waits.style.opacity = 0; if (sweep) sweep.style.display = 'none' } const closed = out && !v.away && add(names, `<div class="abs closed" style="color:var(--gone)">${icon('shut', 26, 1.6)}</div>`)
    const name = add(names, `<div class="t short ${gone ? 'gone' : ''}"></div>`); el.dataset.i = i; return { el, out, closed, waits, shade, film, sweep, lit, name, gone, imgs: [waits, lit] } })
  const glows = [0, 1].map(() => add(under, '<div class="glow"></div>')), cut = drawCut(cutLayer, T, LONG, stands[0].below.cut.parts?.length); if (P.tall) root.classList.add('tall'); if (P.shelf) root.classList.add('shelf')

  const beyond = tail && add(root, '<div class="abs beyond"></div>', { left: 0, top: 0, width: W, height: tail }); if (tail) { endless(beyond, T, after, last); for (const s of stands) for (const k in s) s[k].page = s[k].length, s[k].length += tail }

  let S = null
  // from: how far the row of the new words stood from where it goes. gone: how far the row of the old ones goes. In the tall form words ride with their row
  function say(from, now, gone = 0) { const s = S.words, words = said.reverse()[0], old = said[1]; old.classList.remove('on'); if (gone && !now) old.style.transform = `translateY(${px(gone)})`; words.innerHTML = ''; put(words, { transition: 'none', opacity: 0, transform: `translateY(${from}px)` }); words.classList.add('on')
    text(words, s.title.lines, { x: s.title.x, y: s.title.y, size: s.title.size, lead: s.title.lead, kind: 'strong title', color: s.refused ? 'var(--third)' : '' })
    const mine = day[S.lit], word = mine.no ?? no, sign = mine.follows === undefined ? '' : mine.follows ? 'check' : 'plus', f = s.facts, follow = f.why[0]?.startsWith('↗ ') && f.why[0].slice(2); if (s.refused) press(words, f.who.join(' '), { x: f.x, mid: f.y + CAP * f.size / 2, size: f.size, color: 'var(--second)', mark: mine.away ? 'check' : 'shut', eye: Math.round(1.3 * f.size) })
    else { const name = text(words, f.who, { x: f.x, y: f.y, size: f.size, lead: T.fact.lead, kind: `channel ${f.font === 'tight' ? 'tight' : ''}`, color: 'var(--second)' })
      if (follow) press(words, follow, { x: f.beside !== null ? f.x + f.beside : f.x, mid: f.y + CAP * f.size / 2 + (f.beside !== null ? 0 : f.who.length * T.fact.lead), top: f.beside !== null ? undefined : f.y + CAP * f.size / 2 + f.who.length * T.fact.lead - 27, size: f.size, kind: 'strong', mark: sign }); else if (f.beside !== null) text(words, f.why, { x: f.x + f.beside, y: f.y, size: f.size, color: 'var(--third)', kind: f.font === 'tight' ? 'tight' : '' }); else name.innerHTML += f.why.map(t => `<br><span style="color:var(--third)">${esc(t)}</span>`).join('') }
    piece(words, s.plate); if (s.no && word) press(words, word, { x: s.no.x, mid: s.no.y, top: s.no.y > s.plate.y + s.plate.h ? s.plate.y + s.plate.h : undefined, size: s.no.size, color: word === 'Follow' || word === 'Following' ? 'var(--bone)' : 'var(--third)', kind: word === 'Follow' || word === 'Following' ? 'strong' : '', ...(word === 'Not for me' ? { mark: 'shut', eye: s.no.eye } : word.startsWith('Follow') && { mark: sign }) })
    if (now) put(words, { transform: 'none', opacity: '' }); else { words.offsetHeight; put(words, { transition: '', transform: 'none', opacity: '' }) } }
  // The light travels: it leaves the old picture on the side that faces the new one, and enters the new one from the side it comes from
  const wipe = (p, from) => { const q = shape(p), c = [p.x + p.w / 2, p.y + p.h / 2], dx = from ? from[0] - c[0] : 0, dy = from ? from[1] - c[1] : -1; return Math.abs(dx) * 1.2 > Math.abs(dy) ? dx > 0 ? [q[1], q[1], q[2], q[2]] : [q[0], q[0], q[3], q[3]] : dy > 0 ? [q[3], q[2], q[2], q[3]] : [q[0], q[1], q[1], q[0]] }
  // The tall form. The lit picture does not travel: it is uncovered by the rows that slide up from it, and covered again when they come back.
  // Under it, in its old place, the waiting picture goes out and the words come. `ghost` is what was there before: it leaves on its own.
  function crease(i, before) { const q = panels[i], ghost = q.el.cloneNode(true), opens_ = i === S.lit, at = S.rows[S.lit === i ? S.row : stands[i].below.row], line = (y, { x, w }) => [[x, y], [x + w, y], [x + w, y], [x, y]], jump = (el, css) => { put(el, { transition: 'none', ...css }); el.offsetHeight; el.style.transition = '' }
    sheet.insertBefore(ghost, q.el); ghost.offsetHeight; const imgs = [...ghost.querySelectorAll('img')], was = before.panels[i], sweep = ghost.querySelector('.sweep')
    if (opens_) { const w = S.place; put(ghost, { clipPath: poly(shape(w)), opacity: 0 }); imgs.forEach(m => m.style.transform = image({ ...w, crop: { ...was.crop, left: was.crop.left + was.x - w.x } }, i)) // the waiting picture stays in its row, and goes out
      const p = S.panels[i], from = before.rows[S.row]; jump(q.el, { clipPath: poly(line(from, p)), zIndex: 2 }); for (const m of q.imgs) jump(m, { transform: image({ ...p, y: from - p.h }, i) }) } // it begins as a line on top of its row, where the row is now
    else { const to = { ...was, y: at - was.h }; put(ghost, { clipPath: poly(line(at, was)), zIndex: 2 }); imgs.forEach(m => m.style.transform = image(to, i)); if (sweep) sweep.style.clipPath = 'none' // the lit picture is covered from above
      const p = S.panels[i]; jump(q.el, { clipPath: poly(shape(p)), opacity: 0, zIndex: 1 }); for (const m of q.imgs) jump(m, { transform: image(p, i) }); if (q.sweep) jump(q.sweep, { clipPath: poly([[0, 0], [0, 0], [0, 0], [0, 0]]) }); q.el.offsetHeight; q.el.style.opacity = 1 }
    setTimeout(() => ghost.remove(), 420) }
  function place(before, now) { const lit = shown(S.panels[S.lit], day[S.lit].size), to = [lit.x + lit.w / 2, lit.y + lit.h / 2], old = before && S.panels[before.lit], from = old && [old.x + old.w / 2, old.y + old.h / 2]
    if (P.tall && !now) for (const i of [before.lit, S.lit]) if (i && !panels[i].out) crease(i, before)
    S.panels.forEach((p, i) => { const q = panels[i], on = i === S.lit, near = Math.hypot(Math.max(lit.x - p.x - p.w, 0, p.x - lit.x - lit.w), Math.max(lit.y - p.y - p.h, 0, p.y - lit.y - lit.h)) < .5 * T.reach
      put(q.el, { clipPath: poly(shape(p)), zIndex: on ? 2 : 1, ...(q.out && { visibility: on ? 'hidden' : '' }) }); for (const m of q.imgs) m.style.transform = image(p, i); q.el.classList.toggle('on', on)
      if (q.sweep && P.tall && i) { q.sweep.style.transition = 'none'; q.sweep.style.clipPath = on ? poly(shape(p)) : poly([[0, 0], [0, 0], [0, 0], [0, 0]]) } // it is uncovered lit, so no light travels over it
      else if (q.sweep) { const was = i === before?.lit, set = (p4, move) => { q.sweep.style.transition = move ? '' : 'none'; q.sweep.style.clipPath = poly(p4) } // only two pictures take part: the one that the light leaves, and the one that it reaches
        if (on) { if (!now) { set(wipe(p, from), false); q.sweep.offsetHeight } set(shape(p), !now) } else set(wipe(p, to), was && !now) }
      q.shade.style.opacity = q.gone ? 0 : on ? 0 : 1 - (1 - T.shade) * (near ? 1 : 1 - SINK)
      put(q.film, { background: `url(ROOT/glow/${day[S.lit].id}.jpg) 0 0/100% 100%`, left: lit.x - .6 * T.reach, top: lit.y - .6 * T.reach, width: lit.w + 1.2 * T.reach, height: lit.h + 1.2 * T.reach, webkitMaskImage: falloff(lit.w, lit.h, .6 * T.reach), webkitMaskSize: '100% 100%', opacity: near && !on && !panels[S.lit].gone && !panels[S.lit].out ? FILM : 0 })
      if (q.closed) put(q.closed, { opacity: P.tall && on ? 0 : 1, display: P.tall && on ? 'none' : '', transform: `translate(${px(p.x + p.w / 2 - 13)},${px(p.y + p.h / 2 - 13)})` }) // nothing takes its place. The closed eye says who closed it
      const t = p.title, quiet = t.quiet ? `<br><span class="quiet">${t.quiet.day ? `<b>${esc(t.quiet.day)}</b>` : ''}${esc(t.quiet.text)}</span>` : '', label = (t.lines.map(esc).join('<br>') + quiet).replace(/\u00a0↗/, `<span class="away">${icon('away', T.title.size * .92, 1.5)}</span>`); if (q.name.innerHTML !== label) q.name.innerHTML = label
      q.name.classList.toggle('tight', t.font === 'tight'); put(q.name, { fontSize: T.title.size, lineHeight: T.title.lead, transform: `translate(${px(t.x)},${px(t.y + slotAbove - caps(T.title.size, T.title.lead))})`, opacity: on || q.out ? 0 : 1, pointerEvents: on || q.out ? 'none' : '' }) })
    // the light on bare ground, in the colours of the picture. It starts where the light was, and moves to where it is
    const g = glows.reverse()[0], last = glows[1], e = .8 * T.reach, spot = p => ({ left: 0, top: 0, width: p.w + 2 * e, height: p.h + 2 * e, transform: `translate(${px(p.x - e)},${px(p.y - e)})` })
    if (P.tall && !now) put(g, { transition: 'none', ...spot(lit), opacity: 0 }) // the light comes where the picture opens
    else if (old && !now) { put(g, { transition: 'none', ...spot(lit), transform: `translate(${px(old.x + old.w / 2 - lit.w / 2 - e)},${px(old.y + old.h / 2 - lit.h / 2 - e)})`, opacity: 0 }); put(last, { transform: `translate(${px(to[0] - (parseFloat(last.style.width) || 0) / 2)},${px(to[1] - (parseFloat(last.style.height) || 0) / 2)})` }) }
    put(g, { background: `url(ROOT/glow/${day[S.lit].id}.jpg) ${e * .6}px ${e * .6}px/calc(100% - ${1.2 * e}px) calc(100% - ${1.2 * e}px) no-repeat` }); g.innerHTML = ''; put(g, { webkitMaskImage: falloff(lit.w, lit.h, e), webkitMaskSize: '100% 100%', background: `url(ROOT/glow/${day[S.lit].id}.jpg) 0 0/100% 100%` }); g.offsetHeight; put(g, { transition: now ? 'none' : '', ...spot(lit) })
    g.style.opacity = panels[S.lit].out ? 0 : panels[S.lit].gone ? .12 : .46; if (P.tall) last.style.transition = 'opacity 110ms linear'; last.style.opacity = 0; cut.move(S); if (tail) beyond.style.transform = `translateY(${S.page}px)` }
  const slotAbove = Math.max(10, CAP * T.title.size) + .085 * T.title.size + .75

  // The page gets as long as it is with this light, and rolls so that the picture under the finger stays there (opens() in layout/stand.mjs).
  // The rolling happens at once, and the page starts from where it was seen: so rows and page move as one.
  function look(i, forced) { if (S && i === S.lit && !forced) return; const before = S, from = scroll.scrollTop, way = !before ? { side: 'below', scroll: 0 } : P.tall ? rolls(before, stands[i].below, from, P.window) : opens(before, stands[i], i, from, P.window), now = !before || still.matches || root.classList.contains('still'), r0 = before?.row
    if (forced && forced !== way.side && !P.tall) { way.side = forced; way.scroll = from } S = stands[i][way.side]; root.style.height = Math.max(P.window, S.length, way.scroll + P.window) + 'px'; scroll.scrollTop = way.scroll; const slid = scroll.scrollTop - from
    if (slid && !now) { put(root, { transition: 'none', transform: `translateY(${slid}px)` }); root.offsetHeight; put(root, { transition: '', transform: 'none' }) }
    // Words never arrive later than their row. When the row opens upwards they ride up with it, out from under its old place; when it opens downwards the next row uncovers them.
    const ride = P.tall && before; say(ride ? before.rows[S.row] - S.rows[S.row] : before && S.side === 'above' && S.row !== r0 ? S.zone.h * .5 : 0, now, ride ? S.rows[r0] - before.rows[r0] : 0); place(before, now); if (!P.tall) see(now); tell() }
  function see(now) { if (!long) return; const p = S.panels[S.lit], z = S.words, top = Math.min(p.y, S.zone.y), foot = Math.max(p.y + p.h, z.plate.y + z.plate.h, z.no ? z.no.y + 8 : 0) + 14, s = scroll.scrollTop, to = top < s ? top : foot > s + P.window ? foot - P.window : s; if (Math.abs(to - s) > 1) scroll.scrollTo({ top: to, behavior: now ? 'auto' : 'smooth' }) }

  // A hand moves the light, and only when it means to. See intent.js
  const aim = P.tall ? null : intent(root, { panelAt: e => panels.findIndex(q => q.el.contains(e.target) || q.name === e.target), target: () => { const [a, , c] = S.words.plate.poly; return { plate: S.words.plate, no: S.words.no, zone: S.zone } }, lit: () => S.lit, look })
  // A second tap on the same spot belongs to the first one, whatever has come to lie under the finger since. In the tall form that is Play or
  // "Not for me", so this listens before everything that can be pressed. A tap that was a second one does nothing, and nobody else hears of it.
  let tap = { x: -99, y: -99, t: 0 }; root.addEventListener('click', e => { const again = e.timeStamp - tap.t < 700 && Math.hypot(e.clientX - tap.x, e.clientY - tap.y) < 24; if (again) { e.stopPropagation(); e.preventDefault() } else tap = { x: e.clientX, y: e.clientY, t: e.timeStamp } }, true)
  root.addEventListener('click', e => { const act = e.target.closest?.('[data-hit]'); if (act && said[1].contains(act) | said[0].contains(act)) return void (window.pressed ??= []).push(act.dataset.hit); const n = panels.findIndex(q => q.el.contains(e.target) || q.name === e.target); if (n >= 0) look(n) }) // here Play and "Not for me" would act
  addEventListener('keydown', e => { const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; if (!d) return; e.preventDefault(); if (d[0]) return look(Math.max(0, Math.min(day.length - 1, S.lit + d[0]))); const p = S.panels[S.lit], near = S.panels.map((q, i) => [q.row === p.row + d[1] ? Math.abs(q.x + q.w / 2 - p.x - p.w / 2) : 1e9, i]).sort((a, b) => a[0] - b[0])[0]; if (near[0] < 1e9) look(near[1]) })

  const strip = tools(view, T, W, long, here ?? null, back), fade = strip.querySelector('.fade'), tell = () => { if (fade) fade.style.opacity = Math.max(0, Math.min(1, (scroll.scrollHeight - P.window - scroll.scrollTop) / 24)) }; scroll.addEventListener('scroll', () => { if (root.offsetHeight > Math.max(P.window, S.length) + 1) root.style.height = Math.max(P.window, S.length, scroll.scrollTop + P.window) + 'px'; tell() }); // the dark beyond the end closes as he rolls back
  if (notice) told(view, T, notice); if (head) headOf(view, head); if (P.offline) root.classList.add('offline'); if (T.clock) text(view, clock, { x: T.pad, y: 10.5, size: 13, kind: 'clock' })
  look(0); if (start) { const p = S.panels[start], foot = p.y + p.h + 60; if (foot > P.window) scroll.scrollTop = foot - P.window; look(start) } if (scrolled) scroll.scrollTop = scrolled < 0 ? S.page - .52 * P.window : scrolled; requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove('still')))
  return { look, scroll, stands, get S() { return S }, aim } }

// One line above the page: what is going on, and what follows from it. It never covers anything, and the page stands lower by its height
function told(view, T, { text: words, more, act }) { const size = T.fact.size + (more || act ? 0 : 1), y = T.top - (T.clock ? 17 : 22), mid = y, el = text(view, words, { x: T.pad, y: y - CAP * size / 2, size, color: 'var(--bone)' }), wide = el.getBoundingClientRect().width
  if (more) text(view, more, { x: T.pad + wide + .8 * size, y: y - CAP * size / 2, size, color: 'var(--third)' }); if (act) put(press(view, act, { x: T.pad + wide + 1.4 * size, mid, size, kind: 'strong' }), { zIndex: 4 }) }

// How light falls off around a box: a soft mask, prepared once for each size
const masks = new Map()
function falloff(w, h, e) { const key = [w, h, e].map(Math.round).join(); if (!masks.has(key)) { const q = 6, c = Object.assign(document.createElement('canvas'), { width: Math.ceil((w + 2 * e) / q), height: Math.ceil((h + 2 * e) / q) }), x = c.getContext('2d'), im = x.createImageData(c.width, c.height)
  for (let j = 0, k = 3; j < c.height; j++) for (let i = 0; i < c.width; i++, k += 4) { const v = Math.max(0, 1 - Math.hypot(Math.max(e - i * q, 0, i * q - e - w), Math.max(e - j * q, 0, j * q - e - h)) / e); im.data[k] = 255 * v * v + Math.random() }
  x.putImageData(im, 0, 0); masks.set(key, `url(${c.toDataURL()})`) } return masks.get(key) }

// Endless mode: the next pages, which sleep (layout/asleep.mjs), and one line where the day has no more. Without `to` it only measures.
const APART = 34, OVER = 74 // px between two pages, so that the cut of one ends clearly before the next one begins; room for the last line
function endless(to, T, after, last) { let y = 0; for (const { day, page: S } of after) { y += APART; if (to) { const layer = add(to, '<div class="abs"></div>', { left: 0, top: y, width: T.w, height: S.length }), edge = (p, v) => CUT * (v - p.h / 2)
      S.panels.forEach((p, i) => { const v = day[i], el = add(layer, '<div class="panel"></div>', { clipPath: poly([[p.x + (p.sl ? edge(p, 0) : 0), p.y], [p.x + p.w + (p.sr ? edge(p, 0) : 0), p.y], [p.x + p.w + (p.sr ? edge(p, p.h) : 0), p.y + p.h], [p.x + (p.sl ? edge(p, p.h) : 0), p.y + p.h]]) })
        add(el, `<img src="ROOT/night/${v.id}.jpg" width="${v.size[0]}" height="${v.size[1]}" alt="">`, { transform: `translate(${p.x + p.crop.left}px,${p.y + p.crop.top}px) scale(${p.crop.W / v.size[0]})` }); add(el, '<div class="shade"></div>', { opacity: 1 - (1 - T.shade) * (1 - SINK) })
        const t = p.title; text(layer, t.lines, { x: t.x, y: t.y + Math.max(10, CAP * T.title.size) + .085 * T.title.size + .75, size: T.title.size, lead: T.title.lead, color: 'var(--wait)', kind: t.font === 'tight' ? 'tight' : '' }) }); drawCut(layer, T, S.length, S.cut.parts.length).move(S) } y += S.length }
  if (last) { if (to && last.more) press(to, last.more, { x: T.pad, mid: y + 30, size: T.fact.size + 1, kind: 'strong' }); else if (to) text(to, last, { x: T.pad, y: y + APART, size: T.fact.size + 1, color: 'var(--second)' }); y += OVER } return y }

// The one cut: a thin, quiet line in its own dark. It begins under a first video that stands alone, else at the top, and it runs unbroken
// through pictures and titles to the end of the page. It catches light only where the lit picture touches it.
function drawCut(to, T, long, pieces = 1) { if (!pieces) return { move() {} } // one video alone: nothing to part
  const half = T.line / 2, bars = Array.from({ length: pieces }, () => add(to, '<div class="cut"></div>', { height: long + 400 })), bead = add(bars[0], '<div class="bead"></div>')
  return { move({ cut: c }) { (c.parts ?? [c]).forEach((p, k) => { bars[k].style.clipPath = poly([[p.x0 - half, p.top - .3], [p.x0 + half, p.top - .3], [p.x1 + half, p.end + .3], [p.x1 - half, p.end + .3]]) })
    if (bead.parentNode !== bars[c.at ?? 0]) bars[c.at ?? 0].append(bead); put(bead, c.light ? { opacity: 1, transform: `translateY(${c.light[0]}px)`, height: c.light[1] - c.light[0] } : { opacity: 0 }) } } }

// The four ways out. Always here: at the foot of the window, on the right, in the same order, on every page
function tools(view, T, W, long, here, back) { const strip = add(view, '<div class="foot"></div>', { left: 0, width: T.w, top: T.h - T.bottom - T.foot, height: T.foot + T.bottom })
  if (long) add(strip, '<div class="abs fade" style="left:0;width:100%;top:-36px;height:36px;background:linear-gradient(#0000,#000);pointer-events:none"></div>') // the page goes on under it
  if (back) key(strip, 'back', { x: T.pad + 11, y: T.foot / 2 }, 24, 1.7) // the way back has its place on the other side of the same strip
  const n = 4, x = T.w - T.pad + 13 - n * T.touch; ['search', 'fresh', 'history', 'settings'].forEach((k, i) => key(strip, k, { x: x + (i + .5) * T.touch, y: T.foot / 2 }, T.icon, 1.6).classList.add('tool', ...(k === here ? ['here'] : []))); return strip }
