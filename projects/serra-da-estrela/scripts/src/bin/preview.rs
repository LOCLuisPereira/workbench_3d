//! Candidate puzzle areas side by side in print colours with the piece grid, to pick one.
#[path = "../data.rs"] mod data;
use std::{collections::VecDeque, fs::File, path::Path};

const LAKE: (f64, f64) = (40.3112, -7.5638); // Lago do Viriato (OpenStreetMap)
// (label, square side in km, km moved north-west on each axis) from midway between Torre and the lake
const OPTIONS: [(char, f64, f64); 3] = [('G', 24.0, 2.5), ('H', 23.0, 2.5), ('I', 22.0, 2.5)];
const PUZZLE_MM: f64 = 500.0;
const GRID: usize = 24;
const EXAGGERATION: f64 = 1.5;
const CORE_M: f64 = 1200.0; // the range is centred on its connected ground above this
const BANDS_M: [f64; 3] = [600.0, 1000.0, 1500.0]; // white, orange, red start here
const COLOURS: [[u8; 3]; 4] = [[0x1F, 0xA8, 0xC9], [0xF2, 0xF2, 0xEE], [0xFF, 0x8A, 0x1F], [0xD6, 0x20, 0x20]];
const PANEL: usize = 960; // 40 px per piece
const MARGIN: usize = 24;
const HEAD: usize = 70;

fn glyph(c: char) -> [&'static str; 7] {
    match c {
        '8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'C' => [".####", "#....", "#....", "#....", "#....", "#....", ".####"],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        '6' => [".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."],
        '0' => [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
        '2' => ["####.", "....#", "....#", ".###.", "#....", "#....", "#####"],
        '3' => ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
        '4' => ["#...#", "#...#", "#...#", "#####", "....#", "....#", "....#"],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        _ => ["....."; 7],
    }
}

fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dem = data::Dem::load(&root.join("files/data"))?;
    let water = data::water(&root.join("files/data"))?;
    let (klat, klon) = (111_000.0, 111_320.0 * data::TORRE.0.to_radians().cos());

    // Extent of the range: flood fill from the summit over ground above CORE_M, 100 m steps.
    let (s, w, n, e) = data::BBOX;
    let (nx, ny) = (((e - w) * klon / 100.0) as usize, ((n - s) * klat / 100.0) as usize);
    let at = |i: usize, j: usize| (s + j as f64 * 100.0 / klat, w + i as f64 * 100.0 / klon);
    let start = (((data::TORRE.1 - w) * klon / 100.0) as usize, ((data::TORRE.0 - s) * klat / 100.0) as usize);
    let mut seen = vec![false; nx * ny];
    seen[start.1 * nx + start.0] = true;
    let (mut queue, mut min, mut max) = (VecDeque::from([start]), start, start);
    while let Some((i, j)) = queue.pop_front() {
        min = (min.0.min(i), min.1.min(j));
        max = (max.0.max(i), max.1.max(j));
        for (a, b) in [(i + 1, j), (i.wrapping_sub(1), j), (i, j + 1), (i, j.wrapping_sub(1))] {
            if a < nx && b < ny && !seen[b * nx + a] && dem.at(at(a, b).0, at(a, b).1) >= CORE_M {
                seen[b * nx + a] = true;
                queue.push_back((a, b));
            }
        }
    }
    let middle = ((data::TORRE.0 + LAKE.0) / 2.0, (data::TORRE.1 + LAKE.1) / 2.0);
    let core: Vec<(f64, f64)> = (0..nx * ny).filter(|&k| seen[k]).map(|k| at(k % nx, k / nx)).collect();
    println!("ground above {CORE_M} m: {:.1} km west-east, {:.1} km south-north", (max.0 - min.0) as f64 / 10.0, (max.1 - min.1) as f64 / 10.0);

    let (wide, high) = (OPTIONS.len() * (PANEL + MARGIN) + MARGIN, PANEL + HEAD + MARGIN);
    let mut img = vec![250u8; wide * high * 3];
    let mut set = |x: usize, y: usize, c: [u8; 3]| {
        if x < wide && y < high {
            img[(y * wide + x) * 3..][..3].copy_from_slice(&c);
        }
    };
    for (p, (label, km, shift)) in OPTIONS.into_iter().enumerate() {
        let centre = (middle.0 + shift * 1000.0 / klat, middle.1 - shift * 1000.0 / klon);
        let side = km * 1000.0;
        let m_px = side / PANEL as f64;
        let (ox, oy) = (MARGIN + p * (PANEL + MARGIN), HEAD);
        let elev = |x: f64, y: f64| dem.at(centre.0 + y / klat, centre.1 + x / klon); // metres from centre
        for py in 0..PANEL {
            for px in 0..PANEL {
                let (x, y) = (px as f64 * m_px - side / 2.0, side / 2.0 - py as f64 * m_px);
                let h = elev(x, y);
                let (sx, sy) = ((elev(x + 40.0, y) - elev(x - 40.0, y)) / 80.0, (elev(x, y + 40.0) - elev(x, y - 40.0)) / 80.0);
                let shade = (0.75 + 0.6 * (sx - sy) / (1.0 + sx * sx + sy * sy).sqrt()).clamp(0.4, 1.1);
                // all low land is white: blue is only the base and the water
                let colour = COLOURS[BANDS_M[1..].iter().filter(|b| h >= **b).count() + 1];
                set(ox + px, oy + py, colour.map(|c| (c as f64 * shade).min(255.0) as u8));
            }
        }
        let to_px = |q: (f64, f64)| (((q.1 - centre.1) * klon + side / 2.0) / m_px, (side / 2.0 - (q.0 - centre.0) * klat) / m_px);
        let shores: Vec<_> = water.lakes.iter().flatten().cloned().collect();
        for (lines, r) in [(&water.rivers, 2i64), (&shores, 1), (&water.streams, 0)] {
            for l in lines.iter() {
                for s in l.windows(2) {
                    let (a, b) = (to_px(s[0]), to_px(s[1]));
                    let steps = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0) as usize;
                    for k in 0..=steps {
                        let t = k as f64 / steps as f64;
                        let (x, y) = ((a.0 + (b.0 - a.0) * t) as i64, (a.1 + (b.1 - a.1) * t) as i64);
                        for (dx, dy) in (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))) {
                            let (x, y) = (x + dx, y + dy);
                            if x >= 0 && y >= 0 && (x as usize) < PANEL && (y as usize) < PANEL {
                                set(ox + x as usize, oy + y as usize, [0x0B, 0x5C, 0xA8]);
                            }
                        }
                    }
                }
            }
        }
        for k in 0..=GRID {
            let a = (k * PANEL / GRID).min(PANEL - 1);
            for b in 0..PANEL {
                set(ox + a, oy + b, [40, 40, 40]);
                set(ox + b, oy + a, [40, 40, 40]);
            }
        }
        for (mark, colour) in [(data::TORRE, [0u8, 0, 0]), (LAKE, [0xFF, 0xE0, 0x00])] {
        let (tx, ty) = to_px(mark);
        for d in -12i64..=12 {
            for e in -2i64..=2 {
                set((ox as f64 + tx) as usize + d as usize, (oy as i64 + ty as i64 + e) as usize, colour);
                set((ox as i64 + tx as i64 + e) as usize, (oy as i64 + ty as i64 + d) as usize, colour);
            }
        }
        }
        for (i, ch) in format!("{label} {km} KM").chars().enumerate() {
            for (j, row) in glyph(ch).iter().enumerate() {
                for (b, c) in row.chars().enumerate() {
                    if c == '#' {
                        for d in 0..36 {
                            set(ox + (i * 6 + b) * 6 + d % 6, 14 + j * 6 + d / 6, [20, 20, 20]);
                        }
                    }
                }
            }
        }

        // numbers for the trade-off
        let tile = side / GRID as f64;
        let mm_per_m = EXAGGERATION * PUZZLE_MM / side;
        let (mut lo, mut top, mut count) = (f64::MAX, f64::MIN, [0usize; 4]);
        let mut relief: Vec<f64> = (0..GRID * GRID).map(|k| {
            let mut v: Vec<f64> = (0..256).map(|s| elev(((k % GRID) as f64 + (s % 16) as f64 / 15.0) * tile - side / 2.0, ((k / GRID) as f64 + (s / 16) as f64 / 15.0) * tile - side / 2.0)).collect();
            v.sort_by(f64::total_cmp);
            (lo, top) = (lo.min(v[0]), top.max(v[255]));
            v.iter().for_each(|h| count[BANDS_M.iter().filter(|b| *h >= **b).count()] += 1);
            (v[242] - v[12]) * mm_per_m
        }).collect();
        // nearly flat pieces by quarter; row 0 is the south edge
        let flat = |west: bool, north: bool| relief.iter().enumerate().filter(|(k, r)| **r < 3.0 && (k % GRID < GRID / 2) == west && (k / GRID >= GRID / 2) == north).count();
        println!("{label} flat pieces per quarter (of 144): NW {} NE {} SW {} SE {}", flat(true, true), flat(false, true), flat(true, false), flat(false, false));
        relief.sort_by(f64::total_cmp);
        let inside = core.iter().filter(|q| ((q.1 - centre.1) * klon).abs() <= side / 2.0 && ((q.0 - centre.0) * klat).abs() <= side / 2.0).count();
        println!("{label} centre {:.4}, {:.4}: {km} km (1:{:.0}): {lo:.0}-{top:.0} m = {:.0} mm relief; core inside {:.0}%; piece relief median {:.1} mm, flattest {:.1} mm, under 3 mm: {}; area by band {:?}%",
            centre.0, centre.1, side * 1000.0 / PUZZLE_MM, (top - lo) * mm_per_m, 100.0 * inside as f64 / core.len() as f64,
            relief[relief.len() / 2], relief[0], relief.iter().filter(|r| **r < 3.0).count(), count.map(|c| c * 100 / (GRID * GRID * 256)));
    }
    let out = root.join("docs/preview-centred.png");
    let mut enc = png::Encoder::new(File::create(&out)?, wide as u32, high as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header()?.write_image_data(&img)?;
    println!("{}", out.display());
    Ok(())
}
