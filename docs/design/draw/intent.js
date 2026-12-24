// The light follows the pointer, but it knows where the pointer is going. While it travels towards the words of the lit video, the
// pictures on its way do not take the light. Without this, half the videos could not be played with a mouse.
//
// The way is a wedge: from where the pointer was a moment ago to the two far corners of the words. A pointer inside the wedge that
// comes nearer to the words is on its way. If it stops for REST, or turns away, the picture under it gets the light.
const REST = 260, TRAIL = 90
function intent(root, { panelAt, target, lit, look }) { let trail = [], timer = 0
  const box = () => { const { plate, no, zone } = target(), xs = plate.poly.map(p => p[0]), a = Math.min(...xs, no ? no.x : 1e9), b = Math.max(...xs, no ? no.x + no.w : 0); return { x0: a, x1: b, y0: Math.min(plate.y, zone.y), y1: Math.max(plate.y + plate.h, zone.y + zone.h) } }
  const heading = (from, p) => { const t = box(); if (p.x >= t.x0 && p.x <= t.x1 && p.y >= t.y0 && p.y <= t.y1) return true
    const d = q => Math.hypot(Math.max(t.x0 - q.x, 0, q.x - t.x1), Math.max(t.y0 - q.y, 0, q.y - t.y1)); if (d(p) >= d(from) - .5) return false // it must come nearer
    const corners = [[t.x0, t.y0], [t.x1, t.y0], [t.x1, t.y1], [t.x0, t.y1]].map(([x, y]) => Math.atan2(y - from.y, x - from.x)), way = Math.atan2(p.y - from.y, p.x - from.x), turn = a => Math.atan2(Math.sin(a - way), Math.cos(a - way)), side = corners.map(turn); return Math.min(...side) <= .16 && Math.max(...side) >= -.16 }
  const at = e => { const r = root.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top, t: e.timeStamp } }
  root.addEventListener('pointermove', e => { if (e.pointerType !== 'mouse') return; const p = at(e), last = trail.at(-1); if (last && last.x === p.x && last.y === p.y) return // a row that slides under a resting pointer does not take the light
    trail = [...trail.filter(q => p.t - q.t < TRAIL), p]; clearTimeout(timer); const n = panelAt(e); if (n < 0 || n === lit()) return
    if (trail.length > 1 && heading(trail[0], p)) { timer = setTimeout(() => look(n), REST); return } look(n) })
  return { heading, box } }
