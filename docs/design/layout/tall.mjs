// THE TALL FORM of the light: for windows where the first video stands alone. Every lit video takes the form of the first one there.
//
//   lightTall(page)       works out once what each video needs in the light
//   standTall(page, i)    one state
//   rolls(before, next)   how far the page rolls, so that the row of the tapped picture stays where it is
//
// The picture opens above its row, over the full width, and whole. Its words and Play stand below it, where the picture waited. The row, the
// other pictures in it and the cut stand still: every row keeps its own piece of the cut, and the pieces make one line. The line pauses
// where the lit picture lies.
//
// Two places of the page are in use here. `Y` is where a row stands on the page. Its cut runs as it does on the resting page, where the row
// stands at `rest`. So everything sideways is worked out at the place of rest, and then moved up or down.
import { CAP, CUT, SLOPE, clamp, room, slot } from './type.mjs'
import { crop } from './crop.mjs'
import { set } from './titles.mjs'
import { arrange, inPlace, place, placeIn } from './words.mjs'
import { captionBox, captions, firstOpens, held, lineAt, rowPanels, sideOf, sum, titles, tops, upright } from './page.mjs'
import { slid } from './slide.mjs'

export const ABOVE = 4, BELOW = 20  // px between the lit picture and what stands over it (titles have their own room already), and the row under it
export const SHARE = 3 / 4  // of the width: a lit picture in a large upright window. Over the full width it would push the first video out of sight
const LOW = 18               // px between the last word and the next row
const LONGER = .25           // what each px costs that the page gets longer
const HOLE = 3, GIVES = .9   // what an empty place costs, for each px that it is higher than the picture that waits beside it; what each px costs that the cut gives way

const rowOf = (D, i) => D.rows.findIndex(q => i >= q.from && i < q.from + q.n)

export function lightTall(D) { const { T, videos } = D
  D.first = firstOpens(D)
  titles(D); D.give = videos.map(() => 0); D.more = videos.map(() => 0); D.words = []
  for (let i = 1; i < D.N; i++) { const best = wording(D, i); D.words[i] = best; D.give[i] = best.give; D.more[i] = best.more }
  held(D); D.big = videos.map((v, i) => i && v.state !== 'refused' ? whole(D, v.look) : null) // a refused video has nothing to open: its row stays shut, and Undo stands in its place
 ; return D }

// The lit picture: exactly as it was published, over the full width. In a large upright window over three quarters of it, on its own side
export function whole(D, q) { const w = upright(D.T) ? D.W * SHARE : D.W, [l, t, r] = q.own, W = w / (r - l), h = w / clamp(1.3, q.whole, 2.1); return Math.abs(w / h - q.whole) < .02 ? { w, h, crop: { W, left: -l * W, top: -t * W / q.ratio, faces: 0, words: 0 } } : { w, h, crop: crop(q, w, h, 0, 0, null, true) } }
export const opened = (D, i, wait, y) => { const { w, h, crop } = D.big[i]; return { ...wait, x: sideOf(D, i) > 0 ? 0 : D.W - w, y: y - BELOW - h, w, h, sl: 0, sr: 0, crop } } // y: the top of its row

// The words in the place of video i: every way to set them, with the cut where it is or giving way a little, and the best of them. An empty
// place under the titles beside them should not be higher than the picture that waits there.
export function wording(D, i) { const { T, videos } = D, r = rowOf(D, i), y = tops(D, 0)[r], h = D.heights[r], c = captions(D)[r], side = sideOf(D, i), below = 1.5 * room(T.title.size), found = []
  for (let give = 0; give <= .2 * D.W || !found.length && give <= .4 * D.W; give += 6) { const row = rowPanels(D, r, y, h, side * give), p = row.find(q => q.i === i), mates = row.filter(q => q.i !== i && sideOf(D, q.i) === side), cut = v => lineAt(D, v, side * give), clear = room(T.fact.size) + 2 + T.cut / 2
    const from = p.x < 1 ? T.pad : p.x + T.pad, to = p.x + p.w > D.W - 1 ? D.W - T.pad : p.x + p.w - T.right
    const box = tall => ({ x0: p.sl ? cut(y + tall) + clear : from, x1: p.sr ? cut(y) - clear : to }) // the narrowest part of the place beside words that are `tall`
    const span = mates.length ? tall => ({ x0: side > 0 ? T.pad : cut(y + tall) + clear, x1: side > 0 ? cut(y + h + c) - clear : D.W - T.pad }) : null
    for (const b of settle(box, span, tall => { const { x0, x1 } = box(tall); return inPlace(videos[i], T, x1 - x0, span && { ...span(tall), x: x0, low: h + c - below + 14 }) })) { const more = Math.max(0, b.h + LOW - h - c), hole = more + below - h; found.push({ ...b, give: side * give, more, cost: b.price + LONGER * more + HOLE * Math.max(0, hole) + GIVES * give }) }
    if (found.some(b => b.more + below <= h) && give) break; if (found.length && side > 0 && !mates.length) break }
  if (!found.length) { const low = h + c - below + 14; let x0, x1, b, tall = 150; for (let k = 0; k < 8; k++) { ({ x0, x1 } = beneath(D, i, y, h + c, tall)); b = inPlace(videos[i], T, x1 - x0, null)[0] ?? b; if (b.h <= tall + .5) break; tall = b.h } return { ...b, x: x0, up: low, h: low + b.h, give: 0, more: low + b.h + LOW - h - c } } // no word fits in the place: they stand under the whole side
  return found.reduce((a, b) => b.cost < a.cost - .01 ? b : a) }
// tall: how high the words are. Right of the cut that says where they may begin, because the cut comes nearer the farther down they reach
const beneath = (D, i, y, low, tall) => { const { T } = D, clear = room(T.fact.size) + 2 + T.cut / 2; return sideOf(D, i) > 0 ? { x0: T.pad, x1: lineAt(D, y + low) - clear } : { x0: lineAt(D, y + low + tall) + clear, x1: D.W - T.pad } }
// Beside a leaning cut the width depends on the height, and the height on the width: try it with a guess, and again with what came out
function settle(box, span, ways) { let out = []; for (const guess of [110, 150, 190, 230, 270]) for (const b of ways(guess)) if (b.h <= guess + .5) out.push({ ...b, x: box(b.h).x0 }); return out.length ? out : ways(330).map(b => ({ ...b, x: box(330).x0 })) }

export function standTall(D, i) { const { T, videos } = D, r = rowOf(D, i), rest = tops(D, 0), c = captions(D), shut = tops(D, -1, 0), big = D.big[i], more = i ? D.more[i] : 0, open = big ? ABOVE + big.h + BELOW : 0, give = D.give[i] ?? 0
  const Y = i ? shut.map((v, q) => v + (q >= r ? open : 0) + (q > r ? more : 0)) : rest, at = q => (i && q >= r ? rest[r] - Y[r] : rest[q] - Y[q]), gives = q => i && q >= r ? give : 0 // at: from the page to the place of rest
  const panels = D.rows.flatMap((_, q) => rowPanels(D, q, Y[q] + at(q), D.heights[q], gives(q)).map(p => { const box = captionBox(D, p, gives(q)), wide = box.end - box.x, look = videos[p.i].look, crop = { ...D.held[p.i], left: D.held[p.i].X - p.x }, still = q < r || !i
    return { ...p, y: Y[q], on: p.i === i, crop: still ? crop : slid(look, p, crop), title: { x: box.x, y: Y[q] + p.h, ...(wide >= D.titleRoom[p.i] - 1 ? D.titles[p.i] : set(videos[p.i].short, T.title.size, Math.max(20, wide), D.caps[q])) } } }))
  const length = sum(D.heights) + sum(c) + (i ? open + more : D.first), end = q => q === D.rows.length - 1 ? length : big && q + 1 === r ? Y[q] + D.heights[q] + c[q] - 1.5 * room(T.title.size) + 2 : Y[q + 1]
  const parts = D.rows.map((_, q) => q).slice(1).map(q => ({ top: Y[q], end: end(q), x0: lineAt(D, Y[q] + at(q), gives(q)), x1: lineAt(D, end(q) + at(q), gives(q)) })), S = { lit: i, side: 'below', dir: i ? sideOf(D, i) : 0, row: r, rows: Y, tall: true, length, panels, cut: { parts, light: null } }
  if (!i) { const block = arrange(videos[0], T, D.W - 2 * T.pad), p = panels[0]; return { ...S, words: place(block, T, T.pad, p.h + T.words.top, D.W - T.pad), zone: { y: p.h, h: c[0] + D.first } } }
  const b = D.words[i], wait = panels[i]; if (big) panels[i] = opened(D, i, wait, Y[r])
  return { ...S, place: wait, words: placeIn(b, T, b.x, Y[r] + (b.up ?? 0)), zone: { y: Y[r], h: b.h } } }

// The page rolls so that the row of the tapped picture stays where it is, and only what is above it moves. If the lit picture or its words
// would not be in sight, clear of the fade at the foot, it rolls as much farther as that needs. This function also runs in the drawing, so it uses nothing from outside.
export function rolls(before, next, scroll, window) { const r = next.row, p = next.panels[next.lit], foot = Math.min(next.length, next.zone.y + next.zone.h + 40), want = scroll + next.rows[r] - before.rows[r], to = Math.max(0, Math.min(Math.max(want, foot - window), p.y)); return { side: 'below', scroll: to, moved: to - want, beyond: Math.max(0, to + window - Math.max(window, next.length)) } }
