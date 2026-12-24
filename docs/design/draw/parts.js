// What every drawing shares: elements, icons, and text that stands by its capitals.
// CUT and SLOPE, the lean of the one cut, come from layout/type.mjs: build.mjs writes them in front of this file
const ASCENT = .934, DESCENT = .212, CAP = .7
const add = (to, html, css = {}) => { const t = document.createElement('template'); t.innerHTML = html.trim(); const el = t.content.firstChild; put(el, css); to.append(el); return el }
const put = (el, css) => { for (const k in css) { const v = typeof css[k] === 'number' && !/opacity|zIndex|fontWeight/.test(k) ? css[k] + 'px' : css[k]; if (k.startsWith('--')) el.style.setProperty(k, v); else el.style[k] = v } return el }
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;')
// from the top of a line to the top of its capitals
const caps = (size, lead) => (lead - (ASCENT + DESCENT) * size) / 2 + (ASCENT - CAP) * size
// One or more lines whose first capitals start at y
const text = (to, lines, { x = 0, y, size, lead = size * 1.25, kind = '', color, ...css }) => add(to, `<div class="t ${kind}">${[lines].flat().map(esc).join('<br>')}</div>`, { left: x, top: y - caps(size, lead), fontSize: size, lineHeight: lead, ...(color && { color }), ...css })
const poly = pts => `polygon(${pts.map(p => p.map(v => v.toFixed(2) + 'px').join(' ')).join(',')})`
const icon = (name, s = 22, w = 1.6) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" style="stroke-width:${w * 24 / s}">${ICON[name]}</svg>`
const TURN = '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>'
const ICON = {
  search: '<circle cx="11" cy="11" r="7.5"/><path d="m20.5 20.5-4.2-4.2"/>',
  fresh: '<path d="M8 3.5h8M5.5 7h13"/><rect x="3" y="10.5" width="18" height="10.5" rx="1"/><path d="m10.4 13.4 4.2 2.35-4.2 2.35z"/>',
  history: TURN + '<path d="M12 7v5l3.5 2"/>',
  settings: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
  shut: '<path d="m15 18-.722-3.25M2 8a10.645 10.645 0 0 0 20 0M20 15l-1.726-2.05M4 15l1.726-2.05M9 18l.722-3.25"/>',
  tune: '<path d="M21 5h-7M10 5H3M21 12h-9M8 12H3M21 19h-5M12 19H3M14 3v4M8 10v4M16 17v4"/>',
  back: '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>', plus: '<path d="M5 12h14M12 5v14"/>', check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  full: '<path d="M4 10V4h6M20 14v6h-6"/>', small: '<path d="M10 4v6H4M14 20v-6h6"/>', close: '<path d="M6 6l12 12M18 6 6 18"/>',
  away: '<path d="M14 4h6v6M20 4l-9.5 9.5M18 14v4.500a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 4 18.500v-11A1.500 1.500 0 0 1 5.500 6H10"/>', file: '<path d="M14 3H6v18h12V7z"/><path d="M14 3v4h4"/>',
  again: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>', less: TURN, more: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>' }
// The light on bare ground: one soft picture around a panel of w x h, prepared once
function pool(w, h, reach, strength) { const q = 4, c = Object.assign(document.createElement('canvas'), { width: Math.ceil((w + 2 * reach) / q), height: Math.ceil((h + 2 * reach) / q) }), x = c.getContext('2d'), im = x.createImageData(c.width, c.height)
  for (let j = 0, n = 0; j < c.height; j++) for (let i = 0; i < c.width; i++, n += 4) { const v = Math.max(0, 1 - Math.hypot(Math.max(reach - i * q, 0, i * q - reach - w), Math.max(reach - j * q, 0, j * q - reach - h)) / reach); im.data.set([244, 226, 196, 255 * strength * v * v + Math.random()], n) }
  x.putImageData(im, 0, 0); return `url(${c.toDataURL()})` }
// A plate of bone. slant says which side is the cut. d: how far the foot of a leaning side stands from its head
const plateShape = (w, h, slant) => { const d = CUT * h, a = Math.max(0, -d), b = Math.max(0, d), left = slant === 'left' || slant === 'both', right = slant === 'right' || slant === 'both'; return poly([[left ? a : 0, 0], [right ? w - b : w, 0], [right ? w - a : w, h], [left ? b : 0, h]]) }
const plate = (to, { x, y, w, h, text: words, size, tri, slant, mark }) => add(to, `<div class="plate" role="button" tabindex="0" data-hit="${esc(words)}"><span class="strong" style="font-size:${size}px;gap:8px;padding-${slant === 'left' ? 'left' : 'right'}:${slant === 'both' || !slant ? 0 : h * SLOPE / 2}px">${mark === undefined ? triangle(tri) : mark ? icon(mark, size * 1.15, 2) : ''}<b>${esc(words)}</b></span></div>`, { left: x, top: y, width: w, height: h, '--shape': plateShape(w, h, slant) })
// Play as a piece of the page: its polygon comes from the layout, in the px of the page
const piece = (to, p) => { const box = p.poly, x0 = Math.min(...box.map(q => q[0])), x1 = Math.max(...box.map(q => q[0])), w = x1 - x0; return add(to, `<div class="plate" role="button" tabindex="0" data-hit="${esc(p.text)}"><span class="strong" style="font-size:${p.size}px;gap:8px">${p.mark === undefined ? triangle(p.tri) : p.mark ? icon(p.mark, p.size * .84, 1.6) : ''}<b>${esc(p.text)}</b></span></div>`, { left: x0, top: p.y, width: w, height: p.h, '--shape': poly(box.map(([x, y]) => [x - x0, y - p.y])) }) }
// A word that can be pressed: its hit area is 44 px high and reaches 8 px past the word
const press = (to, words, { x, mid, size, kind = '', color, mark, w, eye, top }) => add(to, `<div class="press" role="button" tabindex="0" data-hit="${esc(words)}" style="font-size:${size}px;${color ? `color:${color};` : ''}">${mark ? icon(mark, eye ?? 16, eye ? 1.6 : 1.8) : ''}<span class="${kind || 'plain'}">${esc(words)}</span></div>`, { left: x - 8, top: top ?? mid - 22, height: top === undefined ? 44 : Math.max(44, 2 * (mid - top)), padding: top === undefined ? '0 8px' : `0 8px ${Math.max(0, 44 - 2 * (mid - top))}px`, gap: eye ? 8 : 5, ...(w && { width: w + 16 }) })
const key = (to, name, { x, y, s = 48 }, size = 26, w = 1.8) => add(to, `<div class="key" role="button" tabindex="0" data-hit="${name}">${icon(name, size, w)}</div>`, { left: x - s / 2, top: y - s / 2, width: s, height: s })
const triangle = s => `<svg width="${s}" height="${s}" viewBox="0 0 12 12"><path fill="currentColor" stroke="none" d="M1.5 0 12 6 1.5 12Z"/></svg>`
