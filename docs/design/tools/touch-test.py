#!/usr/bin/env nix
#!nix shell nixpkgs#python3 --command python3
"""Is everything that can be pressed large enough for a finger? touch-test.py OUT NAME... [--light]

Everything with a `data-hit`, and every picture and row, is asked at each whole px which of them answers there. What counts is the area
that really answers, after others have taken theirs. It must hold a circle of 44 px across, or at least be 44 px in both directions with
its own middle free. Things under a fade or rolled away are left out.
"""
import json, pathlib, subprocess, sys, time
flags = {a for a in sys.argv if a.startswith("--")}; out, *names = [a for a in sys.argv[1:] if not a.startswith("--")]; out = pathlib.Path(out).resolve(); session = f"touch-{time.time_ns()}"
def browse(*a): return subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=120).stdout
ASK = """(()=>{const v=document.getElementById('view'),sc=v.querySelector('.scroll'),b=sc?sc.getBoundingClientRect():{top:0,bottom:innerHeight},far=sc&&sc.scrollHeight-sc.clientHeight-sc.scrollTop>4,veil=v.querySelector('.veil'),top=veil&&sc.scrollTop>1?veil.getBoundingClientRect().bottom:b.top,own=e=>e?.closest('[data-hit],.panel,.short'),out=[];
 for(const e of v.querySelectorAll('[data-hit]')){if(e.closest('.words')&&!e.closest('.words.on'))continue;const r=e.getBoundingClientRect();if(!r.width||getComputedStyle(e).visibility==='hidden')continue;if(e.closest('.scroll')&&(r.top<top||r.bottom>b.bottom-(far?30:0)))continue;if(r.left>=innerWidth-20||r.top>=innerHeight)continue;
  const cx=(r.left+r.right)/2,cy=(r.top+r.bottom)/2,hit=(x,y)=>{const t=document.elementFromPoint(Math.min(innerWidth-1,Math.max(0,x)),Math.min(innerHeight-1,Math.max(0,y)));return own(t)===e||e.contains(t)};let l=0,g=0,t=0,d=0;while(l<60&&hit(cx-l-1,cy)&&cx-l>0)l++;while(g<60&&hit(cx+g+1,cy)&&cx+g<innerWidth-1)g++;while(t<60&&hit(cx,cy-t-1)&&cy-t>0)t++;while(d<60&&hit(cx,cy+d+1)&&cy+d<innerHeight-1)d++;
  out.push({name:e.dataset.hit,w:l+g+1,h:t+d+1,middle:hit(cx,cy)})}return JSON.stringify(out)})()"""
bad, n, least = [], 0, {}
def measure(name):
    global n
    got = browse("eval", ASK).strip(); items = json.loads(json.loads(got)) if got and got != "null" else []
    for it in items:
        n += 1
        if not it["middle"] or it["w"] < 43.5 or it["h"] < 43.5: bad.append((name, it))
for name in names:
    w, h = name.split("-")[-1].split("x"); browse("open", f"file://{out}/{name}/page.html"); browse("set", "viewport", w, h, "1"); time.sleep(.6)
    lights = int(browse("eval", "window.first&&first.S?first.stands.length:0").strip() or 0) if "--light" in flags else 0
    for i in range(lights): browse("eval", f"(()=>{{document.querySelector('.page').classList.add('still');first.look({i});return 1}})()"); time.sleep(.2); measure(f"{name}, light on {i + 1}")
    if not lights: measure(name)
browse("close"); print(f"{n} things to press on {len(names)} pages, {len(bad)} smaller than 44 px"); seen = {}
for name, it in bad: seen.setdefault((it["name"][:26], it["w"], it["h"], it["middle"]), []).append(name)
for (what, w, h, mid), where in sorted(seen.items(), key=lambda v: -len(v[1]))[:40]: print(f"   {what}: {w} x {h}{'' if mid else ', its middle belongs to something else'} ({len(where)}: {where[0]})")
sys.exit(1 if bad else 0)
