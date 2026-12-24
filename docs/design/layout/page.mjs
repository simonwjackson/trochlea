// THE LAYOUT: twelve videos and a window give one page. Pure: the same input always gives the same page.
//
//   page(videos, view, want) view = { w, h, top, bottom, large }, see type.mjs. want.on: endless mode, so the page is one of several. want.last: it is the last one
//   openAt(page, i, before) where the open line goes when the light moves to video i
//
// The page is a pile of rows. One cut runs down through all of them, except through a first row that holds one video, and the last
// row ends at it. The room around words is given first and never bargained with; the pictures get what is left.
// When the window cannot hold twelve pictures that are worth looking at, the page is longer than the window. It still ends.
import { CUT, room, slot, type } from './type.mjs'
import { crop, look, price as cropPrice } from './crop.mjs'
import { needs, price as titlePrice, set, shorten } from './titles.mjs'

const GRID = 96                       // the search puts upright edges on a grid of this many columns; polishing leaves it
const FALL = .90, LEAD = [1.6, 2.2]   // every video is wanted 10 % smaller than the one before it, and the first about twice as big: less on a small window, more on a large one
const GOOD = 60, AT_ONCE = 45         // a page that costs less than GOOD stays as it is; else a longer one may win, but to see all twelve at once is worth AT_ONCE
const LONGER = 40                     // what it costs to put the end farther away, for each e times
const ALONE = 34                      // on a narrow window the first video has the first row for itself, unless another page is this much better
const FEW = 16                        // on a wide window the first row holds three at most, on the same terms: fewer in a row makes them larger
const WIDE = 16 / 9, FLAT = 2.7, FLAT_FIRST = 3.45 // wider than this a picture is a stripe; a first video alone in its row may be wider

export const video = (v, picture) => ({ ...v, short: shorten(v.title), look: look(picture) })

export function page(videos, view, { on = false, last = false } = {}) {
  const T = type(view), key = T.title.size; for (const v of videos) (v.needs ??= {})[key] ??= needs(v.short, key)
  const whole = !on && search(videos, T, { W: T.w, A: T.h - T.top - T.bottom, long: false }); if (whole && whole.cost < GOOD) return whole
  const side = T.w > T.h // too long for the window: the four ways out leave the end of the page and stand at the edge of the window
  const longer = search(videos, T, side ? { W: T.w - T.touch - 2 * T.pad, A: T.h - T.top - T.bottom, long: 'side', last } : { W: T.w, A: T.h - T.top - T.bottom - T.touch - 4, long: 'foot', last })
  return whole && whole.cost < longer.cost + AT_ONCE ? whole : longer }

// ---- which rows
function splits(N, most) { // a row never holds fewer videos than the row above it, except the last, which leaves room for the end
  const out = [], go = (left, low, row) => { if (row.length && left > 0 && left <= most) out.push([...row, left]); for (let n = low; n <= Math.min(most, left - 1); n++) go(left - n, n, [...row, n]) }
  if (N <= most) out.push([N]); go(N, 1, []); return out }

function search(videos, T, { W, A, long, last }) {
  const N = videos.length, at = (a, b) => a + (b - a) * T.step, minW = at(116, 170), minH = at(72, 124), minA = at(9600, 23000)
  const across = T.step >= .6 && !long ? 4 : 2, end = last ? [at(112, 150), at(170, 230)] : long ? [at(44, 60), at(90, 130)] : across === 4 ? [4 * T.touch + 30, 4 * T.touch + 128] : [2 * T.touch + 20, 2 * T.touch + 92]
  const foot = Math.max(0, Math.ceil(room(T.title.size) + 2 - T.bottom)), slots = [1, 2, 3].map(n => slot(T.title, n)), S = slots.map(s => s.all), F = slots.map(s => Math.ceil(s.above + s.letters) + foot)
  const part = videos.map((_, i) => FALL ** i * (i ? 1 : at(...LEAD))), sum = part.reduce((a, b) => a + b, 0), over = CUT * T.open, most = Math.min(7, Math.floor(W / minW))
  let want = []
  // ---- the price of one panel, without its neighbours
  const shape = (i, w, h) => { const a = Math.log(w * h / want[i]), r = Math.log(w / h / WIDE), flat = !i && w > W * .95 ? FLAT_FIRST : FLAT
    return 2.6 * Math.abs(a) + (i ? 0 : 20 * Math.max(0, a - .4)) + 2.2 * Math.abs(r) ** 1.5 + 60 * Math.max(0, Math.log(w / h / flat)) + 9 * Math.max(0, Math.log(1.3 * h / w)) + 24 * Math.max(0, Math.log(minA / (w * h))) + 30 * Math.max(0, Math.log(minW / w)) + 40 * Math.max(0, Math.log(.95 * minH / h)) }
  const roomOf = (w, h, sl, sr) => w + (sr ? CUT * h / 2 : 0) - (sl ? CUT * (h / 2 + 2 * T.title.lead) : 0) - T.pad - T.right
  const panel = (i, w, h, sl, sr, n, moves) => { const q = videos[i].look; let c = cropPrice(q, w, h, sl, sr)
    if (moves && (sl || sr)) c += .7 * Math.max(0, cropPrice(q, w + over * (sl - sr), h, sl, sr) - c) // the same row after it has slid along the cut
    return c + shape(i, w, h) + titlePrice(videos[i].needs[T.title.size], roomOf(w, h, sl, sr), n) + (n === 3 ? .5 : 0) }

  // ---- first in steps: every split into rows, every place for the cut, every height
  const g = W / GRID, q = Math.max(4, Math.round(long ? W / 150 : A / 200)), found = [], sums = v => v.reduce((a, b) => a + b, 0), memo = new Map(), base = Math.floor(minH * .9 / q) * q
  let shortest = Infinity // of the pages that are longer than the window
  for (const rows of splits(N, most).sort((a, b) => a.length - b.length)) for (const loose of long ? [1, 1.2, 1.4] : [1]) {
    const R = rows.length; if (R < 2 && N > 2) continue
    const low = rows.map((n, r) => Math.max(minH * (long ? 1 : .94), W / n / (n === 1 ? 3.45 : 2.75))), good = rows.map((n, r) => Math.max(minH * 1.12, W / n / (n === 1 ? 3 : 2.05)))
    const lines = rows.map((n, r) => r || n > 1 ? 1 : 0), words = T.open + sums(rows.map((n, r) => (r === R - 1 ? F : S)[lines[r]]))
    if (!long && sums(low) + words > A) continue
    const P = long ? Math.round(sums(good) * loose + words) : A, free = P - words; if (P > 2 * shortest) continue; shortest = Math.min(shortest, P)
    if (free / sums(rows.map(n => W / n)) > 1.12) continue // the pictures would be columns
    const about = Math.round(Math.log(free) / .07); want = part.map(v => W * Math.exp(about * .07) * .96 * v / sum) // in steps, so that splits with about the same room share their work
    const levels = Array.from({ length: Math.floor((Math.min(free * .7, W / rows[0] * (rows[0] === 1 ? .5 : .9)) - base) / q) + 1 }, (_, j) => base + j * q), J = levels.length, Y = Math.round(P / q) + 1
    const starts = rows.map((_, r) => sums(rows.slice(0, r)))
    // the best way to fill row r at height j with n title lines, for every place x of the cut
    const row = (r, j, n) => { const last = r === R - 1, moves = r > 0 && !last, key = ((((about * 16 + starts[r]) * 16 + rows[r]) * 4 + moves * 2 + last) * 256 + j) * 4 + n; let c = memo.get(key); if (!c) memo.set(key, c = fill(starts[r], rows[r], levels[j], n, moves, last)); return c }
    const fill = (s, n, h, l, moves, last) => { const out = new Float32Array(GRID + 1).fill(1e9)
      if (n === 1 && !s && !last) return out.fill(panel(0, W, h, 0, 0, l, false))
      const list = (i, sl, sr) => Float32Array.from({ length: GRID + 1 }, (_, k) => k * g - T.gut < 40 ? 1e9 : panel(i, k * g - T.gut, h, sl, sr, l, moves))
      const join = (a, c, up) => { const o = new Float32Array(GRID + 1).fill(1e9); for (let x = 0; x <= GRID; x++) if (a[x] < 1e8) for (let k = 3; k <= (up ? GRID - x : x); k++) { const v = a[x] + c[k], to = up ? x + k : x - k; if (v < o[to]) o[to] = v } return o }
      const zero = at => { const o = new Float32Array(GRID + 1).fill(1e9); o[at] = 0; return o }, left = [zero(0)], right = [zero(GRID)]
      for (let k = 1; k < n; k++) left.push(join(left[k - 1], list(s + k - 1, 0, 0), true))
      if (last) return join(left[n - 1], list(s + n - 1, 0, 1), true)
      for (let k = 1; k < n - 1; k++) right.push(join(right[k - 1], list(s + n - k, 0, 0), false))
      for (let k = 1; k < n; k++) { const a = join(left[k - 1], list(s + k - 1, 0, 1), true), b = join(right[n - k - 1], list(s + k, 1, 0), false); for (let x = 0; x <= GRID; x++) if (a[x] + b[x] < out[x]) out[x] = a[x] + b[x] }
      return out }
    const mine = []
    for (let e = end[0]; e <= end[1] + .1; e += Math.max(6, (end[1] - end[0]) / 8)) { // e: how wide the end is, at half the height of the last row
      const last = levels[Math.max(0, Math.min(J - 1, Math.round((free / R - levels[0]) / q)))], c = W - e - CUT * (P / 2 - F[1] - last / 2)
      const next = Array.from({ length: R + 1 }), pick = Array.from({ length: R }), px = r => r ? T.open : 0
      for (let r = R - 1; r >= 0; r--) { const f = next[r] = new Float32Array(Y * J).fill(1e9), way = pick[r] = new Int32Array(Y * J), after = next[r + 1]
        for (let y = 0; y < (r ? Y : 1); y++) { let m = 1e9, w = 0
          for (let j = 0; j < J; j++) { if (levels[j] >= low[r] * .93) for (let n = 1; n <= (T.step > .5 ? 2 : 3); n++) { if (r && r < R - 1 && n === 1 && T.w < 600) continue
            const size = Math.round((levels[j] + (r === R - 1 ? F : S)[n - 1]) / q), x = Math.round((c + CUT * (y * q + px(r) + levels[j] / 2 - P / 2)) / g); if (x < 0 || x > GRID) continue
            let v; if (r === R - 1) v = Math.abs(y + size - Math.round((P - T.open) / q)) < 1 ? row(r, j, n)[x] : 1e9; else { if (y + size >= Y) continue; v = after[(y + size) * J + j]; if (v < m) v += row(r, j, n)[x] }
            if (v < m) { m = v; w = j * 4 + n } }
            f[y * J + j] = m; way[y * J + j] = w } } }
      const v = next[0][J - 1]; if (v >= 1e8) continue
      const page = { price: v, rows, P, c, want, H: [], n: [], k: [], ups: [] }; let y = 0, j = J - 1
      for (let r = 0; r < R; r++) { const w = pick[r][y * J + j], n = w & 3; j = w >> 2; page.H.push(levels[j]); page.n.push(n); page.x ??= []; page.x.push(Math.round((c + CUT * (y * q + px(r) + levels[j] / 2 - P / 2)) / g)); y += Math.round((levels[j] + (r === R - 1 ? F : S)[n - 1]) / q) }
      mine.push(page) }
    mine.sort((a, b) => a.price - b.price); found.push(...mine.slice(0, 1)) }
  if (!found.length) return null

  // ---- then in px: read the uprights back, let everything move a little, and count the order of sizes too
  const starts = rows => rows.reduce((a, n) => [...a, a.at(-1) + n], [0])
  const build = p => { const R = p.rows.length, s = starts(p.rows), out = []; let y = 0
    p.rows.forEach((n, r) => { const h = p.H[r], last = r === R - 1, line = (last ? F : S)[p.n[r] - 1], x = p.c + CUT * (y + h / 2 - p.P / 2), k = last ? n : p.k[r]
      const edges = [0, ...p.ups[r].slice(0, k - 1)], tail = p.ups[r].slice(k - 1), put = (j, a, b, sl, sr) => out.push({ i: s[r] + j, x: a, w: b - a, y, h, sl, sr, row: r, line, n: p.n[r] }), g = T.gut / 2
      if (n === 1 && !last) put(0, 0, W, 0, 0)
      else { edges.forEach((a, j) => put(j, a + (j ? g : 0), (j === k - 1 ? x : edges[j + 1]) - g, 0, j === k - 1 ? 1 : 0)); if (!last) [x, ...tail].forEach((a, j, all) => put(k + j, a + g, j === all.length - 1 ? W : all[j + 1] - g, j ? 0 : 1, 0)) }
      y += h + line + (r ? 0 : T.open) }); return out }
  const order = list => { let c = 0; const a = list.map(q => q.w * q.h); for (let i = 1; i < a.length; i++) { c += 7 * Math.max(0, Math.log(a[i] / a[i - 1]) - .05) + 40 * Math.max(0, Math.log(at(1.4, 1.7) * a[i] / a[0])); for (let k = 1; k <= i - 3; k++) c += 6 * Math.max(0, Math.log(a[i] / a[k]) - .08) } return c }
  const cost = p => { want = p.want; const list = build(p); let c = order(list); const e = W - list.at(-1).x - list.at(-1).w; c += .4 * Math.max(0, end[0] - e, e - end[1])
    p.H.forEach((h, r) => { if (r) c += 30 * Math.max(0, Math.log(h / p.H[r - 1])) })
    for (const q of list) { if (q.w < 40 || q.h < 40) return 1e9; c += panel(q.i, q.w, q.h, q.sl, q.sr, q.n, q.row > 0 && q.row < p.rows.length - 1) }
    const need = (q, n) => titlePrice(videos[q.i].needs[T.title.size], roomOf(q.w, q.h, q.sl, q.sr), n) // a title line that no title of the row uses belongs to the pictures
    p.n.forEach((n, r) => { if (n > 1 && list.every(q => q.row !== r || need(q, n - 1) <= need(q, n))) c += 5 }); return c }
  const read = p => { want = p.want; const R = p.rows.length, s = starts(p.rows), spare = (p.P - T.open - sums(p.H) - sums(p.n.map((n, r) => (r === R - 1 ? F : S)[n - 1]))) / R; p.H = p.H.map(h => h + spare)
    p.rows.forEach((n, r) => { const last = r === R - 1, moves = r > 0 && !last, X = p.x[r], h = p.H[r], one = (i, k, sl, sr) => k * g - T.gut < 40 ? 1e9 : panel(i, k * g - T.gut, h, sl, sr, p.n[r], moves); let best = { c: Infinity }
      if (n === 1 && !last) { p.k.push(0); p.ups.push([]); return }
      const memo = new Map(), go = (i, m, from, to, first, end) => { // m panels between two edges; first or end is 1 where that edge is the cut
        if (m === 1) return { c: one(i, to - from, first, end), u: [] }; const key = `${i},${m},${from},${to},${first},${end}`; if (memo.has(key)) return memo.get(key); let b = { c: Infinity, u: [] }
        for (let x = from + 3; x < to - 3; x++) { const c0 = one(i, x - from, first, 0); if (c0 >= b.c) continue; const t = go(i + 1, m - 1, x, to, 0, end); if (c0 + t.c < b.c) b = { c: c0 + t.c, u: [x, ...t.u] } } memo.set(key, b); return b }
      if (last) best = { ...go(s[r], n, 0, X, 0, 1), k: n }; else for (let k = 1; k < n; k++) { const a = go(s[r], k, 0, X, 0, 1), b = go(s[r] + k, n - k, X, GRID, 1, 0); if (a.c + b.c < best.c) best = { c: a.c + b.c, k, u: [...a.u, ...b.u] } }
      p.k.push(best.k); p.ups.push(best.u.map(x => x * g)) }); p.price = cost(p); return p }
  const polish = p => { let now = p.price; const R = p.rows.length, attempt = (go, back) => { go(); const c = cost(p); if (c < now - .01) { now = c; return true } back(); return false }
    for (const s of [16, 7, 3, 1]) for (let turn = 0, better = true; better && turn < 4; turn++) { better = false
      for (const d of [-s, s]) { better = attempt(() => p.c += d, () => p.c -= d) || better
        for (const u of p.ups) for (let k = 0; k < u.length; k++) better = attempt(() => u[k] += d, () => u[k] -= d) || better }
      for (let a = 0; a < R; a++) for (let b = 0; b < R; b++) if (a !== b) better = attempt(() => { p.H[a] += s; p.H[b] -= s }, () => { p.H[a] -= s; p.H[b] += s }) || better
      for (let r = 0; r < R; r++) for (const d of [-1, 1]) { const n = p.n[r] + d, of = r === R - 1 ? F : S; if (n < 1 || n > 3 || T.step > .5 && n > 2) continue; const own = [...p.H], more = of[n - 1] - of[p.n[r] - 1]; better = attempt(() => { p.n[r] = n; p.H = p.H.map(h => h - more / R) }, () => { p.n[r] = n - d; p.H = own }) || better } }
    for (let r = 0, list = build(p); r < R; r++) while (p.n[r] > 1 && list.every(q => q.row !== r || titlePrice(videos[q.i].needs[T.title.size], roomOf(q.w, q.h, q.sl, q.sr), p.n[r] - 1) <= titlePrice(videos[q.i].needs[T.title.size], roomOf(q.w, q.h, q.sl, q.sr), p.n[r]))) {
      const of = r === R - 1 ? F : S; p.n[r]--; p.H[r] += of[p.n[r]] - of[p.n[r] - 1] } // a line that is still not used goes to the pictures of its own row
    p.price = cost(p); return p }
  const price = p => p.price + LONGER * Math.log(p.P / A) + (W < 600 && p.rows[0] > 1 ? ALONE : 0) + (W > 1000 && p.rows[0] > 3 ? FEW : 0)
  const ready = found.sort((a, b) => price(a) - price(b)).slice(0, 8).map(read).map(polish).sort((a, b) => price(a) - price(b))
  let best = null
  for (const p of ready.slice(0, 3)) { const list = build(p), rest = list.map(q => crop(videos[q.i].look, q.w, q.h, q.sl, q.sr)), total = price(p) + sums(rest.map(c => 25 * c.faces + 14 * c.words + 5 * c.close)); if (!best || total < best.total) best = { total, p, list, rest } }
  return finish(videos, T, { W, A, long, across }, best.p, best.list, best.rest) }

// ---- the finished page: whole px for what stands still, and every crop in all four states
function finish(videos, T, { W, A, long, across }, p, list, rest) {
  const R = p.rows.length, over = CUT * T.open, r2 = v => Math.round(v * 100) / 100, moves = r => r > 0 && r < R - 1
  const keep = c => ({ W: r2(c.W), left: r2(c.left), top: r2(c.top), grow: c.grow ?? 0, faults: [c.faces, c.words, c.close] }), bad = c => 9 * c.faces + 9 * c.words + 2 * c.close + (c.close ? (10 - c.least) / 10 : 0)
  // Under the light a panel reaches down over the place of its title and shows more of its picture, as far as that cuts nothing new
  const lit = (q, c, w, more) => { const look = videos[q.i].look, own = crop(look, w, q.h, q.sl, q.sr, { ...c, hold: .3 }, true), still = bad(own) <= bad(c) + .05 ? own : c
    for (let g = Math.floor(more); g > 8; g -= 4) { const low = CUT * g / 2, k = crop(look, w + low * (q.sr - q.sl), q.h + g, q.sl, q.sr, { ...c, hold: .3 }, true); if (bad(k) <= bad(c) + .05 && k.W <= 1.5 * c.W) return { ...k, left: k.left + low * q.sl, grow: g } } return { ...still, grow: 0 } }
  const panels = list.map((q, k) => { const look = videos[q.i].look, wide = q.w + over * (q.sl - q.sr) * moves(q.row), a = rest[k], b = moves(q.row) && (q.sl || q.sr) ? crop(look, wide, q.h, q.sl, q.sr, { ...a, hold: .3 }) : a
    const d = CUT * q.h / 2, width = q.w + (q.sr ? d : 0) - (q.sl ? CUT * (q.h / 2 + 2 * T.title.lead) : 0) - T.pad - T.right, title = set(videos[q.i].short, T.title.size, width, q.n)
    // With the words below it the panel may reach down to them; with the words above it, it stops a gutter before the next row
    return { i: q.i, row: q.row, x: r2(q.x), y: r2(q.y), w: r2(q.w), h: r2(q.h), sl: q.sl, sr: q.sr, line: q.line, title, rest: keep(a), slid: keep(b), restLit: keep(lit(q, a, q.w, q.row ? q.line - T.gut : q.line)), slidLit: keep(lit(q, b, wide, q.line)) } })
  const first = p.rows.map((_, r) => panels.find(q => q.row === r)), last = first.at(-1), tops = first.map(q => q.y), H = first.map(q => q.h), line = first.map(q => q.line)
  return { type: T, w: W, h: p.P, window: A, long, across, rows: p.rows, tops, H, line, open: T.open, lone: p.rows[0] === 1, cut: { x: r2(p.c), y: r2(p.P / 2) }, end: { from: last.y, to: p.P }, cost: r2(p.price), panels } }

// The open line goes to the nearer side of the row in the light, so that this row stands still.
export const openAt = (page, i, before = 0) => { const r = page.panels[i].row, R = page.rows.length; return Math.max(0, Math.min(R - 2, Math.min(r, Math.max(r - 1, before)))) }
