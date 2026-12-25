// LISTS AS PICTURES: New, Search, a channel. Every video has its picture, and all of them are the same size: a list is no ranking.
//
//   shelf(rows, window, head, more)   the list as it waits. head: how far down the name of the page and the filters reach. more: it goes on
//                                  after these rows. Then only full rows are shown, the rest waits for the next load (`rows` says what is
//                                  shown), and no sheet holds rows of two loads that settle together. So nothing moves when more comes
//   standShelf(shelf, i, side)     one state, in the same form as stand() gives it, so the same drawing serves both
//
// It is the first page without its search: equal rows, one cut, one light. The tall and the wide form of the light come from tall.mjs and
// stand.mjs as they are. The one thing that is new is a quiet line under each title, because here he looks for something:
//   New        the channel. The first video of a day says the day before it, so the days are told apart without any heading
//   Search     the channel, and how old it is
//   A channel  how old it is
//
// A leaning cut cannot run on for ever. After about as many rows as it needs to cross a quarter of the window it ends, and a new one
// begins: the list goes on as a new sheet, like the pages of endless mode.
import { CUT, SLOPE, clamp, room, type } from './type.mjs'
import { crop } from './crop.mjs'
import { measure, needs, set, shorten } from './titles.mjs'
import { placeIn } from './words.mjs'
import { captionBox, captions, lineAt, rowPanels, sum, titles, tops } from './page.mjs'
import { light, stand } from './stand.mjs'
import { ABOVE, BELOW, opened, whole, wording } from './tall.mjs'
import { slid } from './slide.mjs'
import { asleep } from './asleep.mjs'

const APART = 34                 // px between two sheets
const FLAT = 1.9                 // width of a waiting picture over its height, at half the height of its sheet
const CROSS = .28                // the part of the window that one cut may cross from its top to its end
const LOAD = 20                  // videos that come at once
const TALL = .5                  // the same test as on the first page: a picture over the full width takes at most half of the height

// How many pictures stand in a row, and how many of them left of the cut. An upright window has height to spare, so never more than three there
export const across = (T, tall) => { const n = Math.min(tall ? 3 : 99, Math.max(2, Math.round(T.w / ((225 + 95 * T.step) * Math.min(T.large, 1.35))))); return { n, k: Math.floor(n / 2) } }

export function shelf(rows, view, head, more = false) { const T = type(view), W = T.w, tall = W * 9 / 16 <= TALL * (T.h - T.top - T.bottom - T.foot), { n, k } = across(T, tall), h = W / n / FLAT, under = Math.round(T.title.lead + 2)
  for (const v of rows) (v.needs ??= {})[T.title.size] ??= needs(v.short, T.title.size, 2)
  const pitch = h + captions({ T, caps: [2, 2], under })[0], deep = Math.min(clamp(2, Math.floor(CROSS * W / SLOPE / pitch), 12), tall ? 12 : Math.floor(LOAD / n)), whole_ = tall ? n : deep * n, sheets = []; if (more) rows = rows.slice(0, Math.floor(rows.length / whole_) * whole_)
  for (let from = 0; from < rows.length; from += deep * n) sheets.push({ from, D: sheet(T, rows.slice(from, from + deep * n), { n, k, h, under, tall, full: more ? deep : 0 }) })
  return { T, tall, sheets, rows, window: T.h - head - T.bottom - T.foot } }

// One sheet: rows of the same height, parted by one cut. A last row that is not full keeps its pictures at their size and leaves the rest dark
function sheet(T, videos, { n, k, h, under, tall, full }) { const W = T.w, count = Math.ceil(videos.length / n), rows = Array.from({ length: count }, (_, r) => { const from = r * n, m = Math.min(n, videos.length - from); return { from, n: m, k: m === 1 && k > 1 ? 0 : Math.min(k, m) } })
  const D = { T, videos, N: videos.length, W, rows, heights: rows.map(() => h), caps: rows.map(() => 2), under, goesOn: count < full, window: T.h, alone: false, long: true, minW: W / n * .6, extra: 0 }
  D.mid = Math.max(count, full) * (h + captions({ T, caps: [2, 2], under })[0]) / 2; D.c = W * k / n; D.walls = rows.map(() => [edges(0, D.c, k), edges(D.c, W, n - k)])
  if (!tall) { D.extra = 150; return light(D) }
  titles(D); D.words = videos.map((_, i) => wording(D, i)); D.give = D.words.map(b => b.give); D.more = D.words.map(b => b.more); D.big = videos.map(v => v.state === 'refused' ? null : whole(D, v.look)); keep(D); return D }
const edges = (a, b, m) => Array.from({ length: m - 1 }, (_, j) => a + (b - a) * (j + 1) / m)

// The crop that a waiting picture keeps: it reaches as far as the cut will ever stand over it
function keep(D) { const half = D.T.cut / 2, Y = tops(D, -1, 0); D.held = []; D.rows.forEach((_, r) => { const h = D.heights[r], lean = SLOPE * h / 2, at = lineAt(D, Y[r] + h / 2), low = at + Math.min(0, ...D.give), high = at + Math.max(0, ...D.give, CUT * Math.max(...D.more))
  for (const p of rowPanels(D, r, Y[r])) { const side = d => [p.sl ? d : 0, p.sr ? d : 0, .3], reach = [p.sl ? low + half - lean - p.x : 0, p.sr ? high - half + lean - p.x : p.w], q = D.videos[p.i].look, c = slid(q, p, crop(q, p.w, h, p.sl, p.sr, null, false, reach, [[0, 0, 1], ...(p.sl || p.sr ? [side(low - at), side(high - at)] : [])]), reach); D.held[p.i] = { ...c, X: p.x + c.left } } }) }

// ---- the light. In the tall form the picture opens above its row, also above the first one: there it lies right under the head
function standSheet(D, i, first) { const { T, videos } = D, r = D.rows.findIndex(q => i >= q.from && i < q.from + q.n), shut = tops(D, -1, 0), c = captions(D), big = D.big[i], over = r || !first ? ABOVE : 0, open = big ? over + big.h + BELOW : 0, give = D.give[i], more = D.more[i]
  const Y = shut.map((v, q) => v + (q >= r ? open : 0) + (q > r ? more : 0)), at = q => q >= r ? shut[r] - Y[r] : 0, gives = q => q >= r ? give : 0
  const panels = D.rows.flatMap((_, q) => rowPanels(D, q, Y[q] + at(q), D.heights[q], gives(q)).map(p => { const box = captionBox(D, p, gives(q)), wide = box.end - box.x, kept = { ...D.held[p.i], left: D.held[p.i].X - p.x }; return { ...p, y: Y[q], on: p.i === i, crop: q < r ? kept : slid(videos[p.i].look, p, kept), title: { x: box.x, y: Y[q] + p.h, room: wide, ...(wide >= D.titleRoom[p.i] - 1 ? D.titles[p.i] : set(videos[p.i].short, T.title.size, Math.max(20, wide), D.caps[q])) } } }))
  const length = sum(D.heights) + sum(c) + open + more, end = q => q === D.rows.length - 1 ? length : big && q + 1 === r ? Y[q] + D.heights[q] + c[q] - 1.5 * room(T.title.size) + 2 : Y[q + 1], place = panels[i]
  if (big) panels[i] = opened(D, i, place, Y[r])
  return { row: r, rows: Y, length, panels, place, words: placeIn(D.words[i], T, D.words[i].x, Y[r] + (D.words[i].up ?? 0)), zone: { y: Y[r], h: D.words[i].h }, cut: { parts: D.rows.map((_, q) => ({ top: Y[q], end: end(q), x0: lineAt(D, Y[q] + at(q), gives(q)), x1: lineAt(D, end(q) + at(q), gives(q)) })), light: null } } }

// All sheets of the list, one under the other, with the light on video i of the whole list. The others sleep.
export function standShelf(L, i, side = 'below') { const { T, tall, sheets } = L, out = { lit: i, side: tall ? 'below' : side, tall, rows: [], panels: [], cut: { parts: [], light: null, at: 0 } }; let y = 0, row = 0
  sheets.forEach(({ from, D }, s) => { const mine = i >= from && i < from + D.N, S = mine ? tall ? standSheet(D, i - from, !s) : stand(D, i - from, side) : asleep(D), Y = S.rows ?? tops(D, -1, 0), pieces = mine || !tall ? S.cut.parts ?? [S.cut] : Y.map((v, q) => ({ top: v, end: Y[q + 1] ?? S.length, x0: lineAt(D, v), x1: lineAt(D, Y[q + 1] ?? S.length) }))
    if (s) y += APART; out.rows.push(...Y.map(v => v + y)); if (mine && S.cut.light) out.cut.light = S.cut.light.map(v => v + y), out.cut.at = out.cut.parts.length
    out.cut.parts.push(...pieces.map(p => ({ top: p.top + y, end: p.end + y, x0: p.x0, x1: p.x1 }))); for (const p of S.panels) { const box = captionBox(D, p, !mine ? 0 : tall ? 0 : D.give[i - from][side]); out.panels.push(down({ ...p, i: p.i + from, row: p.row + row, on: mine && p.i === i - from }, y, T, L.rows[p.i + from], p.title.room ?? box.end - box.x)) }
    if (mine) Object.assign(out, { row: S.row + row, dir: S.dir ?? 0, words: lowered(S.words, y), zone: { y: S.zone.y + y, h: S.zone.h }, ...(tall ? { place: { ...S.place, y: S.place.y + y } } : { wait: S.wait + y }) }); y += S.length; row += D.rows.length })
  return { ...out, length: y } }

const lowered = (w, y) => ({ ...w, title: { ...w.title, y: w.title.y + y }, facts: { ...w.facts, y: w.facts.y + y }, plate: { ...w.plate, y: w.plate.y + y, poly: w.plate.poly.map(([a, b]) => [a, b + y]) }, no: w.no && { ...w.no, y: w.no.y + y } })
function down(p, y, T, v, box) { return { ...p, y: p.y + y, title: { ...p.title, y: p.title.y + y, quiet: quiet(v, T.title.size, box) } } }
// The quiet line: the day, when it begins here, and then whose it is and how old. The name of the channel gives way first: day and age are
// what he compares. A day that does not fit alone is written short
function quiet({ day = '', under = '', age = '' }, size, width) { if (measure(day, size, 'strong') > width) day = day.replace(/^(\d+ \w{3})\w+$/, '$1')
  const left = width - (day ? measure(day, size, 'strong') + .6 * size : 0), end = age && under ? `, ${age}` : age; let t = under; if (measure(t + end, size) <= left) return { day, text: t + end }
  while (t && measure(`${t}…${end}`, size) > left) t = t.slice(0, -1).replace(/[\s,]+$/, ''); return { day, text: t.length > 2 ? `${t}…${end}` : measure(age, size) <= left ? age : '' } }

// What a row of a list becomes: the texts under its picture, and those that it gets in the light. `why` stands where the reason stands on the
// first page: "Following" takes it back. `no` stands where "Not for me" stands. An arrow keeps the room for a sign that is drawn there.
export function listed(kind, rows, look) { return rows.map((r, i) => { const follow = r.follows === undefined ? '' : r.follows ? 'Following' : 'Follow'
  const before = rows.slice(0, i).findLast(q => q.state !== 'refused') // a day whose first video is put away is said by the next one
  const texts = kind === 'new' ? { day: before?.when !== r.when ? r.when : '', out: r.state === 'refused' ? 'Put away' : undefined, under: r.by, channel: `${r.by}, ${/^(Today|Yesterday)$/.test(r.when) ? r.when.toLowerCase() : r.when}`, why: `↗ ${follow}`, no: 'Put away' } : kind === 'search' ? { under: r.by, age: r.when, channel: `${r.by}, ${r.when} old`, why: '', no: follow } : { age: r.when, channel: `${r.when} old`, why: '', no: '' }
  return { id: r.id, title: r.title, length: r.length, state: r.state, follows: r.follows, ...texts, short: shorten(r.title) + (r.state === 'browser' ? '\u00a0↗' : ''), look: look(r) } }) }
