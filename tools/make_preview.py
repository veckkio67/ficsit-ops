#!/usr/bin/env python3
"""Genere tools/preview/preview.html : l'interface reelle, mais alimentee par
des reponses JSON exportees par le backend Rust (aucun calcul JS en jeu).

Usage : py -I tools/make_preview.py [vue] [produit]
  vue     : solve | route | db   (defaut : solve)
  produit : motor | HMF | plastic | fuel  (defaut : motor)
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PREVIEW = ROOT / "tools" / "preview"

view = sys.argv[1] if len(sys.argv) > 1 else "solve"
target = sys.argv[2] if len(sys.argv) > 2 else "motor"

catalog = json.loads((PREVIEW / "catalog.json").read_text(encoding="utf-8"))
solves = {}
for f in sorted(PREVIEW.glob("solve-*.json")):
    out = f.stem[len("solve-"):]
    solves[out] = json.loads(f.read_text(encoding="utf-8"))

if target in solves:
    catalog["defaultTarget"] = target
    catalog["defaultRate"] = solves[target]["rate"]

html = (ROOT / "dist" / "index.html").read_text(encoding="utf-8")

stub = f"""<script>
/* Aperçu hors Tauri : le backend est remplace par des reponses Rust exportees. */
const PREVIEW_CAT = {json.dumps(catalog, ensure_ascii=False)};
const PREVIEW_SOLVE = {json.dumps(solves, ensure_ascii=False)};
window.__TAURI__ = {{ core: {{ invoke: async (cmd, args) => {{
  if (cmd === 'get_catalog') return PREVIEW_CAT;
  if (cmd === 'plan_summary') {{
    const p = PREVIEW_CAT.plans.find(x => x.out === args.out);
    return p ? p.summary : {{ nMach: 0, power: 0, rawCount: 0 }};
  }}
  if (cmd === 'solve') return PREVIEW_SOLVE[args.out] || Object.values(PREVIEW_SOLVE)[0];
  if (cmd === 'server_auto') return {{ connected: false, entries: [] }};
  if (cmd === 'list_saves') return [];
  throw new Error('commande inconnue : ' + cmd);
}} }} }};
</script>
"""

marker = "<script>\n/* ============================================================"
if marker not in html:
    raise SystemExit("marqueur du script principal introuvable")
html = html.replace(marker, stub + marker, 1)
html = html.replace("render(state.current);\n    switchTab('route');",
                    f"render(state.current);\n    switchTab('{view}');", 1)

out = PREVIEW / "preview.html"
out.write_text(html, encoding="utf-8")
print(f"ecrit {out}")
