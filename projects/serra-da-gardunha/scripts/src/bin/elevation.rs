//! Elevation map of the wider area with the proposed puzzle square, to approve before generating.
#[path = "../data.rs"] mod data;
use gardunha::*;
use std::{fs::File, path::Path};

const SIDE_M: f64 = 12_000.0;
const CENTRE: (f64, f64) = (40.0846, -7.4921);
const M_PX: f64 = 20.0; // metres per pixel
const VIEW_M: f64 = 22_000.0;

fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dem = data::Dem::load(&root.join("files/data"))?;
    let n = (VIEW_M / M_PX) as usize;
    let (dlat, dlon) = (1.0 / 111_000.0, 1.0 / (111_320.0 * CENTRE.0.to_radians().cos()));
    // metres east and north of the centre
    let elev = |x: f64, y: f64| dem.at(CENTRE.0 + y * dlat, CENTRE.1 + x * dlon);
    let mut img = vec![0u8; n * n * 3];
    let half = SIDE_M / 2.0;
    // same rule as the print: blue is the lowest 60 m inside the square
    let at = |i: usize| i as f64 * SIDE_M / 800.0 - half;
    let low = (0..801 * 801).map(|k| elev(at(k % 801), at(k / 801))).fold(f64::MAX, f64::min);
    for side in [12_000.0, 14_000.0, SIDE_M] {
        let t = side / GRID as f64;
        let mut rel: Vec<f64> = (0..GRID * GRID).map(|k| {
            let v: Vec<f64> = (0..400).map(|s| elev(((k % GRID) as f64 + (s % 20) as f64 / 19.0) * t - side / 2.0, ((k / GRID) as f64 + (s / 20) as f64 / 19.0) * t - side / 2.0)).collect();
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        }).collect();
        rel.sort_by(f64::total_cmp);
        let mm = |r: f64| r * 1.5 / (side / 250.0);
        println!("{} km: flattest piece {:.1} mm, median {:.1} mm, pieces under 3 mm: {}", side / 1000.0, mm(rel[0]), mm(rel[rel.len() / 2]), rel.iter().filter(|r| mm(**r) < 3.0).count());
    }
    println!("lowest point {low:.0} m, blue below {:.0} m", low + 60.0);
    for py in 0..n {
        for px in 0..n {
            let (x, y) = (px as f64 * M_PX - VIEW_M / 2.0, VIEW_M / 2.0 - py as f64 * M_PX);
            let e = elev(x, y);
            let (sx, sy) = ((elev(x + 30.0, y) - elev(x - 30.0, y)) / 60.0, (elev(x, y + 30.0) - elev(x, y - 30.0)) / 60.0);
            let shade = (0.75 + 0.6 * (sx - sy) / (1.0 + sx * sx + sy * sy).sqrt()).clamp(0.4, 1.1);
            let base = FILAMENTS[if e >= 950.0 { 3 } else if e >= 700.0 { 2 } else if e >= low + 60.0 { 1 } else { 0 }].1;
            let contour = (e / 100.0).floor() != (elev(x + M_PX, y) / 100.0).floor() || (e / 100.0).floor() != (elev(x, y - M_PX) / 100.0).floor();
            let outside = x.abs() > half || y.abs() > half;
            let k = shade * if contour { 0.75 } else { 1.0 } * if outside { 0.45 } else { 1.0 };
            for c in 0..3 {
                img[(py * n + px) * 3 + c] = (base[c] as f64 * k).min(255.0) as u8;
            }
        }
    }
    let to_px = |x: f64, y: f64| (((x + VIEW_M / 2.0) / M_PX) as i64, ((VIEW_M / 2.0 - y) / M_PX) as i64);
    let mut rect = |x: i64, y: i64, w: i64, h: i64, c: [u8; 3]| {
        for j in y.max(0)..(y + h).min(n as i64) {
            for i in x.max(0)..(x + w).min(n as i64) {
                img[(j as usize * n + i as usize) * 3..][..3].copy_from_slice(&c);
            }
        }
    };
    let tile = SIDE_M / GRID as f64;
    for k in 0..=GRID {
        let at = k as f64 * tile - half;
        let w = if k == 0 || k == GRID { 5 } else { 2 };
        let (vx, vy) = to_px(at, half);
        rect(vx - w / 2, vy, w, (SIDE_M / M_PX) as i64, [20, 20, 20]);
        let (hx, hy) = to_px(-half, at);
        rect(hx, hy - w / 2, (SIDE_M / M_PX) as i64, w, [20, 20, 20]);
    }
    let mut text = |cx: i64, cy: i64, s: &str, scale: i64| {
        let w = s.len() as i64 * 6 * scale - scale;
        rect(cx - w / 2 - 3, cy - 7 * scale / 2 - 3, w + 6, 7 * scale + 6, [20, 20, 20]);
        for (i, ch) in s.chars().enumerate() {
            for (j, row) in glyph(ch).iter().enumerate() {
                for (b, c) in row.chars().enumerate() {
                    if c == '#' {
                        rect(cx - w / 2 + (i as i64 * 6 + b as i64) * scale, cy - 7 * scale / 2 + j as i64 * scale, scale, scale, [255, 255, 255]);
                    }
                }
            }
        }
    };
    for row in 0..GRID {
        for col in 0..GRID {
            let (x, y) = to_px(col as f64 * tile - half, half - row as f64 * tile);
            text(x + 20, y + 16, &piece_id(col, row), 2);
        }
    }
    let spot = |lat: f64, lon: f64| to_px((lon - CENTRE.1) / dlon, (lat - CENTRE.0) / dlat);
    let marks = std::env::args().skip(1).collect::<Vec<_>>();
    for (i, m) in marks.iter().enumerate() {
        let (lat, lon) = m.split_once(',').ok_or_else(|| anyhow::anyhow!("lat,lon"))?;
        let (x, y) = spot(lat.parse()?, lon.parse()?);
        text(x, y, &(i + 1).to_string(), 3);
    }
    let out = root.join(format!("docs/elevation-{}km.png", SIDE_M / 1000.0));
    let mut enc = png::Encoder::new(File::create(&out)?, n as u32, n as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header()?.write_image_data(&img)?;
    println!("{}", out.display());
    Ok(())
}
