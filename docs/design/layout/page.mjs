// THE PAGE: twelve videos and a window give one finished page. Pure: the same input always gives the same page.
//
//   page(videos, view, want)   the page as it waits: rows, heights, sizes, and where the cut runs
//   stand(page, lit, side)     the same page with the light on video `lit`: every panel, crop, title and word, in px
//
// One cut runs through the whole page, from its top to its end, and parts every row. It gives way to the light: the side he looks at gets
// more room, and the lit picture grows. What the video is stands right under (or over) its picture, on that side of the cut.
// What he can do stands across the cut. Every row waits at its own height, and the row in the light gets the same extra height, wherever
// it is, so the page never changes its length.
import { CAP, CUT, SLOPE, room, slot, type } from './type.mjs'
import { crop, look, price as cropPrice } from './crop.mjs'
import { LAST, needs, price as titlePrice, set, shorten } from './titles.mjs'
import { words } from './words.mjs'

// ---- rank. Size tells how strongly a video is recommended, in three tiers. No video is larger than one in a higher tier.
export const tier = i => i === 0 ? 0 : i < 4 ? 1 : 2
const WANT = [[2.0, 2.6], [1.3, 1.45], [.86, .8]] // the area of each tier against an even share, on a small window and on a large one
const CLOSE = 1.3                     // inside a tier the largest is at most this much larger than the smallest
const WIDE = 16 / 9, FLAT = 2.45, TALL = 1.3 // a picture that is flatter or taller than this loses too much

// ---- what a page costs. Pictures that cut nothing cost 0 to 3 each
const RANK = 400, SPREAD = 40         // a broken tier; a tier that is not close
const LONGER = 45, AT_ONCE = 220       // what it costs to put the end farther away; what it is worth to see all twelve at once
const OFF_CENTRE = 340                // on a wide window the cut runs near the middle, so that both sides hold pictures and Play is near every one of them
const SECOND_LINE = 120               // a title that would end in an ellipsis takes its second line first
const THREE = 5                       // a row of three on a narrow window: two are larger, and their titles are whole

export const video = (v, picture) => ({ ...v, short: shorten(v.title) + (v.state === 'browser' ? '\u00a0↗' : ''), look: look(picture) })

export function page(videos, view, want = {}) {
  const T = type(view), size = T.title.size; for (const v of videos) (v.needs ??= {})[size] ??= needs(v.short, size, 2)
  const window_ = T.h - T.top - T.bottom - T.foot, whole = want.on ? null : best(videos, T, window_, false)
  if (whole && whole.price < 90) return whole
  const long = best(videos, T, window_, true); return whole && (!long || whole.price < long.price + AT_ONCE) ? whole : long }

// ---- 1. which rows, and how many videos stand left of the cut in each
function* patterns(N, most) { // a row never holds fewer videos than the row above it, except the last
  const go = function* (left, low, rows) { if (left === 0) { yield rows; return } for (let n = Math.min(low, left); n <= Math.min(most, left); n++) { if (n < 2 && N > 1) continue; if (n < low && n !== left) continue; for (let k = 1; k < Math.max(2, n); k++) yield* go(left - n, n, [...rows, { from: N - left, n, k }]) } }
  yield* go(N, 2, []) }

function best(videos, T, window_, long) {
  const N = videos.length, W = T.w, at = (a, b) => a + (b - a) * T.step, minW = at(112, 165), most = Math.max(2, Math.floor(W / minW)), found = []
  for (const rows of patterns(N, most)) { const R = rows.length; if (R < 2 && N > 4) continue
    const natural = rows.map(r => W / r.n / 1.95), low = rows.map(r => W / r.n / 2.7), caps = rows.map(() => 2), room_ = extra(T) + sum(captions(T, caps)), need = room_ + sum(low)
    if (!long && (need > window_ || (window_ - room_) / sum(natural) > 1.55)) continue
    for (const loose of long ? [1, 1.2] : [1]) { const H = long ? room_ + sum(natural) * loose : window_; if (long && H < window_ * 1.04) continue; const D = { videos, T, N, W, H, rows, caps, long, window: window_, swing: at(.07, .045) * W, minW, heights: natural.map(h => h * (H - room_) / sum(natural)) }
      D.shares = rows.map(r => [new Array(r.k).fill(1 / r.k), new Array(r.n - r.k).fill(1 / (r.n - r.k))]); D.want = wanted(D); D.c = middle(D); const off = askew(D); if (off < .16) found.push({ D, off: off * 60 + balance(D) }) } }
  if (!found.length) return null
  const tried = found.sort((a, b) => a.off - b.off).slice(0, long ? 26 : 34).map(({ D }) => { D.price = cost(D); return polish(D, [24, 9]) }).sort((a, b) => a.total - b.total).slice(0, 6).map(D => polish(D, [6, 2, 1])).sort((a, b) => a.total - b.total)
  const D = tried[0]; D.price = D.total; return finish(D) }

const sum = v => v.reduce((a, b) => a + b, 0)
const captions = (T, caps) => caps.map((n, r) => r === caps.length - 1 ? Math.ceil(slot(T.title, n).above + slot(T.title, n).letters) + 3 : slot(T.title, n).all) // the last titles stand on the strip with the tools, which has room of its own
const extra = T => T.open + T.grow // what the row in the light gets on top of its own height
const wanted = D => { const at = ([a, b]) => a + (b - a) * D.T.step, w = D.videos.map((_, i) => at(WANT[tier(i)]) * (tier(i) ? .985 ** i : 1)), area = sum(D.heights) * D.W; return w.map(v => area * v / sum(w)) }

// Where the cut would stand if every row had its own, and how far one straight line is from that
const own = (D, r, y) => { const { from, n, k } = D.rows[r], w = D.want.slice(from, from + n).map(v => v ** .5); return D.W * sum(w.slice(0, k)) / sum(w) - CUT * (y - D.H / 2) }
const middle = D => { const y = tops(D, 0); return sum(D.rows.map((_, r) => own(D, r, y[r] + D.heights[r] / 2))) / D.rows.length }
const askew = D => { const y = tops(D, 0); return Math.sqrt(sum(D.rows.map((_, r) => (own(D, r, y[r] + D.heights[r] / 2) - D.c) ** 2)) / D.rows.length) / D.W }
const balance = D => sum(D.rows.map(r => D.W < 600 && r.n > 2 ? THREE : 0))

// ---- 2. geometry. dir: 1 when the light is left of the cut, -1 when it is right of it
const tops = (D, lit) => { const c = captions(D.T, D.caps), g = extra(D.T), out = []; let y = 0; D.rows.forEach((_, r) => { out.push(y); y += D.heights[r] + c[r] + (r === lit ? g : 0) }); return out }
export const lineAt = (D, dir, y) => D.c + dir * D.swing + CUT * (y - D.H / 2)

// The panels of one row between the edge of the window and the cut. `y` and `h` are those of the waiting panels; the lit one brings its own.
function rowPanels(D, r, dir, y, h, lit, litY, litH) {
  const { from, n, k } = D.rows[r], { gut, cut } = D.T, line = (yy, hh) => lineAt(D, dir, yy + hh / 2), out = []
  for (const side of [0, 1]) { const m = side ? n - k : k, first = side ? from + k : from, end = side ? D.W : 0, inner = line(y, h) + (side ? cut / 2 : -cut / 2), space = Math.abs(inner - end) - (m - 1) * gut, shares = [...D.shares[r][side]]
    const at = lit - first; if (at >= 0 && at < m && m > 1) widen(D, shares, at, space, Math.abs(lineAt(D, -dir, y + h / 2) + (side ? cut / 2 : -cut / 2) - end) - (m - 1) * gut, litH * WIDE)
    let x = side ? null : 0; const widths = shares.map(v => v * space)
    if (side) x = D.W - sum(widths) - (m - 1) * gut
    widths.forEach((w, j) => { const i = first + j, on = i === lit, yy = on ? litY : y, hh = on ? litH : h, edge = side ? j === 0 : j === m - 1; let a = x, b = x + w
      if (edge) { const l = line(yy, hh) + (side ? cut / 2 : -cut / 2); if (side) a = l; else b = l } // each panel meets the cut at its own height
      out.push({ i, row: r, side, x: a, y: yy, w: b - a, h: hh, sl: side && edge ? 1 : 0, sr: !side && edge ? 1 : 0 }); x += w + gut }) }
  return out }
// The lit picture takes room from the others on its side, down to the least that still means something. None of the others is ever wider
// than it was while the light stood across the cut, so no edge of the lit picture moves inwards, and it never leaves the finger.
function widen(D, shares, at, space, narrow, aim) { const least = Math.min(D.minW * .84, space / shares.length), rest = 1 - shares[at], want = Math.min(space - (shares.length - 1) * least, Math.max(space * shares[at], aim)); let taken = 0
  shares.forEach((v, j) => { if (j === at) return; const w = Math.min(v / rest * (space - want), v * narrow); shares[j] = w / space; taken += w }); shares[at] = 1 - taken / space }
const waiting = (D, dir, lit) => { const y = tops(D, lit); return D.rows.flatMap((_, r) => rowPanels(D, r, dir, y[r], D.heights[r], -1)) }

// ---- 3. the price of a page
function cost(D) { const { T, videos } = D, last = D.rows.length - 1, a = waiting(D, 1, 0), b = waiting(D, -1, last); let c = 0
  const all = [[a, 1], [b, -1], [waiting(D, 1, last), 1], [waiting(D, -1, 0), -1]]; D.titleRoom = a.map((_, i) => Math.min(...all.map(([list, dir]) => captionRoom(D, list[i], dir)))) // so that a title breaks in the same way wherever the light is
  for (const [k, list] of [a, b].entries()) { const area = list.map(p => p.w * p.h)
    list.forEach((p, i) => { if (p.w < 40 || p.h < 40) { c += 1e6; return } c += .5 * cropPrice(videos[i].look, p.w, p.h, p.sl, p.sr) + .5 * shape(D, i, p.w, p.h) })
    for (const t of [1, 2]) { const own = area.filter((_, i) => tier(i) === t); if (own.length > 1) c += SPREAD * Math.max(0, Math.log(Math.max(...own) / Math.min(...own) / CLOSE)) } }
  for (const [list] of all) { const area = list.map(p => p.w * p.h); for (const t of [0, 1]) { const low = Math.min(...area.filter((_, i) => tier(i) === t)), high = Math.max(0, ...area.filter((_, i) => tier(i) > t)); if (high * 1.05 > low) c += RANK * (.05 + Math.log(high * 1.05 / low)) } }
  D.rows.forEach((row, r) => { for (let i = row.from; i < row.from + row.n; i++) { const p = titlePrice(videos[i].needs[T.title.size], D.titleRoom[i], D.caps[r]); c += 1.7 * p + (p >= LAST && D.caps[r] === 1 ? SECOND_LINE : 0) } if (r && D.heights[r] > D.heights[r - 1] * 1.02) c += 30 * Math.log(D.heights[r] / D.heights[r - 1]) })
  D.total = c + balance(D) + (D.W > 900 ? OFF_CENTRE * Math.max(0, Math.abs(D.c / D.W - .5) - .07) : 0) + (D.long ? 120 * Math.max(0, Math.log((D.heights[0] + extra(T) + 60) / (.76 * D.window))) : 0) + (D.long ? LONGER * Math.log(Math.max(1, D.H / D.window)) : 0); return D.total }
function shape(D, i, w, h) { const off = Math.log(w * h / D.want[i]), r = w / h; return 3 * Math.abs(off) + 1.6 * Math.abs(Math.log(r / WIDE)) ** 1.5 + 150 * Math.max(0, Math.log(r / FLAT)) + 34 * Math.max(0, Math.log(TALL / r)) + 30 * Math.max(0, Math.log(D.minW / w)) + 60 * Math.max(0, Math.log((72 + 40 * D.T.step) / h)) }

// A title stands under its picture, keeps clear of the cut on its way down, and ends before the next picture begins
export function captionBox(D, p, dir) { const { T } = D, need = room(T.title.size) + 1, low = p.y + p.h + slot(T.title, 2).above + slot(T.title, 2).letters, l = y => lineAt(D, dir, y)
  const x = p.sl ? Math.max(l(p.y + p.h) + T.cut / 2 + need, p.x - p.h * SLOPE / 2 * -Math.sign(CUT) + T.pad) : p.x + T.pad, end = p.sr ? l(low) - T.cut / 2 - need : p.x + p.w - T.right; return { x, end } }
const captionRoom = (D, p, dir) => { const b = captionBox(D, p, dir); return b.end - b.x }

// ---- 4. let everything move a little for as long as that helps: first in large steps, then in small ones
function polish(D, steps) { let now = cost(D); const R = D.rows.length, attempt = (go, back) => { go(); const c = cost(D); if (c < now - .01) { now = c; return true } back(); return false }
  for (const s of steps) for (let turn = 0, moved = true; moved && turn < 5; turn++) { moved = false
    for (const d of [-s, s]) moved = attempt(() => D.c += d, () => D.c -= d) || moved
    for (let a = 0; a < R; a++) for (let b = 0; b < R; b++) if (a !== b) moved = attempt(() => { D.heights[a] += s; D.heights[b] -= s }, () => { D.heights[a] -= s; D.heights[b] += s }) || moved
    for (const sides of D.shares) for (const v of sides) for (let j = 1; j < v.length; j++) for (const d of [-s / D.W, s / D.W]) moved = attempt(() => { v[j] += d; v[j - 1] -= d }, () => { v[j] -= d; v[j - 1] += d }) || moved
    for (let r = 0; r < R; r++) { const n = 3 - D.caps[r], had = captions(D.T, D.caps)[r], keep = [...D.heights]; moved = attempt(() => { D.caps[r] = n; const more = had - captions(D.T, D.caps)[r]; D.heights = D.heights.map(h => h + more / R) }, () => { D.caps[r] = 3 - n; D.heights = keep }) || moved } }
  cost(D); return D }

// ---- 5. the finished page, and the page with the light on one of its videos
function finish(D) { const { T, videos } = D; D.type = T; D.titles = videos.map((v, i) => set(v.short, T.title.size, D.titleRoom[i], D.caps[D.rows.findIndex(r => i >= r.from && i < r.from + r.n)]))
  D.base = waiting(D, 1, 0).map(p => crop(videos[p.i].look, p.w, p.h, p.sl, p.sr)); return D }

// The lit picture is as high as it may be, unless a lower one shows more: nobody and no word that was there in the dark goes missing in the light.
function litHeight(D, r, dir, lit, y, most) { const look = D.videos[lit].look, was = D.base[lit]; let best = null
  for (const part of [1, .93, .86, .79]) { const h = most * part, p = rowPanels(D, r, dir, y, D.heights[r], lit, y, h).find(q => q.i === lit), c = crop(look, p.w, h, p.sl, p.sr, { ...was, hold: .12 }, true), lost = Math.max(0, was.people - c.people) * 10 + Math.max(0, was.told - c.told) * 6; if (!best || lost < best.lost - .5) best = { h, lost }; if (!lost) break }
  return best.h }

// side: 'below' when the words stand under the lit picture, 'above' when they stand over it. The tapped picture never leaves the finger:
// when the light comes from a row above, the row opens upwards, and when it comes from below, downwards.
export function stand(D, lit, side = 'below') { const { T, videos } = D, r = D.rows.findIndex(q => lit >= q.from && lit < q.from + q.n), Y = tops(D, r), c = captions(T, D.caps), g = extra(T), under = side === 'below', left = lit < D.rows[r].from + D.rows[r].k, dir = left ? 1 : -1
  const litY = under ? Y[r] : Y[r] + T.open, reach = litHeight(D, r, dir, lit, litY, D.heights[r] + c[r] + T.grow - (under ? 0 : T.gut + 2)) // the lit picture takes the place of its own title too
  const panels = D.rows.flatMap((_, q) => q === r ? rowPanels(D, r, dir, under ? Y[r] : Y[r] + g, D.heights[r], lit, litY, reach) : rowPanels(D, q, dir, Y[q], D.heights[q], -1)).sort((a, b) => a.i - b.i)
  for (const p of panels) { const on = p.i === lit, near = { ...D.base[p.i], hold: on ? .12 : .4 }; p.crop = crop(videos[p.i].look, p.w, p.h, p.sl, p.sr, near, on); p.on = on
    const box = captionBox(D, p, dir), t = D.titles[p.i], wide = box.end - box.x; p.title = { x: box.x, y: p.y + p.h, ...(wide >= D.titleRoom[p.i] - 1 ? t : set(videos[p.i].short, T.title.size, wide, D.caps[p.row])) } }
  const S = { lit, side, dir, row: r, panels, zone: { y: under ? litY + reach : Y[r], h: T.open }, line: { top: lineAt(D, dir, 0), end: lineAt(D, dir, D.H) } }
  S.words = words(videos[lit], D, S); return S }

// The light comes from video `before`: the row opens towards it. In the same row it stays as it is.
export const sideOf = (D, i, before, side = 'below') => { const row = j => D.rows.findIndex(q => j >= q.from && j < q.from + q.n); return before === undefined ? 'below' : row(i) === row(before) ? side : row(i) > row(before) ? 'above' : 'below' }
