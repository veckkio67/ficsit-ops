#!/usr/bin/env python3
"""Genere tests/expected.json depuis le moteur Python d'origine.

Outil de developpement uniquement : sert de reference pour verifier que le
portage Rust produit exactement les memes chiffres.
"""
import json
import os
import sys
from pathlib import Path

# Dossier contenant le moteur Python de reference (satisfactorie.py).
# Par defaut : deux niveaux au-dessus de ce script ; surchargeable par
# la variable d'environnement SATISFACTORIE_DIR.
REFERENCE_DIR = os.environ.get("SATISFACTORIE_DIR") or str(
    Path(__file__).resolve().parents[2]
)
sys.path.insert(0, REFERENCE_DIR)
import satisfactorie as S  # noqa: E402

CASES = [(out, 7.5) for out in S.BYOUT]
CASES += [
    ("motor", 1.0),
    ("motor", 30.0),
    ("screw", 240.0),
    ("ironPlate", 20.0),
    ("HMF", 1.0),
    ("supercomputer", 3.75),
    ("plastic", 20.0),
    ("aluminumIngot", 60.0),
    ("magneticFieldGenerator", 1.0),
    ("adaptiveControlUnit", 2.5),
]

out = []
for item, rate in CASES:
    g = S.build_graph(item, rate)
    t99 = S.totals(g, 99)
    t4 = S.totals(g, 4)
    nodes = {}
    for k, n in g["nodes"].items():
        nodes[k] = {
            "raw": n["raw"],
            "ext": bool(n.get("ext")),
            "d": n["d"],
            "rate": n.get("rate"),
            "count": n.get("count"),
            "machine": n["rec"]["m"] if n["rec"] else None,
        }
    out.append({
        "out": item, "rate": rate,
        "nodes": nodes,
        "edges": [{"src": e["src"], "dst": e["dst"], "rate": e["rate"]}
                  for e in g["edges"]],
        "raw": g["raw"], "byp": g["byp"], "ext": g["ext"], "need": g["need"],
        "totals99": {
            "machines": t99["machines"], "rawMachines": t99["raw_machines"],
            "power": t99["power"], "locked": t99["locked"],
            "nMach": t99["n_mach"],
        },
        "totals4": {
            "machines": t4["machines"], "rawMachines": t4["raw_machines"],
            "power": t4["power"], "locked": t4["locked"],
            "nMach": t4["n_mach"],
        },
    })

with open("tests/expected.json", "w", encoding="utf-8") as f:
    json.dump(out, f, ensure_ascii=False, indent=1)
print(f"{len(out)} cas ecrits dans tests/expected.json")
