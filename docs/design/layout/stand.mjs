// THE LIGHT: the page with the light on one of its videos. Everything has a place in px, so a drawing holds no layout of its own.
//
//   light(page)               works out once what each video needs in the light: its slot, its words, and the extra height of a row
//   stand(page, lit, side)    one state. side: 'below' when the words stand under the lit picture, 'above' when they stand over it
//   opens(before, next, ...)  which side a row opens to, so that the tapped picture stays under the finger
import { SLOPE, clamp, room } from './type.mjs'
import { lawful } from './crop.mjs'
import { slid } from './slide.mjs'
import { standTall } from './tall.mjs'
import { set } from './titles.mjs'
import { actions, arrange, place } from './words.mjs'
import { captionBox, captions, sideOf, held, lengthOf, lineAt, rowPanels, sum, titles, tops } from './page.mjs'

const WIDE = 16 / 9
const KEEPS = .6 // of itself: what a picture beside the lit one keeps at least. More than half, so that its middle stays where he aimed
const rowOf = (D, i) => D.rows.findIndex(q => i >= q.from && i < q.from + q.n)

// The extra height follows from the words, and the width of the words from where the row stands. So it is worked out until it holds.
export function light(D) { D.slots = []; D.memo ??= new Map(); D.open = []; D.give = D.videos.map(() => ({ below: 0, above: 0 })); const all = D.videos.map((_, i) => i), below = all.filter(i => rowOf(D, i) || !D.alone)
  if (D.alone) D.first = Math.max(20, D.T.words.top + arrange(D.videos[0], D.T, D.W - 2 * D.T.pad).h + D.T.words.low - captions(D)[0])
  if (!below.length) { titles(D); held(D); D.extra = 0 } // one video alone
  for (let turn = 0; turn < 5 && below.length; turn++) { titles(D); held(D); for (const i of below) D.open[i] = settled(D, i); if (D.long) even(D, below); const most = Math.max(...below.map(i => D.open[i])), more = D.extra - most, now = sum(D.heights); D.extra = most; if (Math.abs(more) < .5) break
    if (!D.long && now + sum(captions(D)) + most > D.window - 40) D.heights = D.heights.map(h => h * (now + more) / now) }
  if (!D.long) for (const i of below) D.open[i] = D.extra; if (D.alone) D.open[0] = D.first
  for (const i of all) D.slots[i] = { below: slot(D, i, 'below', D.open[i]), above: slot(D, i, 'above', D.open[i]) }
  // the finished page looks at itself in every light: a row in which a title loses words on its one line gets a second line, and the page starts again
  const poor = D.caps.findIndex((n, r) => n < 2 && !D.two?.has(r) && all.some(i => ['below', 'above'].some(side => stand(D, i, side).panels.some(p => p.row === r && !p.on && p.title.step > 1)))); if (poor < 0) return D;
  (D.two ??= new Set()).add(poor); D.caps[poor] = 2; if (!D.long) { const now = sum(D.heights); D.heights = D.heights.map(h => h * (now - D.T.title.lead) / now) } return light(D) }
// How much the cut must give way for video i: what its side lacks, where it is narrowest beside the words, for Play and "Not for me"
function missing(D, i, side, e) { const { T } = D, r = rowOf(D, i), dir = sideOf(D, i), act = actions(D.videos[i], T), need = Math.max(act.plate.w, act.no?.w ?? 0) + 2 + T.cut / 2 + room(T.focus.size) + 1, Y = tops(D, r, e)[r], under = side === 'below' ? D.heights[r] + captions(D)[r] : 0, wide = dir > 0 ? lineAt(D, Y + under) - T.pad : D.W - T.pad - lineAt(D, Y + under + e); return dir * Math.max(0, need - wide) }
function settled(D, i) { let e = D.open[i] ?? D.extra; if (!D.long) e = D.extra; for (let k = 0; k < 5; k++) { const need = Math.max(...['below', 'above'].map(side => { D.give[i][side] = missing(D, i, side, e); return slot(D, i, side, e).need })); if (Math.abs(need - e) < .3) return need; e = need } return e }

// All videos of a row open it equally far. So when the light goes to a neighbour, nothing moves but the light.
function even(D, below) { D.rows.forEach((q, r) => { const own = below.filter(i => rowOf(D, i) === r), most = Math.max(...own.map(i => D.open[i])); for (const i of own) { D.open[i] = most; for (const side of ['below', 'above']) D.give[i][side] = missing(D, i, side, most) } }) }

// The slot of one lit picture and the block of its words. The law chooses the slot: the best one in which no face and no word is cut.
function slot(D, i, side, e) { const { T, videos } = D, r = rowOf(D, i), dir = sideOf(D, i), Y = tops(D, r, e)[r], h = D.heights[r], c = captions(D)[r], was = D.held[i], give = D.give[i][side]
  if (D.alone && !r) { const b = arrange(videos[0], T, D.W - 2 * T.pad); return { panel: { ...rowPanels(D, 0, 0)[0], crop: { ...was, left: was.X } }, beside: [], block: b, x: T.pad, y: h + T.words.top, end: D.W - T.pad, need: 0 } }
  const most = h + c + T.grow, over = H => Math.max(0, H - (h + c - T.gut - 2)), y = H => side === 'below' ? Y : Y + e - over(H), panel = (H, aim) => lit(D, r, dir, i, y(H), H, aim, give)
  const forms = shapes(D, i, most, h, panel), key = forms.flat().map(v => v.toFixed(0)).join() + i, sides = panel(h, h * WIDE), found = D.memo.get(key) ?? lawful(videos[i].look, forms, sides.sl, sides.sr, was); D.memo.set(key, found)
  const p = { ...panel(found.h, found.w), crop: found.crop, inside: found.inside }, half = T.cut / 2, clear = room(T.focus.size) + 1, bottom = p.y + p.h, neighbours = D.rows[r][dir > 0 ? 'k' : 'n'] - (dir > 0 ? 0 : D.rows[r].k) > 1
  // the words get the whole side, but never come nearer to the cut than the room that letters need
  const from = side === 'below' ? Math.max(bottom, neighbours ? Y + h + c - 1.5 * room(T.title.size) : 0) + T.words.top : Y + T.words.low - 12, tall = side === 'below' ? e : p.y - from - T.words.top, edge = v => lineAt(D, v, give), x0 = dir > 0 ? T.pad : Math.max(edge(from), edge(from + Math.max(tall, 60))) + half + clear, x1 = dir > 0 ? Math.min(edge(from), edge(from + tall)) - half - clear : D.W - T.pad
  const spare = side === 'below' ? Y + h + c + e - from - T.words.low : p.y - T.words.top - Y - T.words.low + 12, block = arrange(videos[i], T, x1 - x0, spare), x = clamp(x0, p.sl ? x0 : p.x + T.pad, Math.max(x0, x1 - block.w)), need = side === 'below' ? from - Y + block.h + T.words.low - h - c : T.words.low - 12 + block.h + T.words.top + over(p.h)
  return { panel: p, beside: beside(D, r, dir, i, p.y, p.h, p.w, give, side === 'below' ? Y : Y + e).filter(q => q.i !== i), block, x, y: side === 'below' ? from : p.y - T.words.top - block.h, end: null, need } }

// The shapes that a lit picture may take, the best first. Beside others it takes room from them, and a little more where the cut takes a
// corner of it. Alone on its side it is as wide as its side, and as high as the whole picture asks for.
function shapes(D, i, most, h, panel) { const ratio = clamp(1.5, D.videos[i].look.ratio, 1.9), full = panel(most, 9999), out = [], add = (H, aim) => { H = Math.max(h, H); out.push([panel(H, aim).w, H]) }
  if (panel(h, 0).w < full.w - 2) for (const k of [1, .93, .86, .79]) for (const more of [0, .13, .26]) add(most * k, Math.max(h, most * k) * (ratio + more))
  else for (const k of [1, .94, 1.04, 1.08, 1.14, 1.2]) add(k > 1 ? full.w / ratio * k : Math.min(most, full.w / ratio) * k, 9999)
  return out }

// The lit panel at y with height h. aim: how wide it wants to be. The others on its side get narrower, but the picture in them holds still,
// and no edge of the lit panel moves inwards: so it never leaves the finger.
function lit(D, r, dir, i, y, h, aim, give) { return beside(D, r, dir, i, y, h, aim, give).find(p => p.i === i) }
export function beside(D, r, dir, i, y, h, aim, give, rowY = y) { const { T } = D, side = rowPanels(D, r, rowY, D.heights[r], give).filter(p => sideOf(D, p.i) === dir), at = rowPanels(D, r, y, h, give).find(p => p.i === i), others = side.filter(p => p.i !== i), inner = lineAt(D, y + h / 2, give) - dir * T.cut / 2
  if (!others.length) return [at]
  const space = Math.abs(inner - (dir > 0 ? 0 : D.W)) - others.length * T.gut, w = clamp(at.w, aim, Math.max(at.w, space - KEEPS * sum(others.map(p => p.w)))), k = (space - w) / sum(others.map(p => p.w)), out = []
  let x = dir > 0 ? 0 : D.W; for (const p of dir > 0 ? side : [...side].reverse()) { const on = p.i === i, own = on ? w : p.w * k, a = dir > 0 ? x : x - own; x = dir > 0 ? x + own + T.gut : x - own - T.gut
    const q = { ...p, x: a, w: own, ...(on && { y, h }) }; if (!on && (p.sl || p.sr)) { const edge = lineAt(D, rowY + p.h / 2, give) - dir * T.cut / 2; if (dir > 0) q.w = edge - q.x; else { q.w = q.x + q.w - edge; q.x = edge } } out.push(q) }
  return out }

export function stand(D, i, side = 'below') { if (D.alone) return standTall(D, i); const { T, videos } = D, r = rowOf(D, i), dir = sideOf(D, i), e = D.open[i], Y = tops(D, r, e), S = D.slots[i][side], p = S.panel, alone = D.alone && !r, give = D.give[i][side], wait = side === 'above' && !alone ? Y[r] + e : Y[r]
  const row = alone ? [p] : [...rowPanels(D, r, wait, D.heights[r], give).filter(q => sideOf(D, q.i) !== dir), ...beside(D, r, dir, i, p.y, p.h, p.w, give, wait).map(q => q.i === i ? p : q)]
  const panels = D.rows.flatMap((_, q) => q === r ? row : rowPanels(D, q, Y[q], D.heights[q], give)).sort((a, b) => a.i - b.i).map(q => ({ ...q, on: q.i === i, crop: q.i === i ? p.crop : slid(videos[q.i].look, q, { ...D.held[q.i], left: D.held[q.i].X - q.x }) }))
  for (const q of panels) { const box = captionBox(D, q, give), wide = box.end - box.x; q.title = { x: box.x, y: q.y + q.h, ...(wide >= D.titleRoom[q.i] - 1 ? D.titles[q.i] : set(videos[q.i].short, T.title.size, Math.max(20, wide), D.caps[q.row])) } }
  const words = place(S.block, T, S.x, S.y, S.end), length = lengthOf(D, r, e), top = D.alone ? Y[1] : 0, line = y => lineAt(D, y, give)
  return { lit: i, side, dir, row: r, wait, length, panels, words, zone: side === 'above' && !alone ? { y: Y[r], h: p.y - Y[r] } : { y: p.y + p.h, h: Y[r] + D.heights[r] + captions(D)[r] + e - p.y - p.h },
    cut: D.rows.length > 1 || !D.alone ? { top, end: length, x0: line(top), x1: line(length), light: p.sl || p.sr ? [p.y, p.y + p.h] : null } : null } }

// Which side does the row open to? The tapped picture must stay under the finger. The page may be longer than the window, so it can also
// roll: `scroll` and `window` say what is in sight. before: the state that is left. next: { below, above }. Gives the side and the new scroll.
// When the page gets shorter than where he is, it does not pull the picture away: `beyond` is the dark that stays under its end until he
// rolls the page himself. This function also runs in the drawing, so it uses nothing from outside.
export function opens(before, next, i, scroll, window) { const from = before.panels[i], row = next.below.row, order = row === before.row ? [before.side, before.side === 'above' ? 'below' : 'above'] : row > before.row ? ['above', 'below'] : ['below', 'above']
  const tries = order.map(side => { const S = next[side], p = S.panels[i], to = Math.max(0, scroll + S.wait - from.y), top = Math.min(p.y, S.zone.y), low = Math.max(p.y + p.h, S.zone.y + S.zone.h - 14)
    return { side, scroll: to, slip: Math.max(0, from.y - scroll - S.wait) + (row === before.row ? 0 : Math.abs(S.wait - from.y) * .14), // a row that moves on the page also moves along the cut
       beyond: Math.max(0, to + window - Math.max(window, S.length)), hidden: Math.max(0, to - top) + Math.max(0, low - to - window) } })
  return tries.reduce((a, b) => b.slip * 4 + b.hidden + b.beyond < a.slip * 4 + a.hidden + a.beyond - 1 ? b : a) }
