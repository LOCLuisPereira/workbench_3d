//! Writes the whole set to models/: plate-<n>.3mf (pieces), water-<n>.3mf (inserts, laid out like
//! the pieces of the same plate), a one-piece test, and seating.json for the HTML viewer.
//! No glue anywhere: pieces stand side by side and inserts drop into their slots.
#[path = "../data.rs"] mod data;
#[path = "../mesh.rs"] mod mesh;
#[path = "../piece.rs"] mod piece;
#[path = "../settings.rs"] mod settings;
#[path = "../simplify.rs"] mod simplify;
#[path = "../threemf.rs"] mod threemf;

use anyhow::{ensure, Context, Result};
use mesh::Mesh;
use piece::*;
use std::path::Path;

const SIDE_M: f64 = 22_000.0; // option I, chosen by the owner
const CENTRE: (f64, f64) = (40.3391, -7.6178);
const EXAGGERATION: f64 = 1.5;
const MIN_Z: f64 = 3.4;
const ORANGE_M: f64 = 1000.0;
const RED_M: f64 = 1500.0;
const RIVER_HALF: f64 = 1.05; // slot half-widths in mm
const STREAM_HALF: f64 = 0.75;
const TOLERANCE: f64 = 0.02; // mm the mesh simplification may move a surface
const PER_ROW: usize = 7; // 7 x 7 pieces on a plate
const SPACING: f64 = 27.0;
const FIRST: (f64, f64) = (60.0, 36.0);

type Pt = (f64, f64);
type Line = (Vec<Pt>, f64); // points and slot half-width

struct Built {
    id: String,
    parts: Vec<(u8, Mesh)>,
    insert: Vec<(f64, Mesh)>, // (slot floor it sits on, body standing on z = 0)
    top: f64,
    relief: f64,
    water: f64, // share of the piece
    edge_water: f64, // share of the insert within 1.5 mm of the piece edge
}

fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Even-odd test over all shore segments, so rings split into several lines work.
fn in_lake(p: Pt, shore: &[Vec<Pt>]) -> bool {
    shore.iter().flat_map(|l| l.windows(2)).filter(|s| {
        let (a, b) = (s[0], s[1]);
        (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)
    }).count() % 2 == 1
}

/// Does the bounding box of a line come near the piece square at `o`?
fn near(l: &[Pt], o: Pt) -> bool {
    let fold = |f: fn(f64, f64) -> f64, start: f64| l.iter().fold((start, start), |a, p| (f(a.0, p.0), f(a.1, p.1)));
    let (min, max) = (fold(f64::min, f64::MAX), fold(f64::max, f64::MIN));
    min.0 < o.0 + PIECE + 2.0 && max.0 > o.0 - 2.0 && min.1 < o.1 + PIECE + 2.0 && max.1 > o.1 - 2.0
}

fn build(col: usize, row: usize, elev: &(impl Fn(f64, f64) -> f64 + Sync), level: &(impl Fn(f64) -> f64 + Sync), lines: &[Line], lakes: &[Vec<Vec<Pt>>]) -> Result<Built> {
    let id = piece_id(col, row);
    let o = (col as f64 * PIECE + GAP, (GRID - 1 - row) as f64 * PIECE + GAP);
    let c = cell();
    let bands = [(0.0, BASE_TOP), (BASE_TOP, level(ORANGE_M)), (level(ORANGE_M), level(RED_M)), (level(RED_M), 1000.0)];

    let mut h: Vec<f64> = (0..(N + 1) * (N + 1)).map(|k| level(elev(o.0 + (k % (N + 1)) as f64 * c, o.1 + (k / (N + 1)) as f64 * c))).collect();
    for z in h.iter_mut() {
        for (_, edge) in bands {
            if (*z - edge).abs() < 2e-3 {
                *z = edge + 2e-3;
            }
        }
    }

    // water cells, looking only at what is near this piece
    let mut wet = vec![false; N * N];
    let centre = |k: usize| (o.0 + ((k % N) as f64 + 0.5) * c, o.1 + ((k / N) as f64 + 0.5) * c);
    for (l, half) in lines.iter().filter(|l| near(&l.0, o)) {
        for s in l.windows(2).filter(|s| near(s, o)) {
            (0..N * N).for_each(|k| wet[k] |= seg_dist(centre(k), s[0], s[1]) <= *half);
        }
    }
    for lake in lakes.iter().filter(|l| near(&l.concat(), o)) {
        (0..N * N).for_each(|k| wet[k] |= in_lake(centre(k), lake));
    }
    fill_corners(&mut wet);
    let keep = insert_cells(&wet);
    // a slot only where it will hold an insert
    let mut floor = vec![None; N * N];
    for g in groups(&wet).into_iter().filter(|g| g.iter().any(|&k| keep[k])) {
        let low = g.iter().flat_map(|&k| {
            let v = k / N * (N + 1) + k % N;
            [h[v], h[v + 1], h[v + N + 1], h[v + N + 2]]
        }).fold(f64::MAX, f64::min);
        let mut f = low - SLOT_UNDER;
        for (_, edge) in bands {
            if (f - edge).abs() < 2e-3 {
                f = edge - 2e-3;
            }
        }
        ensure!(f - ENGRAVE >= 0.6, "{id}: slot floor {f:.2} mm is too close to the underside");
        g.iter().for_each(|&k| floor[k] = Some(f));
    }

    let body = Columns { present: vec![true; N * N], floor: floor.clone(), engraved: id_mask(&id), h: h.clone() };
    let mut parts = Vec::new();
    for (i, b) in bands.iter().enumerate() {
        let m = body.band(b.0, b.1);
        if !m.tris.is_empty() {
            ensure!(m.open_edges() == 0, "{id} filament {}: {} open edges", i + 1, m.open_edges());
            parts.push((i as u8 + 1, simplify::simplified(m, TOLERANCE)));
        }
    }

    let mut insert = Vec::new();
    for g in groups(&keep) {
        let f = floor[g[0]].context("insert outside a slot")?;
        let mut present = vec![false; N * N];
        g.iter().for_each(|&k| present[k] = true);
        let top = h.iter().map(|z| (z - RECESS - f).max(0.6)).collect();
        let m = Columns { present, floor: vec![None; N * N], engraved: vec![false; N * N], h: top }.band(0.0, 1000.0);
        ensure!(m.open_edges() == 0, "{id} insert: {} open edges", m.open_edges());
        insert.push((f, simplify::simplified(m, TOLERANCE)));
    }

    let top = h.iter().cloned().fold(f64::MIN, f64::max);
    let relief = top - h.iter().cloned().fold(f64::MAX, f64::min);
    let water = keep.iter().filter(|k| **k).count() as f64 / (N * N) as f64;
    let rim = (1.5 / c) as usize;
    let at_rim = (0..N * N).filter(|&k| keep[k] && [k % N, k / N, N - 1 - k % N, N - 1 - k / N].iter().any(|&d| d < rim)).count();
    let edge_water = at_rim as f64 / keep.iter().filter(|k| **k).count().max(1) as f64;
    Ok(Built { id, parts, insert, top, relief, water, edge_water })
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dem = data::Dem::load(&root.join("files/data"))?;
    let water = data::water(&root.join("files/data"))?;

    let (klat, klon) = (111_000.0, 111_320.0 * data::TORRE.0.to_radians().cos());
    let (lat0, lon0) = (CENTRE.0 - SIDE_M / 2.0 / klat, CENTRE.1 - SIDE_M / 2.0 / klon);
    let m_mm = SIDE_M / (GRID as f64 * PIECE); // metres per mm
    let elev = |x: f64, y: f64| dem.at(lat0 + y * m_mm / klat, lon0 + x * m_mm / klon);
    let lo = (0..2001 * 2001).map(|k| elev((k % 2001) as f64 * 0.25, (k / 2001) as f64 * 0.25)).fold(f64::MAX, f64::min);
    let level = |m: f64| MIN_Z + (m - lo) * EXAGGERATION / m_mm;

    let local = |l: &[(f64, f64)]| l.iter().map(|p| ((p.1 - lon0) * klon / m_mm, (p.0 - lat0) * klat / m_mm)).collect::<Vec<Pt>>();
    let lines: Vec<Line> = water.rivers.iter().map(|l| (local(l), RIVER_HALF)).chain(water.streams.iter().map(|l| (local(l), STREAM_HALF))).collect();
    let lakes: Vec<Vec<Vec<Pt>>> = water.lakes.iter().map(|lake| lake.iter().map(|l| local(l)).collect()).collect();

    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut all: Vec<Built> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads).map(|t| {
            let (elev, level, lines, lakes) = (&elev, &level, &lines, &lakes);
            s.spawn(move || (t..GRID * GRID).step_by(threads).map(|k| build(k % GRID, k / GRID, elev, level, lines, lakes)).collect::<Result<Vec<_>>>())
        }).collect();
        workers.into_iter().map(|w| w.join().expect("worker")).collect::<Result<Vec<_>>>()
    })?.into_iter().flatten().collect();

    // Low pieces together: their plates never reach orange or red, and their towers stay short
    all.sort_by(|a, b| a.top.total_cmp(&b.top));

    let out = root.join("models");
    std::fs::create_dir_all(&out)?;
    for e in std::fs::read_dir(&out)? {
        let p = e?.path();
        if p.extension().is_some_and(|x| x == "3mf") {
            std::fs::remove_file(p)?;
        }
    }
    let template = root.join("files/bambu-a1-settings.json");
    let project = settings::project(&template, (4.0, 110.0))?;
    let bare = project.replace("\"enable_prime_tower\": \"1\"", "\"enable_prime_tower\": \"0\"");

    // Test piece: one slot body, a fair amount of water, most relief, no red (short tower)
    let test = all.iter().enumerate().filter(|(_, p)| p.insert.len() == 1 && p.edge_water < 0.25 && (0.06..0.2).contains(&p.water) && p.top < level(RED_M))
        .max_by(|a, b| a.1.relief.total_cmp(&b.1.relief)).context("no test piece")?.0;

    let mut seating = serde_json::Map::new();
    let (mut wet_pieces, mut bodies, mut tallest_insert) = (0, 0, 0.0f64);
    let mut test_id = String::new();
    let flat = (128.0 - PIECE / 2.0, 128.0 - PIECE / 2.0);
    let mut rest = all.into_iter().enumerate().peekable();
    let mut plate_no = 0;
    while rest.peek().is_some() {
        plate_no += 1;
        let (mut pieces, mut inserts) = (Vec::new(), Vec::new());
        for slot in 0..PER_ROW * PER_ROW {
            let Some((n, p)) = rest.next() else { break };
            let (x, y) = (FIRST.0 + (slot % PER_ROW) as f64 * SPACING, FIRST.1 + (slot / PER_ROW) as f64 * SPACING);
            let mut piece = threemf::Piece { id: p.id.clone(), x, y, parts: p.parts };
            let floors: Vec<f64> = p.insert.iter().map(|i| i.0).collect();
            let mut insert = threemf::Piece { id: format!("{}-water", p.id), x, y, parts: p.insert.into_iter().map(|i| (1, i.1)).collect() };
            if !floors.is_empty() {
                wet_pieces += 1;
                bodies += floors.len();
                let tall = insert.parts.iter().flat_map(|m| m.1.verts.iter().map(|v| v[2])).fold(0.0, f64::max);
                tallest_insert = tallest_insert.max(tall);
                seating.insert(p.id.clone(), serde_json::json!(floors));
            }
            if n == test {
                test_id = p.id.clone();
                (piece.x, piece.y, insert.x, insert.y) = (flat.0, flat.1, flat.0, flat.1);
                threemf::write(&out.join(format!("test-{test_id}.3mf")), std::slice::from_ref(&piece), &project)?;
                threemf::write(&out.join(format!("test-{test_id}-no-tower.3mf")), std::slice::from_ref(&piece), &bare)?;
                threemf::write(&out.join(format!("test-{test_id}-water.3mf")), std::slice::from_ref(&insert), &bare)?;
                println!("test piece {test_id}: relief {:.1} mm, top {:.1} mm, water {:.0}%", p.relief, p.top, p.water * 100.0);
                (piece.x, piece.y, insert.x, insert.y) = (x, y, x, y);
            }
            pieces.push(piece);
            if !insert.parts.is_empty() {
                inserts.push(insert);
            }
        }
        threemf::write(&out.join(format!("plate-{plate_no}.3mf")), &pieces, &project)?;
        if !inserts.is_empty() {
            threemf::write(&out.join(format!("water-{plate_no}.3mf")), &inserts, &bare)?;
        }
    }
    std::fs::write(out.join("seating.json"), serde_json::to_string(&seating)?)?;
    println!("{} pieces on {plate_no} plates; {wet_pieces} hold water in {bodies} insert bodies, the tallest {tallest_insert:.1} mm", GRID * GRID);
    Ok(())
}
