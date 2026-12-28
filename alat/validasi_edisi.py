#!/usr/bin/env python3
"""Validator acuan untuk edisi CABook (format cabook.edition/1).

Pakai:  python validasi_edisi.py <folder edisi atau folder induk> [...]
Butuh:  pip install jsonschema
Keluar dengan kode 1 bila ada kesalahan. Validator Rust di edition-format harus menolak
hal yang sama; skrip ini adalah pembanding, bukan penggantinya.
"""
import json, re, sys
from pathlib import Path
from jsonschema import Draft202012Validator

SK = Path(__file__).resolve().parent.parent / "skema"
SCH = {p.name.split(".")[0]: Draft202012Validator(json.loads(p.read_text(encoding="utf-8"))) for p in SK.glob("*.schema.json")}
ORDER = ["day", "week", "month", "quarter", "year", "season", "book"]
TOK = re.compile(r"\s*(?:(\d+(?:\.\d+)?)|([a-z][a-z0-9_]*)|(>=|<=|==|!=|[-+*/(),<>]))")
FN = {"if": (3, 3), "min": (2, 9), "max": (2, 9), "round": (1, 1)}

def parse_expr(s):
    """Tata bahasa: or > and > banding > tambah > kali > negatif > atom. Mengembalikan (ast, nama variabel)."""
    toks, i = [], 0
    while i < len(s):
        if s[i:].strip() == "": break
        m = TOK.match(s, i)
        if not m: raise ValueError(f"karakter tidak dikenal di posisi {i}: {s!r}")
        toks.append(("n", m[1]) if m[1] else ("id", m[2]) if m[2] else ("op", m[3])); i = m.end()
    pos, names = 0, set()
    def peek(): return toks[pos] if pos < len(toks) else (None, None)
    def nxt():
        nonlocal pos; t = peek(); pos += 1; return t
    def need(v):
        if nxt()[1] != v: raise ValueError(f"diharapkan {v!r} di {s!r}")
    def left(sub, ops):
        def f():
            a = sub()
            while peek()[1] in ops and peek()[0] in ("op", "id"): o = nxt()[1]; a = (o, a, sub())
            return a
        return f
    def atom():
        k, v = nxt()
        if k == "n": return ("num", v)
        if v == "(": a = ore(); need(")"); return a
        if v == "-": return ("neg", atom())
        if k == "id" and v not in ("and", "or"):
            if peek()[1] == "(":
                if v not in FN: raise ValueError(f"fungsi tidak dikenal: {v}")
                nxt(); args = [ore()]
                while peek()[1] == ",": nxt(); args.append(ore())
                need(")"); lo, hi = FN[v]
                if not lo <= len(args) <= hi: raise ValueError(f"jumlah argumen {v} salah")
                return ("call", v, args)
            names.add(v); return ("var", v)
        raise ValueError(f"rumus tidak lengkap: {s!r}")
    mul = left(atom, ("*", "/")); add = left(mul, ("+", "-")); cmp_ = left(add, (">", "<", ">=", "<=", "==", "!=")); ande = left(cmp_, ("and",)); ore = left(ande, ("or",))
    a = ore()
    if pos != len(toks): raise ValueError(f"sisa teks di rumus {s!r}")
    return a, names

def load(d):
    J = lambda p: json.loads(p.read_text(encoding="utf-8"))
    d = Path(d)
    return dict(dir=d, edition=J(d / "edition.json"), lists=J(d / "lists.json"), sample=J(d / "sample.json"),
                pages={p.stem: J(p) for p in sorted((d / "pages").glob("*.json"))},
                content={p.stem: J(p) for p in sorted((d / "content").glob("*.json"))} if (d / "content").is_dir() else {})

def check(E):
    err = []
    def bad(where, msg): err.append(f"{where}: {msg}")
    def sch(name, obj, where):
        for e in SCH[name].iter_errors(obj):
            deep = min(e.context, key=lambda c: -len(c.absolute_path)) if e.context else e
            bad(where, "skema: /" + "/".join(map(str, deep.absolute_path)) + " " + deep.message[:200])
    ed, pages, lists, content = E["edition"], E["pages"], E["lists"]["lists"], E["content"]
    sch("edition", ed, "edition.json"); sch("lists", E["lists"], "lists.json"); sch("sample", E["sample"], "sample.json")
    for k, p in pages.items(): sch("page", p, f"pages/{k}.json")
    for k, c in content.items(): sch("content", c, f"content/{k}.json")
    if err: return err
    hij = ed["calendar"]["system"] == "hijri"
    allowed = {"book", "season", "day"} if hij else {"book", "year", "quarter", "month", "week", "day"}
    if ed["calendar"]["to"] - ed["calendar"]["from"] + 1 != 10: bad("edition.json", "rentang harus tepat 10 tahun")
    roles = {r["key"] for r in ed["people"]["roles"]}
    listed = [p for s in ed["sections"] for p in s["pages"]]
    if len(listed) != len(set(listed)): bad("edition.json", "halaman muncul dua kali di sections")
    for x in set(listed) ^ set(pages): bad("edition.json", f"halaman {x} tidak cocok antara sections dan pages/")
    for x in set(ed["contents"]) ^ set(content): bad("edition.json", f"konten {x} tidak cocok")
    for lk, l in lists.items():
        ks = [i["key"] for i in l["items"]]
        if len(ks) != len(set(ks)): bad("lists.json", f"kunci ganda di {lk}")
    B = {}
    for k, p in pages.items():
        w = f"pages/{k}.json"
        if p["key"] != k: bad(w, "key tidak sama dengan nama file")
        if p["period"] not in allowed: bad(w, f"period {p['period']} tidak dipakai kalender ini")
        ids = [b["id"] for b in p["blocks"]]
        if len(ids) != len(set(ids)): bad(w, "id blok ganda")
        for b in p["blocks"]: B[f"{k}.{b['id']}"] = (b, p)
    def fields_of(ref):
        b, _ = B[ref]
        if b.get("view_of"): return fields_of(b["view_of"])
        out = {}
        if b["type"] in ("fields", "schedule"): out = {f["key"]: f for f in b["fields"]}
        elif b["type"] == "table": out = {f["key"]: f for f in b["columns"]}
        elif b["type"] == "grid":
            for ax in (b["rows"], b["cols"]):
                if ax["from"] == "fields": out.update({f["key"]: f for f in ax["fields"]})
            if "cell" in b: out[b["cell"]["key"]] = b["cell"]
        elif b["type"] == "calculator": out = {f["key"]: f for f in b["inputs"]}
        return out
    def src(w, s, row=None, per_person=False):
        if s["op"] == "expr":
            try: _, names = parse_expr(s["expr"])
            except ValueError as e: return bad(w, str(e))
            if names != set(s["vars"]): bad(w, f"variabel rumus {names} tidak sama dengan vars {set(s['vars'])}")
            for v in s["vars"].values(): src(w, v, row, per_person)
            return
        if s["op"] == "row":
            if row is None or s["field"] not in row: bad(w, f"row.{s['field']} tidak ada")
            return
        if s["block"] not in B: return bad(w, f"blok {s['block']} tidak ada")
        b, p = B[s["block"]]
        if s["op"] == "calc":
            if b["type"] != "calculator" or s["output"] not in {o["key"] for o in b["outputs"]}: bad(w, f"calc {s['block']}.{s['output']} tidak ada")
            return
        if b.get("view_of"): bad(w, "sumber tidak boleh menunjuk view_of")
        fs = fields_of(s["block"])
        f = s.get("field", "v" if "v" in fs else None)
        if s["op"] in ("sum", "avg", "min", "max", "last") and (f not in fs or (s["op"] != "last" and fs[f]["type"] not in ("number", "money", "percent", "rating"))): bad(w, f"field {f} pada {s['block']} tidak bisa di-{s['op']}")
        if s["op"] in ("count", "points", "streak") and f not in fs: bad(w, f"field {f} tidak ada di {s['block']}")
        if s["window"] != "period" and s["window"] not in allowed: bad(w, f"window {s['window']} tidak dipakai kalender ini")
        if s["window"] != "period" and ORDER.index(s["window"]) < ORDER.index(p["period"]): bad(w, f"window {s['window']} lebih kecil dari period blok")
        it = s.get("item")
        if it not in (None, "*", "$row"):
            ls = [ax["list"] for ax in (b.get("rows", {}), b.get("cols", {})) if ax.get("from") == "list"]
            if not any(it in {i["key"] for i in lists[l]["items"]} for l in ls if l in lists): bad(w, f"item {it} tidak ada di {s['block']}")
        if s.get("person") == "current" and not per_person: bad(w, "person=current hanya untuk blok per_person")
        for c in s.get("where", []):
            if c["field"] not in fs: bad(w, f"where.{c['field']} tidak ada di {s['block']}")
            elif isinstance(c["eq"], str) and not c["eq"].startswith("$") and fs[c["field"]]["type"] == "choice" and "options" in fs[c["field"]] and c["eq"] not in {o["key"] for o in fs[c["field"]]["options"]}: bad(w, f"where {c['field']}={c['eq']} bukan pilihan")
    def fld(w, f, sib):
        ty = f["type"]
        if ty in ("choice", "multi") and ("options" in f) == ("options_from" in f): bad(w, f"{f['key']}: pilih salah satu options atau options_from")
        if "options_from" in f and f["options_from"] not in lists: bad(w, f"daftar {f['options_from']} tidak ada")
        if (ty == "ref") != ("ref" in f): bad(w, f"{f['key']}: ref tidak lengkap")
        if ty == "ref" and (f["ref"] not in B or B[f["ref"]][0]["type"] != "table" or f.get("ref_label") not in fields_of(f["ref"])): bad(w, f"{f['key']}: tujuan ref salah")
        if "computed" in f: src(w + "." + f["key"], f["computed"], sib)
        if "show_if" in f and f["show_if"]["field"] not in sib: bad(w, "show_if menunjuk field yang tidak ada")
        if ty in ("rating",) and not ("min" in f and "max" in f): bad(w, f"{f['key']}: rating butuh min dan max")
        for r in f.get("roles", []):
            if r not in roles: bad(w, f"peran {r} tidak ada")
    for ref, (b, p) in B.items():
        w = ref; pp = b.get("per_person", False)
        if pp and not ed["people"]["enabled"]: bad(w, "per_person butuh people.enabled")
        for r in b.get("person_roles", []):
            if r not in roles: bad(w, f"peran {r} tidak ada")
        if b.get("sensitive") and b.get("ai") != "none": bad(w, "blok sensitive wajib ai=none")
        fs = fields_of(ref) if not (b.get("view_of") and b["view_of"] not in B) else {}
        if not b.get("view_of"):
            for f in fs.values(): fld(w, f, fs)
        if b["type"] == "grid":
            if b.get("view_of"):
                if b["view_of"] not in B or B[b["view_of"]][0]["type"] != "grid" or B[b["view_of"]][0].get("view_of"): bad(w, "view_of harus menunjuk grid asli")
            else:
                kinds = [b["rows"]["from"], b["cols"]["from"]]
                if kinds[0] == kinds[1]: bad(w, "rows dan cols sama")
                if ("fields" in kinds) == ("cell" in b): bad(w, "pakai cell bila tidak ada sumbu fields, dan sebaliknya")
                if pp and "people" in kinds: bad(w, "per_person tidak dipakai bersama sumbu people")
            for ax in (b.get("rows", {}), b.get("cols", {})):
                if ax.get("from") == "list" and ax["list"] not in lists: bad(w, f"daftar {ax['list']} tidak ada")
                if ax.get("from") == "days" and p["period"] in ("day", "book", "year", "quarter"): bad(w, "sumbu days hanya untuk week, month, season")
                if ax.get("from") == "people" and not ed["people"]["enabled"]: bad(w, "sumbu people butuh people.enabled")
        if b["type"] == "table":
            for x in b.get("totals", []):
                if x["column"] not in fs: bad(w, f"total {x['column']} tidak ada")
        if b["type"] == "goal": src(w, b["target"], None, pp); src(w, b["progress"], None, pp)
        if b["type"] == "summary":
            for x in b["tiles"]: src(w, x["source"], None, pp)
        if b["type"] == "chart":
            for x in b["series"]: src(w, x["source"], None, pp)
            if b["x"] == "record_date" and "date_field" not in b: bad(w, "record_date butuh date_field")
        if b["type"] == "calendar":
            for m in b["marks"]:
                if m["block"] not in B: bad(w, f"blok {m['block']} tidak ada"); continue
                for k in ("date_field", "title_field", "repeat_field"):
                    if k in m and m[k] not in fields_of(m["block"]): bad(w, f"{k} {m[k]} tidak ada")
        if b["type"] == "reading" and b["content"] not in content: bad(w, f"konten {b['content']} tidak ada")
        if b["type"] == "calculator":
            for o in b["outputs"]:
                try: _, n = parse_expr(o["formula"])
                except ValueError as e: bad(w, str(e)); continue
                for v in n - {f["key"] for f in b["inputs"]}: bad(w, f"variabel {v} tidak ada di inputs")
    for k, c in content.items():
        days = [i["day"] for i in c["items"] if "day" in i]
        if len(days) != len(set(days)): bad(f"content/{k}", "hari ganda")
        for i in c["items"]:
            if i["status"] == "approved" and not (i["reviewed_by"] and i["reviewed_at"]): bad(f"content/{k}/{i['key']}", "approved tanpa nama dan tanggal peninjau")
    ppl = {x["key"] for x in E["sample"]["people"]}
    for n, e in enumerate(E["sample"]["entries"]):
        if e["block"] not in B or e["field"] not in fields_of(e["block"]): bad(f"sample.entries[{n}]", "blok atau field tidak ada")
        elif e["person"] and e["person"] not in ppl: bad(f"sample.entries[{n}]", "orang tidak ada")
        elif "computed" in fields_of(e["block"])[e["field"]]: bad(f"sample.entries[{n}]", "field computed tidak boleh diisi")
    for n, r in enumerate(E["sample"]["records"]):
        if r["block"] not in B: bad(f"sample.records[{n}]", "blok tidak ada"); continue
        fs = fields_of(r["block"])
        for v in set(r["values"]) - set(fs): bad(f"sample.records[{n}]", f"kolom {v} tidak ada")
        for f in fs.values():
            if f.get("required") and f["key"] not in r["values"]: bad(f"sample.records[{n}]", f"kolom wajib {f['key']} kosong")
    return err

def main(argv):
    dirs = []
    for a in argv or [str(SK.parent / "edisi")]:
        p = Path(a); dirs += [p] if (p / "edition.json").exists() else sorted(x.parent for x in p.glob("*/edition.json"))
    if not dirs: print("Tidak ada edisi ditemukan"); return 1
    total = 0
    for d in dirs:
        E = load(d); e = check(E); total += len(e)
        nb = sum(len(p["blocks"]) for p in E["pages"].values())
        print(f"{'LULUS' if not e else 'GAGAL'}  {d.name}: {len(E['pages'])} halaman, {nb} blok, {len(E['lists']['lists'])} daftar")
        for x in e: print("   -", x)
    return 1 if total else 0

if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
