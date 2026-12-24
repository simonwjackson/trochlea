// A PAGE WITHOUT LIGHT. In endless mode the next twelve follow under the first ones, as a page of their own: the same rule, with its own
// first video and its own cut. Only one video in all of them is in the light, so the other pages sleep: every row at its waiting height.
//
//   asleep(page)   what a drawing needs of it, with 0 at the top of that page
//
// It decides nothing. Rows, heights, crops, titles and the cut come from page() as they are.
import { captionBox, captions, lineAt, rowPanels, sum, tops } from './page.mjs'

export function asleep(D) { const Y = tops(D, -1, 0), rest = tops(D, 0), length = sum(D.heights) + sum(captions(D)), first = D.alone ? 1 : 0
  // where the first video stands alone, every row keeps the piece of the cut that it has when he comes to the page
  const at = q => D.alone ? rest[q] - Y[q] : 0, panels = D.rows.flatMap((_, q) => rowPanels(D, q, Y[q] + at(q)).map(p => ({ ...p, y: Y[q], crop: { ...D.held[p.i], left: D.held[p.i].X - p.x }, title: { x: captionBox(D, p).x, y: Y[q] + p.h, ...D.titles[p.i] } })))
  const parts = D.rows.length > first ? [{ top: Y[first], end: length, x0: lineAt(D, Y[first] + at(first)), x1: lineAt(D, length + at(first)) }] : []
  return { length, panels, cut: { parts, light: null } } }
