//! Labelled topographic map of the puzzle area, written as SVG to docs/.
#[path = "../data.rs"] mod data;
use anyhow::{Context, Result};
use gardunha::*;
use serde_json::Value;
use std::{fmt::Write as _, fs, path::Path};

const SIDE_M: f64 = 12_000.0;
const VIEW_M: f64 = 13_600.0;
const CENTRE: (f64, f64) = (40.0846, -7.4921);
const PX: f64 = 1360.0; // map size, 10 m per pixel
const PANEL: f64 = 300.0;

fn base64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Hypsometric tint, green lowland to pale summit.
fn tint(e: f64) -> [f64; 3] {
    const STOPS: [(f64, [f64; 3]); 6] = [
        (300.0, [150.0, 186.0, 140.0]), (450.0, [196.0, 212.0, 150.0]), (600.0, [236.0, 220.0, 155.0]),
        (800.0, [214.0, 170.0, 110.0]), (1000.0, [170.0, 122.0, 90.0]), (1230.0, [225.0, 215.0, 208.0]),
    ];
    let i = STOPS.iter().position(|s| s.0 > e).unwrap_or(STOPS.len() - 1).max(1);
    let (a, b) = (STOPS[i - 1], STOPS[i]);
    let t = ((e - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * t)
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dem = data::Dem::load(&root.join("files/data"))?;
    let water = data::water(&root.join("files/data"))?;
    let features: Value = serde_json::from_slice(&data::features(&root.join("files/data"))?)?;
    let elements = features["elements"].as_array().context("elements")?;

    let (dlat, dlon) = (1.0 / 111_000.0, 1.0 / (111_320.0 * CENTRE.0.to_radians().cos()));
    let ppm = PX / VIEW_M; // pixels per metre
    let spot = |lat: f64, lon: f64| ((lon - CENTRE.1) / dlon * ppm + PX / 2.0, PX / 2.0 - (lat - CENTRE.0) / dlat * ppm);
    let elev = |px: f64, py: f64| dem.at(CENTRE.0 + (PX / 2.0 - py) / ppm * dlat, CENTRE.1 + (px - PX / 2.0) / ppm * dlon);

    // shaded relief
    let n = PX as usize;
    let mut img = Vec::with_capacity(n * n * 3);
    for y in 0..n {
        for x in 0..n {
            let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
            let (sx, sy) = ((elev(x + 3.0, y) - elev(x - 3.0, y)) / 60.0, (elev(x, y - 3.0) - elev(x, y + 3.0)) / 60.0);
            let shade = (0.78 + 0.55 * (sx - sy) / (1.0 + sx * sx + sy * sy).sqrt() + 0.22 / (1.0 + sx * sx + sy * sy).sqrt()).clamp(0.5, 1.12);
            img.extend(tint(elev(x, y)).map(|c| (c * shade).min(255.0) as u8));
        }
    }
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, n as u32, n as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header()?.write_image_data(&img)?;
    }

    let mut s = String::new();
    write!(s, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{PX}\" viewBox=\"0 0 {w} {PX}\" font-family=\"Helvetica, Arial, sans-serif\"><rect width=\"{w}\" height=\"{PX}\" fill=\"#fbfaf6\"/>", w = PX + PANEL)?;
    write!(s, "<clipPath id=\"map\"><rect width=\"{PX}\" height=\"{PX}\"/></clipPath><g clip-path=\"url(#map)\"><image width=\"{PX}\" height=\"{PX}\" href=\"data:image/png;base64,{}\"/>", base64(&png_bytes))?;

    // contour lines by marching squares
    const STEP: usize = 4;
    let cells = n / STEP;
    let grid: Vec<f64> = (0..(cells + 1) * (cells + 1)).map(|k| elev((k % (cells + 1) * STEP) as f64, (k / (cells + 1) * STEP) as f64)).collect();
    let (mut thin, mut bold) = (String::new(), String::new());
    let mut labels: Vec<(f64, f64, u32)> = Vec::new();
    for level in (350..=1200).step_by(50) {
        let l = level as f64 + 0.01;
        for j in 0..cells {
            for i in 0..cells {
                let at = |i: usize, j: usize| grid[j * (cells + 1) + i];
                let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let mut cross = Vec::new();
                for k in 0..4 {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    let (va, vb) = (at(a.0, a.1), at(b.0, b.1));
                    if (va < l) != (vb < l) {
                        let t = (l - va) / (vb - va);
                        cross.push(((a.0 as f64 + (b.0 as f64 - a.0 as f64) * t) * STEP as f64, (a.1 as f64 + (b.1 as f64 - a.1 as f64) * t) * STEP as f64));
                    }
                }
                for p in cross.chunks_exact(2) {
                    let d = if level % 200 == 0 { &mut bold } else { &mut thin };
                    write!(d, "M{:.1} {:.1}L{:.1} {:.1}", p[0].0, p[0].1, p[1].0, p[1].1)?;
                    let (x, y) = p[0];
                    if level % 200 == 0 && x > 60.0 && y > 60.0 && x < PX - 60.0 && y < PX - 60.0 && labels.iter().all(|q| (q.0 - x).hypot(q.1 - y) > 260.0) {
                        labels.push((x, y, level));
                    }
                }
            }
        }
    }
    write!(s, "<g fill=\"none\" stroke=\"#6b4a2b\"><path d=\"{thin}\" stroke-width=\"0.5\" opacity=\"0.45\"/><path d=\"{bold}\" stroke-width=\"1.2\" opacity=\"0.7\"/></g>")?;

    // water and roads
    let line = |pts: &[(f64, f64)]| pts.iter().enumerate().map(|(i, p)| { let q = spot(p.0, p.1); format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, q.0, q.1) }).collect::<String>();
    for l in &water.lakes {
        write!(s, "<path d=\"{}Z\" fill=\"#7fc3e8\" stroke=\"#2b7bb0\" stroke-width=\"0.8\"/>", line(l))?;
    }
    for (set, width) in [(&water.rivers, 3.0), (&water.streams, 1.4)] {
        for l in set.iter() {
            write!(s, "<path d=\"{}\" fill=\"none\" stroke=\"#2b7bb0\" stroke-width=\"{width}\"/>", line(l))?;
        }
    }
    for e in elements.iter().filter(|e| e["type"] == "way") {
        let pts: Vec<(f64, f64)> = e["geometry"].as_array().into_iter().flatten().filter_map(|p| Some((p["lat"].as_f64()?, p["lon"].as_f64()?))).collect();
        let (w, c) = match e["tags"]["highway"].as_str() {
            Some("motorway" | "trunk") => (4.0, "#c0392b"),
            Some("primary" | "secondary") => (3.0, "#d9822b"),
            _ => (1.8, "#ffffff"),
        };
        let d = line(&pts);
        write!(s, "<path d=\"{d}\" fill=\"none\" stroke=\"#444\" stroke-width=\"{}\" opacity=\"0.6\"/><path d=\"{d}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"{w}\"/>", w + 1.2)?;
    }
    for (x, y, l) in &labels {
        write!(s, "<text x=\"{x:.0}\" y=\"{y:.0}\" font-size=\"12\" fill=\"#4a3015\" stroke=\"#fff\" stroke-width=\"3\" paint-order=\"stroke\" text-anchor=\"middle\">{l} m</text>")?;
    }

    // puzzle square and pieces
    let half = SIDE_M / 2.0 * ppm;
    let (o, side, tile) = (PX / 2.0 - half, half * 2.0, half * 2.0 / GRID as f64);
    write!(s, "<path d=\"M0 0H{PX}V{PX}H0ZM{o} {o}v{side}h{side}v-{side}Z\" fill=\"#fff\" fill-opacity=\"0.5\" fill-rule=\"evenodd\"/><g stroke=\"#111\" fill=\"none\"><rect x=\"{o}\" y=\"{o}\" width=\"{side}\" height=\"{side}\" stroke-width=\"3\"/>")?;
    for k in 1..GRID {
        let a = o + k as f64 * tile;
        write!(s, "<path d=\"M{a:.1} {o}v{side}M{o} {a:.1}h{side}\" stroke-width=\"0.9\" stroke-dasharray=\"6 4\"/>")?;
    }
    s.push_str("</g>");
    for row in 0..GRID {
        for col in 0..GRID {
            write!(s, "<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"15\" font-weight=\"bold\" fill=\"#111\" opacity=\"0.6\">{}</text>", o + col as f64 * tile + 5.0, o + row as f64 * tile + 17.0, piece_id(col, row))?;
        }
    }

    // places and peaks, most important first; a label that would overlap is left out
    let rank = |e: &Value| match e["tags"]["place"].as_str() {
        Some("city") => 0,
        Some("town") => 1,
        _ if e["tags"]["name"] == "Gardunha" => 1,
        Some("village") => 2,
        Some("hamlet") => 4,
        _ => 3,
    };
    let mut points: Vec<&Value> = elements.iter().filter(|e| e["type"] == "node" && e["tags"]["name"].is_string()).collect();
    points.sort_by_key(|e| rank(e));
    let mut used: Vec<[f64; 4]> = Vec::new();
    let mut skipped = Vec::new();
    for e in points {
        let (x, y) = spot(e["lat"].as_f64().context("lat")?, e["lon"].as_f64().context("lon")?);
        if !(0.0..PX).contains(&x) || !(0.0..PX).contains(&y) {
            continue;
        }
        let name = e["tags"]["name"].as_str().unwrap_or("");
        let peak = e["tags"]["natural"] == "peak";
        let (size, weight) = match rank(e) { 0 => (30.0, "bold"), 1 => (22.0, "bold"), 2 => (18.0, "bold"), 3 => (16.0, "normal"), _ => (13.0, "normal") };
        if peak {
            write!(s, "<path d=\"M{x:.0} {:.0}l8 14h-16Z\" fill=\"#111\" stroke=\"#fff\"/>", y - 9.0)?;
        } else {
            write!(s, "<circle cx=\"{x:.0}\" cy=\"{y:.0}\" r=\"{}\" fill=\"#fff\" stroke=\"#111\" stroke-width=\"2\"/>", size / 5.0)?;
        }
        let text = match e["tags"]["ele"].as_str() { Some(h) if peak => format!("{name} {h} m"), _ => name.to_string() };
        let w = text.chars().count() as f64 * size * 0.55;
        let free = [(x + 9.0, y + size * 0.35), (x - 9.0 - w, y + size * 0.35), (x - w / 2.0, y - 12.0), (x - w / 2.0, y + size + 8.0)].into_iter().find(|&(lx, ly)| {
            lx > 2.0 && lx + w < PX - 2.0 && ly - size > 2.0 && ly < PX - 2.0 && used.iter().all(|r| lx > r[2] || lx + w < r[0] || ly - size > r[3] || ly < r[1])
        });
        let Some((lx, ly)) = free else {
            skipped.push(name.to_string());
            continue;
        };
        used.push([lx, ly - size, lx + w, ly]);
        write!(s, "<text x=\"{lx:.0}\" y=\"{ly:.0}\" font-size=\"{size}\" font-weight=\"{weight}\" fill=\"#111\" stroke=\"#fff\" stroke-width=\"4\" paint-order=\"stroke\">{}</text>", esc(&text))?;
    }
    s.push_str("</g>");

    // side panel
    let x = PX + 24.0;
    write!(s, "<g fill=\"#111\"><text x=\"{x}\" y=\"48\" font-size=\"28\" font-weight=\"bold\">Serra da Gardunha</text><text x=\"{x}\" y=\"76\" font-size=\"15\">Castelo Branco district, Portugal</text><text x=\"{x}\" y=\"100\" font-size=\"15\">Puzzle square: 12 x 12 km, {GRID} x {GRID}</text>")?;
    write!(s, "<text x=\"{x}\" y=\"150\" font-size=\"18\" font-weight=\"bold\">Elevation</text>")?;
    for (i, e) in [1200.0, 1100.0, 1000.0, 900.0, 800.0, 700.0, 600.0, 500.0, 400.0].iter().enumerate() {
        let c = tint(*e);
        let y = 164.0 + i as f64 * 30.0;
        write!(s, "<rect x=\"{x}\" y=\"{y}\" width=\"46\" height=\"30\" fill=\"rgb({:.0},{:.0},{:.0})\"/><text x=\"{}\" y=\"{}\" font-size=\"15\">{e} m</text>", c[0], c[1], c[2], x + 58.0, y + 20.0)?;
    }
    write!(s, "<text x=\"{x}\" y=\"470\" font-size=\"15\">Contours every 50 m,</text><text x=\"{x}\" y=\"490\" font-size=\"15\">heavy every 200 m</text>")?;
    for (i, (c, t)) in [("#2b7bb0", "River or named stream"), ("#d9822b", "Main road"), ("#999", "Local road")].iter().enumerate() {
        let y = 530.0 + i as f64 * 28.0;
        write!(s, "<path d=\"M{x} {y}h46\" stroke=\"{c}\" stroke-width=\"4\"/><text x=\"{}\" y=\"{}\" font-size=\"15\">{t}</text>", x + 58.0, y + 5.0)?;
    }
    let bar = 2000.0 * ppm;
    write!(s, "<path d=\"M{x} 660h{bar}M{x} 650v20M{} 650v20\" stroke=\"#111\" stroke-width=\"3\" fill=\"none\"/><text x=\"{x}\" y=\"694\" font-size=\"15\">2 km</text>", x + bar)?;
    write!(s, "<path d=\"M{} 730l14 44l-14-10l-14 10Z\"/><text x=\"{}\" y=\"798\" font-size=\"18\" font-weight=\"bold\" text-anchor=\"middle\">N</text>", x + 20.0, x + 20.0)?;
    write!(s, "<text x=\"{x}\" y=\"{}\" font-size=\"12\">Elevation: AWS Terrain Tiles</text><text x=\"{x}\" y=\"{}\" font-size=\"12\">Map data © OpenStreetMap contributors</text></g></svg>", PX - 40.0, PX - 20.0)?;

    let out = root.join("docs/topographic-map.svg");
    fs::write(&out, s)?;
    println!("{}\nlabels left out: {}", out.display(), skipped.join(", "));
    Ok(())
}
