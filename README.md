# workbench_3d

3D printing projects for a Bambu Lab A1, built with Rust tools that produce print-ready files.

## Projects

| Project | What it is |
|---|---|
| [serra-da-gardunha](projects/serra-da-gardunha/root.md) | 25 x 25 cm, 36-piece terrain puzzle of Serra da Gardunha, Portugal, with inlaid rivers |

![Labelled map of the puzzle area](projects/serra-da-gardunha/docs/topographic-map.svg)

## Quick start

Needs macOS, [Rust](https://rustup.rs) and [Bambu Studio](https://bambulab.com/en/download/studio) in `/Applications` (tested with 02.09.02.65).

```
git clone https://github.com/LOCLuisPereira/workbench_3d.git
cd workbench_3d/projects/serra-da-gardunha/scripts
cargo run --release --bin generate   # downloads map data, writes ../models/*.3mf
cargo view                           # 3D viewer
```

Models are not in git; `generate` rebuilds them. Then open a `.3mf` in Bambu Studio, load blue, white, orange and red in slots 1 to 4, and print `test-C3.3mf` and `test-rivers-C3.3mf` before the plates. The `rivers-` files are the blue strips to glue into the grooves.

## Slicing optimization

All 36 pieces, slicer estimates:

| | Time | Filament |
|---|---|---|
| Painted water, 0.20mm Standard | 23 h 27 | 458 g |
| Painted water, tuned settings | 21 h 08 | 332 g |
| Inlaid water, tuned settings | 11 h 47 | 239 g |

- **Separate water strips:** the biggest saving, as there are far fewer filament changes
- **Colours as flat height bands:** each layer prints in one filament
- **Lightning infill at 10%**, purge into infill and purge volumes per color pair

None of this has been verified on a physical print yet. Check that the strips fit and bend, and that the pieces feel solid.

To try other settings:

```
cargo run --release --bin tune -- ../models/plate-2.3mf                    # built-in variants
cargo run --release --bin tune -- ../models/plate-2.3mf -- layer_height=0.24
```

## Best practices

- Approve a preview of the area and framing before generating models
- Change one slicing setting at a time and measure it
- Print one test piece before a full plate
- Avoid dull pieces: check the relief of every piece
- Check free disk space before slicing

Working standards for coding agents are in [AGENTS.md](AGENTS.md).

## Data credits

- Elevation: [AWS Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) ([attribution](https://github.com/tilezen/joerd/blob/master/docs/attribution.md))
- Water, places, peaks and roads: © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, ODbL
