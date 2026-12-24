#!/usr/bin/env nix
#!nix shell nixpkgs#python3 --command python3
"""A second tap on the same spot belongs to the video of the first one. tap-test.py OUT NAME...

When the light goes to a tapped picture, rows move, and near the slanted edge another picture can come to lie under the finger. On the
finished drawing, from five lights and three places of the roll, this taps every picture in sight in its middle and near its four corners,
and at once again on the same spot. It passes when the light stays with the first video. Then it makes sure that the rule does not hold
anything up: a tap elsewhere right after the first, and a tap on the same spot after a second, are taps of their own. In the tall form Play and "Not for me" come to lie under the finger: a second
tap must press neither.
"""
import json, pathlib, subprocess, sys, time
out, *names = sys.argv[1:]; out = pathlib.Path(out).resolve(); fails = 0
WALK = """window.out=null;(async()=>{const sleep=t=>new Promise(r=>setTimeout(r,t)),sc=document.querySelector('.scroll'),root=document.querySelector('.page'),base=sc.getBoundingClientRect(),o={taps:0,same:0,slid:0,bad:[],else_:0,elseOk:0,late:0,lateOk:0,over:{},pressed:0};window.pressed=[];
const click=(x,y)=>document.elementFromPoint(x,y)?.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:x,clientY:y})),forget=()=>root.dispatchEvent(new MouseEvent('click',{clientX:-999,clientY:-999}));
const set=(i,part)=>{root.classList.add('still');first.look(i===0?1:0);first.look(i);sc.scrollTop=part*(sc.scrollHeight-sc.clientHeight);forget()};
const lean=(p,y)=>CUT*(y-p.y-p.h/2),spot=(p,u,v)=>{const r=root.getBoundingClientRect(),y=p.y+p.h*v,a=p.x+(p.sl?lean(p,y):0),b=p.x+p.w+(p.sr?lean(p,y):0);return[r.left+a+(b-a)*u,r.top+y]};
const under=(x,y)=>+(document.elementFromPoint(x,y)?.closest('.panel')?.dataset.i??-1),slips=[];
for(const i of [0,3,6,9,11])for(const part of [0,.5,1])for(let j=0;j<12;j++)for(const [u,v] of [[.5,.5],[.06,.1],[.94,.9],[.06,.9],[.94,.1]]){if(j===i)continue;set(i,part);const [x,y]=spot(first.S.panels[j],u,v);if(y<base.top+2||y>base.bottom-2||under(x,y)!==j)continue;
 click(x,y);o.taps++;if(first.S.lit!==j){o.bad.push('first tap '+[i+1,j+1,u,v]);continue}const now=under(x,y),act=document.elementFromPoint(x,y)?.closest('[data-hit]')?.dataset.hit;if(act){const k=act==='Not for me'?act:'Play';o.over[k]=(o.over[k]??0)+1}if(now!==j){o.slid++;if(slips.length<6&&(act||now>=0))slips.push([i,part,j,u,v])}const n0=pressed.length;click(x,y);if(pressed.length>n0)o.bad.push(`from ${i+1} to ${j+1} at ${u},${v}: the second tap pressed ${pressed.at(-1)}`);first.S.lit===j?o.same++:o.bad.push(`from ${i+1} to ${j+1} at ${u},${v}: light went on to ${first.S.lit+1}`)}
for(const [a,b] of [[1,2],[2,1],[1,0]]){set(3,0);click(...spot(first.S.panels[a],.5,.5));const [x,y]=spot(first.S.panels[b],.5,.5);if(y>base.bottom||y<base.top)continue;const n=under(x,y);click(x,y);o.else_++;if(first.S.lit===n)o.elseOk++;else o.bad.push('tap elsewhere was lost')}
for(const [i,part,j,u,v] of slips){set(i,part);const [x,y]=spot(first.S.panels[j],u,v);click(x,y);await sleep(1000);const n=under(x,y);const act=document.elementFromPoint(x,y)?.closest('.words.on [data-hit]'),n1=pressed.length;click(x,y);o.late++;if(act?pressed.length===n1+1:n<0||first.S.lit===n)o.lateOk++;else o.bad.push('late tap was lost')}
window.out=JSON.stringify(o)})().catch(e=>window.out=JSON.stringify({bad:[String(e)],taps:0}));1"""
for k, name in enumerate(names):
    session = f"tap-{time.time_ns()}"; browse = lambda *a: subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=120).stdout
    w, h = name.split("-")[-1].split("x"); browse("open", f"file://{out}/{name}/page.html"); browse("set", "viewport", w, h, "1"); time.sleep(.8); browse("eval", WALK); got = ""
    for _ in range(120):
        time.sleep(1); got = browse("eval", "window.out").strip()
        if got and got != "null": break
    r = json.loads(json.loads(got)) if got and got != "null" else {"bad": ["no answer"], "taps": 0}; browse("close"); fails += len(r["bad"])
    print(f"{name}: {r.get('same', 0)} of {r['taps']} second taps stayed with the first video, {r.get('slid', 0)} of them with something else under the finger ({', '.join(f'{v} on {k}' for k, v in r.get('over', {}).items()) or 'nothing to press'}); taps elsewhere {r.get('elseOk', 0)} of {r.get('else_', 0)}, late taps {r.get('lateOk', 0)} of {r.get('late', 0)}" + "".join(f"\n   {b}" for b in r["bad"][:8]))
sys.exit(1 if fails else 0)
