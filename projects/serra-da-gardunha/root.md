---
name: serra-da-gardunha
description: 25 x 25 cm, 36-piece terrain puzzle of Serra da Gardunha
status: designing
created: 2026-12-30
updated: 2026-12-30
filaments: ["PLA Basic blue", "PLA Basic white", "PLA Basic orange", "PLA Basic red"]
---

# Serra da Gardunha puzzle

Serra da Gardunha, Castelo Branco district, Portugal. Labelled map: `docs/topographic-map.svg`.

## Design

- 6 x 6 square pieces, about 41.7 mm each (41.4 mm printed). Columns A-F west to east, rows 1-6 north to south
- 12 x 12 km of ground (1:48 000) centred on the range at 40.0846, -7.4921
- Vertical exaggeration 1.5x. Elevation 360-1215 m gives 26.7 mm of relief
- Trade-off chosen over 16 x 16 km: the eastern tail of the ridge is cut off, but fewer pieces are flat.
  The south-east pieces are still flat (8 pieces under 3 mm of relief, ignoring the extreme 5% of heights)
- ID engraved 0.6 mm into the underside; the underline marks south

| Filament slot | Colour | Used for |
|---|---|---|
| 1 | blue | base, rivers, named streams, lakes, lowest 60 m |
| 2 | white | up to 700 m |
| 3 | orange | 700-950 m |
| 4 | red | above 950 m |

## Printing (Bambu Studio CLI estimates, 0.20 mm, A1)

Optimized: lightning infill 10%, purge into infill, purge volumes per color pair. Check `test-C3` for color bleed and rough tops.

| File | Pieces | Time | Filament |
|---|---|---|---|
| `test-C3.3mf` | 1 | 1 h 44 min | 23 g |
| `plate-1.3mf` | 9 | 5 h 43 min | 87 g |
| `plate-2.3mf` | 9 | 5 h 37 min | 90 g |
| `plate-3.3mf` | 9 | 6 h 10 min | 95 g |
| `plate-4.3mf` | 9 | 3 h 38 min | 60 g |

Print `test-C3.3mf` first and check colour, detail and the engraved ID before the plates.

## Commands (from `scripts/`)

```
cargo run --release --bin generate    # writes ../models/*.3mf
cargo view                            # opens the 3D viewer
cargo run --release --bin tune -- ../models/plate-2.3mf   # compare slicing settings
cargo run --release --bin elevation   # print-colour elevation map in ../docs/
cargo run --release --bin map         # labelled topographic map in ../docs/
```

Settings are constants at the top of each file in `scripts/src/bin/`.
## Data

In `files/data/` (not committed).

- Elevation: AWS Terrain Tiles (https://registry.opendata.aws/terrain-tiles/)
- Water, places, peaks and roads: © OpenStreetMap contributors, ODbL
