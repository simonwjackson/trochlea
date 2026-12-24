// Watching. state: 'video' only the picture, 'controls' after a tap, 'skipped' a part was just skipped, 'end' the video is over.
const FALLOFF = 54
function watching(view, S, v, state = 'controls') {
  const { picture: P, strip: B, size, tab } = S, mid = B.y + B.h / 2, base = B.y + B.h, W = B.w, over = state === 'controls' || state === 'end', now = state === 'end' ? v.length : v.now, nowX = state === 'end' ? W : S.now
  add(view, `<img class="abs frame" src="ROOT/${v.frame}" alt="">`, { left: P.x, top: P.y, width: P.w, height: P.h })
  if (state === 'video') return
  const sheet = (l, r, y = B.y, b = base) => { const c = (x, yy) => x <= 0 ? 0 : x >= W ? W : x + CUT * (yy - mid); return poly([[c(l, y), y], [c(r, y), y], [c(r, b), b], [c(l, b), b]]) }
  const back = (to, g) => { const lead = size * 1.2, off = CUT * lead / 2; add(to, `<div class="key strong back" style="font-size:${size}px;line-height:${lead}px;text-align:center"><span><span style="position:relative;left:${-off}px">Go</span><br><span style="position:relative;left:${off}px">back</span></span></div>`, { left: g.a, top: B.y, width: g.b - g.a, height: B.h }) }
  if (state === 'skipped') { // only the gap of the strip, at its own place
    const g = S.gaps.find(g => g.back); add(view, '<div class="abs dark" style="inset:0;background:#000"></div>', { clipPath: poly([[g.a + CUT * (B.y - mid), B.y], [g.b + CUT * (B.y - mid), B.y], [g.b + CUT * B.h / 2, base], [g.a + CUT * B.h / 2, base]]) }); return back(view, g) }
  const T = S.T
  if (B.y < P.y + P.h) add(view, '<div class="abs dark" style="background:#000"></div>', { left: 0, right: 0, top: B.y - T.gut, bottom: 0 })
  const strip = add(view, '<div class="abs strip" style="inset:0"></div>')
  for (const s of S.cells) { const n = String(s.moment).padStart(3, '0'), full = s.b - s.a + 2 * CUT * B.h, pw = Math.max(B.h * 16 / 9, full), ph = pw * 9 / 16, fx = s.face ? s.face[0] + s.face[2] / 2 : .5, eye = s.face ? s.face[1] + s.face[3] * .45 : .45
    const x = Math.min(s.a - CUT * B.h / 2, Math.max(s.b + CUT * B.h / 2 - pw, (s.a + s.b) / 2 - fx * pw)), y = Math.min(B.y, Math.max(base - ph, B.y + B.h * .45 - eye * ph))
    const one = (dir, clip, opacity = 1) => add(add(strip, '<div class="abs" style="inset:0"></div>', { clipPath: clip, opacity }), `<img class="abs" src="ROOT/${dir}/${n}.jpg" alt="">`, { left: x, top: y, width: pw, height: ph })
    if (s.to > now) one('moments-night', sheet(Math.max(s.a, s.from < now ? nowX : s.a), s.b), .92)
    if (s.from < now) one('moments', sheet(s.a, Math.min(s.b, nowX)))
    if (s.from < now && s.to > now) for (let e = 0; e < FALLOFF; e += 3) one('moments', sheet(nowX + e, Math.min(s.b, nowX + e + 3)), .55 * (1 - e / FALLOFF) ** 2) } // the light runs a little ahead of the time
  for (const g of S.gaps) if (g.back && state !== 'end') back(view, g)
  if (state !== 'end') { // the handle: the time on bone, clearly above the strip, and the cut that runs from it down through the moments
    add(view, '<div class="abs handle" style="inset:0;background:var(--bone)"></div>', { clipPath: sheet(nowX - 1.5, nowX + 1.5, B.y - tab.lift - 1, base) })
    const hx = Math.min(W - S.wide / 2 - 8, Math.max(S.wide / 2 + 8, nowX - CUT * (B.h / 2 + tab.lift + tab.h / 2))), l = tab.h * CUT
    add(view, `<div class="key strong tab" style="background:var(--bone);color:#000;font-size:${size}px">${v.nowText}</div>`, { left: hx - S.wide / 2, top: B.y - tab.lift - tab.h, width: S.wide, height: tab.h, clipPath: poly([[0, 0], [S.wide - l, 0], [S.wide, tab.h], [l, tab.h]]) }) }
  // words
  text(view, S.title.lines, { x: S.title.x, y: S.title.y, size: S.title.size, lead: S.title.lead, kind: 'strong title' })
  text(view, v.channel, { x: S.channel.x, y: S.channel.y, size, color: 'var(--second)', width: S.channel.w + 1, overflow: 'hidden', textOverflow: 'ellipsis' })
  add(view, `<div class="abs" style="display:flex;align-items:center;gap:5px;height:44px;font-size:${size}px;white-space:nowrap" role="button">${icon(v.follows ? 'check' : 'plus', 16, 1.8)}<span class="strong">${v.follows ? 'Following' : 'Follow'}</span></div>`, { left: S.follow.x, top: S.follow.y + CAP * size / 2 - 22 })
  text(view, 'More like this', { x: S.like.x, y: S.like.y, size, kind: 'strong' }); text(view, v.clock, { x: S.length.x, y: S.length.y, size, color: 'var(--third)' })
  // keys
  const at = (html, { x, y }, s = 64, name = '') => add(view, `<div class="key ${name}" role="button">${html}</div>`, { left: x - s / 2, top: y - s / 2, width: s, height: s }), ten = d => icon(d, 50, 1.6) + '<span class="abs strong ten" style="font-size:14px">10</span>'
  at(icon('back', 26, 1.8), S.back, S.back.s); at(icon('tune', 24, 1.6), S.tune, S.tune.s); at(ten('less'), S.keys.less); at(ten('more'), S.keys.more)
  const w = 44, h = 52, s = CUT * h / 2, m = w / 2, k = 5 // pause: one block of bone, and the cut through it
  at(state === 'end' ? icon('again', 46, 2) : `<svg width="${w}" height="${h}"><path fill="currentColor" stroke="none" d="M0 0H${m - k - s}L${m - k + s} ${h}H0ZM${m + k - s} 0H${w}V${h}H${m + k + s}Z"/></svg>`, S.keys.play, 88, 'play')
}
