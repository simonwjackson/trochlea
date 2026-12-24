// PAGES OF WORDS: the start, the import, settings. They speak like the first page does: left of the cut stands what it is, across the
// cut stands what he can do about it, on the same line. So a page of words is a short column of pairs, and it needs no boxes and no rules.
//
//   say(view, { name, rows, door })   rows = [{ what, text, act | choices | word }]
//
// act: the one plate of the page. choices: words side by side, the chosen one on bone. word: a quiet way on.
// door: the start has nothing to show yet, so the cut stands open and light falls through.
import { CAP, CUT, DOWN, room, type } from './type.mjs'
import { lines, measure } from './titles.mjs'

const READ = 480 // px. A line of words is never wider than this

// How far down the last row with something to do stands, about: the cut leans, so there the side right of it is narrowest
const deepest = rows => 90 + 92 * rows.findLastIndex(r => r.act || r.word || r.choices)

export function say(view, { name, rows, door, big }) {
  const T = type(view), wide = T.beside, H = T.h - T.top - T.bottom - T.foot, size = T.fact.size + .8 * T.large, lead = size * 1.36, title = big ? T.focus.size * 1.12 : size + 2, half = T.cut / 2, clear = room(title) + 2
  const S = { T, w: T.w, h: H, items: [], door: !!door, line: null }, across = Math.max(...rows.map(r => Math.max(r.act ? plateWide(r.act, T) + half : 0, r.word ? measure(r.word.text, size) + (r.word.mark ? 1.3 * size + 8 : 0) + half + clear : 0, r.choices ? r.choices.reduce((a, t) => a + measure(t, size, 'strong') + 26, half + 6) : 0)))
  const c = Math.min(T.w * (wide ? .56 : .635), T.w - T.pad - across - CUT * (deepest(rows) - H / 2)), line = y => c + CUT * (y - H / 2); S.line = { top: line(0), end: line(H) }
  let y = wide ? 40 - CAP * T.focus.size / 2 : 34 - CAP * T.focus.size / 2 // the name stands where every page has it
  if (name) { S.items.push({ kind: 'words', lines: [name], x: T.pad, y, size: T.focus.size, lead: T.focus.size, strong: true, color: 'bone' }); y += CAP * T.focus.size + 3.6 * room(T.focus.size) } else y = H * (wide ? .30 : .24)
  for (const row of rows) { const top = y, x = T.pad, most = Math.min(READ, Math.min(line(y), line(y + 150)) - half - clear - x), put = (text, s, l, strong, color) => { let t = null; for (let n = 1; n <= 9 && !t; n++) { t = lines(text, n, v => measure(v, s, strong ? 'strong' : 'text')); if (t && t[1] > most) t = null } S.items.push({ kind: 'words', lines: t[0], x, y, size: s, lead: l, strong, color }); y += CAP * s + (t[0].length - 1) * l }
    put(row.what, title, title * (big ? 1.16 : 1.25), true, 'bone'); const mid = top + CAP * title / 2
    for (const t of [row.text ?? []].flat()) { y += (big ? 1.9 : 1.05) * room(size) + 1; put(t, size, lead, false, big ? 'second' : 'third') }
    if (row.act) S.plate = plate(row.act, T, line, half, mid, 'strong'); if (row.word) S.items.push({ kind: 'press', text: row.word.text, mark: row.word.mark, x: line(mid + (row.act ? 52 : 0)) + half + clear, mid: mid + (row.act ? 52 : 0), size })
    if (row.choices) { const h = 32 * Math.min(T.large, 1.4); let at = line(mid) + half + 6; row.choices.forEach((text, i) => { const w = Math.ceil(measure(text, size, 'strong') + 26); S.items.push({ kind: 'cell', text, x: at, y: mid - h / 2, w, h, on: i === row.on, size }); at += w }) }
    y += DOWN * size + 3.3 * room(size) + (big ? 10 : 0) }
  return S }

const plateSize = T => (T.beside ? 17 : 16) * Math.min(T.large, 1.25), plateWide = ({ text, mark }, T) => Math.ceil(measure(text, plateSize(T), 'strong') + (mark ? 1.15 * plateSize(T) + 8 : 0) + 42) // what stands across the cut must fit there, so the cut makes room for it
function plate({ text, mark }, T, line, half, mid) { const size = plateSize(T), h = Math.max(T.words.plate, 44), y = Math.round(mid - h / 2), inner = v => line(v) + half, w = plateWide({ text, mark }, T), outer = Math.min(T.w, inner(mid) + w)
  return { text, mark: mark ?? '', size, tri: 0, y, h, poly: [[inner(y), y], [outer, y], [outer, y + h], [inner(y + h), y + h]] } }
