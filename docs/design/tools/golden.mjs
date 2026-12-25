// What the port must give back: node golden.mjs MATERIAL OUT.json [day] [sizes]. A size may end in @1.5: the text size that the system asks for
//                               node golden.mjs --check GOLDEN.json   makes the pages again from the input in the file, and ends with 1 when they differ
// For each size: what goes in (titles, texts, and what pictures.json knows, exactly as it is), the page, and every light, rounded to a
// hundredth of a px. The input is never rounded: the third digit of a box around a word can move a picture by 18 px.
// Take the invented day, never a real one, for a file that goes into the repository.
import { readFileSync, writeFileSync } from 'node:fs'
import { page, video } from '../layout/page.mjs'
import { stand } from '../layout/stand.mjs'
import { SIZES } from '../layout/sizes.mjs'
export const neat = v => JSON.parse(JSON.stringify(v, (_, x) => typeof x === 'number' ? Math.round(x * 100) / 100 : x))
// Where two results first differ by more than a hundredth, or null
export function differs(a, b, at = '') { if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) > .011 ? `${at}: ${a} and ${b}` : null; if (a === null || typeof a !== 'object' || b === null || typeof b !== 'object') return a === b ? null : `${at}: ${a} and ${b}`
  for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) { const found = differs(a[k], b[k], `${at}/${k}`); if (found) return found } return null }
export function verdict(file, old, now) { const found = differs(old, now); console.log(found ? `${file} differs from its own input at ${found}` : `${file} comes out of its own input`); process.exit(found ? 1 : 0) }

const panel = p => ({ i: p.i, row: p.row, x: p.x, y: p.y, w: p.w, h: p.h, sl: p.sl, sr: p.sr, on: !!p.on, crop: { W: p.crop.W, left: p.crop.left, top: p.crop.top }, title: { x: p.title.x, y: p.title.y, lines: p.title.lines, font: p.title.font } })
const pages = (videos, sizes) => Object.fromEntries(sizes.map(s => { const [size, large] = s.split('@'), window = { ...SIZES[size], ...(large && { large: +large }) }, V = videos.map(v => video(v, v.picture)), q = page(V, window); return [s, { window, form: q.alone ? 'tall' : 'wide', rows: q.rows, heights: q.heights, cut: { x: q.c, at: q.mid }, walls: q.walls, lines: q.caps, lights: videos.flatMap((_, i) => (q.alone ? ['below'] : ['below', 'above']).map(side => { const S = stand(q, i, side); return { light: i, side, length: S.length, panels: S.panels.map(panel), words: S.words, cut: S.cut } })) }] }))
if (process.argv[1].endsWith('golden.mjs')) { const [root, out, day = '0', sizes = '486x1075,360x780,1280x800,486x1075@1.5,1232x1973,1973x1232'] = process.argv.slice(2), read = f => JSON.parse(readFileSync(f))
  if (root === '--check') { const old = read(out); verdict(out, old.sizes, neat(pages(old.videos, Object.keys(old.sizes)))) }
  const P = read(`${root}/pictures.json`), videos = read(`${root}/days.json`)[+day].slice(0, 12).map(v => ({ ...v, picture: P[v.id] })), gold = pages(videos, sizes.split(','))
  writeFileSync(out, JSON.stringify({ videos, sizes: neat(gold) }) + '\n'); console.log(out, Object.keys(gold).join(', ')) }
