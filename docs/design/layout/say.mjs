// PAGES OF WORDS: the start, the first night, settings, what is not for him, the import, a damaged library. They speak like the first page
// does: left of the cut stands what it is, across the cut stands what he can do about it, on the same line. So a page of words is a short
// column of pairs, and it needs no boxes and no rules.
//
//   say(view, { name, rows, door, big, list, find })   rows = [{ what, text, act | choices | word, done }]
//
// act: the one plate of the page. choices: words side by side, the chosen one on bone. word: a quiet way on.
// door: nothing to show yet, so the cut stands open and light falls through. big: the words are the page, not a list of settings.
// find: a line to type in, for a list of more than twenty. What is typed stands where the hint stood, and the rows are those that fit.
// list: many short rows. The page may roll; the cut stands still, and what stands across it slides along it.
import { CAP, CUT, DOWN, room, type } from './type.mjs'
import { chosen, lines, measure } from './titles.mjs'

const READ = 480 // px. A line of words is never wider than this

export function say(view, { name, rows, door, big, list, find }) {
  const T = type(view), wide = T.beside, H = T.h - T.top - T.bottom - T.foot, size = T.fact.size + .8 * T.large, lead = size * 1.36, title = big ? T.focus.size : list ? size : size + 2, half = T.cut / 2, clear = room(title) + 2
  const S = { T, w: T.w, h: H, items: [], door: !!door, list: !!list }
  // the cut makes room for the widest thing that stands across it, where the cut leans farthest: beside the last row that has something to do
  const across = Math.max(0, ...rows.map(r => Math.max(r.act ? plateWide(r.act, T) + half : 0, r.word ? wordWide(r.word, size) + half + clear : 0, r.choices ? cells(r.choices, size).at(-1).end + half + 6 : 0)))
  const deepest = list ? H : 90 + 92 * rows.findLastIndex(r => r.act || r.word || r.choices), c = Math.min(T.w * (wide ? .56 : .635), T.w - T.pad - across - CUT * (deepest - H / 2)), line = y => c + CUT * (y - H / 2); S.line = { top: line(0), end: line(H) }
  const wrap = (text, s, strong, most) => { for (let n = 1; n <= 9; n++) { const t = lines(text, n, v => measure(v, s, strong ? 'strong' : 'text')); if (!t || t[1] <= most || n === 9) return t?.[0] ?? text.split(' ') } }
  let y = (wide ? 40 : 34) - CAP * T.focus.size / 2 // the name stands where every page has it
  const put = (text, s, l, strong, color) => { const most = Math.min(READ, (list ? line(0) : Math.min(line(y), line(y + 150))) - half - clear - T.pad), t = wrap(text, s, strong, most); S.items.push({ kind: 'words', lines: t, x: T.pad, y, size: s, lead: l, strong, color }); y += CAP * s + (t.length - 1) * l }
  // a long name breaks before it reaches the cut
  if (name) { const big = T.focus.size, t = wrap(name, big, true, line(0) - half - room(big) - 2 - T.pad); S.items.push({ kind: 'words', lines: t, x: T.pad, y, size: big, lead: big * 1.13, strong: true, color: 'bone' }); y += CAP * big + (t.length - 1) * big * 1.13 + 3.6 * room(big) } else y = H * (wide ? .30 : .24)
  if (find) { y -= 1.2 * room(T.focus.size); const mid = y + CAP * size / 2, icon = 1.2 * size; S.items.push({ kind: 'field', text: find.text || find.hint, typed: !!find.text, x: T.pad, mid, size, icon, caret: T.pad + icon + 9 + (find.text ? measure(find.text, size) + 2 : 0) }); y = mid + 22 + 1.4 * room(size) }
  for (const row of rows) { const mid = y + CAP * title / 2, tone = row.done ? 'third' : list ? 'second' : 'bone'
    put(row.what, title, title * (big ? 1.16 : 1.25), !list, tone)
    if (row.text) { y += (big ? 1.9 : list ? 1.1 : 1.05) * room(size) + 1; put(row.text, size, lead, false, big ? 'second' : 'third') }
    if (row.act) S.plate = plate(row.act, T, line, half, mid)
    if (row.word) { const at = mid + (row.act ? 52 : 0); S.items.push({ kind: 'press', text: row.word.text, mark: row.word.mark, x: line(at) + half + clear, mid: at, size, color: row.done ? 'bone' : list ? 'third' : 'second' }) }
    if (row.choices) { const h = chosen(size).high, x = line(mid) + half + 6; for (const [i, q] of cells(row.choices, size).entries()) S.items.push({ kind: 'cell', text: q.text, x: x + q.x, y: mid - h / 2, w: q.end - q.x, h, on: i === row.on, size }) }
    y += DOWN * size + (list ? 2.5 : 3.3) * room(size) + (big ? 10 : 0) }
  S.length = y; return S }

const wordWide = ({ text, mark }, size) => measure(text, size) + (mark ? 1.3 * size + 8 : 0)
function cells(texts, size) { let x = 0; return texts.map(text => { const w = Math.ceil(measure(text, size, 'strong') + 2 * chosen(size).side), q = { text, x, end: x + w }; x += w; return q }) }
const plateSize = T => (T.beside ? 17 : 16) * Math.min(T.large, 1.25), plateWide = ({ text, mark }, T) => Math.ceil(measure(text, plateSize(T), 'strong') + (mark ? 1.15 * plateSize(T) + 8 : 0) + 42)
function plate({ text, mark }, T, line, half, mid) { const size = plateSize(T), h = Math.max(T.words.plate, 44), y = Math.round(mid - h / 2), inner = v => line(v) + half, w = plateWide({ text, mark }, T), outer = Math.min(T.w, inner(mid) + w)
  return { text, mark: mark ?? '', size, tri: 0, y, h, poly: [[inner(y), y], [outer, y], [outer, y + h], [inner(y + h), y + h]] } }
