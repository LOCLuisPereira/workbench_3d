---
name: serra-da-estrela
description: 50 x 50 cm, 576-piece terrain puzzle of Serra da Estrela with drop-in water
status: printing
created: 2027-01-01
updated: 2027-01-01
filaments: ["PLA Basic blue", "PLA Basic white", "PLA Basic orange", "PLA Basic red"]
---

# Serra da Estrela puzzle

Follows [serra-da-gardunha](../serra-da-gardunha/root.md), four times its area.

## Design

- 50 x 50 cm, 24 x 24 = 576 pieces, 20.5 mm printed. Columns A-X west to east, rows 1-24 north to south
- 22 x 22 km (1:44 000) centred on 40.3391, -7.6178 (option I), vertical exaggeration 1.5x
- White below 1000 m, orange 1000-1500 m, red above; blue for the base and water
- No glue. Water is a drop-in insert per piece: 2.1 mm river and 1.5 mm stream slots, vertical walls,
  0.15 mm clearance per side, a flat floor under every slot, the water surface 0.3 mm below the banks.
  Insert parts under 0.75 mm wide are left out: mostly water that only clips a piece edge
- ID engraved 0.6 mm underneath; the underline marks south

## Files (`models/`, not in git)

| File | Contents |
|---|---|
| `test-S7.3mf` | print first: one piece |
| `test-S7-water.3mf` | print first: its water insert |
| `test-S7-no-tower.3mf` | same piece without a prime tower, to compare |
| `plate-1..12.3mf` | pieces, lowest first, up to 49 a plate |
| `water-<n>.3mf` | inserts of plate n, each where its piece sits on the plate. They carry no ID: move them into their pieces plate by plate |
| `viewer.html` | 3D view of the puzzle, plates and pieces |

All files slice. Full set without tests: 93 h 54 and 2000 g (slicer estimates); per file in `docs/slicing.md`.

## To check on the test print

- Insert fit: drops in by hand, without glue (clearance is `N` in `scripts/src/piece.rs`)
- Thinnest inserts (0.75 to 1.2 mm) and thin piece walls where water runs along an edge
- Colour changes with and without the tower
- Handling of a 20 mm wide, 40-60 mm tall piece, and the ID underneath

## Commands (from `scripts/`)

```
cargo run --release --bin generate   # all 3MF files in ../models/
cargo view                           # writes ../models/viewer.html; open it in a browser
cargo run --release --bin slice      # slices everything, writes ../docs/slicing.md
cargo run --release --bin preview    # candidate areas in ../docs/
```

## Data

In `files/data/` (not committed). Elevation: AWS Terrain Tiles. Water: © OpenStreetMap contributors, ODbL.

## Not done yet

- No labelled topographic map (peaks, places, roads), which `AGENTS.md` asks for
- Nothing printed: insert fit, thin parts and colour changes are unverified
