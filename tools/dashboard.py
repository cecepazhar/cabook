"""Writes docs/dashboard.html from PROGRESS.md, git and the gate log, every 10 seconds.

Run:  python tools/dashboard.py          (loop, stop with Ctrl+C)
      python tools/dashboard.py --once
"""
import html, re, shutil, subprocess, sys, time
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "dashboard.html"
STATES = ["DONE", "DOING", "UNVERIFIED", "BLOCKED", "TODO"]
e = html.escape


def git(*args):
    r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return r.stdout.strip()


def phases():
    out = []
    for line in (ROOT / "PROGRESS.md").read_text(encoding="utf-8").splitlines():
        if line.startswith("## Fase"):
            out.append((line[3:], []))
        elif out and re.match(r"\| \d+\.\d+ \|", line):
            out[-1][1].append([c.strip() for c in line.strip("|").split("|")][:4])
    return out


def gate():
    logs = sorted(ROOT.glob("docs/bukti/*/*ci*.log"), key=lambda p: p.stat().st_mtime)
    if not logs:
        return "Belum ada log gerbang", []
    log = logs[-1]
    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
    steps = [l for l in lines if l.startswith((">>>", "FAILED", "ALL STEPS"))]
    if any(l.startswith("ALL STEPS") for l in steps):
        state = "LULUS"
    elif any(l.startswith("FAILED") for l in steps):
        state = "GAGAL"
    elif time.time() - log.stat().st_mtime < 300:
        state = "BERJALAN"
    else:
        state = "BERHENTI tanpa hasil"
    when = datetime.fromtimestamp(log.stat().st_mtime).strftime("%H:%M:%S")
    return f"{state} &middot; log terakhir berubah {when}", steps


def render():
    data = phases()
    tasks = [t for _, ts in data for t in ts]
    count = {s: sum(t[1] == s for t in tasks) for s in STATES}
    pct = round(100 * count["DONE"] / len(tasks)) if tasks else 0
    state, steps = gate()
    cards = "".join(f'<div class="card {s}"><b>{count[s]}</b><span>{s}</span></div>' for s in STATES)
    body = []
    for name, ts in data:
        d = sum(t[1] == "DONE" for t in ts)
        active = any(t[1] in ("DOING", "BLOCKED") for t in ts)
        rows = "".join(
            f'<tr><td>{e(t[0])}</td><td><span class="tag {e(t[1])}">{e(t[1])}</span></td><td>{e(t[2])}</td><td class="muted">{e(t[3])}</td></tr>'
            for t in ts)
        body.append(
            f'<details data-k="{e(name)}"{" open" if active else ""}><summary><span>{e(name)}</span>'
            f'<progress max="{len(ts) or 1}" value="{d}"></progress><em>{d}/{len(ts)}</em></summary><table>{rows}</table></details>')
    free = shutil.disk_usage(ROOT).free // 2**30
    dirty = len([l for l in git("status", "--porcelain").splitlines() if l])
    ahead = git("rev-list", "--count", "origin/main..main") or "?"
    page = f"""<!doctype html><html lang="id"><head><meta charset="utf-8"><meta http-equiv="refresh" content="10">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>CABook: progres</title><style>
body{{margin:0;font:14px/1.5 Segoe UI,system-ui,sans-serif;background:#09090b;color:#e4e4e7;padding:24px;max-width:1000px;margin:auto}}
h1{{margin:0;color:#14b8a6}} h2{{font-size:15px;margin:24px 0 8px}} .muted{{color:#a1a1aa}}
.cards{{display:flex;gap:8px;flex-wrap:wrap}} .card{{background:#18181b;border-radius:8px;padding:10px 18px}} .card b{{display:block;font-size:24px}} .card span{{font-size:11px;color:#a1a1aa}}
progress{{width:100%;height:10px;accent-color:#14b8a6}} details{{background:#18181b;border-radius:8px;padding:8px 14px;margin:6px 0}}
summary{{cursor:pointer;display:grid;grid-template-columns:1fr 200px 50px;gap:12px;align-items:center}} em{{font-style:normal;text-align:right}}
table{{width:100%;border-collapse:collapse;margin-top:8px}} td{{border-top:1px solid #27272a;padding:4px 8px;vertical-align:top}}
.tag{{font-size:11px;border-radius:4px;padding:1px 6px;background:#27272a}} .DONE{{color:#2dd4bf}} .DOING{{color:#fbbf24}} .BLOCKED{{color:#f87171}}
pre{{background:#18181b;border-radius:8px;padding:12px;overflow:auto;white-space:pre-wrap}}</style></head><body>
<h1>CABook 1.0</h1><div class="muted">Diperbarui {datetime.now():%d-%m-%Y %H:%M:%S} &middot; halaman menyegarkan diri tiap 10 detik</div>
<h2>Tugas selesai: {count["DONE"]} dari {len(tasks)} ({pct}%)</h2><progress max="100" value="{pct}"></progress>
<div class="cards">{cards}</div>
<p class="muted">Persentase ini jumlah tugas, bukan perkiraan waktu atau bobot kerja. Status tugas diisi agent di PROGRESS.md; log gerbang, git, dan disk dibaca langsung.</p>
<h2>Gerbang: {state}</h2><pre>{e(chr(10).join(steps)) or "-"}</pre>
<h2>Fase</h2>{"".join(body)}
<h2>Git dan disk</h2><p>Commit belum di-push: {e(ahead)} &middot; berkas berubah: {dirty} &middot; disk kosong: {free} GB</p>
<pre>{e(git("log", "--format=%h  %ad  %s", "--date=format:%d-%m %H:%M", "-8"))}</pre>
<script>
for (const d of document.querySelectorAll('details')) {{
  const k = 'open:' + d.dataset.k, v = sessionStorage.getItem(k);
  if (v !== null) d.open = v === '1';
  d.addEventListener('toggle', () => sessionStorage.setItem(k, d.open ? '1' : '0'));
}}
</script></body></html>"""
    OUT.write_text(page, encoding="utf-8")


if __name__ == "__main__":
    while True:
        try:
            render()
        except Exception as err:  # keep the loop alive while files are being rewritten
            print("render failed:", err, flush=True)
        if "--once" in sys.argv:
            break
        time.sleep(10)
