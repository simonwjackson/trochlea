// A LIST: what he went to on purpose. New, History, Search, a channel.
//
//   list(view, content, lit)   content = { head, rows, more }, lit = the row in the light
//
// The first page turned around. There the pictures wait in the dark and the words come with the light. Here the words wait, because
// he is looking for something by name, and the picture comes with the light. So there is one picture, and it is large enough to mean something.
//
//   beside   wide windows: the words left of the cut, the picture right of it. It slides along the cut to stay level with its row
//   inline   narrow windows: the row in the light opens and holds its picture. The play plate is what the cut leaves over of it
import { CAP, CUT, DOWN, SLOPE, clamp, room, type } from './type.mjs'
import { crop } from './crop.mjs'
import { chosen, lines, measure } from './titles.mjs'

const LEVEL = .53         // where the cut stands at half the height of a wide window
const PIECE = .70         // how much of a narrow window the picture takes, at half its height. The rest is for the plate
const FADE = 40           // the height over which a list that goes on sinks into the dark

export function list(view, content, lit = 0) {
  const T = type(view), beside = T.beside && view.h >= 420, L = { T, kind: beside ? 'beside' : 'inline', w: view.w, h: view.h, top: T.top, bottom: view.h - T.bottom - T.foot, lit }
  L.size = (T.fact.size + .8 * T.large); L.lead = L.size * 1.26
  L.gap = Math.max(T.touch - 4 - L.lead, 1.9 * room(L.size)) // between two rows, so that each row is at least 44 px to a finger
  L.head = head(L, content.head, content.rows)
  return beside ? placeBeside(L, content) : placeInline(L, content) }

// ---- the head: the way back, and where he is
function head(L, { name, field, follow, filters }, rows) {
  const { T } = L, big = T.focus.size, y = L.top + (T.beside ? 40 : 34), when = Math.max(0, ...rows.map(r => measure(r.when ?? '', L.size)))
  const x = T.pad + (L.kind === 'beside' && when ? when + 22 : 0) // titles and the name of the page share one left edge
  const H = { y, x, name: { text: name ?? field ?? '', size: big, y: y - CAP * big / 2 }, bottom: y + CAP * big / 2 + 2.1 * room(big) }
  if (follow) { const text = follow.on ? 'Following' : 'Follow'; H.follow = { text, on: follow.on, size: L.size, x: x + measure(name, big, 'strong') + 1.6 * room(big), y, w: 21 + measure(text, L.size, 'strong') } }
  if (field !== undefined) { H.caret = x + measure(field, big, 'strong') + 3; H.field = true }
  if (filters) { // words, not menus: what is chosen is said, and a tap opens the choices in their place
    let at = L.kind === 'beside' ? x : T.pad, line = H.bottom + CAP * L.size / 2 - (L.kind === 'beside' ? 2 : 4) + (filters.some(f => f.open) ? 6 : 0); H.filters = []; const plated = H.plated = chosen(L.size)
    for (const f of filters) { const open = f.open, items = open ? f.choices : [f.choices[f.on]]
      items.forEach((text, i) => { const on = open ? i === f.on : true, w = measure(text, L.size), plate = open && on; if (at + w > L.w * (L.kind === 'beside' ? LEVEL - .06 : 1) - T.pad) { at = L.kind === 'beside' ? x : T.pad; line += T.touch - 3 }
        H.filters.push({ text, x: at + (plate ? plated.side : 0), y: line, w, on, plate, quiet: !open && f.on === 0 || open && !on }); at += w + (plate ? 2 * plated.side : 0) + 1.9 * room(L.size) }); if (open) { at = L.kind === 'beside' ? x : T.pad; line += T.touch - 3 } }
    H.bottom = line + CAP * L.size / 2 + 3 * room(L.size) }
  return H }

// ---- the words of one row: the title, and behind it, quieter, whose it is. The name gives way first, then the end of the title.
function run(row, width, size, most, wideWhen) {
  const by = [row.by, wideWhen ? row.when : null].filter(Boolean), t = measure, gap = 14, out = []
  const title = fit(row.title, width, size, most), last = title.lines.at(-1); let x = t(last, size, title.font), y = title.lines.length - 1
  title.lines.forEach((text, i) => out.push({ text, x: 0, line: i, kind: 'title', font: title.font }))
  by.forEach((text, i) => { let w = t(text, size); if (x + gap + w > width) { if (y + 1 < most) { y++; x = -gap } else if (width - x - gap > 60) { while (t(text + '…', size) > width - x - gap) text = text.slice(0, -1).trimEnd(); text += '…'; w = t(text, size) } else return }
    out.push({ text, x: x + gap, line: y, kind: i ? 'when' : 'by', font: 'text' }); x += gap + w })
  return { runs: out, lines: y + 1 } }
function fit(text, width, size, most, font = 'text') { // as few lines as possible, each as full as it goes
  const words = text.split(' '), out = ['']; const wide = s => measure(s, size, font)
  for (const w of words) { const next = out.at(-1) ? out.at(-1) + ' ' + w : w; if (wide(next) <= width || !out.at(-1)) out[out.length - 1] = next; else out.push(w) }
  if (out.length <= most) return { lines: out, font }
  if (font === 'text') return fit(text, width, size, most, 'tight')
  let end = out[most - 1]; while (end.includes(' ') && wide(end + '…') > width) end = end.slice(0, end.lastIndexOf(' ')); return { lines: [...out.slice(0, most - 1), end.replace(/[\s,:;&.–-]+$/, '') + '…'], font } }

// ---- wide: words | picture
function placeBeside(L, { rows, more }) {
  const { T, head } = L, g = T.cut / 2; L.cut = { x: L.w * LEVEL, y: L.h / 2, top: L.w * LEVEL - CUT * L.h / 2, end: L.w * LEVEL + CUT * L.h / 2 }; const cut = y => L.cut.x + CUT * (y - L.cut.y)
  const width = Math.min(cut(head.y), cut(L.bottom)) - g - 1.6 * room(L.size) - head.x; let y = head.bottom; L.rows = []
  rows.forEach((r, i) => { if (r.apart) y += 1.6 * L.gap; const on = i === L.lit, words = on ? { ...lit(r, width, L.size + .5), on } : run(r, width, L.size, 2), h = CAP * L.size + (words.lines - 1) * L.lead
    L.rows.push({ i, y, h, x: head.x, when: r.when && (i === 0 || r.when !== rows[i - 1].when ) ? { x: T.pad, text: r.when } : null, ...words }); y += h + L.lead - CAP * L.size + L.gap })
  L.more = more ? { x: head.x, y, text: 'More' } : null; L.length = y + (more ? CAP * L.size : -L.gap) + 2 * room(L.size)
  if (!rows.length) return nothing(L)
  if (L.lit < 0) return L
  const v = rows[L.lit], q = L.rows[L.lit], w0 = L.w - cut(L.h * .3), ph = clamp(180, w0 / (16 / 9), L.h * .58), under = 1.5 * room(T.fact.size), plate = plateOf(v, T), block = ph + under + plate.h + under
  const first = L.rows[0].y, last = Math.min(L.rows.at(-1).y, L.bottom - 30), part = last > first ? clamp(0, (q.y - first) / (last - first), 1) : 0, py = Math.round(part * (L.bottom - block)) // level with its row
  const x = cut(py + ph / 2) + g, w = L.w - x; L.panel = { x, y: py, w, h: ph, sl: 1, sr: 0, crop: shot(v, w, ph, 1, 0), part: v.left }
  const foot = cut(py + ph + under) + g + room(T.fact.size) + 4, mid = py + ph + under + plate.h / 2; L.plate = { ...plate, x: foot, y: mid - plate.h / 2, slant: 'right' }
  acts(L, v, foot + plate.w + 26, L.w - T.pad, mid); return L }

// ---- narrow: the row opens. Its picture ends at the cut, and the plate is the piece beyond it
function placeInline(L, { rows, more, grouped }) {
  const { T, head } = L, x = T.pad, width = L.w - 2 * T.pad, big = T.focus.size, g = T.cut; let y = head.bottom, before = null; L.rows = []; L.marks = []
  rows.forEach((r, i) => { const mark = grouped && !r.left && r.when !== before; if (mark) { if (i) y += .5 * L.gap; L.marks.push({ text: r.when, x, y }); y += CAP * L.size + .8 * L.gap } before = r.left ? null : r.when; if (r.apart && !mark) y += .8 * L.gap
    if (i === L.lit) { const on = lit(r, width, big), tall = CAP * big + (on.lines - 1) * on.lead; L.rows.push({ i, y, h: tall, x, ...on, on: true }); y += tall + 1.25 * room(big) + DOWN * big
      const pw = Math.min(L.w * PIECE, .46 * (L.bottom - L.top) * 16 / 9), ph = Math.round(pw / (16 / 9)), plate = plateOf(r, T), edge = yy => pw + CUT * (yy - ph / 2), high = Math.max(plate.h, 48), py = y + ph - high
      L.panel = { x: 0, y, w: pw, h: ph, sl: 0, sr: 1, crop: shot(r, pw, ph, 0, 1), part: r.left }
      const px = edge(ph) + g, slant = SLOPE * high; L.blade = { x: pw + g / 2, y, h: ph }; L.plate = { ...plate, h: high, x: px, y: py, w: Math.min(L.w - px, 210), slant: 'left', shift: slant }
      const line = y + ph + 1.35 * room(T.fact.size) + CAP * T.fact.size / 2; acts(L, r, x, L.w - T.pad, line); y = line + CAP * T.fact.size / 2 + DOWN * T.fact.size + 1.55 * L.gap; return }
    const words = run(r, width, L.size, 2, !grouped || r.left), h = CAP * L.size + (words.lines - 1) * L.lead; L.rows.push({ i, y, h, x, ...words }); y += h + L.lead - CAP * L.size + L.gap })
  if (!rows.length) return nothing(L)
  L.more = more ? { x, y, text: 'More' } : null; L.length = y + (more ? CAP * L.size : -L.gap) + 2 * room(L.size); return L }

// Nothing found: said in the place of the first row
function nothing(L) { L.none = { x: L.head.x, y: L.head.bottom + 8 }; L.more = null; L.length = L.head.bottom + 100; return L }

// ---- shared
const lit = (r, width, size) => { let l; for (let n = 1; n <= 4 && !l; n++) { const t = lines(r.title, n, s => measure(s, size, 'strong')); if (t && t[1] <= width) l = t[0] } l ??= r.title.split(' ')
  return { runs: l.map((text, i) => ({ text, x: 0, line: i, kind: 'title', font: 'strong' })), lines: l.length, size, lead: size * 1.2 } }
const shot = (v, w, h, sl, sr) => { const c = crop(v.look, w, h, sl, sr, null, true); return { W: c.W, left: c.left, top: c.top } }
function plateOf(v, T) { const size = (T.beside ? 17 : 16) * Math.min(T.large, 1.25), text = v.plate ?? v.length, tri = .75 * size; return { text, size, tri, w: Math.ceil(measure(text, size, 'strong') + tri + 8 + 40), h: T.words.plate } }
// whose it is, and what he can do. On the left the channel, at the end the one way to be rid of it
function acts(L, v, x, end, mid) { const { T } = L, size = T.fact.size, y = mid - CAP * size / 2; let at = x
  const no = v.act ? { text: v.act, sure: v.sure, w: measure(v.act, size, v.sure ? 'strong' : 'text') + (v.act === 'Not for me' ? 21 : 0), y: mid } : null; if (no) no.x = end - no.w; const free = (no ? no.x - 24 : end) - x, follow = v.follows === undefined ? null : { on: v.follows, text: v.follows ? 'Following' : 'Follow' }; if (follow) follow.w = 21 + measure(follow.text, size, 'strong')
  L.by = { text: v.by, x: at, y, size, w: Math.min(measure(v.by, size), free - (follow ? follow.w + 16 : 0)) }; at += L.by.w + 16; if (follow) L.follow = { ...follow, x: at, y: mid, size }; if (no) L.no = { ...no, size } }
