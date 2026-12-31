#!/usr/bin/env python3
"""Private TaxCraft visitor dashboard. Runs on this computer only: http://127.0.0.1:8791

Reads the anonymous totals through the signed-in Cloudflare tool (wrangler), so nothing about them is public.
"""
import datetime as dt, glob, html, json, os, subprocess, sys, time, webbrowser
from http.server import BaseHTTPRequestHandler, HTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
PORT = 8791
SQL = ("SELECT 'count' AS kind, day AS k, name, n FROM counts WHERE day >= date('now', '-62 days') "
       "UNION ALL SELECT 'active', CAST(minute AS TEXT), '', n FROM active "
       "WHERE minute >= CAST(strftime('%s','now') AS INTEGER) / 60 - 2")
cache = {"at": 0.0, "rows": []}


def wrangler():
    found = glob.glob(os.path.expanduser("~/.npm/_npx/*/node_modules/wrangler/bin/wrangler.js"))
    return ["node", max(found, key=os.path.getmtime)] if found else ["npx", "wrangler"]


def rows():
    if time.time() - cache["at"] > 25:
        out = subprocess.run([*wrangler(), "d1", "execute", "taxcraft-stats", "--remote", "--json", "--command", SQL],
                             cwd=HERE, capture_output=True, text=True, timeout=60)
        if out.returncode:
            raise RuntimeError((out.stderr or out.stdout).strip()[-600:])
        cache.update(at=time.time(), rows=json.loads(out.stdout[out.stdout.index("["):])[0]["results"])
    return cache["rows"]


def summary(data, today, minute):
    counts = {(r["k"], r["name"]): r["n"] for r in data if r["kind"] == "count"}
    active = {int(r["k"]): r["n"] for r in data if r["kind"] == "active"}
    total = lambda name, since: sum(n for (d, k), n in counts.items() if k == name and d >= since.isoformat())
    month, monday = today.replace(day=1), today - dt.timedelta(days=today.weekday())
    countries = {}
    for (d, k), n in counts.items():
        if k.startswith("country:") and d >= month.isoformat():
            countries[k[8:]] = countries.get(k[8:], 0) + n
    days = [today - dt.timedelta(days=29 - i) for i in range(30)]
    return {
        # Every open, visible page reports once a minute, so the last full minute is who is there now
        "tiles": [("Active now", active.get(minute - 1, 0)), ("Visitors today", total("day", today)),
                  ("This week", total("week", monday)), ("This month", total("month", month))],
        "use": [("App opened this month", total("open", month)), ("Slips read this month", total("slip", month)),
                ("PDFs exported this month", total("pdf", month))],
        "days": [(d, counts.get((d.isoformat(), "day"), 0)) for d in days],
        "countries": sorted(countries.items(), key=lambda c: -c[1])[:12],
    }


def page(s):
    top = max([n for _, n in s["days"]] + [4])
    top += -top % 4
    bars = "".join(
        f'<div class="col" tabindex="0" data-tip="{d:%a %b} {d.day}: {n} visitor{"" if n == 1 else "s"}">'
        f'<i style="height:{n / top * 100:.2f}%"></i></div>' for d, n in s["days"])
    grid = "".join(f'<span style="bottom:{q * 25}%">{top * q // 4}</span>' for q in range(5))
    dates = "".join(f"<span>{s['days'][i][0]:%b} {s['days'][i][0].day}</span>" for i in (0, 10, 20, 29))
    tiles = "".join(f"<div class=tile><p>{k}</p><b>{v:,}</b></div>" for k, v in s["tiles"])
    table = lambda items: "".join(f"<tr><td>{html.escape(str(k))}<td>{v:,}" for k, v in items)
    return f"""<!doctype html><meta charset=utf-8><title>TaxCraft visitors</title><meta http-equiv=refresh content=30>
<meta name=viewport content="width=device-width"><style>
:root{{color-scheme:dark}}body{{margin:0;background:#0b0b0b;color:#efefef;font:15px system-ui,sans-serif}}
main{{max-width:960px;margin:auto;padding:28px 20px}}h1{{font-size:22px;margin:0 0 18px}}h2{{font-size:15px;margin:0 0 14px}}
.row{{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:12px;margin-bottom:12px}}
.tile,.card{{background:#191919;border-radius:10px;padding:16px 18px}}.tile p{{margin:0 0 4px;color:#9c9c9c}}.tile b{{font-size:32px;font-weight:600}}
.card{{margin-bottom:12px}}.plot{{position:relative;height:200px;margin-left:34px}}
.grid span{{position:absolute;left:-34px;right:0;border-bottom:1px solid #303030;color:#9c9c9c;font-size:12px;line-height:1.2;padding-left:2px}}
.bars{{position:absolute;inset:0;display:flex;gap:2px}}.col{{flex:1;display:flex;align-items:flex-end;justify-content:center;outline:0}}
.col i{{width:100%;max-width:24px;background:#338ced;border-radius:4px 4px 0 0}}.col:hover,.col:focus{{background:#ffffff12}}
.dates{{display:flex;justify-content:space-between;margin:6px 0 0 34px;color:#9c9c9c;font-size:12px}}
#tip{{position:fixed;pointer-events:none;background:#303030;padding:6px 10px;border-radius:6px;font-size:13px;display:none}}
table{{width:100%;border-collapse:collapse}}td{{padding:6px 0;border-top:1px solid #303030}}td+td{{text-align:right;font-variant-numeric:tabular-nums}}
summary{{color:#9c9c9c;cursor:pointer;margin-top:12px}}small{{color:#9c9c9c}}</style><main><h1>TaxCraft visitors</h1>
<div class=row>{tiles}</div><div class=card><h2>Visitors per day, last 30 days</h2><div class=plot><div class=grid>{grid}</div>
<div class=bars>{bars}</div></div><div class=dates>{dates}</div><details><summary>Show as a table</summary><table>{table([(f"{d:%b} {d.day}", n) for d, n in reversed(s["days"])])}</table></details></div>
<div class=row><div class=card><h2>What people used</h2><table>{table(s["use"])}</table></div>
<div class=card><h2>Visitors by country this month</h2><table>{table(s["countries"]) or "<tr><td>No visitors yet"}</table></div></div>
<small>Days are in UTC. Refreshes every 30 seconds. People who block tracking aren't counted.</small></main><div id=tip></div><script>
const t=document.getElementById('tip');for(const c of document.querySelectorAll('.col')){{const show=()=>{{const r=c.getBoundingClientRect();t.textContent=c.dataset.tip;t.style.display='block';
t.style.left=Math.min(Math.max(8,r.left+r.width/2-t.offsetWidth/2),innerWidth-t.offsetWidth-8)+'px';t.style.top=r.top-34+'px'}};c.onmouseenter=c.onfocus=show;c.onmouseleave=c.onblur=()=>t.style.display='none'}}</script>"""


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        # Refuse other names for this address, so a website can't read the page through the browser
        if self.headers.get("Host") not in (f"127.0.0.1:{PORT}", f"localhost:{PORT}") or self.path != "/":
            return self.send_error(404)
        now = dt.datetime.now(dt.timezone.utc)
        try:
            body, code = page(summary(rows(), now.date(), int(now.timestamp()) // 60)), 200
        except Exception as e:
            body, code = f"<meta http-equiv=refresh content=30><h1>Couldn't read the counts</h1><pre>{html.escape(str(e))}</pre>", 502
        self.send_response(code)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(body.encode())

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    try:
        server = HTTPServer(("127.0.0.1", PORT), Handler)
    except OSError:
        server = None  # already running: just open it
    if "--no-open" not in sys.argv:
        webbrowser.open(f"http://127.0.0.1:{PORT}/")
    if server:
        server.serve_forever()
