//! Elevation (AWS Terrain Tiles) and water (OpenStreetMap), cached in files/data/.
use anyhow::{Context, Result};
use std::{fs, io::Read, path::Path};

pub const Z: u32 = 12; // about 29 m per sample, finer than a 0.4 mm mesh cell
pub const BBOX: (f64, f64, f64, f64) = (40.05, -8.00, 40.65, -7.15); // south, west, north, east
pub const TORRE: (f64, f64) = (40.3219, -7.6129); // summit, 1993 m

fn tile_xy(lat: f64, lon: f64) -> (f64, f64) {
    let n = (1u32 << Z) as f64;
    let r = lat.to_radians();
    ((lon + 180.0) / 360.0 * n, (1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
}

fn cached(path: &Path, fetch: impl FnOnce() -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    if let Ok(b) = fs::read(path) {
        return Ok(b);
    }
    let b = fetch()?;
    fs::create_dir_all(path.parent().context("no parent")?)?;
    fs::write(path, &b)?;
    Ok(b)
}

fn read_all(r: ureq::Response) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    r.into_reader().take(80_000_000).read_to_end(&mut v)?;
    Ok(v)
}

pub struct Dem { x0: u32, y0: u32, w: usize, h: usize, v: Vec<f32> }

impl Dem {
    pub fn load(dir: &Path) -> Result<Dem> {
        let (ax, ay) = tile_xy(BBOX.2, BBOX.1);
        let (bx, by) = tile_xy(BBOX.0, BBOX.3);
        let (x0, y0, x1, y1) = (ax as u32, ay as u32, bx as u32, by as u32);
        let (w, h) = (((x1 - x0 + 1) * 256) as usize, ((y1 - y0 + 1) * 256) as usize);
        let mut v = vec![0f32; w * h];
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let bytes = cached(&dir.join(format!("tiles/{Z}_{tx}_{ty}.png")), || {
                    let url = format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{Z}/{tx}/{ty}.png");
                    read_all(ureq::get(&url).call()?)
                })?;
                let mut reader = png::Decoder::new(&bytes[..]).read_info()?;
                let mut buf = vec![0; reader.output_buffer_size()];
                let info = reader.next_frame(&mut buf)?;
                let ch = info.color_type.samples();
                anyhow::ensure!(info.width == 256 && info.height == 256 && ch >= 3, "unexpected tile format");
                for py in 0..256 {
                    for px in 0..256 {
                        let p = &buf[(py * 256 + px) * ch..];
                        let e = p[0] as f32 * 256.0 + p[1] as f32 + p[2] as f32 / 256.0 - 32768.0;
                        v[((ty - y0) as usize * 256 + py) * w + (tx - x0) as usize * 256 + px] = e;
                    }
                }
            }
        }
        Ok(Dem { x0, y0, w, h, v })
    }

    pub fn at(&self, lat: f64, lon: f64) -> f64 {
        let (x, y) = tile_xy(lat, lon);
        let px = ((x - self.x0 as f64) * 256.0 - 0.5).clamp(0.0, (self.w - 2) as f64);
        let py = ((y - self.y0 as f64) * 256.0 - 0.5).clamp(0.0, (self.h - 2) as f64);
        let (i, j, fx, fy) = (px as usize, py as usize, px.fract(), py.fract());
        let g = |i: usize, j: usize| self.v[j * self.w + i] as f64;
        (g(i, j) * (1.0 - fx) + g(i + 1, j) * fx) * (1.0 - fy) + (g(i, j + 1) * (1.0 - fx) + g(i + 1, j + 1) * fx) * fy
    }
}

type Line = Vec<(f64, f64)>; // lat, lon
pub struct Water { pub rivers: Vec<Line>, pub streams: Vec<Line>, pub lakes: Vec<Vec<Line>> } // a lake is the lines of its shore

/// Rivers, named streams and the shorelines of lakes and reservoirs.
pub fn water(dir: &Path) -> Result<Water> {
    let (s, w, n, e) = BBOX;
    let q = format!("[out:json][timeout:180][bbox:{s},{w},{n},{e}];(way[waterway~\"^(river|stream)$\"];way[natural=water];relation[natural=water];);out geom;");
    let bytes = cached(&dir.join("water.json"), || {
        read_all(ureq::post("https://overpass-api.de/api/interpreter").set("User-Agent", "workbench-puzzle").send_form(&[("data", &q)])?)
    })?;
    let j: serde_json::Value = serde_json::from_slice(&bytes)?;
    let line = |g: &serde_json::Value| -> Line { g.as_array().map(|g| g.iter().filter_map(|p| Some((p["lat"].as_f64()?, p["lon"].as_f64()?))).collect()).unwrap_or_default() };
    let mut out = Water { rivers: vec![], streams: vec![], lakes: vec![] };
    for el in j["elements"].as_array().context("no elements")? {
        match el["tags"]["waterway"].as_str() {
            Some("river") => out.rivers.push(line(&el["geometry"])),
            Some(_) if el["tags"]["name"].is_string() => out.streams.push(line(&el["geometry"])),
            Some(_) => {}
            None if el["type"] == "relation" => out.lakes.push(el["members"].as_array().into_iter().flatten().map(|m| line(&m["geometry"])).collect()),
            None => out.lakes.push(vec![line(&el["geometry"])]),
        }
    }
    Ok(out)
}
