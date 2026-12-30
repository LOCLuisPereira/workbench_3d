# workbench_3d

3D printing projects for a Bambu Lab A1, built with Rust tools that produce print-ready files.

## Projects

| Project | What it is |
|---|---|
| [serra-da-gardunha](projects/serra-da-gardunha/root.md) | 25 x 25 cm, 36-piece terrain puzzle of Serra da Gardunha, Portugal |

![Labelled map of the puzzle area](projects/serra-da-gardunha/docs/topographic-map.svg)

## Quick start

Needs macOS, [Rust](https://rustup.rs) and [Bambu Studio](https://bambulab.com/en/download/studio) in `/Applications` (tested with 02.09.02.65).

```
git clone https://github.com/LOCLuisPereira/workbench_3d.git
cd workbench_3d/projects/serra-da-gardunha/scripts
cargo run --release --bin generate   # downloads map data, writes ../models/*.3mf
cargo view                           # 3D viewer
```

Models are not in git; `generate` rebuilds them. Then open a `.3mf` in Bambu Studio, load blue, white, orange and red in slots 1 to 4, and print `test-C3.3mf` before the plates.

## Slicing optimization

Compared with the 0.20mm Standard profile, on all 36 pieces (slicer estimates):

| | Time | Filament |
|---|---|---|
| Standard | 23 h 27 | 458 g |
| Optimized | 21 h 08 | 332 g |

- **Lightning infill at 10%:** the biggest saving; it only supports the top surface
- **Purge volumes per color pair:** less when going to a dark color, more when going to a light one
- **Purge into infill:** hides part of the waste inside the piece

These have not been verified on a physical print yet. Check the test piece for color bleed, rough tops and sturdiness. 0.24 mm layers save about 2 more hours but show more layer steps.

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
