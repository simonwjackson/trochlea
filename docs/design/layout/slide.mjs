// A waiting picture that the light narrows slides sideways, without zoom, until the main person is whole, no word is cut in the middle, and no
// other face is cut, in this order. But it never cuts a word that was whole or gone: then the face stays as it is.
// When all is well it does not move, and it never moves farther than it must.
import { CUT, SLOPE } from './type.mjs'
import { faults } from './crop.mjs'

const STEP = 2                        // px
const MAIN = 3000, WORD = 1200, CUT_FACE = 300 // what it costs, against 1 for each px of the way: the main person cut or gone; a word cut in the middle; another face that an edge cuts

export function slid(look, p, crop, reach = null) { if (crop.small) return crop
  const lean = SLOPE * p.h / 2, high = Math.min(p.sl ? -lean : 0, reach?.[0] ?? 0), low = Math.max(p.w + (p.sr ? lean : 0), reach?.[1] ?? 0) - crop.W, H = crop.W / look.ratio // high and low: as far as the picture reaches. reach: how far it must, because the cut will move
  const edge = (on, x, y) => x + (on ? CUT * (y - p.h / 2) : 0)
  const people = left => { let cut = 0; for (const [k, f] of look.faces.entries()) { const a = left + f.x * crop.W, b = left + f.r * crop.W, soft = k ? 1.5 : Math.max(1.5, .06 * (b - a)), ys = [crop.top + f.y * H, crop.top + f.b * H].map(y => Math.min(p.h, Math.max(0, y))), L = ys.map(y => edge(p.sl, 0, y)), R = ys.map(y => edge(p.sr, p.w, y)); if (b <= Math.min(...L) + 1 || a >= Math.max(...R) - 1) { if (!k) cut += MAIN; continue } if (a < Math.max(...L) - soft || b > Math.min(...R) + soft) cut += k ? CUT_FACE : MAIN } return cut }
  const words = left => WORD * faults(look, p.w, p.h, p.sl, p.sr, crop.W, left, crop.top).words, had = words(crop.left), now = people(crop.left) + had; if (!now) return crop
  let best = { left: crop.left, cost: now }; for (let d = STEP; d <= high - low; d += STEP) for (const left of [crop.left - d, crop.left + d]) { if (left > high + .5 || left < low - .5) continue; const c = people(left) + d; if (c >= best.cost) continue; const w = words(left); if (w <= had && c + w < best.cost) best = { left, cost: c + w } }
  return { ...crop, left: best.left } }
