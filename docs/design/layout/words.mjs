// THE WORDS OF THE VIDEO IN THE LIGHT: what it is, whose it is, why he sees it, Play, and "Not for me".
// They stand together, right under (or over) their own picture, on its side of the cut. Nothing of them ever stands across the cut.
//
//   arrange(video, T, width, spare)   how they stand in a given width, from their own corner. Pure. spare: the height that is there anyway
//   place(block, x, y, end)    the same block somewhere on the page
//   inPlace(video, T, width, span), placeIn(block, T, x, y)   the same two for the tall form, where the words stand in the place of the picture
//
// Three ways to stand. The lowest one that keeps the title large is taken; where there is height to spare, the one with the largest title:
//   row     title | Play | Not for me      wide
//   beside  title | Play over Not for me   full width of a phone, or one side of a desktop
//   stack   title over Play, Not for me    one side of a phone
import { CAP, CUT, room } from './type.mjs'
import { lines, measure } from './titles.mjs'

const SIZES = [1, .93, .86, .78], MOST = 5   // the title steps down in size before a word of it is lost
const SMALLER = 75, THIRD = 10               // what a smaller title and each line after the second are worth, in px of height

export function arrange(video, T, width, spare = 0) {
  const v = said(video), act = actions(video, T), out = []
  const row = act.plate.w + (act.no ? 24 + act.no.w : 0), column = Math.max(act.plate.w, act.no?.w ?? 0), gap = 1.9 * room(T.fact.size) + 4
  if (T.beside) for (const t of texts(v, T, width - gap - row)) out.push({ ...t, kind: 'row', h: Math.max(t.h, act.plate.h), w: t.w + gap + row })
  if (act.no) for (const t of texts(v, T, width - gap - column)) out.push({ ...t, kind: 'beside', h: Math.max(t.h, act.tall), w: t.w + gap + column })
  for (const t of texts(v, T, width)) { const fits = !act.no || act.plate.w + 16 + act.no.w <= width; out.push({ ...t, kind: 'stack', fits, h: t.h + T.words.act + (fits ? act.plate.h : act.tall), w: Math.max(t.w, fits ? act.plate.w + (act.no ? 16 + act.no.w : 0) : column) }) }
  const best = (out.length ? out : [cutShort(v, T, width, act)]).reduce((a, b) => Math.max(b.h, spare) + b.price < Math.max(a.h, spare) + a.price - .5 ? b : a)
  return { ...best, act, gap, column, refused: v.state === 'refused' } }

// What is said about a video that is not like the others. A refused one: its picture is out, Undo stands where Play stood, and the
// one step further is offered where the facts were
const said = v => v.state === 'refused' ? { ...v, act: 'Undo', mark: '', channel: v.out ?? `Nothing more from ${v.channel}`, why: '' } : v.state === 'browser' ? { ...v, act: v.length, mark: 'away', why: 'Opens in the browser' } : v.fresh ? { ...v, act: v.length, why: 'Because you follow it' } : { ...v, act: v.length }

// Every way to set title and facts in a width: the title in fewer or more lines, larger or smaller
function texts(v, T, width, { least = 90, sizes = SIZES, font, smaller = SMALLER } = {}) { const out = []; if (width < least) return out
  const under = facts(v, T, width, font), text = v.short.replace('\u00a0↗', '')
  for (const k of sizes) for (let n = 1; n <= MOST; n++) { const size = T.focus.size * k, l = lines(text, n, t => measure(t, size, 'strong')); if (!l || l[1] > width) continue
    out.push(textBlock(l[0], l[1], size, T, under, smaller * (1 - k) + THIRD * Math.max(0, n - 2))); break }
  return out }
function textBlock(rows, wide, size, T, under, price) { const lead = size * (rows.length > 1 ? 1.13 : 1.18), title = CAP * size + (rows.length - 1) * lead, facts = title + T.words.between
  return { title: { lines: rows, size, lead }, facts: { ...under, y: facts }, w: Math.max(wide, under.w), h: facts + under.h, price } }

// Whose it is and why he sees it share one line. When they do not fit, the reason takes its own line, and as many as it needs before it
// loses a word. "Because" always stays: without it the reason reads like a statement about the channel beside it.
function facts(v, T, width, font = 'text') { const size = T.fact.size, lead = T.fact.lead, eye = v.state === 'refused' ? Math.round(1.3 * size) + 8 : 0, wide = t => measure(t, size, font), channel = eye + wide(v.channel), why = v.why ? wide(v.why) : 0, gap = .85 * size
  if (channel + (why && gap + why) <= width) return { who: [v.channel], rows: v.why ? [v.why] : [], beside: v.why ? channel + gap : null, w: channel + (why && gap + why), h: CAP * size, font }
  const who = broken(v.channel, width - eye, wide), rows = v.why ? broken(v.why, width, wide) : []; return { who, rows, beside: null, w: Math.min(width, Math.max(...who.map(t => eye + wide(t)), ...rows.map(wide))), h: CAP * size + (who.length + rows.length - 1) * lead + (v.why?.startsWith('↗') ? 4 : 0), font } } // "Following" on a line of its own can be pressed, as Play under it: so it keeps 4 px more
// In as few lines as hold it. Only a single word that is wider than the whole side loses its end
function broken(text, width, wide) { let out = [text]; for (let n = 2; n <= text.split(' ').length && Math.max(...out.map(wide)) > width; n++) out = lines(text, n, wide)[0]; return out.map(t => { if (wide(t) <= width) return t; while (t && wide(t + '…') > width) t = t.slice(0, -1); return t + '…' }) }

// Play, and "Not for me", which is the quietest thing here
export function actions(video, T, small = false) { const v = said(video); const size = (T.beside ? 17 : 16) * Math.min(T.large, 1.25) * (T.step > 1 ? 1 + (T.step - 1) * .16 : 1), tri = .75 * size, h = T.words.plate, fact = T.fact.size, eye = Math.round(1.3 * fact)
  const plate = { text: v.act, mark: v.mark, size, tri, h, w: Math.ceil(Math.max(small ? 84 : T.beside ? 112 : 96, measure(v.act, size, 'strong') + (v.mark === '' ? 0 : tri + 8) + 2 * (small ? 15 : T.beside ? 22 : 17))) }, no = v.state === 'refused' ? null : { w: eye + 7 + measure('Not for me', fact), size: fact, eye }
  return { plate, no, tall: h + (no ? 1.25 * room(fact) + CAP * fact : 0) } }

function cutShort(v, T, width, act) { const k = SIZES.at(-1), size = T.focus.size * k, words = v.short.split(' '); let l = null
  while (words.length > 1 && !l) { words.pop(); l = lines(words.join(' ').replace(/[\s,:;&.]+$/, '') + '…', MOST, t => measure(t, size, 'strong')); if (l && l[1] > width) l = null }
  const t = textBlock(l?.[0] ?? words, l?.[1] ?? width, size, T, facts(v, T, width), 99); return { ...t, kind: 'stack', fits: false, h: t.h + T.words.act + act.tall } }

// end: where the actions may end when they stand at the far end of the page, as on a phone under the first video
export function place(b, T, x, y, end = null) {
  const { act, title, facts: f, kind } = b, size = T.fact.size, h = act.plate.h, at = end !== null && kind !== 'stack', px = at ? end - (kind === 'row' ? act.plate.w + (act.no ? 24 + act.no.w : 0) : act.plate.w) : kind === 'stack' ? x : x + b.w - (kind === 'row' ? act.plate.w + (act.no ? 24 + act.no.w : 0) : b.column)
  const text = kind === 'stack' ? f.y + f.h : b.h, py = Math.round(kind === 'stack' ? y + text + T.words.act : kind === 'row' ? y + b.h / 2 - h / 2 : y + (b.h - act.tall) / 2), lean = CUT * h // one side of Play is a piece of the cut: the side away from the words beside it
  const w = act.plate.w, poly = at ? [[px, py], [px + w, py], [px + w, py + h], [px + lean, py + h]] : [[px, py], [px + w - lean, py], [px + w, py + h], [px, py + h]]
  const plate = { ...act.plate, x: px, y: py, poly }, under = !(kind === 'row' || kind === 'stack' && b.fits), no = act.no && { ...act.no, x: under ? at ? end - act.no.w : px : px + w + (kind === 'row' ? 24 : 16), y: under ? py + h + 1.25 * room(size) + CAP * size / 2 : py + h / 2 }
  const ty = y + (kind === 'stack' ? 0 : (b.h - (f.y + f.h)) / 2), fy = ty + f.y
  return { refused: b.refused, title: { ...title, x, y: ty }, facts: { x, y: fy, size, who: f.who, why: f.rows, beside: f.beside, font: f.font }, plate, no } }

// up: words that fit nowhere in the place of their picture stand this far under its top (`wording` in tall.mjs). It is a part of their height h, but
// not of the words themselves.
// ---- the tall form. All ways to set the words in the place of their picture; tall.mjs chooses by what they leave empty beside them.
//   beside  title | Play over Not for me
//   stack   title over Play, Not for me beside it or under it
//   span    where two pictures share a side: the title in its own column, Play and Not for me on one line under both. Play stays under its title
const NARROW = [...SIZES, .72], CLOSE = { between: 12, act: 13 }, SET_CLOSE = 7, SMALL = 190 // the smallest title is as large as a waiting one, and the last way out: a lit title should look lit. Closer lines cost a little
export function inPlace(video, T, width, span) { const v = said(video), act = actions(video, T, true), out = [], column = Math.max(act.plate.w, act.no?.w ?? 0), gap = 1.9 * room(T.fact.size) + 4
  for (const close of [false, true]) { const t = close ? { ...T, words: { ...T.words, ...CLOSE } } : T, how = { least: 64, sizes: NARROW, font: close ? 'tight' : 'text', smaller: SMALL }, more = close ? SET_CLOSE : 0
    if (act.no) for (const b of texts(v, t, width - gap - column, how)) out.push({ ...b, kind: 'beside', price: b.price + more, h: Math.max(b.h, act.tall), w: b.w + gap + column })
    if (column <= width) for (const b of texts(v, t, width, how)) { const fits = !act.no || act.plate.w + 16 + act.no.w <= width; out.push({ ...b, kind: 'stack', fits, down: b.h + t.words.act, price: b.price + more, h: b.h + t.words.act + (fits ? act.plate.h : act.tall), w: column }) }
    if (span) for (const b of texts(v, t, width, how)) { const down = Math.max(b.h + t.words.act, span.low), row = act.plate.w + (act.no ? 16 + act.no.w : 0); if (row > span.x1 - span.x0) continue
      const px = span.x + row <= span.x1 ? span.x : span.x + act.plate.w <= span.x1 && span.x - 16 - (act.no?.w ?? 0) >= span.x0 ? span.x : span.x1 - row, first = px + row <= span.x1 + .5; out.push({ ...b, kind: 'span', down, px, nx: first ? px + act.plate.w + 16 : px - 16 - (act.no?.w ?? 0), price: b.price + more + 5, h: down + act.plate.h, w: row }) } }
  return out.map(b => ({ ...b, act, gap, column, refused: v.state === 'refused' })) }
export function placeIn(b, T, x, y) { const { act, title, facts: f, kind } = b, high = b.h - (b.up ?? 0), size = T.fact.size, { w, h } = act.plate, lean = CUT * h, px = kind === 'beside' ? x + b.w - b.column : kind === 'span' ? b.px : x, py = Math.round(kind === 'beside' ? y + (high - act.tall) / 2 : y + b.down), level = kind === 'span' || kind === 'stack' && b.fits
  const plate = { ...act.plate, x: px, y: py, poly: [[px, py], [px + w - lean, py], [px + w, py + h], [px, py + h]] }, no = act.no && { ...act.no, x: kind === 'span' ? b.nx : level ? px + w + 16 : px, y: level ? py + h / 2 : py + h + 1.25 * room(size) + CAP * size / 2 }
  const ty = y + (kind === 'beside' ? (high - f.y - f.h) / 2 : 0); return { refused: b.refused, title: { ...title, x, y: ty }, facts: { x, y: ty + f.y, size, who: f.who, why: f.rows, beside: f.beside, font: f.font }, plate, no } }
