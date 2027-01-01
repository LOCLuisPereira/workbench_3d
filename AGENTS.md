# AGENTS.md

Instructions for coding agents working in this repo. `CLAUDE.md` imports this file, so edit this one.

`workbench_3d` holds several 3D printing projects. We are a team: be efficient, and fine-tune models before committing filament to them.

## Behaviour

- Make the routine design calls yourself and say what you chose. Ask when the answer changes what gets built.
- **Show before building.** Get an OK on a preview of the subject and framing before generating or regenerating models.
- Check requirements with numbers (relief per piece, print time, filament, changes) and report where one is not met, with the trade-off and your pick.
- Report what was not verified, such as anything only a physical print can show.
- Look at your own renders before presenting them, then open them for the owner.
- Never start a print, commit or push without the owner's go-ahead.
- Leave files the owner added (such as reference photos) where they are unless asked to move them.

## Procedure for a new project

1. **Brief:** subject, final size, piece size, loaded colors. Look at any reference photos first.
2. **Data:** gather it, and confirm the subject is centred by measuring its extent, not by guessing.
3. **Preview:** an image with the framing and piece grid in print colors, plus alternatives if requirements conflict. Wait for OK.
4. **Generate:** Rust tool writes the `.3mf` files; meshes must be checked watertight.
5. **Slice:** every file through the Bambu Studio CLI; record time and filament.
6. **Inspect:** viewer snapshots, including undersides.
7. **Deliver**, update `root.md`, then test-print one piece before the full set.
8. **Learn:** once printed, photograph it, write what worked and what did not in `root.md`, and move durable lessons into this file.

## Deliverables (every project)

- Print-ready `.3mf` files in `models/`: `test-<piece>.3mf` and `plate-<n>.3mf`, plus strip files when a feature is inlaid
- A Rust viewer that reads those exact files: assembled, plates, single piece, underside, piece IDs, a `--snapshot` mode, launched with `cargo view`
- A preview image for approval, and for terrain a labelled topographic map (places, peaks with heights, water, roads, contours, piece grid, scale, north, legend, data credits) in `docs/`
- `root.md` with design choices, filament slots, print time and grams per file, and commands

## Colour without waste

Filament changes dominate time and waste. Design them out before tuning settings:

- Make colours flat height bands, so each layer prints in one filament. No surface painting
- **Default suggestion: inlay thin features.** For any new print with thin features in another colour (rivers, streams, roads, borders, lettering), propose at the brief and preview stages to leave a groove in the model and print the feature separately as flat strips glued in. Say what it saves and what it costs (gluing, fragile strips); the owner decides. On Gardunha the water strips were too thin and fell out, and the owner dropped them: say this when suggesting it, and test-fit one before building the rest
- Do not reuse the `inlay.rs` strip dimensions as they are: the groove walls slope, so the groove is far wider than the strip
- Lay strips out as seen on their piece, with an ID tag, and leave out bits under 4 mm

On Gardunha, painted water took 21 h 08 and 332 g; leaving the grooves empty took 11 h 06 and 234 g (sliced estimates). The printed empty grooves still read as rivers, so offer that as an option next to strips: it needs no gluing.

## Slicing

Start from lightning infill 10%, purge into infill and per-color-pair purge volumes (in `settings.rs`): on Gardunha this cut filament 27% and time 10% against 0.20mm Standard. Compare settings with `cargo run --release --bin tune` and keep only optimized model files.

Purge volumes in `settings.rs` are set for the colors in `FILAMENTS` (blue in slot 1). Recheck them when a filament color changes. Gardunha was printed with black instead and shows a grey band below the white: purge bleed or thin white over black, not determined.

## Definition of print-ready

The owner only opens the file in Bambu Studio, checks the colors and prints: no modelling, cutting or repair there.

- Set up for the A1 (256 × 256 × 256 mm), at most four filaments already assigned
- Anything too big is already split
- Parts oriented and arranged on plates, supports kept to a minimum
- Watertight and slices without errors

## Style

**Puzzles**
- Square pieces, 0.15 mm trimmed per side. Small, but no smaller than about 30 mm
- Avoid dull pieces: minimise those with little relief
- ID (column letter west to east, row number north to south) engraved 0.6 mm underneath, mirrored to read when flipped, underline marking south

**Terrain colors** (filament slots, from the owner's reference prints)

| Slot | Color | Used for |
|---|---|---|
| 1 | blue | base, lowest ground, water |
| 2 | white | middle heights |
| 3 | orange | high ground |
| 4 | red | highest ridges and peaks |

Colors follow elevation by one rule across the whole model. Vertical exaggeration is 1.5× unless the owner says otherwise.

## Project layout

```
projects/<project-name>/     # kebab-case
  root.md                    # required
  docs/.gitkeep              # documentation, maps, previews
  files/.gitkeep             # supporting files; files/data/ is downloaded and ignored
  scripts/.gitkeep           # one Cargo project
  models/.gitkeep            # never committed
```

`root.md` starts with:

```yaml
---
name: <project-name>        # same as the folder
description: <one line>
status: idea                # idea | designing | printing | done | paused
created: YYYY-MM-DD
updated: YYYY-MM-DD         # change on every edit
filaments: []               # up to 4, in slot order
---
```

Models stay out of git to keep the repo small; `.gitignore` covers `models/` and model and G-code files anywhere. Git is not a backup for them.

## Code

- All scripts and tooling are in **Rust**. No Python or shell script files; use Cargo aliases as launchers.
- Pin the toolchain per project in `rust-toolchain.toml`. Keep dependencies light.
- Tunable values are named constants at the top of the file.
- `projects/serra-da-gardunha/scripts/` is the working reference for terrain, 3MF writing, engraving and the viewer.

**Mesh and terrain** (values and fixes proven on Gardunha)
- About 0.4 mm mesh cells, 2.4 mm base slab, terrain at least 3.4 mm high
- Check `open_edges() == 0` on every part before writing
- Cells touching only at a corner make a mesh non-manifold: run `fill_corners` on masks
- Nudge heights that land on a color band level, and cut shared edges in a fixed point order, so neighbours get identical vertices
- Downloaded data is cached in `files/data/`; delete a file there to fetch it again

## References

`topo_puzzle/references/` holds the owner's photos: the reference prints and the printed Gardunha puzzle. Its `README.md` says what each shows; add a line there for new photos.

## Setup and gotchas

- macOS; Bambu Lab A1, 0.4 mm nozzle; Bambu PLA Basic, 0.20mm Standard; Bambu Studio 02.09.02.65
- CLI: `/Applications/BambuStudio.app/Contents/MacOS/BambuStudio`
- A generated 3MF needs `Metadata/project_settings.config` with every inherited profile value resolved (see `settings.rs`), or colors are lost or the CLI crashes
- Edit Rust sources with the Edit tool; multi-line regex patching has silently removed code
- Change one slicing setting at a time and measure it with `tune`
- In zsh, pass several settings as an array; an unquoted string is not split
- A full disk shows up as a vague slicing error: check free space first
- No Bambu Studio MCP servers: the community ones found were unofficial and little used, and their code was not reviewed

## Publishing

The repo is public. Commit with the GitHub no-reply email, never a personal one, and add nothing private. Credit data sources in `README.md`. Check photos for location data and anything private before committing them.

## Maintaining this file

The agent owns this file. Update it when a decision, tool or convention changes, remove what is no longer true, and keep it short.
