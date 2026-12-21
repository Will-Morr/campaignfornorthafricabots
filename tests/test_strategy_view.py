"""Checks for the strategy view prototype's data extraction."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VIEW = ROOT / "prototype" / "strategy-view"


class StrategyViewData(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "data.json"
            subprocess.run([sys.executable, str(VIEW / "extract.py"), str(out)], check=True, capture_output=True)
            cls.data = json.loads(out.read_text())

    def test_every_hex_is_placed_once(self):
        ids = [h[0] for h in self.data["hexes"]]
        records = sum(1 for _ in open(ROOT / "data/semantic/hexes.jsonl"))
        self.assertEqual(len(ids), records)
        self.assertEqual(len(ids), len(set(ids)))

    def test_replay_hexes_exist(self):
        ids = {h[0] for h in self.data["hexes"]}
        for run in self.data["replay"]["runs"]:
            for f in run["frames"] + run["continuation"]:
                for side in ("axis", "cw"):
                    self.assertIn(f[side]["hex"], ids)

    def test_named_places_and_routes_reference_map_hexes(self):
        ids = {h[0] for h in self.data["hexes"]}
        self.assertTrue(all(n[0] in ids for n in self.data["names"]))
        self.assertTrue(all(a in ids and b in ids for a, b, _ in self.data["routes"]))


if __name__ == "__main__":
    unittest.main()
