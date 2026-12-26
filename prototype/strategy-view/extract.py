"""Build a compact map + replay bundle for the 3D prototype (reads repo data only)."""
import json, re, sys
from pathlib import Path
repo = Path(__file__).resolve().parents[2]
out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent / "data.json"
svg = (repo / "assets/map/reconstructed.svg").read_text()
pos = {i: (float(x), float(y)) for i, x, y in re.findall(r'<use href="#cell" id="([^"]+)" x="([-\d.]+)" y="([-\d.]+)"', svg)}
T = {"clear":0,"desert":1,"rough":2,"rock_gravel":3,"delta":4,"salt_marsh":5,"sea":6,"coast":7,"mountain":8,"swamp":9,"heavy_vegetation":10}
hexes, names, feats = [], [], []
for line in open(repo / "data/semantic/hexes.jsonl"):
    h = json.loads(line)
    if h["id"] not in pos: continue
    x, y = pos[h["id"]]
    hexes.append([h["id"], round(x/100, 3), round(y/100, 3), T[h["terrain"]]])
    if h["name"]: names.append([h["id"], h["name"]])
    for f in h["features"]:
        k = f if isinstance(f, str) else f.get("kind")
        feats.append([h["id"], k])
seen = {n[1] for n in names}
for line in open(repo / "data/features/points.jsonl"):
    p = json.loads(line)
    feats.append([p["hex"], p["kind"]])
    if p.get("name") and p["kind"] in ("village_bir", "oasis", "port") and p["name"] not in seen:
        names.append([p["hex"], p["name"], "minor"]); seen.add(p["name"])
routes = []
for line in open(repo / "data/features/routes.jsonl"):
    r = json.loads(line)
    if r["kind"] in ("road", "railroad") and r.get("to") in pos and r["hex"] in pos:
        routes.append([r["hex"], r["to"], r["kind"]])
replay = json.loads((repo / "review/turn.json").read_text())
out.write_text(json.dumps({"terrains": list(T), "hexes": hexes, "names": names, "features": feats, "routes": routes, "replay": replay}, separators=(",", ":")))
print(len(hexes), len(names), len(feats), len(routes), out.stat().st_size)
