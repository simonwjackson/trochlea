// A page of words (layout/say.mjs)
function sayPage(view, S, { clock = '07:10' } = {}) { const { T } = S, tone = { bone: 'var(--bone)', second: 'var(--second)', third: 'var(--third)' }
  if (S.door) { const { x, y } = S.door, at = v => x + CUT * (v - y), under = add(view, '<div class="side"></div>'), reach = .8 * T.reach, step = 40 // the light through the cut, in one soft picture
    const c = Object.assign(document.createElement('canvas'), { width: Math.ceil(S.w / 4), height: Math.ceil(S.h / 4) }), g = c.getContext('2d'), im = g.createImageData(c.width, c.height)
    for (let j = 0, k = 0; j < c.height; j++) for (let i = 0; i < c.width; i++, k += 4) { const d = i * 4 - at(j * 4), v = Math.max(0, 1 - Math.abs(d) / (d < 0 ? 2.1 * reach : reach)); im.data.set([244, 226, 196, 255 * .30 * v * v * v + Math.random()], k) } g.putImageData(im, 0, 0)
    add(under, '<div class="abs glow on" style="inset:0"></div>', { background: `url(${c.toDataURL()}) 0 0/100% 100%` }); add(under, '<div class="abs door" style="inset:0;background:var(--bone)"></div>', { clipPath: poly([[at(0) - 2, 0], [at(0) + 2, 0], [at(S.h) + 2, S.h], [at(S.h) - 2, S.h]]) }) }
  if (T.top) text(view, clock, { x: T.pad, y: 10.5, size: 13, kind: 'clock' })
  if (S.head) { key(view, 'back', S.head.back); text(view, S.head.text, { x: S.head.x, y: S.head.y, size: S.head.size, kind: 'strong' }) }
  for (const q of S.items) {
    if (q.kind === 'words') text(view, q.lines, { x: q.x, y: q.y, size: q.size, lead: q.lead, kind: q.font === 'strong' ? 'strong' : '', color: tone[q.color] })
    if (q.kind === 'go') add(view, `<div class="abs" role="button" data-hit="${esc(q.text)}"></div>`, { left: q.x - 8, top: q.y, width: q.w + 16, height: q.h })
    if (q.kind === 'cell') { if (q.on) add(view, '<div class="abs chosen" style="background:var(--bone)"></div>', { left: q.x, top: q.y, width: q.w, height: q.h, clipPath: plateShape(q.w, q.h, 'both') }); add(view, `<div class="key" role="button" data-hit="${esc(q.text)}"><span class="${q.on ? 'strong' : 'plain'}" style="font-size:${q.size}px;color:${q.on ? '#000' : 'var(--third)'}">${esc(q.text)}</span></div>`, { left: q.x, top: q.y + q.h / 2 - 22, width: q.w, height: 44 }) } }
  if (S.plate) plate(view, { ...S.plate, mark: S.plate.mark ?? '' })
  if (S.other) press(view, S.other.text, { x: S.other.x, mid: S.other.mid, size: S.other.size, mark: S.other.mark, color: 'var(--bone)' }) }
