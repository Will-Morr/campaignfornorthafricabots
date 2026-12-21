# Strategy view prototype

A 3D, turn-based-strategy-style view of the campaign map with an animated
replay of a recorded practice exercise. Open
[north-africa-3d.html](north-africa-3d.html) in a browser. It is a single
self-contained file and works offline.

**Status: exploratory prototype.** This sits outside the G3 gameplay viewer
plan in [the work queue](../../docs/backlog.md#g3--first-visual-slice) and
changes no gate. It reads existing records only and plays no live game.

## What it shows

- **Terrain** from [hex records](../../data/semantic/hexes.jsonl) placed with
  the cell positions in [the reconstructed map](../../assets/map/reconstructed.svg),
  plus [points](../../data/features/points.jsonl) and road and railroad
  [routes](../../data/features/routes.jsonl). The transcription is unverified,
  and many routes are candidates.
- **Units** replaying both branches of [turn.json](../../review/turn.json), a
  synthetic Land exercise on hexes B1219–B1223 (see the
  [review notes](../../review/README.md)). Stage III frames are followed by the
  recorded continuation.
- **Seat views.** Referee sees everything. The Axis and Commonwealth views fog
  the map beyond 3 hexes, hide enemy TOE, Ammo and Fuel, hide referee dice,
  and hide the other side's decision options.
- **Decision panel.** At each choice point it lists the high-level options open
  to the acting side and marks the bot's choice. Only the fire-again-or-stop
  choice has both branches recorded; other options read "Not recorded".
  The option lists are written by hand in `decisionAt` in `main.js`. The
  engine does not yet enumerate legal options.

Controls: drag to pan, right-drag to rotate, scroll to zoom, Space to play or
pause, → to step, G to toggle the hex grid. Click the minimap to jump.

## Rebuild

Requires Node and Python 3. From this directory:

```sh
npm ci
npm run build
```

`extract.py` writes `data.json` from the repository records, esbuild bundles
`main.js` with three.js, and `assemble.py` inlines the bundle into
`index.template.html`. The build is deterministic. Commit the regenerated
`north-africa-3d.html`. The check in `tests/test_strategy_view.py` verifies
that every replayed hex exists on the map.
