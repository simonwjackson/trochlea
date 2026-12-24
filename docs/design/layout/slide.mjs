// A waiting picture that the light narrows slides sideways, without zoom, until a face is whole and none is cut. A face comes before words.
// When all is well it does not move, and it never moves farther than it must.
import { CUT, SLOPE } from './type.mjs'
import { faults } from './crop.mjs'

const STEP = 2                        // px
const CUT_FACE = 1000, NOBODY = 600, WORD = 12 // what it costs, against 1 for each px of the way: a face that an edge cuts; nobody whole; a cut word

export function slid(look, p, crop, reach = null) { if (!look.faces.length) return crop
  const lean = SLOPE * p.h / 2, high = Math.min(p.sl ? -lean : 0, reach?.[0] ?? 0), low = Math.max(p.w + (p.sr ? lean : 0), reach?.[1] ?? 0) - crop.W, H = crop.W / look.ratio // high and low: as far as the picture reaches. reach: how far it must, because the cut will move
  const edge = (on, x, y) => x + (on ? CUT * (y - p.h / 2) : 0)
  const people = left => { let cut = 0, whole = 0; for (const f of look.faces) { const a = left + f.x * crop.W, b = left + f.r * crop.W, ys = [crop.top + f.y * H, crop.top + f.b * H].map(y => Math.min(p.h, Math.max(0, y))), L = ys.map(y => edge(p.sl, 0, y)), R = ys.map(y => edge(p.sr, p.w, y)); if (b <= Math.min(...L) + 1 || a >= Math.max(...R) - 1) continue; if (a >= Math.max(...L) - 1.5 && b <= Math.min(...R) + 1.5) whole++; else cut++ } return CUT_FACE * cut + (whole ? 0 : NOBODY) }
  const words = left => WORD * faults(look, p.w, p.h, p.sl, p.sr, crop.W, left, crop.top).words, now = people(crop.left); if (!now) return crop
  let best = { left: crop.left, cost: now + words(crop.left) }; for (let d = STEP; d <= high - low; d += STEP) for (const left of [crop.left - d, crop.left + d]) { if (left > high + .5 || left < low - .5) continue; const c = people(left) + d; if (c < best.cost && c + words(left) < best.cost) best = { left, cost: c + words(left) } }
  return { ...crop, left: best.left } }
