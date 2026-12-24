#!/usr/bin/env nix
#!nix shell nixpkgs#python3 --command python3
"""With a mouse, can every video be played? intent-test.py SPEEDS OUT NAME..., SPEEDS in px for each ms, such as 0.6,1.4,3

On the finished drawing, with the light on each of the twelve videos in turn, and with its words on both sides, a pointer walks in a
straight line from three points of the lit picture to Play and to "Not for me", at three speeds. It passes when the light never
leaves the video on the way and the pointer ends on the thing it went for. The second test walks from the lit picture to the middle of
every other picture that is not behind the words: there the light must have moved within 0.4 s.
"""
import json, pathlib, subprocess, sys, time
speeds = sys.argv.pop(1).split(","); out, *names = sys.argv[1:]; session = f"intent-{time.time_ns()}"
def browse(*a): return subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=170).stdout
WALK = """window.walked=null;(async()=>{const root=document.querySelector('.page'),roll=document.querySelector('.scroll'),box={get left(){return root.getBoundingClientRect().left},get top(){return root.getBoundingClientRect().top}},sleep=t=>new Promise(r=>setTimeout(r,t)),send=(x,y)=>{const X=box.left+x,Y=box.top+y,at=document.elementFromPoint(X,Y);if(at)at.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,clientX:X,clientY:Y,pointerType:'mouse'}));return at},
 walk=async(a,b,speed)=>{const far=Math.hypot(b[0]-a[0],b[1]-a[1]),n=Math.max(4,Math.round(far/speed/16));for(let k=0;k<=n;k++){const q=k/n,e=q*q*(3-2*q);send(a[0]+(b[0]-a[0])*e,a[1]+(b[1]-a[1])*e);await sleep(16)}},
 middle=el=>{const r=el.getBoundingClientRect();return[r.left+r.width/2-box.left,r.top+r.height/2-box.top]};let good=0,bad=[],other=0,late=[];const speeds=[%s];
 for(let i=0;i<first.stands.length;i++)for(const side of ['below','above']){if(i<2&&side==='above')continue;for(const speed of speeds)for(const what of ['Play','Not for me']){for(const [u,v] of [[.5,.5],[.1,.15],[.9,.85]]){
   root.classList.add('still');first.look(i===0?1:0,'below');first.look(i,side);await sleep(20);root.classList.remove('still');const S=first.S,p=S.panels[i],words=document.querySelector('.words.on'),goal=what==='Play'?words.querySelector('.plate'):words.querySelector('.press');if(!goal)continue;
   const a=[p.x+p.w*u,p.y+p.h*v],b=middle(goal);send(...a);await sleep(100);await walk(a,b,speed);await sleep(30);const end=document.elementFromPoint(box.left+b[0],box.top+b[1]);if(first.S.lit===i&&goal.contains(end))good++;else bad.push(`${i+1} ${side} ${what} from ${u},${v} at ${speed}: light on ${first.S.lit+1}`)}}}
 for(let i=0;i<first.stands.length;i++)for(let j=0;j<first.stands.length;j++){if(i===j)continue;root.classList.add('still');first.look(i===0?1:0,'below');first.look(i,'below');await sleep(20);root.classList.remove('still');const S=first.S,p=S.panels[i],q=S.panels[j],a=[p.x+p.w/2,p.y+p.h/2],b=[q.x+q.w/2,q.y+q.h/2],seen=([,y])=>{const r=roll.getBoundingClientRect(),Y=box.top+y;return Y>r.top+4&&Y<r.bottom-4};if(!seen(a)||!seen(b))continue;send(...a);await sleep(100);await walk(a,b,1.2);let t=0;while(first.S.lit!==j&&t<400){await sleep(20);t+=20}other++;if(first.S.lit!==j)late.push(`${i+1} to ${j+1}: light on ${first.S.lit+1}, pointer over ${document.elementFromPoint(box.left+b[0],box.top+b[1])?.className}, 1 now at y ${Math.round(first.S.panels[0].y)} h ${Math.round(first.S.panels[0].h)}, aimed at ${b.map(Math.round)}`)}
 window.walked=JSON.stringify({good,bad,other,late})})().catch(e=>window.walked=JSON.stringify({good:0,bad:[String(e)],other:0,late:[]}));1"""
fails = 0
for name in names:
    w, h = name.split("-")[-1].split("x"); browse("open", f"file://{pathlib.Path(out).resolve()}/{name}/page.html"); browse("set", "viewport", w, h, "1"); time.sleep(.6)
    for speed in speeds:
        browse("eval", WALK % speed); got = ""
        for _ in range(700):
            time.sleep(1); got = browse("eval", "window.walked").strip()
            if got and got != "null": break
        r = json.loads(got) if got else {"bad": ["no answer"], "good": 0, "other": 0, "late": []}; r = json.loads(r) if isinstance(r, str) else r; fails += len(r["bad"]) + len(r["late"])
        print(f"{name} at {speed} px/ms: {r['good']} ways to the words kept the light, {len(r['bad'])} lost it; {r['other'] - len(r['late'])} of {r['other']} ways to another picture took it along" + "".join(f"\n   lost: {b}" for b in r["bad"][:8]) + "".join(f"\n   late: {b}" for b in r["late"][:8]), flush=True)
browse("close"); sys.exit(1 if fails else 0)
