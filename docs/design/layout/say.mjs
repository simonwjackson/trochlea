// PAGES OF WORDS: the start, the import, settings. One column, read from the top, and never more than one plate.
//
//   say(view, { head, big, text, steps, plate, other, settings, door })
//
// door: only the start has it. The cut stands open by a hand's breadth and light falls through, because there is nothing to show yet.
import { CAP, CUT, DOWN, room, type } from './type.mjs'
import { lines, measure } from './titles.mjs'

const READ = 520 // px. A line of words is never wider than this

export function say(view, c) {
  const T = type(view), wide = T.beside, size = T.fact.size + .8 * T.large, lead = size * 1.38, big = T.focus.size * (c.door ? 1.25 : 1), S = { T, w: T.w, h: T.h, size, lead, items: [] }
  const x = c.head && wide ? T.pad + 40 : c.door && wide ? 4 * T.pad : T.pad, edge = c.door ? T.w * (wide ? .60 : .80) : T.w, width = Math.min(READ, edge - x - (c.door ? .07 * T.h : 0) - T.pad), y0 = T.top + (wide ? 40 : 34)
  if (c.head) S.head = { back: { x: T.pad + 11, y: y0, s: T.touch }, x: T.pad + 40, size: T.focus.size, y: y0 - CAP * T.focus.size / 2, text: c.head }
  if (c.door) S.door = { x: edge, y: T.h / 2 }
  let y = c.head ? y0 + CAP * T.focus.size / 2 + 3.4 * room(T.focus.size) : T.top + (T.h - T.top) * (wide ? .30 : .26)
  const put = (kind, text, s, l, font, color, w = width, at = x) => { let t = null; for (let n = 1; n <= 9 && !t; n++) { t = lines(text, n, v => measure(v, s, font === 'strong' ? 'strong' : 'text')); if (t && t[1] > w) t = null } S.items.push({ kind, lines: t[0], x: at, y, size: s, lead: l, font, color }); y += CAP * s + (t[0].length - 1) * l }
  if (c.big) { put('words', c.big, big, big * 1.2, 'strong', 'bone'); y += 2 * room(big) }
  for (const p of c.text ?? []) { put('words', p, size, lead, 'text', 'second'); y += 1.9 * room(size) }
  if (c.steps) { y += .4 * room(size); c.steps.forEach((p, i) => { S.items.push({ kind: 'words', lines: [String(i + 1)], x, y, size, lead, font: 'text', color: 'third' }); put('words', p, size, lead, 'text', 'second', width - 28, x + 28); y += 1.9 * room(size) }) }
  if (c.plate) { y += .9 * room(size); const s = (wide ? 17 : 16) * Math.min(T.large, 1.25), h = Math.max(T.words.plate, 44), w = Math.ceil(measure(c.plate.text, s, 'strong') + (c.plate.mark ? 1.15 * s + 8 : 0) + 44); S.plate = { ...c.plate, x, y, w, h, size: s, slant: 'right' }; y += h + 1.5 * room(size) }
  if (c.other) { S.other = { ...c.other, x, mid: y + T.touch / 2 - 6, size }; y += T.touch }
  if (c.settings) for (const o of c.settings) { const right = Math.min(T.w - T.pad, x + READ), h = 34 * Math.min(T.large, 1.4), cell = o.choices?.map(t => Math.ceil(measure(t, size, 'strong') + 30)), all = cell ? cell.reduce((a, b) => a + b, 0) : 0, note = o.note && put.bind(null)
    const top = y; put('words', o.name, size + .5, lead, 'strong', 'bone', right - x - all - 24); if (o.note) { y += .8 * room(size) + 2; put('words', o.note, size, lead, 'text', 'third', right - x - all - 24) }
    if (cell) { let at = right - all; const mid = top + (y - top) / 2; o.choices.forEach((text, i) => { S.items.push({ kind: 'cell', text, x: at, y: mid - h / 2, w: cell[i], h, on: i === o.on, size }); at += cell[i] }) }
    else S.items.push({ kind: 'go', text: o.name, x, y: top - 14, w: right - x, h: y - top + 28 })
    y += 3.2 * room(size) + DOWN * size }
  if (c.foot) S.items.push({ kind: 'words', lines: [c.foot], x, y: T.h - T.bottom - 2 * room(size) - CAP * size, size, lead, font: 'text', color: 'third' })
  return S }
