// Lay out every day at every size, and say what fails. node try.mjs MATERIAL [days] [sizes]
import { readFileSync } from 'node:fs'
import { page, video } from '../layout/page.mjs'
import { SIZES } from '../layout/sizes.mjs'
globalThis.TELL = process.env.TELL
const root = process.argv[2], read = f => JSON.parse(readFileSync(`${root}/${f}`)), P = read('pictures.json'), DAYS = read('days.json').map(d => d.map(v => video(v, P[v.id])))
const days = process.argv[3] ? process.argv[3].split(',').map(Number) : DAYS.map((_, i) => i), sizes = process.argv[4] ? process.argv[4].split(',') : Object.keys(SIZES), all = { faults: 0, titles: [0, 0, 0, 0, 0], panels: 0 }
for (const s of sizes) for (const d of days) { const t = performance.now(), p = page(DAYS[d], SIZES[s]), ms = performance.now() - t
  const sum = k => p.panels.reduce((a, q) => a.map((v, j) => v + q[k].faults[j]), [0, 0, 0]), steps = [0, 0, 0, 0, 0]; p.panels.forEach(q => { steps[q.title.step]++; all.titles[q.title.step]++; all.panels++ }); const f = ['rest', 'slid', 'restLit', 'slidLit'].map(sum); all.faults += f[0][0] + f[0][1] + f[0][2]
  console.log(s.padEnd(10), `day ${d}`, `${Math.round(ms)} ms`.padStart(8), p.rows.join('-').padEnd(12), `${Math.round(p.w)} x ${Math.round(p.h)}`.padEnd(12), p.long || 'whole', 'H', p.H.map(Math.round).join(' ').padEnd(24), 'cost', String(p.cost).padEnd(6), 'faces/words/close', f.map(v => v.join('/')).join('  '), 'titles', steps.join('/')) }
console.log('all:', all.panels, 'panels, faults at rest', all.faults, 'titles: as they are, tight, whole sentence, tight sentence, ellipsis', all.titles.join(' / '))
