#!/usr/bin/env nix
#!nix shell nixpkgs#python3 --command python3
"""Does every page open without a script error, and does a page that rolls stop at its end? open-test.py OUT [part of a name]

Opens every page. A page passes when no script failed on the way and no picture is missing, when the tools and (on lists) the way back are there, and when the
first page rolls exactly as far as its last title: with the light where it is, and with the light on the first and on the last video.
"""
import json, pathlib, subprocess, sys, time
out = pathlib.Path(sys.argv[1]).resolve(); part = sys.argv[2] if len(sys.argv) > 2 else ""; session = f"open-{time.time_ns()}"
def browse(*a): return subprocess.run(["agent-browser", "--session", session, "--allow-file-access", *a], capture_output=True, text=True, timeout=90).stdout
ASK = """(()=>{const o={tools:document.querySelectorAll('.tool').length,back:!!document.querySelector('[data-hit=back]'),size:document.querySelector('.view').children.length,bad:window.failed||[],lost:[...document.images].filter(i=>i.complete&&!i.naturalWidth).length};if(window.first&&first.S){const s=document.querySelector('.scroll');o.ends=[];document.querySelector('.page').classList.add('still');for(const i of [first.S.lit,0,first.stands.length-1]){first.look(i,first.stands[i].below.side);s.scrollTop=0;s.dispatchEvent(new Event('scroll'));s.scrollTop=99999;s.dispatchEvent(new Event('scroll'));o.ends.push(Math.round(s.scrollTop+s.clientHeight-Math.max(first.S.length,s.clientHeight)))}}return JSON.stringify(o)})()"""
names = sorted(p.parent.name for p in out.glob("*/page.html") if part in p.parent.name); fails = 0; ends = 0
for name in names:
    page = out / name / "page.html"; w, h = name.split("-")[-1].split("x"); probe = out / name / ".probe.html"
    probe.write_text(page.read_text().replace("<body>", "<body><script>window.failed=[];addEventListener('error',e=>failed.push(e.message));addEventListener('unhandledrejection',e=>failed.push(String(e.reason)))</script>", 1))
    browse("open", f"file://{probe}"); browse("set", "viewport", w, h, "1"); time.sleep(.25); got = browse("eval", ASK).strip(); probe.unlink()
    try: r = json.loads(json.loads(got))
    except Exception: r = {"bad": [f"no answer: {got[:80]}"], "tools": 0, "size": 0}
    wrong = list(r["bad"]); watching = name.startswith("watch")
    if not r["size"]: wrong.append("empty")
    if r.get("lost"): wrong.append(f"{r['lost']} pictures missing")
    if not watching and r["tools"] != (0 if name.startswith("library") else 4): # a damaged library leaves nothing else to do
         wrong.append(f"{r['tools']} tools")
    if name.split("-")[0] in ("new", "history", "search", "channel", "settings", "import") and not r["back"]: wrong.append("no way back")
    for e in r.get("ends", []): ends += 1; wrong += [f"rolls {e} px past its end"] if abs(e) > 1 else []
    if wrong: fails += 1; print(f"{name}: {'; '.join(wrong)}")
browse("close"); print(f"{len(names)} pages opened, {fails} with a fault, {ends} ends measured"); sys.exit(1 if fails else 0)
