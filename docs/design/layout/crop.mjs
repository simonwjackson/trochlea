// Which part of a picture a panel shows. A picture is cut so that faces and words are whole and have room, or are not there.
//
// A panel is w wide at half its height and h high. sl and sr are 1 where its left or right side is the cut, else 0.
// The search runs in panel heights, so one search serves every panel of the same shape.
import { CUT, SLOPE } from './type.mjs'
export const NEED = 10.5 // px between the words in a picture and any edge
const PLATE = .3         // words often stand on a plate that reaches this much of their height past them: it goes with them
const EYE = .42          // the eyes stand a little above the middle

// what a broken promise costs. room: words nearer than NEED to an edge. tight: words that have less room than they are high. margin: the
// part of the panel that shows the continued margin of a picture instead of the picture, for each tenth of its width or height.
// Wishes about size and place cost 0 to 3
// lost: how much of what matters in the picture is left out; lostBlind: the same without a face. through: an edge that cuts through
// something that stands out, for each side of the panel. above: what is cut off at the top of a picture without a face, because heads that
// the program does not know as faces are up there.
// face: for each twelfth of its outline that is outside; half: the same for a second face; away: a second face that is left out
export const PRICE = { face: 13, near: 5, half: 8, away: 50, words: 44, room: 40, tight: 12, margin: 5, lost: 4, lostBlind: 9, through: 26, above: 14 }

export function look(p) { // from pictures.json
  const tallest = Math.max(0, ...p.faces.map(f => f.box[3])), people = p.faces.filter(f => f.box[3] >= .6 * tallest && f.box[3] >= .05).slice(0, 4), ratio = p.size[0] / p.size[1] // an audience does not count
  const f = people.map(({ box: [x, y, w, h] }) => ({ x, y, r: x + w, b: y + h })), mean = v => v.reduce((a, b) => a + b, 0) / v.length
  const mass = p.words.reduce((a, [l, t, r, b]) => a + (r - l) * (b - t), 0) || 1
  const grid = p.matters ?? new Array(COLS * ROWS).fill(1), sums = table2(grid), hard = table2(grid.map(v => v * v / 99)); return { sums, hard, all: sums.at(-1), mass, own: p.own ?? [0, 0, 1, 1], ratio, faces: f, tall: Math.max(0, ...f.map(f => f.b - f.y)), words: p.words, tables: new Map(),
    x: f.length ? (Math.min(...f.map(f => f.x)) + Math.max(...f.map(f => f.r))) / 2 : p.detail[0], y: f.length ? mean(people.map(f => f.eye)) : p.detail[1] } }

// Sums over the grid of what matters, so that any part of it can be asked in one step
const COLS = 32, ROWS = 18
function table2(grid) { const s = new Float64Array((COLS + 1) * (ROWS + 1)); for (let y = 0; y < ROWS; y++) for (let x = 0, line = 0; x < COLS; x++) { line += grid[y * COLS + x]; s[(y + 1) * (COLS + 1) + x + 1] = s[y * (COLS + 1) + x + 1] + line } return s }
function corner(s, x, y) { x = Math.min(COLS, Math.max(0, x * COLS)); y = Math.min(ROWS, Math.max(0, y * ROWS)); const i = Math.min(COLS - 1, x | 0), j = Math.min(ROWS - 1, y | 0), f = x - i, g = y - j, a = j * (COLS + 1) + i, b = a + COLS + 1; return (s[a] * (1 - f) + s[a + 1] * f) * (1 - g) + (s[b] * (1 - f) + s[b + 1] * f) * g }
const part = (s, x0, y0, x1, y1) => corner(s, x1, y1) - corner(s, x0, y1) - corner(s, x1, y0) + corner(s, x0, y0)
const EDGE = .03 // an edge is felt this far on both sides, as a part of the picture

const RING = Array.from({ length: 12 }, (_, k) => [.5 + Math.cos(k * Math.PI / 6) / 2, .5 + Math.sin(k * Math.PI / 6) / 2])

// The best crops for a panel of aspect a: one for each distance in `needs` (in panel heights) that words must keep.
// near: the crop that this one moves from. It stays as close to it as it can.
export function search(q, a, sl, sr, needs, { zooms = 16, across = 18, down = 10, most = 2.2, margin = PRICE.margin, dearer = 1, near = null, around = null } = {}) {
  const d = SLOPE / 2, x0 = sl ? -d : 0, wide = a + (sr ? d : 0) - x0, R = q.ratio, base = Math.max(wide, R), eye = q.faces.length ? EYE : .5, first = q.faces[0], dear = first ? 1.2 : 4 // without a face nobody knows what matters, so as much as possible stays in sight
  const L = y => sl ? CUT * (y - .5) : 0, E = y => a + (sr ? CUT * (y - .5) : 0), best = needs.map(() => ({ cost: Infinity })), n = q.words.length
  const inside = new Float32Array(n), cut = new Float32Array(n); let limit = Infinity
  const weigh = (W, left, top) => { const H = W / R, seen = wide / (W * H)
    let cost = dear * (1 - seen) + 10 * Math.max(0, .5 - seen) + 1.5 * Math.abs((left + q.x * W) / a - .5) + Math.abs(top + q.y * H - eye) + 3 * Math.max(0, .34 - (first ? q.tall * H : .34))
    const o = q.own, beyond = Math.max(0, left + o[0] * W - x0) / wide + Math.max(0, x0 + wide - left - o[2] * W) / wide + Math.max(0, top + o[1] * H) + Math.max(0, 1 - top - o[3] * H); cost += margin * 10 * beyond
    const u0 = (x0 - left) / W, u1 = (x0 + wide - left) / W, v0 = -top / H, v1 = (1 - top) / H, s = q.sums, dense = (a, b, c, e) => part(q.hard, a, b, c, e) / Math.max(1e-6, (c - a) * (e - b) * COLS * ROWS * 99)
    cost += dearer * (first ? PRICE.lost : PRICE.lostBlind) * (1 - part(s, u0, v0, u1, v1) / q.all)
    if (!first) cost += PRICE.above * Math.max(0, v0)
    if (cost >= limit) return
    if (u0 > .012) cost += PRICE.through * dense(u0 - EDGE, v0, u0 + EDGE, v1); if (u1 < .988) cost += PRICE.through * dense(u1 - EDGE, v0, u1 + EDGE, v1)
    if (v0 > .012) cost += PRICE.through * dense(u0, v0 - EDGE, u1, v0 + EDGE); if (v1 < .988) cost += PRICE.through * dense(u0, v1 - EDGE, u1, v1 + EDGE)
    if (near) cost += near.hold * (9 * Math.abs(W / Math.max(near.W, base) - 1) + 3 * Math.abs(left + q.x * W - near.left - q.x * near.W) / a + 2 * Math.abs(top + q.y * H - near.top - q.y * near.W / R))
    if (cost >= limit) return
    for (let k = 0; k < q.faces.length; k++) { const f = q.faces[k], l = left + f.x * W, w = (f.r - f.x) * W, t = top + f.y * H, h = (f.b - f.y) * H; let out = 0, gap = 9
      for (const [u, v] of RING) { const x = l + u * w, y = t + v * h, g = Math.min(y, 1 - y, x - L(y), E(y) - x); if (g < -.006) out++; if (g < gap) gap = g }
      if (out) cost += out === 12 && k ? PRICE.away * dearer ** 2 : (k ? PRICE.half : PRICE.face) * out ** .8
      else { const own = f.y < .02 || f.b > .98 || f.x < .02 || f.r > .98; if (gap < .03 && !own) cost += k ? 2 : PRICE.near; cost += 2.5 * Math.max(0, .2 * h - t) } // hair
      if (cost >= limit) return }
    for (let k = 0; k < n; k++) { const b = q.words[k], l = left + b[0] * W, t = top + b[1] * H, r = left + b[2] * W, u = top + b[3] * H, t1 = Math.max(0, t), u1 = Math.min(1, u), o = PLATE * (u - t); inside[k] = 9; cut[k] = 0
      if (u + o <= 0 || t - o >= 1 || r + o <= Math.min(L(t1), L(u1)) || l - o >= Math.max(E(t1), E(u1))) { cost += dearer * (first ? 1.5 : 7) * (b[2] - b[0]) * (b[3] - b[1]) / q.mass; continue } // left out: a small loss, or a large one when the words are the picture
      inside[k] = Math.min(t, 1 - u, l - Math.max(L(t1), L(u1)), Math.min(E(t1), E(u1)) - r); cut[k] = inside[k] < -.004 ? PRICE.words * (.6 + 8 * (b[3] - b[1])) : 0 }
    let crammed = 0; for (let k = 0; k < n; k++) { const tall = Math.min(.2, (q.words[k][3] - q.words[k][1]) * H); if (inside[k] < tall) crammed = Math.max(crammed, (tall - inside[k]) / .2) } // large letters want more room, as much as they are high
    cost += PRICE.tight * Math.min(1, crammed)
    let worst = 0
    for (let j = 0; j < needs.length; j++) { const need = needs[j]; let c = cost
      for (let k = 0; k < n && c < best[j].cost; k++) { if (inside[k] >= need) continue
        const tiny = (q.words[k][3] - q.words[k][1]) * H < need * .57 // letters under 6 px are texture
        c += dearer * (cut[k] || PRICE.room * (.25 + .75 * (need - inside[k]) / need)) * (tiny ? .12 : 1) }
      if (c < best[j].cost) best[j] = { cost: c, W, left, top }
      if (best[j].cost > worst) worst = best[j].cost }
    limit = worst }
  if (around) { const { W: w0, left: l0, top: t0, dz, dx, dy } = around // a closer look around a crop that was found before
    for (let i = -4; i <= 4; i++) { const W = Math.max(base, w0 * (1 + dz * i / 4)); for (let j = -4; j <= 4; j++) for (let k = -4; k <= 4; k++) {
      const grown = W / w0, left = Math.min(x0, Math.max(x0 + wide - W, l0 - q.x * w0 * (grown - 1) + dx * j / 4)), top = Math.min(0, Math.max(1 - W / R, t0 - q.y * w0 / R * (grown - 1) + dy * k / 4)); weigh(W, left, top) } }
    return best }
  for (let z = 0; z <= zooms; z++) { const W = base * (1 + (most - 1) * z / zooms), H = W / R, sx = W - wide, sy = H - 1
    if (dear * (1 - wide / (W * H)) >= limit) break
    for (let i = 0; i <= across; i++) { if (i && sx < .004) break; for (let j = 0; j <= down; j++) { if (j && sy < .004) break; weigh(W, x0 - sx * i / across, -sy * j / down) } } }
  return best }

// ---- once for each picture: what it costs to show it in a panel of any shape. This is all that the search for a page needs to know.
export const SHAPES = Array.from({ length: 36 }, (_, i) => .78 * 1.062 ** i), HEIGHTS = [60, 70, 82, 96, 112, 132, 156, 186, 226, 290, 400, 600]
export function table(q, sl, sr) { const key = sl * 2 + sr; let t = q.tables.get(key)
  if (!t) { const needs = HEIGHTS.map(h => NEED / h); t = HEIGHTS.map(() => new Float32Array(SHAPES.length))
    SHAPES.forEach((a, i) => search(q, a, sl, sr, needs).forEach((c, j) => t[j][i] = c.cost)); q.tables.set(key, t) }
  return t }
export function price(q, w, h, sl, sr) { // read between two shapes; where the price jumps, the worse one counts
  const t = table(q, sl, sr); let j = 0; while (j < HEIGHTS.length - 1 && HEIGHTS[j + 1] <= h) j++
  const i = Math.log(w / h / SHAPES[0]) / Math.log(1.062), row = t[j]; if (i <= 0) return row[0] + 9 * -i; if (i >= SHAPES.length - 1) return row[SHAPES.length - 1] + 9 * (i - SHAPES.length + 1)
  const k = Math.floor(i), f = i - k, u = row[k], v = row[k + 1]; return Math.abs(u - v) < 3 ? u + (v - u) * f : f < .2 ? u : f > .8 ? v : Math.max(u, v) }

// The crop of one real panel, in px: W is the width of the whole picture, left and top its corner from the corner of the panel.
export function crop(q, w, h, sl, sr, near = null, light = false) { // light: the panel is lit, and a margin would show
  const a = w / h, needs = [NEED / h], n = near && { W: near.W / h, left: near.left / h, top: near.top / h, hold: near.hold ?? 1 }, margin = light ? 9 * PRICE.margin : PRICE.margin, dearer = light ? 2 : 1 // the light never shows less of a picture than the dark did
  let c = search(q, a, sl, sr, needs, { zooms: 24, across: 24, down: 14, near: n, margin, dearer })[0]
  for (const s of [1, .3, .09]) { const next = search(q, a, sl, sr, needs, { near: n, margin, dearer, around: { W: c.W, left: c.left, top: c.top, dz: .05 * s, dx: .08 * s, dy: .08 * s } })[0]; if (next.cost <= c.cost) c = next }
  return { W: c.W * h, left: c.left * h, top: c.top * h, cost: c.cost, ...faults(q, w, h, sl, sr, c.W * h, c.left * h, c.top * h) } }

// An independent look at a finished panel, in px: what is cut, and what stands too near an edge.
export function faults(q, w, h, sl, sr, W, left, top) {
  const H = W / q.ratio, L = y => sl ? CUT * (y - h / 2) : 0, E = y => w + (sr ? CUT * (y - h / 2) : 0); let faces = 0, words = 0, close = 0, least = 99, people = 0, told = 0
  q.faces.forEach((f, k) => { let out = 0; for (const [u, v] of RING) { const x = left + (f.x + (f.r - f.x) * u) * W, y = top + (f.y + (f.b - f.y) * v) * H; if (Math.min(y, h - y, x - L(y), E(y) - x) < -1.5) out++ } if (out < 4) people++; if (out && !(k && out === 12)) faces++ })
  for (const b of q.words) { const l = left + b[0] * W, t = top + b[1] * H, r = left + b[2] * W, u = top + b[3] * H, t1 = Math.max(0, t), u1 = Math.min(h, u); if (u - t < 6) continue
    if (u <= .5 || t >= h - .5 || r <= Math.min(L(t1), L(u1)) + .5 || l >= Math.max(E(t1), E(u1)) - .5) continue
    const g = Math.min(t, h - u, l - Math.max(L(t1), L(u1)), Math.min(E(t1), E(u1)) - r); if (g >= -1) told += (b[2] - b[0]) * (b[3] - b[1]) / q.mass; if (g < -1) words++; else if (g < 9.5) { close++; least = Math.min(least, g) } }
  return { faces, words, close, least, people, told } } // people and told: who is in the picture, and how much of its words
