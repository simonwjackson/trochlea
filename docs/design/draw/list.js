// A list. stands[i] is the layout with the light on row i (layout/list.mjs), for every row whose picture is at hand.
function listPage(view, stands, rows, lit, { clock = '07:10', here, none, scrolled } = {}) {
  let L = stands[lit] ?? stands[-1]; const { T, head } = L, beside = L.kind === 'beside', stage = add(view, '<div class="side"></div>') // the picture and its light lie under the words
  const top = T.top, scroll = add(view, '<div class="scroll" tabindex="-1"></div>', { top, width: beside && L.panel ? L.cut.x - CUT * L.cut.y : L.w, height: L.bottom - top }), sheet = add(scroll, '<div class="abs"></div>', { left: 0, right: 0, top: -top, height: L.length })
  const inside = beside ? stage : add(sheet, '<div class="abs" style="left:0;top:0;width:100%"></div>'), words = add(sheet, '<div class="abs" style="left:0;top:0;width:100%"></div>', { '--reach': (L.lead + L.gap - CAP * L.size) / 2 + 'px' })
  // the head stands still. What scrolls away sinks into the dark behind it
  const veil = add(view, '<div class="abs veil" style="left:0;opacity:0;transition:opacity 120ms;background:linear-gradient(#000 calc(100% - 20px),#0000);pointer-events:none"></div>', { top: T.top, height: head.bottom - T.top + 8, width: beside ? L.cut.x - CUT * L.cut.y - 14 : L.w }); scroll.addEventListener('scroll', () => veil.style.opacity = Math.min(1, scroll.scrollTop / 24))
  if (T.top) text(view, clock, { x: T.pad, y: 10.5, size: 13, kind: 'clock' })
  headOf(view, L)
  // the rows, each written twice: as it waits, and in the light
  const color = { title: 'var(--second)', by: 'var(--third)', when: 'var(--third)' }
  const els = rows.map((r, i) => { const el = add(words, '<div class="row"><div class="waiting"></div><div class="shining"></div></div>'), wait = stands[i === 0 ? stands.findLastIndex((s, k) => s && k !== 0) : stands.findIndex((s, k) => s && k !== i)] ?? stands[-1], w = wait.rows[i], gone = r.state === 'watched'
    const write = (to, q, size, lead, on) => q.runs.forEach(t => text(to, t.text, { x: q.x + t.x, y: t.line * lead, size, lead, kind: t.font === 'text' ? '' : t.font, color: on ? 'var(--bone)' : t.kind === 'when' && r.left ? 'var(--second)' : gone ? t.kind === 'title' ? 'var(--third)' : 'var(--gone)' : color[t.kind] }))
    write(el.children[0], w, L.size, L.lead); if (stands[i]) { const s = stands[i].rows[i]; write(el.children[1], s, s.size, s.lead, true) }
    const when = L.rows[i].when; if (when) text(el, when.text, { x: when.x, y: 0, size: L.size, color: r.left ? 'var(--second)' : 'var(--third)' }); el.dataset.hit = r.title.slice(0, 20); return el })
  const marks = (L.marks ?? []).map(m => text(words, m.text, { x: m.x, y: 0, size: L.size, color: 'var(--third)' }))
  const more = L.more && press(words, L.more.text, { x: L.more.x, mid: 0, size: L.size + 1, kind: 'strong' })
  let shot = null
  function picture() { const P = L.panel, v = rows[L.lit]; if (shot) { const old = shot; old.style.opacity = 0; setTimeout(() => old.remove(), 260) } if (!P) return
    const el = shot = add(inside, '<div class="abs fades" style="left:0;top:0;width:100%;height:100%"></div>'), gone = v.state === 'watched', reach = .7 * T.reach, d = SLOPE * P.h / 2
    add(el, '<div class="abs glow on"></div>', { left: P.x - reach, top: P.y - reach, width: P.w + 2 * reach, height: P.h + 2 * reach, background: `url(ROOT/glow/${v.id}.jpg) 0 0/100% 100%`, webkitMaskImage: falloff(P.w, P.h, reach), webkitMaskSize: '100% 100%', opacity: gone ? .1 : .42 })
    if (L.blade) { const b = L.blade, half = T.line / 2; add(el, '<div class="abs cut lit" style="inset:0;height:100%"></div>', { height: b.y + b.h, clipPath: poly([[b.x - CUT * b.h / 2 - half, b.y], [b.x - CUT * b.h / 2 + half, b.y], [b.x + CUT * b.h / 2 + half, b.y + b.h], [b.x + CUT * b.h / 2 - half, b.y + b.h]]) }) }
    const x0 = P.sl ? P.x - d : P.x, w = P.w + d, edge = (x, y) => x + CUT * (y - P.h / 2), lean = CUT * P.h / 2, whole = poly(P.sl ? [[d - lean, 0], [w, 0], [w, P.h], [d + lean, P.h]] : [[0, 0], [P.w - lean, 0], [P.w + lean, P.h], [0, P.h]]) // the panel, cut on one side
    const image = (dir, clip, opacity = 1) => add(add(el, '<div class="shot"></div>', { left: x0, top: P.y, width: w, height: P.h, clipPath: clip, opacity }), `<img src="ROOT/${dir}/${v.id}.jpg" width="${v.size[0]}" alt="">`, { transform: `translate(${P.x - x0 + P.crop.left}px,${P.crop.top}px) scale(${P.crop.W / v.size[0]})` })
    if (P.part || gone) image('night', whole, gone ? .8 : 1); if (gone) return after(el)
    if (!P.part) image('lit', whole)
    else { const at = P.x - x0 + P.part * P.w; image('lit', poly([[P.sl ? d - lean : 0, 0], [edge(at, 0), 0], [edge(at, P.h), P.h], [P.sl ? d + lean : 0, P.h]])); add(el, '<div class="abs now" style="background:var(--bone)"></div>', { left: x0, top: P.y, width: w, height: P.h, clipPath: poly([[edge(at, 0) - 1.5, 0], [edge(at, 0) + 1.5, 0], [edge(at, P.h) + 1.5, P.h], [edge(at, P.h) - 1.5, P.h]]) }) }
    after(el) }
  function after(el) { const v = rows[L.lit]; el.style.pointerEvents = 'auto'; el.style.height = 0; plate(el, { ...L.plate, mark: v.mark }); const b = L.by; if (b.text) press(el, b.text, { x: b.x, mid: b.y + CAP * b.size / 2, size: b.size, color: 'var(--second)', w: b.w + 1 })
    if (L.follow) press(el, L.follow.text, { x: L.follow.x, mid: L.follow.y, size: L.follow.size, kind: 'strong', mark: L.follow.on ? 'check' : 'plus' }); if (L.no) press(el, L.no.text, { x: L.no.x, mid: L.no.y, size: L.no.size, color: L.no.sure ? 'var(--bone)' : 'var(--third)', kind: L.no.sure ? 'strong' : '', mark: L.no.text === 'Not for me' && 'shut' }) }
  function place() { els.forEach((el, i) => { const q = L.rows[i]; put(el, { transform: `translateY(${q.y}px)`, height: q.h }); el.classList.toggle('on', q.on === true) }); marks.forEach((m, k) => { const q = L.marks[k]; if (q) m.style.transform = `translateY(${q.y}px)` }); if (more) more.style.transform = `translateY(${L.more.y + CAP * L.size / 2}px)`; sheet.style.height = L.length + 'px'; picture(); blade?.move(L) }
  const blade = beside && L.panel ? drawBlade(stage, L) : null
  function look(i) { if (!stands[i] || L.lit === i) return; L = stands[i]; place() }
  place(); blade?.move(L); els.forEach((el, i) => { el.addEventListener('click', () => look(i)); el.addEventListener('pointermove', e => { if (e.pointerType === 'mouse' && (e.movementX || e.movementY)) look(i) }) })
  addEventListener('keydown', e => { const d = { ArrowUp: -1, ArrowDown: 1 }[e.key]; if (d) { e.preventDefault(); let i = L.lit + d; while (i >= 0 && i < rows.length && !stands[i]) i += d; look(i) } })
  tools(view, T, L.w, false, here, true); if (L.none) { text(words, none.what, { x: L.none.x, y: L.none.y, size: L.size + 2, kind: 'strong' }); text(words, none.text, { x: L.none.x, y: L.none.y + 2.1 * L.size, size: L.size, color: 'var(--second)' }); if (none.act) press(words, none.act, { x: L.none.x, mid: L.none.y + 4.9 * L.size, size: L.size, color: 'var(--bone)' }) } if (L.length > L.bottom) add(view, '<div class="abs fade"></div>', { left: 0, width: beside ? L.cut.end - 14 : L.w, top: L.bottom - 40, height: 40, background: 'linear-gradient(#0000, #000)', pointerEvents: 'none' })
  if (scrolled) scroll.scrollTop = scrolled
  return { look, scroll, stands } }

// The cut of a wide list parts the words from the picture over the whole height, and catches light only beside the picture
function drawBlade(to, L) { const cut = drawCut(to, L.T, L.h); return { move: L => cut.move({ cut: { top: 0, end: L.bottom, x0: L.cut.x - CUT * L.cut.y, x1: L.cut.x + CUT * (L.bottom - L.cut.y), light: L.panel ? [L.panel.y, L.panel.y + L.panel.h] : null } }) } }

// The head of a list, in both forms: where he is, or what he looks for, whether he follows it, and the filters as words
function headOf(view, L) { const { head } = L
  text(view, head.name.text, { x: head.x, y: head.name.y, size: head.name.size, kind: 'strong' })
  if (head.field) add(view, '<div class="abs caret" style="background:var(--bone)"></div>', { left: head.caret, top: head.name.y - .2 * head.name.size, width: 2, height: 1.1 * head.name.size })
  if (head.follow) press(view, head.follow.text, { x: head.follow.x, mid: head.follow.y, size: head.follow.size, kind: 'strong', mark: head.follow.on ? 'check' : 'plus' })
  for (const f of head.filters ?? []) { if (f.plate) add(view, '<div class="abs chosen" style="background:var(--bone)"></div>', { left: f.x - head.plated.side, top: f.y - head.plated.high / 2, width: f.w + 2 * head.plated.side, height: head.plated.high, clipPath: plateShape(f.w + 2 * head.plated.side, head.plated.high, 'both') }); press(view, f.text, { x: f.x, mid: f.y, size: L.size, color: f.plate ? '#000' : f.quiet ? 'var(--third)' : 'var(--bone)', kind: f.plate ? 'strong' : '' }) } }
