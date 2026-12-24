// What every drawing shares: elements, icons, and text that stands by its capitals.
const CUT = Math.tan(8 * Math.PI / 180), ASCENT = .934, DESCENT = .212, CAP = .7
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
  again: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>', less: TURN, more: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>' }
const triangle = s => `<svg width="${s}" height="${s}" viewBox="0 0 12 12"><path fill="currentColor" stroke="none" d="M1.5 0 12 6 1.5 12Z"/></svg>`
