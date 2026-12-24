// Titles: how they are shortened, how they break into lines, and how wide a panel must be to hold them.
import { readFileSync } from 'node:fs'
const LETTERS = JSON.parse(readFileSync(new URL('letters.json', import.meta.url)))
export const measure = (text, size, font = 'text') => { let x = 0; for (const c of text) x += LETTERS[font][c] ?? (c === '↗' ? 1.05 : undefined) ?? (c > '\u2e80' ? 1 : .55); return x * size }

// YouTube titles carry the name of the show behind a bar or a dash. The first part is the title, unless it says too little: a part of one
// or two words is mostly the name of a guest, and then the next part stays with it.
const SAYS = 3 // words
export function shorten(title) { for (const mark of title.matchAll(/ \| | - | – | — | \(/g)) { const first = title.slice(0, mark.index).trim(); if (first.split(' ').length >= SAYS) return first } return title }

// The balanced break into n lines: the widest line is as narrow as it can be. Gives [lines, width of the widest].
export function lines(text, n, wide) {
  const words = text.split(' '), sum = [0], gap = wide(' '); words.forEach((w, i) => sum.push(sum[i] + wide(w) + gap))
  const span = (a, b) => sum[b] - sum[a] - gap, best = Array.from({ length: n + 1 }, () => new Array(words.length + 1).fill(null)); best[0][0] = [0, null, 0]
  for (let k = 1; k <= n; k++) for (let b = 1; b <= words.length; b++) for (let a = k - 1; a < b; a++) { const p = best[k - 1][a]; if (!p) continue
    const v = Math.max(p[0], span(a, b)), even = p[2] + span(a, b) ** 2, had = best[k][b]; if (!had || v < had[0] - .01 || v < had[0] + .01 && even < had[2]) best[k][b] = [v, a, even] } // among equals the one whose lines are most alike, so no word stands alone
  if (!best[n][words.length]) return null
  const out = []; for (let k = n, b = words.length; k > 0; k--) { const a = best[k][b][1]; out.unshift(words.slice(a, b).join(' ')); b = a }
  return [out, best[n][words.length][0]] }

// A title that is too long ends at its last whole sentence, if that says something: two words before a colon, three before another mark.
export function sentences(text) { const out = [], words = text.split(' ')
  for (let i = words.length - 1; i > 0; i--) { const w = words[i - 1]; if (/[?!.]$/.test(w) && i >= 3 && !/^(vs|ft|feat|mr|mrs|dr|st)\.$/i.test(w)) out.push(words.slice(0, i).join(' ')); else if (/:$/.test(w) && i >= 2) out.push(words.slice(0, i).join(' ').slice(0, -1)) }
  return out }

// The ladder. Each step is worse than the one before it, and an ellipsis is the last way out.
export const STEPS = [{ font: 'text', price: 0 }, { font: 'tight', price: .8 }, { font: 'text', whole: true, price: 3.5 }, { font: 'tight', whole: true, price: 4 }, { price: 14 }]
export const LAST = STEPS.at(-1).price // of the ellipsis
export function needs(text, size, most = 3) { // needs[step][n - 1]: the width that n lines ask for
  return STEPS.slice(0, 4).map(({ font, whole }) => Array.from({ length: most }, (_, k) => { let low = Infinity
    for (const t of whole ? sentences(text) : [text]) for (let n = 1; n <= k + 1; n++) { const l = lines(t, n, s => measure(s, size, font)); if (l) low = Math.min(low, l[1]) }
    return low + .5 })) }
export function price(need, width, n) { for (let s = 0; s < 4; s++) if (width >= need[s][n - 1]) return STEPS[s].price; return STEPS[4].price }

const bare = line => line.replace(/ [|–—-]$/, '') // where a line breaks at a bar or a dash, the break says the same

// The lines that are drawn, and how the title got there.
export function set(text, size, width, n) {
  const parts = text.split(/ [|–—-] /); if (n >= parts.length && parts.length === 2) for (const font of ['text', 'tight']) if (parts.every(t => measure(t, size, font) + .5 <= width) && measure(text, size, font) > width) return { lines: parts, font, step: font === 'text' ? 0 : 1 } // two parts break where they are two
  for (let s = 0; s < 4; s++) { const { font, whole } = STEPS[s], wide = t => measure(t, size, font)
    for (const t of whole ? sentences(text) : [text]) for (let k = 1; k <= n; k++) { const l = lines(t, k, wide); if (l && l[1] + .5 <= width) return { lines: l[0].map(bare), font, step: s } } }
  const words = text.split(' '), wide = t => measure(t, size, 'tight')
  while (words.length > 1) { words.pop(); const t = words.join(' ').replace(/[\s,:;&.–-]+$/, '') + '…'; for (let k = 1; k <= n; k++) { const l = lines(t, k, wide); if (l && l[1] <= width) return { lines: l[0].map(bare), font: 'tight', step: 4 } } }
  let t = words[0]; while (t.length > 1 && wide(t + '…') > width) t = t.slice(0, -1); return { lines: [t === words[0] ? t : t + '…'], font: 'tight', step: 4 } }

// A chosen word stands on a small plate of bone. How far the plate reaches past the word on each side, and how high it is
export const chosen = size => { const need = Math.max(10, .7 * size); return { side: Math.ceil(need + 4), high: Math.ceil(.7 * size + 2 * need) + 5 } }
