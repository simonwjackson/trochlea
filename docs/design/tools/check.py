#!/usr/bin/env nix
#!nix shell --impure --expr ``with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [ p.pillow p.numpy ])`` --command python3
"""No unintentional tangents: measure the room around every visible letter and icon on the finished drawings.

    check.py MATERIAL OUT NAME... [--light] [--gaps]

Two photographs of each page: one with only letters and icons, one with only the things they can come near (pictures, plates, the
strip, lines, the edge of the window). Letters are found as pixels in the first; the way to the next thing is counted in the second,
over the whole length of the words, in all four directions. The page is asked only which words are meant, never where they stand.
Words inside pictures come from pictures.json, which was measured on the pictures in the same way.

The rule: room >= the height of the capitals and never under 10 px. Under a title 1.5 times the room above it. Two lines of one title
nearer to each other than to anything else. Words in pictures whole and with 10 px of room, and half their own height, or absent.
Meant, and named in the guide: when a picture cannot reach down to its words without losing something, the light on the ground joins them.
--light moves the light to each of the twelve videos. --gaps prints every gap.
"""
import io, json, pathlib, subprocess, sys, time
import numpy as np
from PIL import Image

flags = {a for a in sys.argv if a.startswith("--")}; root, out, *names = [a for a in sys.argv[1:] if not a.startswith("--")]
root, out = pathlib.Path(root).resolve(), pathlib.Path(out).resolve(); KNOWN = json.loads((root / "pictures.json").read_text())
S, NEAR, session = 2, 70, f"check-{time.time_ns()}"

def browse(*a): return subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=90).stdout
def js(code):
    got = browse("eval", code).strip(); got = json.loads(got) if got else None
    return json.loads(got) if isinstance(got, str) and got[:1] in "[{" else got
def photo(css):
    js("(()=>{let s=document.getElementById('chk')||document.head.appendChild(Object.assign(document.createElement('style'),{id:'chk'}));s.textContent=" + json.dumps(css) + ";return 1})()")
    time.sleep(.12); f = pathlib.Path("/tmp") / f"{session}.png"; browse("screenshot", str(f)); im = np.asarray(Image.open(f).convert("RGB")).astype(np.int16); f.unlink(); return im
STILL = "*,*::before,*::after{transition:none!important}"
LETTERS = STILL + "*,*::before{background:transparent!important;color:#fff!important}html,body{background:#000!important}img,.panel,.glow,.fade,.dark,.cut,.tip,.film,.door,.chosen,.play svg{visibility:hidden!important}.words.on{opacity:1!important}"
THINGS = STILL + ":root{--bone:#00f!important}*{color:transparent!important}.glow,.fade,.film,.tip,.bead,.dawn{display:none!important}.panel{background:var(--tag)!important}.panel>*{visibility:hidden!important}.cut,.door{background:#fff!important}.words{z-index:9}.frame,.strip img{filter:brightness(0) invert(1)}.strip>*{opacity:1!important}svg{visibility:hidden!important}.play svg{visibility:visible!important}.play svg path{fill:#00f}"
ITEMS = """(()=>{const out=[],v=document.getElementById('view'),shown=e=>{for(let o=e;o&&o!==v;o=o.parentElement)if(getComputedStyle(o).opacity==='0')return false;return true};
 const add=(kind,name,r,size,more)=>r.width&&r.height&&out.push({kind,name,box:[r.left,r.top,r.right,r.bottom],size,...more});
 for(const t of v.querySelectorAll('.t')){if(!shown(t))continue;const g=document.createRange();g.selectNodeContents(t);const cut=getComputedStyle(t).overflow==='hidden'?t:g;add(t.classList.contains('short')?'title':t.classList.contains('title')?'big title':'text',t.textContent,cut.getBoundingClientRect(),parseFloat(getComputedStyle(t).fontSize),{row:[...v.querySelectorAll('.row')].indexOf(t.closest('.row')),rolls:!!t.closest('.scroll'),lines:t.querySelectorAll('br').length+1})}
 for(const t of v.querySelectorAll('.strong,.no span,.plain')){if(t.classList.contains('t')||!shown(t))continue;const g=document.createRange();g.selectNodeContents(t.querySelector('b')||t);add('text',t.textContent,g.getBoundingClientRect(),parseFloat(getComputedStyle(t).fontSize),{rolls:!!t.closest('.scroll'),ten:t.classList.contains('ten'),lines:t.querySelectorAll('br').length+1})}
 v.querySelectorAll('svg').forEach(s=>{if(!shown(s)||s.closest('.play')||s.closest('.plate'))return;add('icon',s.dataset.name||'icon',s.getBoundingClientRect(),0,{rolls:!!s.closest('.scroll'),ring:!!s.parentElement.querySelector('.ten')})});
 if(window.first&&first.S){const o=v.querySelector('.scroll'),dy=o.offsetTop-o.scrollTop,dx=o.offsetLeft;first.S.panels.forEach((p,i)=>{const el=v.querySelectorAll('.panel')[i],on=i===first.S.lit,im=el.querySelector(on&&el.querySelector('.sweep')?'.sweep img':'img'),q=im.getBoundingClientRect();el.style.setProperty('--tag',`rgb(255,${i*16},0)`);out.push({kind:'panel',on,i,mid:p.x+p.w/2+dx,name:decodeURIComponent(im.src.split('/').pop().replace('.jpg','')),box:[p.x+dx,p.y+dy,p.x+p.w+dx,p.y+p.h+dy],pic:[q.left,q.top,q.width,q.height]})})}
 return JSON.stringify(out)})()"""

def measure(letters, things, items, fold, roof):
    H, W = letters.shape[:2]; ink, bad, seen, joined = letters.max(2) > 110, [], [], []
    lit = next((p["box"] for p in items if p["kind"] == "panel" and p["on"]), None)
    for it in items:
        if it["kind"] == "panel": continue
        x0, y0, x1, y1 = [int(round(v * S)) for v in it["box"]]; x0, y0, x1, y1 = max(x0 - 2, 0), max(y0 - 2, 0), min(x1 + 2, W), min(y1 + 2, H)
        if x1 <= x0 or y1 <= y0 or it.get("rolls") and (y1 > fold - 40 * S or y0 < roof): continue # scrolled away, or on its way into the dark at the foot
        part = ink[y0:y1, x0:x1]; ys, xs = np.nonzero(part.any(1))[0], np.nonzero(part.any(0))[0]
        if not len(ys): continue
        l, r, t, b = x0 + xs[0], x0 + xs[-1] + 1, y0 + ys[0], y0 + ys[-1] + 1
        ground = np.median(things[t:b, l:r].reshape(-1, 3), axis=0); X0, Y0, X1, Y1 = max(0, l - NEAR), max(0, t - NEAR), min(W, r + NEAR), min(H, b + NEAR)
        other = np.abs(things[Y0:Y1, X0:X1] - ground).max(2) > 60
        def walk(lines, room): # lines: does something stand in the 1st, 2nd, 3rd ... line away from the letters
            hit = np.nonzero(lines)[0]; return (hit[0] / S, "thing") if len(hit) else (room / S, "screen") if room < NEAR else (99, "")
        gap = {"above": walk(other[:t - Y0, l - X0:r - X0].any(1)[::-1], t), "below": walk(other[b - Y0:, l - X0:r - X0].any(1), H - b), "left": walk(other[t - Y0:b - Y0, :l - X0].any(0)[::-1], l), "right": walk(other[t - Y0:b - Y0, r - X0:].any(0), W - r)}
        need = 12 if it["kind"] == "icon" else max(10, .7 * it["size"]); label = f"{it['kind']:10}{it['name'][:40]}"
        if it.get("ten"): continue # meant: it stands inside its own ring
        if "--gaps" in flags: print("     ", label, " ".join(f"{k} {d:.1f}" for k, (d, _) in gap.items()))
        for k, (d, what) in gap.items():
            seen.append(d)
            if d < need - .6: bad.append(f"{label}: {d:.1f} px {k}, needs {need:.1f}")
        a, u = gap["above"], gap["below"]
        if it["kind"] == "title" and a[1] == "thing" and u[1] == "thing" and u[0] < 1.5 * a[0] - .6: bad.append(f"{label}: {u[0]:.1f} px below, only {u[0] / a[0]:.2f} times the {a[0]:.1f} px above")
        if it["lines"] > 1 if "lines" in it else False:
            empty = run = 0
            for v in ink[t:b, l:r].any(1): run = 0 if v else run + 1; empty = max(empty, run)
            if empty / S > min(a[0], u[0]): bad.append(f"{label}: its lines stand {empty / S:.1f} px apart, an edge {min(a[0], u[0]):.1f} px")
        # letters against other letters and icons: two texts that nearly touch read as one
        mine = np.zeros_like(other); mine[max(0, y0 - Y0):y1 - Y0, max(0, x0 - X0):x1 - X0] = True; \
            [mine.__setitem__((slice(max(0, int(n["box"][1] * S) - Y0), max(0, int(n["box"][3] * S) + 2 - Y0)), slice(max(0, int(n["box"][0] * S) - 2 - X0), max(0, int(n["box"][2] * S) + 2 - X0))), True) for n in items if it.get("row", -1) >= 0 and n.get("row") == it["row"]]; rest = ink[Y0:Y1, X0:X1] & ~mine # the lines of one row of a list are one text
        if not it.get("ring"):
            side = [walk(rest[t - Y0:b - Y0, :l - X0].any(0)[::-1], 999)[0], walk(rest[t - Y0:b - Y0, r - X0:].any(0), 999)[0]]; up = [walk(rest[:t - Y0, l - X0:r - X0].any(1)[::-1], 999)[0], walk(rest[b - Y0:, l - X0:r - X0].any(1), 999)[0]]
            if min(side) < 6: bad.append(f"{label}: other letters {min(side):.1f} px beside it")
            if min(up) < 6: bad.append(f"{label}: other letters {min(up):.1f} px over or under it")
        if ground[2] > 200 and ground[0] < 60: # on a plate: the plate itself touches nothing by accident
            cy = (t + b) // 2; blue = (things[:, :, 2] > 200) & (things[:, :, 0] < 60); pl, pr = l, r
            while pl > 0 and blue[cy, pl - 1]: pl -= 1
            while pr < W and blue[cy, pr]: pr += 1
            pt, pb = t, b; m = (pl + pr) // 2
            while pt > 0 and blue[pt - 1, m]: pt -= 1
            while pb < H and blue[pb, pl + 12]: pb += 1
            frame = things[max(0, pt - NEAR):pt, pl:pr]; under = things[pb + 2:pb + NEAR, pl:pr]
            for k, d in (("left", pl / S), ("right", (W - pr) / S)):
                if 0 < d < 9.4: bad.append(f"plate     {it['name']}: {d:.1f} px {k}, needs 10")
        if it["kind"] == "big title" and lit: # the words of the video in the light stand nearer to it than to the next pictures. When they stand over it, the last of them counts
            foot = max([n["box"][3] for n in items if n["kind"] == "text" and n["box"][1] > it["box"][1] and n["box"][3] < lit[1] + 6 and n["box"][0] < lit[2]] or [it["box"][3]]) - 5; under = lit[3] < t / S + 2; near = t / S - lit[3] if under else lit[1] - foot
            others = [p["box"] for p in items if p["kind"] == "panel" and not p["on"]]; far = min([p[1] - foot for p in others if p[1] > foot] or [999]) if under else min([t / S - p[3] for p in others if p[3] < t / S] or [999])
            if far < near - .6: (joined if under else bad).append(f"{label}: {near:.1f} px from its own picture, {far:.1f} px from the next one")
    words = []
    for p in items: # words inside the pictures, against the panel as it was drawn
        if p["kind"] != "panel": continue
        red = (things[:, :, 0] > 250) & (np.abs(things[:, :, 1] - 16 * p["i"]) < 3) & (things[:, :, 2] < 3)
        x, y, w, h = p["pic"]; top, bottom = max(0, int(round(p["box"][1] * S))), min(int(round(p["box"][3] * S)), fold)
        for a, b_, c, d in KNOWN[p["name"]]["words"]:
            X0, Y0, X1, Y1 = [int(round(v * S)) for v in (x + a * w, y + b_ * h, x + c * w, y + d * h)]; tall = (Y1 - Y0) / S
            if tall < 6 or Y1 <= top or Y0 >= bottom or int(round(p["box"][3] * S)) > fold: continue
            spans, x_, w_ = [], max(0, int((p["box"][0] - 40) * S)), int((p["box"][2] + 40) * S); mid = int(p["mid"] * S)
            for yy in range(max(Y0, top + 1), min(Y1, bottom - 1), 3):
                on = np.nonzero(red[yy, x_:w_])[0]
                if not len(on): continue
                best = min(np.split(on, np.nonzero(np.diff(on) > 3)[0] + 1), key=lambda q: max(q[0] + x_ - mid, mid - q[-1] - x_, 0)); spans.append((best[0] + x_, best[-1] + x_)) # its own piece of the row, not its neighbour's
            if not spans or X1 <= min(q[0] for q in spans) + 3 or X0 >= max(q[1] for q in spans) - 3: continue
            room = dict(above=(Y0 - top) / S, below=(bottom - Y1) / S, left=(X0 - max(q[0] for q in spans)) / S, right=(min(q[1] for q in spans) - X1) / S); side = min(room, key=room.get)
            tight = room[side] < .5 * min(tall, .2 * (bottom - top) / S)
            if room[side] < 9.2 or tight: words.append(f"in picture {p['name']} words {tall:.0f} px tall: " + (f"cut {side}" if room[side] < -.8 else f"{room[side]:.1f} px {side}"))
    return bad, words, seen, joined

total, crowded, fails = 0, 0, 0
for name in names:
    w, h = map(int, name.split("-")[-1].split("x")); browse("open", f"file://{out}/{name}/page.html"); browse("set", "viewport", str(w), str(h), str(S)); time.sleep(.5)
    for i in range(12) if "--light" in flags else [None]:
        if i is not None: js(f"(()=>{{document.querySelector('.page').classList.add('still');first.look({i});return 1}})()"); time.sleep(.28)
        items = js(ITEMS); fold = js("(()=>{const s=document.querySelector('.scroll');return s?Math.round((s.offsetTop+s.clientHeight)*2):1e6})()"); roof = js("(()=>{const s=document.querySelector('.scroll');return s&&s.scrollTop>0?Math.round(s.offsetTop*2):0})()"); long = js("(()=>{const s=document.querySelector('.scroll');return s&&s.scrollHeight>s.clientHeight+2?1:0})()")
        letters, things = photo(LETTERS), photo(THINGS); photo(""); bad, words, seen, joined = measure(letters, things, items, min(fold if long else 10**6, letters.shape[0]), roof); total += len(seen); fails += len(bad); crowded += len(words)
        print(f"{name}{'' if i is None else f', light on {i + 1}'}: {len(seen)} gaps, smallest {min(seen):.1f} px, {len(bad)} break the rule" + "".join(f"\n      {line}" for line in bad + words + ['meant: ' + v for v in joined]), flush=True)
browse("close"); print(f"{total} gaps measured, {fails} break the rule; words in pictures without their room: {crowded}")
