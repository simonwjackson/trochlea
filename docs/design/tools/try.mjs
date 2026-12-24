// Lay out every day at every size, and say what fails. node try.mjs MATERIAL [days] [sizes]
import { readFileSync } from 'node:fs'
import { page, sideOf, stand, tier, video } from '../layout/page.mjs'
import { CUT } from '../layout/type.mjs'
import { SIZES } from '../layout/sizes.mjs'
const root = process.argv[2], read = f => JSON.parse(readFileSync(`${root}/${f}`)), P = read('pictures.json'), DAYS = read('days.json').map(d => d.map(v => video(v, P[v.id])))
const days = process.argv[3] ? process.argv[3].split(',').map(Number) : DAYS.map((_, i) => i), sizes = process.argv[4] ? process.argv[4].split(',') : Object.keys(SIZES), all = { titles: [0, 0, 0, 0, 0], ranks: 0, faults: [0, 0, 0] }
for (const s of sizes) for (const d of days) { const t = performance.now(), D = page(DAYS[d], SIZES[s]), ms = performance.now() - t, S = stand(D, 0), area = S.panels.map(p => p.w * p.h), steps = [0, 0, 0, 0, 0]; S.panels.forEach(p => { if (!p.on) { steps[p.title.step]++; all.titles[p.title.step]++ } })
  const f = [0, 0, 0]; let ranks = 0, grown = []; for (let i = 0; i < 12; i++) { const q = stand(D, i, i ? 'above' : 'below'); if (i % 4 === 0) q.panels.forEach(p => { f[0] += p.crop.faces; f[1] += p.crop.words; f[2] += p.crop.close }); const a = q.panels.map(p => p.w * p.h); grown.push(a[i] / (area[i] === a[i] ? D.heights[0] * S.panels[0].w : area[i])); q.panels.forEach(x => q.panels.forEach(y => { if (!x.on && !y.on && tier(x.i) < tier(y.i) && x.row !== q.row && y.row !== q.row && a[x.i] < a[y.i] * .999) ranks++ })) }
  // a tap in the middle of any picture, and near its corners, still lies in that picture when the light has arrived
  let left = 0, taps = 0; const lean = (p, y) => CUT * (y - p.y - p.h / 2), from = (p, y) => p.x + (p.sl ? lean(p, y) : 0), to = (p, y) => p.x + p.w + (p.sr ? lean(p, y) : 0), inside = (p, [x, y]) => x >= from(p, y) - 1 && x <= to(p, y) + 1 && y >= p.y && y <= p.y + p.h
  for (let i = 0; i < 12; i++) for (const s0 of ['below', 'above']) { const a = stand(D, i, s0); for (let j = 0; j < 12; j++) { if (i === j) continue; const p = a.panels[j], b = stand(D, j, sideOf(D, j, i, s0)).panels[j]; for (const [u, v] of [[.5, .5], [.12, .12], [.88, .88], [.12, .88], [.88, .12]]) { taps++; const y = p.y + p.h * v; if (!inside(b, [from(p, y) + (to(p, y) - from(p, y)) * u, y])) left++ } } }
  all.left = (all.left ?? 0) + left; all.taps = (all.taps ?? 0) + taps
  all.ranks += ranks; f.forEach((v, k) => all.faults[k] += v)
  console.log(s.padEnd(10), `day ${d}`, `${Math.round(ms)} ms`.padStart(8), D.rows.map(r => `${r.k}|${r.n - r.k}`).join(' ').padEnd(20), D.long ? `long ${Math.round(D.H)}/${Math.round(D.window)}` : 'whole', 'H', D.heights.map(Math.round).join(' ').padEnd(20), 'caps', D.caps.join(''), 'price', D.price.toFixed(0).padEnd(4), 'titles', steps.join('/'), 'ranks broken', ranks, 'light x', Math.min(...grown).toFixed(1), '-', Math.max(...grown).toFixed(1), 'cuts', f.join('/'), `taps lost ${left}/${taps}`) }
console.log('titles: as they are, tight, whole sentence, tight sentence, ellipsis', all.titles.join(' / '), 'ranks broken', all.ranks, 'faces/words/close', all.faults.join('/'), `taps lost ${all.left} of ${all.taps}`)
