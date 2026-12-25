// THE PAGE: up to twelve videos and a window give one finished page. Pure: the same input always gives the same page.
//
//   page(videos, view)       the page as it waits: rows, heights, and where the cut runs
//   stand(page, lit, side)   (stand.mjs) the same page with the light on video `lit`
//
// Where a window is narrow, the first video stands alone: full width, and whole. The one cut begins under it. Elsewhere the first video
// shares its row, and the cut begins at the top. The cut parts every row below its beginning and runs on through the titles.
// Every row waits at its own height. The row in the light gets the same extra height, wherever it is.
// Nothing in the page moves sideways: the cut stands still, the upright edges between pictures too, and so do the pictures inside their
// panels. Rows only move up and down, and slide past the cut as they do.
import { CUT, SLOPE, clamp, room, slot, type } from './type.mjs'
import { crop, look, price as cropPrice } from './crop.mjs'
import { needs, price as titlePrice, set, shorten, STEPS } from './titles.mjs'
import { arrange } from './words.mjs'
import { beside, light } from './stand.mjs'
import { slid } from './slide.mjs'
import { lightTall, SHARE } from './tall.mjs'

// ---- rank. Size tells how strongly a video is recommended, in three tiers. No video is larger than one in a higher tier.
export const tier = i => i === 0 ? 0 : i < 4 ? 1 : 2
const WANT = [[2.0, 2.6], [1.42, 1.45], [.86, .8]] // the area of each tier against an even share, on a small window and on a large one
const CLOSE = 1.3                     // inside a tier the largest is at most this much larger than the smallest
const WIDE = 16 / 9, FLAT = 2.45, TALL = 1.3 // a picture that is flatter or taller than this loses too much
const ALONE = .5                      // the first video stands alone where it takes no more of the window than this when it is whole
// A LARGE UPRIGHT WINDOW is one where the first video stands alone and that is at least UPRIGHT px wide: a tablet, a turned screen. There
// the page is seen at once, as on a desktop: the rows under the first video share the height that is left, with up to three in a row, and four only where three do not fit.
const UPRIGHT = 800, MANY = [3, 4]
export const upright = T => T.w >= UPRIGHT

// ---- what a page costs. Pictures that cut nothing cost 0 to 3 each
const RANK = 3600, SPREAD = 40, WORDY = 2.6         // a broken tier; a tier that is not close; a title that loses words
const LONGER = 90, AT_ONCE = 250      // what it costs to put the end farther away; what it is worth to see all twelve at once
const TOO_WIDE = 2.5                  // for each px that a lit picture lacks to be whole
const GROWS = 400, UPRIGHTS = 150, EMPTY = 400 // only in a large upright window: a picture that hardly grows in the light; one that is higher than wide; the part of the window that a day with fewer videos leaves empty
const OFF_CENTRE = 1500               // on a wide window the cut runs near the middle, so that both sides hold pictures

export const video = (v, picture) => ({ ...v, short: shorten(v.title) + (v.state === 'browser' ? '\u00a0↗' : ''), look: look(picture) })
export const sum = v => v.reduce((a, b) => a + b, 0)

export function page(videos, view, want = {}) {
  const T = type(view), size = T.title.size; for (const v of videos) (v.needs ??= {})[size] ??= needs(v.short, size, 2)
  const window_ = T.h - T.top - T.bottom - T.foot, alone = T.w / WIDE <= ALONE * window_
  if (alone && upright(T)) for (const many of MANY) { const D = best([...counts(videos.length - 1, 2, many)].flatMap(parted).map(rows => start(videos, T, window_, rows, { alone }))); if (D) return lightTall(D) } // else, with very large text, it rolls
  if (alone) return lightTall(best(under(videos.length - 1, T.w, want.rows).map(rows => start(videos, T, window_, rows, { alone, long: true }))))
  const all = [...patterns(videos.length, most(T))], whole = best(all.map(rows => start(videos, T, window_, rows, {})))
  if (whole && (whole.total < 90 || videos.length < 12)) return light(whole)
  const long = best(all.map(rows => start(videos, T, window_, rows, { long: true }))); return light(whole && (!long || whole.total < long.total + AT_ONCE) ? whole : long) }

// ---- 1. which rows, and how many videos stand left of the cut in each
const most = T => Math.max(2, Math.floor(T.w / (112 + 53 * T.step)))
// A row never holds fewer videos than the row above it, except the last
export function* patterns(N, most) { const go = function* (left, low, rows) { if (left === 0) { yield rows; return } for (let n = Math.min(low, left); n <= Math.min(most, left); n++) { if (n < 2 && N > 1) continue; if (n < low && n !== left) continue; for (let k = 1; k < Math.max(2, n); k++) yield* go(left - n, n, [...rows, { from: N - left, n, k }]) } }
  yield* go(N, 2, []) }
// Under a first video that stands alone each picture gets at least LEAST px of width, so a phone has pairs, and one row of three at the end
// when the number is odd. Two in a row leave room for a face and for a whole title. Measured over seven days on 486 x 1075: rows of three make
// the page fit the window, but then 21 of 77 titles end in "…" and pictures shrink to 117 x 66. Pairs need 1.25 windows, and it is 7 titles
// and 145 x 82. `only` asks for other rows, to measure that again.
const LEAST = 170
export function under(M, W, only) { if (!M) return [[{ from: 0, n: 1, k: 1 }]] // one video: nothing to part, so no cut
  const widest = Math.max(2, Math.floor(W / LEAST)), all = only ? [[...only].slice(1).map(Number)] : widest > 2 && M > 1 ? [...counts(M, 2, widest)] : [M < 2 ? [M] : [...Array((M - (M % 2 ? 3 : 0)) / 2).fill(2), ...(M % 2 ? [3] : [])]]
  return all.flatMap(parted) }
// Every way to part these rows by the cut, under a first video that stands alone
function parted(list) { let out = [[{ from: 0, n: 1, k: 1 }]], from = 1; for (const n of list) { const f = from; out = out.flatMap(rows => Array.from({ length: Math.max(1, n - 1) }, (_, k) => [...rows, { from: f, n, k: k + 1 }])); from += n } return out }
function* counts(M, low, most) { if (!M) { yield []; return } for (let n = low; n <= Math.min(most, M); n++) for (const rest of counts(M - n, n, most)) yield [n, ...rest] }

// ---- 2. the first guess for a pattern of rows, and what may move from there
function start(videos, T, window_, rows, { alone = false, long = false }) { const W = T.w, N = videos.length, D = { T, videos, N, W, rows, window: window_, alone, long, minW: 112 + 53 * T.step }
  D.caps = rows.map(() => 2); D.heights = rows.map((r, i) => alone && !i ? W / clamp(1.6, videos[0].look.whole, 2.1) : W / r.n / (alone ? 2 : 1.95))
  D.extra = estimate(D); D.mid = long ? sum(D.heights) * .6 : window_ / 2
  if (!long && !fit(D)) return null
  D.want = wanted(D); D.c = middle(D); D.walls = rows.map((r, i) => walls(D, r, i)); D.off = askew(D); return D.off < .16 ? D : null }
// What the row in the light gets on top of its own height, before it is known exactly: the words of the video that asks for the most
function estimate(D) { const { T, W, videos } = D, side = W / 2 - 2 * T.pad - 4; return T.words.top + T.words.low + Math.max(0, ...videos.slice(D.alone ? 1 : 0).map(v => (v.blocks ??= {})[Math.round(side)] ??= arrange(v, T, side).h)) }
// A page that is seen at once: its rows share what the words leave. With few videos it ends before the window does.
function fit(D) { if (D.alone) return fitUnder(D)
  const free = D.window - sum(captions(D)) - D.extra, now = sum(D.heights), lowest = sum(D.rows.map(r => D.W / r.n / 2.75)), highest = sum(D.rows.map(r => D.W * (r.n === 1 ? .6 : 1 / r.n) / (D.N < 12 ? WIDE : 1.5))); if (free < lowest || D.N === 12 && free > highest * 1.05) return false
  D.heights = D.heights.map(h => h * Math.min(free, highest) / now); return true }
const litArea = (D, q) => (D.W * SHARE) ** 2 / clamp(1.3, q.whole, 2.1)
// The same under a first video that stands alone and keeps its height. A full day takes no rows that would leave the foot of the window empty
function fitUnder(D) { const [first, ...low] = D.heights, own = D.rows.slice(1), free = D.window - first - sum(captions(D)) - firstOpens(D), highest = sum(own.map(r => D.W / r.n / (D.N < 12 ? WIDE : 1.45))); if (free < sum(own.map(r => D.W / r.n / 2.75)) || D.N === 12 && free > highest * 1.05) return false
  const k = Math.min(free, highest) / sum(low); D.heights = [first, ...low.map(h => h * k)]; return true }
// What a first video that stands alone needs under it for its words, on top of the place of its title
export const firstOpens = D => { const { T, videos } = D, side = D.W - 2 * T.pad; return Math.max(20, T.words.top + arrange(videos[0], T, side).h + T.words.low - captions(D)[0]) }
const wanted = D => { const at = ([a, b]) => a + (b - a) * D.T.step, first = D.alone ? 1 : 0, w = D.videos.map((_, i) => at(WANT[tier(i)]) * (tier(i) ? .985 ** i : 1)), area = sum(D.heights.slice(first)) * D.W, all = sum(w.slice(first)); return w.map((v, i) => i < first ? D.heights[0] * D.W : area * v / all) }
// Where the cut would stand if every row had its own, and how far one straight line is from that
const cutRows = D => D.rows.map((_, r) => r).filter(r => !(D.alone && !r))
const own = (D, r, y) => { const { from, n, k } = D.rows[r], w = D.want.slice(from, from + n).map(v => v ** .5); return n === 1 ? D.W * .6 : D.W * sum(w.slice(0, k)) / sum(w) - CUT * (y - D.mid) }
const middle = D => { const y = tops(D, 0), rows = cutRows(D); if (!rows.length) return D.W / 2; return sum(rows.map(r => own(D, r, y[r] + D.heights[r] / 2))) / rows.length }
const askew = D => { const y = tops(D, 0), rows = cutRows(D); if (!rows.length) return 0; return Math.sqrt(sum(rows.map(r => (own(D, r, y[r] + D.heights[r] / 2) - D.c) ** 2)) / rows.length) / D.W }
// The upright edges of a row: x of each gap between two pictures on the same side
function walls(D, { from, n, k }, r) { const y = tops(D, 0)[r] + D.heights[r] / 2, at = D.c + CUT * (y - D.mid), even = (a, b, m) => Array.from({ length: m - 1 }, (_, j) => a + (b - a) * (j + 1) / m); return D.alone && !r ? [[], []] : [even(0, at, k), even(at, D.W, n - k)] }

// ---- 3. geometry. A side is 1 left of the cut, -1 right of it, and 0 for the first video that stands alone
export const captions = D => { const { title } = D.T; return D.caps.map((n, r) => (r === D.caps.length - 1 && !D.goesOn ? Math.ceil(slot(title, n).above + slot(title, n).letters) + 3 : slot(title, n).all) + (D.under ?? 0)) } // only lists have these two (shelf.mjs). under: room for a quiet line below the titles. goesOn: more rows will follow the last one
// What the row in the light gets on top of its own height. A page that is seen at once gives every row the same, so it never changes its
// length. A page that rolls gives each video what its own words need: `open` in stand.mjs.
export const extraOf = (D, r) => D.alone && !r ? D.first ?? 60 : D.extra
export function tops(D, lit, open = extraOf(D, lit)) { const c = captions(D), out = []; let y = 0; D.rows.forEach((_, r) => { out.push(y); y += D.heights[r] + c[r] + (r === lit ? open : 0) }); return out }
export const lengthOf = (D, lit, open = extraOf(D, lit)) => sum(D.heights) + sum(captions(D)) + open
// The one cut stands still. When a row opens, the rows under it slide down, and so they slide along the cut.
// Only where the side in the light is narrower than Play and its words need does the cut give way, by what is missing and no more (`give`).
export const lineAt = (D, y, give = 0) => D.c + give + CUT * (y - D.mid)
export const sideOf = (D, i) => { const r = D.rows.findIndex(q => i >= q.from && i < q.from + q.n); return D.alone && !r ? 0 : i < D.rows[r].from + D.rows[r].k ? 1 : -1 }

// The panels of a waiting row at height y. A panel is x..x+w at half its height; sl and sr say which of its sides is the cut
export function rowPanels(D, r, y, h = D.heights[r], give = 0) { const { from, n, k } = D.rows[r], g = D.T.gut / 2, half = D.T.cut / 2, cut = lineAt(D, y + h / 2, give)
  if (D.alone && !r) return [{ i: 0, row: 0, x: 0, y, w: D.W, h, sl: 0, sr: 0 }]
  return Array.from({ length: n }, (_, j) => { const right = j >= k, m = right ? j - k : j, w = D.walls[r][right ? 1 : 0], a = right && !m ? cut + half : m ? w[m - 1] + g : 0, b = !right && j === k - 1 ? cut - half : m < w.length ? w[m] - g : D.W; return { i: from + j, row: r, x: a, y, w: b - a, h, sl: right && !m ? 1 : 0, sr: !right && j === k - 1 ? 1 : 0 } }) }
const waiting = (D, lit, open) => { const y = tops(D, lit, open); return D.rows.flatMap((_, r) => rowPanels(D, r, y[r])) }

// A title stands under its picture, keeps clear of the cut on its way down, and ends before the next picture begins
export function captionBox(D, p, give = 0) { const { T } = D, need = room(T.title.size) + 1, top = p.y + p.h, low = top + slot(T.title, 2).above + slot(T.title, 2).letters + (D.under ?? 0), far = (a, b) => Math.max(lineAt(D, a, give), lineAt(D, b, give)), near = (a, b) => Math.min(lineAt(D, a, give), lineAt(D, b, give))
  return { x: p.sl ? Math.max(far(top, low) + T.cut / 2 + need, lineAt(D, top, give) + T.cut / 2 + T.pad) : p.x + T.pad, end: p.sr ? near(top, low) - T.cut / 2 - need : p.x + p.w - T.right } }

// The room of every title as he sees it first. Where the light later leaves a title less, it breaks anew: `stand`
const roomAtRest = D => rooms(D, waiting(D, 0))
const rooms = (D, list) => list.map(p => { const b = captionBox(D, p); return b.end - b.x })
// The least room that a title gets while its row waits: when rows slide down along the cut, one side loses some
const leastRoom = D => { const down = rooms(D, waiting(D, 0, D.extra)), up = rooms(D, waiting(D, D.rows.length - 1)); return down.map((v, i) => Math.min(v, up[i])) }

// ---- 4. the price of a page
function cost(D) { const { T, videos } = D, last = D.rows.length - 1, down = waiting(D, 0, D.extra), up = waiting(D, last, D.extra), first = D.alone ? 1 : 0; let c = 0
  D.titleRoom = roomAtRest(D); const least = leastRoom(D)
  D.caps = lineCounts(D, least); if (!D.long && !fit(D)) return D.total = 1e9
  for (let i = first; i < D.N; i++) { const p = down[i], low = Math.min(p.w, up[i].w), high = Math.max(p.w, up[i].w), q = videos[i].look; if (low < 40 || p.h < 34) return D.total = 1e9
    c += .6 * cropPrice(q, low, p.h, p.sl, p.sr) + .4 * cropPrice(q, (low + high) / 2, p.h, p.sl, p.sr) + shape(D, i, (low + high) / 2, p.h) + WORDY / 2 * (titlePrice(videos[i].needs[T.title.size], D.titleRoom[i], D.caps[p.row]) + titlePrice(videos[i].needs[T.title.size], least[i], D.caps[p.row])) }
  // the tiers hold wherever the light is: with every row down (it is in the first), with none down (in the last), and with only the lower ones down
  const areas = [down, up].map(list => list.map(p => p.w * p.h))
  for (const [upper, lower] of [[0, 0], [1, 1], [1, 0]]) for (const t of [0, 1]) { let low = 1e9, high = 0, end = 0; areas[upper].forEach((v, i) => { if (tier(i) === t) { low = Math.min(low, v); end = down[i].row } }); areas[lower].forEach((v, i) => { if (tier(i) > t && (upper === lower || down[i].row > end)) high = Math.max(high, v) }); if (high * 1.01 > low) c += RANK / 3 * (.05 + Math.log(high * 1.01 / low)) }
  for (const area of areas) for (const t of [1, 2]) { const v = area.filter((_, i) => tier(i) === t); if (v.length > 1) c += SPREAD * Math.max(0, Math.log(Math.max(...v) / Math.min(...v) / CLOSE)) }
  // a picture that is alone on its side is as wide as its side. If it cannot be whole in the light without a higher row, every row pays for that
  if (!D.alone) for (const p of down) { const { k, n } = D.rows[p.row], most = p.h + captions(D)[p.row] + T.grow; if ((sideOf(D, p.i) > 0 ? k : n - k) === 1) c += TOO_WIDE * Math.max(0, p.w / videos[p.i].look.whole - most) }
  for (let r = 1; r <= last; r++) if (D.heights[r] > D.heights[r - 1] * 1.02) c += 30 * Math.log(D.heights[r] / D.heights[r - 1])
  // in a large upright window a waiting picture is at most half as large as in the light, and no narrower than it is high
  if (D.alone && upright(T)) for (const p of down.slice(1)) c += GROWS * Math.max(0, Math.log(2.1 * p.w * p.h / litArea(D, videos[p.i].look))) + UPRIGHTS * Math.max(0, Math.log(1.15 * p.h / Math.min(p.w, up[p.i].w)))
  if (D.alone && !D.long && D.N < 12) c += EMPTY * Math.max(0, 1 - lengthOf(D, 0) / D.window)
  if (D.W > 900 && !(D.alone && upright(T))) c += OFF_CENTRE * Math.max(0, Math.abs(D.c / D.W - .5) - .08)
  if (D.long) c += LONGER * Math.log(Math.max(1, lengthOf(D, 0) / D.window)) + (D.alone ? 0 : 120 * Math.max(0, Math.log((D.heights[0] + D.extra + 60) / (.76 * D.window))))
  return D.total = c }
function shape(D, i, w, h) { const off = Math.log(w * h / D.want[i]), r = w / h; return (D.alone ? 1 : 3) * Math.abs(off) + 1.6 * Math.abs(Math.log(r / WIDE)) ** 1.5 + 150 * Math.max(0, Math.log(r / FLAT)) + 34 * Math.max(0, Math.log(TALL / r)) + 30 * Math.max(0, Math.log(D.minW / w)) + 60 * Math.max(0, Math.log((72 + 40 * D.T.step) / h)) }
// One line of titles only where every title of the row stands whole on one line. Else the row has two, also when that is only so while the row is pushed down: the second line comes before any "…"
const lineCounts = (D, least) => D.rows.map(({ from, n }, r) => !D.two?.has(r) && D.videos.slice(from, from + n).every((v, j) => titlePrice(v.needs[D.T.title.size], least[from + j], 1) <= STEPS[1].price) ? 1 : 2)

// ---- 5. try every pattern, and let the good ones move for as long as that helps: first in large steps, then in small ones
function best(found) { const list = found.filter(Boolean).sort((a, b) => a.off - b.off).slice(0, 34); if (!list.length) return null
  const rough = list.map(D => { cost(D); return polish(D, [24, 9]) }).sort((a, b) => a.total - b.total).slice(0, 5), D = rough.map(D => polish(D, [6, 2, 1])).sort((a, b) => a.total - b.total)[0]; return D.total < 1e8 ? D : null }
function polish(D, steps) { let now = cost(D); const rows = cutRows(D); if (!rows.length) return D
  const attempt = go => { const { c, heights, walls } = D, keep = [c, [...heights], walls.map(s => s.map(v => [...v]))]; go(); const next = cost(D); if (next < now - .01) { now = next; return true } [D.c, D.heights, D.walls] = keep; return false }
  for (const s of steps) for (let turn = 0, moved = true; moved && turn < 6; turn++) { moved = false; const go = f => { moved = attempt(f) || moved }
    for (const d of [-s, s]) { go(() => D.c += d); for (const r of rows) { if (D.long) go(() => D.heights[r] += d / 2); for (const q of rows) if (q !== r && d > 0) go(() => { D.heights[r] += d; D.heights[q] -= d }) } if (D.long) go(() => rows.forEach(r => D.heights[r] += d / 2))
      const [first, last] = [rows[0], rows.at(-1)]; for (const z of [0, 1]) if (D.walls[first][z].length) go(() => { D.heights[first] += s; if (!D.long) D.heights[last] -= s; D.walls[first][z][z ? D.walls[first][z].length - 1 : 0] += d }) // a higher row and a moved edge at once: one alone would make a neighbour too small for its tier
      D.walls.forEach((sides, r) => sides.forEach((w, z) => w.forEach((_, j) => go(() => D.walls[r][z][j] += d)))) } }
  cost(D); return D }

// ---- 6. what is worked out once for the finished page
export function titles(D) { if (D.long) D.caps = lineCounts(D, leastRoom(D)); D.titleRoom = roomAtRest(D); const { T, videos } = D; D.titles = videos.map((v, i) => set(v.short, T.title.size, D.titleRoom[i], D.caps[D.rows.findIndex(r => i >= r.from && i < r.from + r.n)])) }
// The crop that a waiting picture keeps. The cut will pass over it, so the picture reaches as far as the cut ever goes, and faces and
// words stand inside the part that always stays in sight. X is where the picture lies on the page; it never changes.
export function held(D) { const { T, videos } = D, half = T.cut / 2, all = [], last = D.rows.length - 1
  D.rows.forEach((_, r) => { const rest = tops(D, 0)[r], ys = [...new Set([rest, tops(D, r)[r], tops(D, r)[r] + extraOf(D, r), tops(D, last)[r]])], h = D.heights[r], at = lineAt(D, rest + h / 2), given = D.alone ? [] : D.give.flatMap(g => [g.below, g.above]), gives = [Math.min(0, ...given), Math.max(0, ...given)], lines = D.alone ? [at, at + Math.min(0, ...D.give), at + Math.max(0, ...D.give), at + CUT * Math.max(...D.more)] : ys.flatMap(y => gives.map(g => lineAt(D, y + h / 2, g))), low = Math.min(...lines), high = Math.max(...lines)
    for (const p of rowPanels(D, r, rest)) { if (D.alone && !r) { all[0] = first(D, p); continue } // the panel as he sees it first. The cut will stand up to low and high
      const lean = SLOPE * h / 2, side = (d, v) => [p.sl ? d : 0, p.sr ? d : 0, v], near = !r && p.i && sideOf(D, p.i) === sideOf(D, 0) ? beside(D, 0, sideOf(D, 0), 0, 0, h + captions(D)[0] + T.grow, (h + captions(D)[0] + T.grow) * WIDE, 0, 0).find(q => q.i === p.i) : null, seen = near ? [near.x - p.x, near.x + near.w - p.x - p.w] : null // beside the first video, which is in the light when he comes
      const moves = [near ? [...seen, 1] : [0, 0, 1], ...(near ? [[0, 0, .5]] : []), ...(p.sl || p.sr ? [side(low - at, .3), side(high - at, .3)] : [])], reach = [p.sl ? low + half - lean - p.x : 0, p.sr ? high - half + lean - p.x : p.w], c = crop(videos[p.i].look, p.w, h, p.sl, p.sr, null, false, reach, moves), kept = D.alone ? slid(videos[p.i].look, p, c, reach) : c; all[p.i] = { ...kept, X: p.x + kept.left } } })
  D.held = all }
// The first video that stands alone is whole, waiting and lit: exactly the picture as it was published, without the margin that small panels need
function first(D, p) { const q = D.videos[0].look, [l, t, r] = q.own, W = p.w / (r - l); if (Math.abs(p.w / p.h - q.whole) < .02) return { W, X: -l * W, left: -l * W, top: -t * W / q.ratio, people: q.faces.length, told: 1, faces: 0, words: 0 }
  const c = crop(q, p.w, p.h, 0, 0, null, true); return { ...c, X: c.left } }
