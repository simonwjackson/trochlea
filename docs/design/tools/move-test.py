#!/usr/bin/env python3
"""Do the words of a video stay on their row while the light moves, in the tall form?

    move-test.py OUT NAME...

Moves the light over several videos and stops the movement at 0, 60, 120, 180, 231, 300 and 360 ms. At each moment it compares where the
new words are with where their row is. While they can be seen, the words that come and the words that go may be 1 px off.
"""
import json, pathlib, subprocess, sys, time
out, *names = sys.argv[1:]; out = pathlib.Path(out).resolve(); session = f"move-{time.time_ns()}"
def browse(*a): return subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=120).stdout
ASK = """(async()=>{const out=[],wait=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))),y=e=>e.getBoundingClientRect().top;
 for(const [a,b] of [[0,3],[3,6],[6,3],[3,4],[4,8],[8,1]]){if(b>=first.stands.length)continue;const page=document.querySelector('.page');page.classList.add('still');first.look(a);await wait();await new Promise(r=>setTimeout(r,60));page.classList.remove('still');await wait();
  const was=first.S,old=[...document.querySelectorAll('.words')].find(w=>w.classList.contains('on'));first.look(b);const now=first.S,words=[...document.querySelectorAll('.words')].find(w=>w.classList.contains('on')),all=document.getAnimations();all.forEach(m=>m.pause());
  const name=r=>[...document.querySelectorAll('.short')][now.panels.findIndex((p,i)=>p.row===r&&i!==b&&i!==a)]; // a title of the same row: where the row is
  for(const t of [0,60,120,180,231,300,360]){all.forEach(m=>m.currentTime=t);const at=(w,S,r)=>{const n=name(r);if(!n)return null;const i=[...document.querySelectorAll('.short')].indexOf(n),el=w.firstElementChild;if(!el)return null;const base=S.panels[i].title.y,real=y(n)-now.panels[i].title.y;return Math.round(10*((y(w)-(real+now.rows[r]-S.rows[r]))))/10};
   out.push([a+1,b+1,t,at(words,now,now.row),+getComputedStyle(words).opacity,old&&was.row!==now.row?at(old,was,was.row):null,old?+getComputedStyle(old).opacity:0])}
  all.forEach(m=>m.finish());await wait()}return JSON.stringify(out)})()"""
wrong = 0
for name in names:
    w, h = name.split("-")[-1].split("x"); browse("open", f"file://{out}/{name}/page.html"); browse("set", "viewport", w, h, "1"); time.sleep(.6); got = json.loads(json.loads(browse("eval", ASK).strip())); worst = [0, 0]
    base = {}
    for a, b, t, new, seen, old, dim in got:
        if t == 360: base[(a, b)] = (new, old)
    for a, b, t, new, seen, old, dim in got:
        n0 = base[(a, b)][0]; off = None if new is None or n0 is None else new - n0
        if off is not None and seen > .02 and abs(off) > 1: wrong += 1; print(f"{name}: light {a} to {b}, {t} ms: the new words are {off:.0f} px off their row, {seen:.0%} visible")
        if off is not None and seen > .02: worst[0] = max(worst[0], abs(off))
        first = next((o for x, y, u, _, _, o, _ in got if (x, y, u) == (a, b, 0)), None); left = None if old is None or first is None else old - first # the old words begin on their row
        if left is not None and dim > .02 and t < 360: worst[1] = max(worst[1], abs(left)); wrong += abs(left) > 1
    print(f"{name}: the words that come are at most {worst[0]:.1f} px off their row, those that go {worst[1]:.1f}")
browse("close"); sys.exit(1 if wrong else 0)
