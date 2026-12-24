#!/usr/bin/env nix
#!nix shell --impure --expr ``with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [ p.pillow p.numpy ])`` --command python3
"""Can every word and every sign be read on what really lies behind it? contrast.py OUT NAME... [--light]

The page is photographed without its letters and signs. For each word its own colour is held against the brightest ground behind it (the
darkest, for black letters on a plate), so the coloured light around a lit picture counts. Needed (WCAG 2.2 AA): 4.5 for text, 3 for large
text (24 px, or 18.7 px strong), 3 for signs. Words that a fade covers on their way out are left out. --light goes through all lights.
Prints what fails, and for each colour the lowest value that was found.
"""
import io, json, pathlib, re, subprocess, sys, time
import numpy as np
from PIL import Image
flags = {a for a in sys.argv if a.startswith("--")}; out, *names = [a for a in sys.argv[1:] if not a.startswith("--")]; out = pathlib.Path(out).resolve(); session = f"contrast-{time.time_ns()}"
def browse(*a): return subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=90).stdout
def js(code):
    got = browse("eval", code).strip(); got = json.loads(got) if got and got != "null" else None
    return json.loads(got) if isinstance(got, str) and got[:1] in "[{" else got
ITEMS = """(()=>{const v=document.getElementById('view'),o=[],op=e=>{let a=1;for(;e&&e!==v;e=e.parentElement)a*=+getComputedStyle(e).opacity;return a},sc=v.querySelector('.scroll'),b=sc?sc.getBoundingClientRect():{top:0,bottom:9e9},far=sc&&sc.scrollHeight-sc.clientHeight-sc.scrollTop>4;
 const add=(e,r,name,sign)=>{const c=getComputedStyle(e),a=op(e);if(a<.6||!r.width||c.visibility==='hidden')return;const rolls=!!e.closest('.scroll');if(rolls&&(r.top<b.top+1||r.bottom>b.bottom-(far?38:0)))return;o.push({name,sign,size:parseFloat(c.fontSize),strong:+c.fontWeight>=700,color:c.color,a,box:[r.left,r.top,r.right,r.bottom]})};
 for(const e of v.querySelectorAll('.t,.press span,.key span,.plate b')){if(!e.textContent.trim())continue;for(const n of e.childNodes)if(n.nodeType===3&&n.textContent.trim()){const g=document.createRange();g.selectNodeContents(n);for(const r of g.getClientRects())add(e,r,n.textContent.trim().slice(0,34),false)}else if(n.nodeType===1&&n.tagName==='SPAN'){const g=document.createRange();g.selectNodeContents(n);for(const r of g.getClientRects())add(n,r,n.textContent.trim().slice(0,34),false)}}
 for(const e of v.querySelectorAll('svg'))add(e,e.getBoundingClientRect(),(e.closest('[data-hit]')?.dataset.hit??'sign'),true);return JSON.stringify(o)})()"""
BARE = "*,*::before,*::after{transition:none!important}*{color:transparent!important}svg *{stroke:transparent!important;fill:transparent!important}"
lum = lambda c: (lambda v: np.where(v <= .04045, v / 12.92, ((v + .055) / 1.055) ** 2.4) @ np.array([.2126, .7152, .0722]))(np.asarray(c, float) / 255)
low, bad, n = {}, [], 0
def measure(name):
    global n
    items = js(ITEMS) or []; js("(()=>{const s=document.head.appendChild(document.createElement('style'));s.id='bare';s.textContent=" + json.dumps(BARE) + ";return 1})()"); time.sleep(.12); f = f"/tmp/{session}.png"; browse("screenshot", f); im = np.asarray(Image.open(f).convert("RGB")); js("(()=>{document.getElementById('bare').remove();return 1})()"); k = im.shape[1] / js("innerWidth")
    for it in items:
        x0, y0, x1, y1 = [int(round(v * k)) for v in it["box"]]; part = im[max(0, y0):y1, max(0, x0):x1].reshape(-1, 3)
        if not len(part): continue
        rgb = np.array([float(v) for v in re.findall(r"[\d.]+", it["color"])[:3]]); L = lum(part); dark = lum(rgb) < .1; ground = np.percentile(L, 1 if dark else 99); g = part[np.argmin(np.abs(L - ground))]; ink = lum(rgb * it["a"] + g * (1 - it["a"])); hi, lo = max(ink, ground), min(ink, ground); ratio = (hi + .05) / (lo + .05)
        need = 3 if it["sign"] or it["size"] >= 24 or it["strong"] and it["size"] >= 18.66 else 4.5; n += 1; key = "#%02x%02x%02x" % tuple(int(v) for v in rgb)
        if ratio < low.get((key, it["sign"]), (99,))[0]: low[(key, it["sign"])] = (ratio, name, it["name"])
        if ratio < need: bad.append((ratio, need, name, it["name"]))
for name in names:
    w, h = name.split("-")[-1].split("x"); browse("open", f"file://{out}/{name}/page.html"); browse("set", "viewport", w, h, "1"); time.sleep(.6)
    if "--light" in flags and js("!!(window.first&&first.S)"):
        for i in range(js("first.stands.length")): js(f"(()=>{{document.querySelector('.page,.view').classList.add('still');first.look({i});return 1}})()"); time.sleep(.3); measure(f"{name}, light on {i + 1}")
    else: measure(name)
browse("close"); print(f"{n} words and signs on {len(names)} pages, {len(bad)} too weak")
for r, need, page, word in sorted(bad)[:30]: print(f"   {r:.2f}, needs {need}: {word} ({page})")
for (key, sign), (r, page, word) in sorted(low.items(), key=lambda v: v[1][0]): print(f"{key} {'sign' if sign else 'text'}: lowest {r:.2f}, {word} ({page})")
sys.exit(1 if bad else 0)
