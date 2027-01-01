---
name: serra-da-gardunha
description: 25 x 25 cm, 36-piece terrain puzzle of Serra da Gardunha without rivers
status: done
created: 2026-12-30
updated: 2027-01-01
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

Colours are flat height bands, so every layer prints in one filament.

| Filament slot | Colour | Used for |
|---|---|---|
| 1 | blue (printed in black) | base, lowest 60 m |
| 2 | white | up to 700 m |
| 3 | orange | 700-950 m |
| 4 | red | above 950 m |

## Rivers: dropped

This project is built without rivers. The inlay strips were too thin and fell out of the printed pieces, so do not print `rivers-<n>.3mf` or `test-rivers-C3.3mf`.
The pieces keep their empty river grooves, so the whole set matches. `generate` still writes the grooves and strip files.

## Result

All 36 pieces printed and assembled; photos and notes in [topo_puzzle/references](../../topo_puzzle/references/README.md).
The owner considers the trial a success: overall quality and the pipeline were the focus. The empty grooves read well as rivers. Print settings can still be optimized (there is some stringing on the high ground). The photos were taken on an uneven surface, so they do not show how well the pieces fit.

## Printing (Bambu Studio CLI estimates, 0.20 mm, A1)

Lightning infill 10%, purge into infill, purge volumes per color pair.

| File | Contents | Time | Filament |
|---|---|---|---|
| `test-C3.3mf` | piece C3 | 41 min | 11 g |
| `plate-1.3mf` | 9 pieces | 2 h 52 min | 59 g |
| `plate-2.3mf` | 9 pieces | 2 h 50 min | 61 g |
| `plate-3.3mf` | 9 pieces | 2 h 56 min | 62 g |
| `plate-4.3mf` | 9 pieces | 2 h 28 min | 52 g |

Full set without tests: about 11 h 6 min and 234 g.

## Commands (from `scripts/`)

```
cargo run --release --bin generate    # writes ../models/*.3mf
cargo view                            # 3D viewer; I shows or hides the unused strips
cargo run --release --bin tune -- ../models/plate-2.3mf   # compare slicing settings
cargo run --release --bin elevation   # print-colour elevation map in ../docs/
cargo run --release --bin map         # labelled topographic map in ../docs/
```

Settings are constants at the top of each file in `scripts/src/bin/`; groove dimensions are in `scripts/src/inlay.rs`.

## Data

In `files/data/` (not committed).

- Elevation: AWS Terrain Tiles (https://registry.opendata.aws/terrain-tiles/)
- Water, places, peaks and roads: © OpenStreetMap contributors, ODbL
