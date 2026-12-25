// Every light of the lists as pictures, at every size, with normal and large text: node try-lists.mjs [golden-lists.json]
// It needs nothing but the golden file, which holds the invented rows and what is known of their pictures.
import { readFileSync } from 'node:fs'
import { faults, look } from '../layout/crop.mjs'
import { listed, shelf, standShelf } from '../layout/shelf.mjs'
import { SIZES } from '../layout/sizes.mjs'
import { measure } from '../layout/titles.mjs'
import { room } from '../layout/type.mjs'
const G = JSON.parse(readFileSync(process.argv[2] ?? new URL('../golden-lists.json', import.meta.url))), looks = Object.fromEntries(Object.entries(G.pictures).map(([id, p]) => [id, look(p)])), many = (kind, n) => listed(kind, Array.from({ length: n }, (_, i) => G.rows[kind][i % G.rows[kind].length]), r => looks[r.id])
let bad = 0
for (const size in SIZES) for (const large of [1, 1.5]) for (const kind of ['new', 'search']) { const view = { ...SIZES[size], large }, A = shelf(many(kind, 20), view, 120, true), B = shelf(many(kind, 40), view, 120, true), T = A.T, n = { lights: 0, 'lit pictures cut': 0, 'words across the cut or past the edge': 0, 'moved by the next twenty': 0, 'waiting pictures of another height': 0, 'quiet lines without room': 0, 'words out of their place': 0, 'half words at rest': 0 }
  const cutAt = (c, y) => { const p = c.cut.parts.find(p => y >= p.top && y <= p.end); return p ? p.x0 + (p.x1 - p.x0) * (y - p.top) / (p.end - p.top) : null }
  A.rows.forEach((v, i) => { for (const side of A.tall ? ['below'] : ['below', 'above']) { const a = standShelf(A, i, side), b = standShelf(B, i, side), lit = a.panels[i], w = a.words; n.lights++; if (lit.crop.faces > 0 || lit.crop.words > 0) n['lit pictures cut']++
    a.panels.forEach((p, j) => { const q = b.panels[j]; if (Math.max(Math.abs(p.x - q.x), Math.abs(p.y - q.y), Math.abs(p.w - q.w), Math.abs(p.h - q.h)) > .5) n['moved by the next twenty']++; if (j === i) return; if (p.row !== lit.row && Math.abs(p.h - a.panels.find((q, k) => k !== i && q.row !== lit.row).h) > .5) n['waiting pictures of another height']++
      const t = p.title.quiet, end = p.title.x + (t.day ? measure(t.day, T.title.size, 'strong') + (t.text ? .6 * T.title.size : 0) : 0) + measure(t.text, T.title.size), y = p.title.y + p.title.lines.length * T.title.lead + T.title.lead, c = p.sr ? cutAt(a, y) : null; if (end > (c === null ? p.x + p.w : c - 6) + .5) n['quiet lines without room']++ })
    if (A.tall) { const at = A.sheets.findLast(q => q.from <= i), b = at.D.words[i - at.from], y = a.zone.y + (b.up ?? 0); if (Math.abs(Math.min(w.title.y, w.plate.y) - y) > 1 || Math.max(w.plate.y + w.plate.h, w.facts.y + b.facts.h) > a.zone.y + b.h + 1) n['words out of their place']++ }
    if (!i && side === 'below') for (const p of a.panels) if (!p.on) n['half words at rest'] += faults(A.rows[p.i].look, p.w, p.h, p.sl, p.sr, p.crop.W, p.crop.left, p.crop.top).words
    const lines = [...w.title.lines.map((t, k) => [w.title.x, measure(t, w.title.size, 'strong'), w.title.y + k * w.title.lead + 8]), [w.plate.x, w.plate.w, w.plate.y + w.plate.h / 2]], left = lines[0][0] < (cutAt(a, lines[0][2]) ?? 0)
    if (lines.some(([x, wide, y]) => { const c = cutAt(a, y); return x < 0 || x + wide > T.w || c !== null && (left ? x + wide > c - 4 : x < c + 4) })) n['words across the cut or past the edge']++ } })
  const wrong = Object.entries(n).slice(1).filter(([, v]) => v); bad += wrong.length; console.log(size, large, kind, A.tall ? 'tall' : 'wide', A.rows.length, 'shown,', n.lights, 'lights:', wrong.map(([k, v]) => `${v} ${k}`).join(', ') || 'good') }
console.log(bad ? `${bad} FAULTS` : 'all good'); process.exit(bad ? 1 : 0)
