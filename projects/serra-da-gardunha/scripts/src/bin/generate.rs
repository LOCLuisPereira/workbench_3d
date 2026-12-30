#[path = "../data.rs"] mod data;
#[path = "../inlay.rs"] mod inlay;
#[path = "../mesh.rs"] mod mesh;
#[path = "../piece.rs"] mod piece;
#[path = "../threemf.rs"] mod threemf;
#[path = "../settings.rs"] mod settings;

use anyhow::{ensure, Result};
use gardunha::*;
use std::path::Path;

const SIDE_M: f64 = 12_000.0; // ground covered by the 250 mm puzzle (1:48 000)
// middle of the part of the Gardunha range above 700 m
const CENTRE: (f64, f64) = (40.0846, -7.4921);
const EXAGGERATION: f64 = 1.5; // vertical scale relative to horizontal
const BLUE_M_ABOVE_MIN: f64 = 60.0; // lowest ground is blue, as in the reference prints
const MIN_Z: f64 = 3.4;
const HIGH_M: f64 = 700.0; // orange above this
const PEAK_M: f64 = 950.0; // red above this

const LAT_M: f64 = 111_000.0;
fn lon_m() -> f64 { 111_320.0 * data::SUMMIT.0.to_radians().cos() }

/// Relief (p95 - p5, metres) of each square for a window with this south-west corner.
fn reliefs(dem: &data::Dem, lat0: f64, lon0: f64) -> Vec<f64> {
    const N: usize = 12;
    let t = SIDE_M / GRID as f64;
    let mut out = Vec::new();
    for r in 0..GRID {
        for c in 0..GRID {
            let mut v: Vec<f64> = (0..N * N).map(|k| {
                let x = (c as f64 + (k % N) as f64 / (N - 1) as f64) * t;
                let y = (r as f64 + (k / N) as f64 / (N - 1) as f64) * t;
                dem.at(lat0 + y / LAT_M, lon0 + x / lon_m())
            }).collect();
            v.sort_by(f64::total_cmp);
            out.push(v[N * N * 95 / 100] - v[N * N * 5 / 100]);
        }
    }
    out
}

const RIVER_HALF: f64 = 0.8; // groove half-widths in mm
const STREAM_HALF: f64 = 0.65;
const CELL_MM: f64 = 50.0; // spacing of the river groups on their plates

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dem = data::Dem::load(&root.join("files/data"))?;
    let water = data::water(&root.join("files/data"))?;

    let (lat0, lon0) = (CENTRE.0 - SIDE_M / 2.0 / LAT_M, CENTRE.1 - SIDE_M / 2.0 / lon_m());
    let rel = reliefs(&dem, lat0, lon0);

    // Geography in puzzle millimetres (origin south-west).
    let mm = SIDE_M / (GRID as f64 * PIECE); // metres per mm
    let to_mm = |p: &(f64, f64)| ((p.1 - lon0) * lon_m() / mm, (p.0 - lat0) * LAT_M / mm);
    let lines = |v: &[Vec<(f64, f64)>]| v.iter().map(|l| l.iter().map(to_mm).collect::<Vec<_>>()).collect::<Vec<_>>();
    let (rivers, streams, lakes) = (lines(&water.rivers), lines(&water.streams), lines(&water.lakes));
    let water = inlay::Water {
        lines: rivers.into_iter().map(|l| (l, RIVER_HALF)).chain(streams.into_iter().map(|l| (l, STREAM_HALF))).collect(),
        lakes,
    };
    let elev = |x: f64, y: f64| dem.at(lat0 + y * mm / LAT_M, lon0 + x * mm / lon_m());

    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for j in 0..=1000 {
        for i in 0..=1000 {
            let e = elev(i as f64 * 0.25, j as f64 * 0.25);
            lo = lo.min(e);
            hi = hi.max(e);
        }
    }
    let k = EXAGGERATION / mm; // print mm per ground metre
    let z_blue = MIN_Z + BLUE_M_ABOVE_MIN * k;
    let z_high = MIN_Z + (HIGH_M - lo) * k;
    ensure!(z_high > piece::BASE_TOP + 1.0, "orange band starts inside the base");
    let z_peak = MIN_Z + (PEAK_M - lo) * k;

    let size = PIECE - 2.0 * GAP;
    let mut pieces = Vec::new();
    let mut strips = Vec::new();
    for row in 0..GRID {
        for col in 0..GRID {
            let id = piece_id(col, row);
            let (ox, oy) = (col as f64 * PIECE + GAP, (GRID - 1 - row) as f64 * PIECE + GAP);
            let wet = inlay::PieceWater::new(&water, (ox, oy), size);
            let mut g = piece::Grid { size, h: vec![] };
            for j in 0..=piece::CELLS {
                for i in 0..=piece::CELLS {
                    let (x, y) = g.xy(i, j);
                    let p = (ox + x, oy + y);
                    let carve = wet.carve((x, y));
                    let mut h = MIN_Z + (elev(p.0, p.1) - lo) * k - carve;
                    for z in [z_blue, z_high, z_peak] { if (h - z).abs() < 2e-3 { h = z + 2e-3; } }
                    g.h.push(h.max(piece::BASE_TOP + 0.2));
                }
            }
            // colours are flat height bands, so each layer prints in one filament
            let plain = |_: f64, _: f64| 0;
            let mut parts = vec![
                (1u8, g.base(&piece::id_mask(&id))),
                (1, g.band(piece::BASE_TOP, z_blue, &plain)),
                (2, g.band(z_blue, z_high, &plain)),
                (3, g.band(z_high, z_peak, &plain)),
                (4, g.band(z_peak, 1000.0, &plain)),
            ];
            parts.retain(|p| !p.1.tris.is_empty());
            for (f, m) in &parts {
                ensure!(m.open_edges() == 0, "{id} filament {f}: {} open edges", m.open_edges());
            }
            if !wet.is_empty() {
                println!("strips {id} {}", wet.strips);
                let (mesh, tag) = (wet.mesh(), inlay::tag(&id, (0.0, -7.8)));
                ensure!(mesh.open_edges() == 0 && tag.open_edges() == 0, "{id} strips are not watertight");
                strips.push((
                    threemf::Piece { id: format!("{id}-water"), x: 0.0, y: 0.0, parts: vec![(1, mesh)] },
                    threemf::Piece { id: format!("{id}-tag"), x: 0.0, y: 0.0, parts: vec![(1, tag)] },
                ));
            }
            pieces.push(threemf::Piece { id, x: 0.0, y: 0.0, parts });
        }
    }

    println!("window SW {lat0:.5},{lon0:.5}  side {SIDE_M} m  elevation {lo:.0}..{hi:.0} m  vertical x{:.2} ({:.1} mm of relief)", k * mm, (hi - lo) * k);
    println!("orange above {HIGH_M} m = {z_high:.1} mm, red above {PEAK_M} m = {z_peak:.1} mm");
    println!("relief per piece (m), north row first:");
    for row in (0..GRID).rev() {
        println!("  {}", rel[row * GRID..(row + 1) * GRID].iter().map(|r| format!("{r:4.0}")).collect::<Vec<_>>().join(" "));
    }

    // River plates: 25 groups each, laid out like the piece seen from above, ID tag below.
    let out = root.join("models");
    let test_id = "C3-water";
    let flat = settings::project(&root.join("files/bambu-a1-settings.json"), (4.0, 110.0))?;
    let mut groups = strips.into_iter();
    for n in 0.. {
        let mut plate = Vec::new();
        for i in 0..25 {
            let Some((mut mesh, mut tag)) = groups.next() else { break };
            (mesh.x, mesh.y) = (4.0 + (i % 5) as f64 * CELL_MM, 210.0 - (i / 5) as f64 * CELL_MM);
            (tag.x, tag.y) = (mesh.x, mesh.y);
            if mesh.id == test_id {
                let at = 128.0 - size / 2.0;
                let (x, y) = (mesh.x, mesh.y);
                (mesh.x, mesh.y, tag.x, tag.y) = (at, at, at, at);
                let pair = [mesh, tag];
                threemf::write(&out.join("test-rivers-C3.3mf"), &pair, &flat)?;
                let [mut m, mut t] = pair;
                (m.x, m.y, t.x, t.y) = (x, y, x, y);
                (mesh, tag) = (m, t);
            }
            plate.extend([mesh, tag]);
        }
        if plate.is_empty() {
            break;
        }
        println!("rivers-{}: strips for {} pieces", n + 1, plate.len() / 2);
        threemf::write(&out.join(format!("rivers-{}.3mf", n + 1)), &plate, &flat)?;
    }

    // Plates of 9 pieces, laid out 3 x 3 on the A1 bed, plus a one-piece test.
    let project = settings::project(&root.join("files/bambu-a1-settings.json"), (4.0, 110.0))?;
    let test = pieces.iter().position(|p| p.id == "C3").unwrap();
    let t = &mut pieces[test];
    (t.x, t.y) = (128.0 - size / 2.0, 128.0 - size / 2.0);
    threemf::write(&out.join("test-C3.3mf"), std::slice::from_ref(t), &project)?;
    let mut rest = pieces;
    for n in 0.. {
        if rest.is_empty() {
            break;
        }
        let mut plate: Vec<_> = rest.drain(..rest.len().min(9)).collect();
        for (i, p) in plate.iter_mut().enumerate() {
            (p.x, p.y) = (128.0 + (i % 3) as f64 * 60.0 - 85.0, 128.0 + (i / 3) as f64 * 60.0 - 85.0);
        }
        threemf::write(&out.join(format!("plate-{}.3mf", n + 1)), &plate, &project)?;
    }
    Ok(())
}
