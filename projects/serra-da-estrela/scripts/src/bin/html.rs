//! Packs the generated 3MF files into web/viewer.html, written to models/viewer.html.
//! The page shows exactly what will be printed.
#[path = "../mesh.rs"] mod mesh;
#[path = "../piece.rs"] mod piece;
#[path = "../simplify.rs"] mod simplify;

use anyhow::{Context, Result};
use mesh::Mesh;
use piece::*;
use serde_json::{json, Value};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

const TOLERANCE: f64 = 0.08; // mm, coarser than the print files to keep the page light

struct Object { name: String, bed: [f64; 2], parts: Vec<(usize, Mesh)> } // (filament 0-3, mesh)

fn load(path: &Path) -> Result<Vec<Object>> {
    let mut z = zip::ZipArchive::new(File::open(path)?)?;
    let mut entry = |name: &str| -> Result<String> {
        let mut s = String::new();
        z.by_name(name)?.read_to_string(&mut s)?;
        Ok(s)
    };
    let (model, cfg) = (entry("3D/3dmodel.model")?, entry("Metadata/model_settings.config")?);
    let (model, cfg) = (roxmltree::Document::parse(&model)?, roxmltree::Document::parse(&cfg)?);
    let meta = |n: roxmltree::Node, key: &str| n.children().find(|c| c.attribute("key") == Some(key)).and_then(|c| c.attribute("value")).map(str::to_string);
    let filament: HashMap<&str, usize> = cfg.descendants().filter(|n| n.has_tag_name("part")).filter_map(|p| Some((p.attribute("id")?, meta(p, "extruder")?.parse::<usize>().ok()? - 1))).collect();
    let names: HashMap<&str, String> = cfg.descendants().filter(|n| n.has_tag_name("object")).filter_map(|o| Some((o.attribute("id")?, meta(o, "name")?))).collect();
    let objects: HashMap<&str, roxmltree::Node> = model.descendants().filter(|n| n.has_tag_name("object")).filter_map(|o| Some((o.attribute("id")?, o))).collect();
    let mut out = Vec::new();
    for item in model.descendants().filter(|n| n.has_tag_name("item")) {
        let oid = item.attribute("objectid").context("item")?;
        let t: Vec<f64> = item.attribute("transform").context("transform")?.split(' ').filter_map(|v| v.parse().ok()).collect();
        let mut parts = Vec::new();
        for comp in objects[oid].descendants().filter(|n| n.has_tag_name("component")) {
            let part = comp.attribute("objectid").context("component")?;
            let num = |n: roxmltree::Node, a: &str| n.attribute(a).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            let verts: Vec<[f64; 3]> = objects[part].descendants().filter(|n| n.has_tag_name("vertex")).map(|n| [num(n, "x"), num(n, "y"), num(n, "z")]).collect();
            let mut m = Mesh::default();
            for tri in objects[part].descendants().filter(|n| n.has_tag_name("triangle")) {
                let v = |a: &str| verts[num(tri, a) as usize];
                m.tri(v("v1"), v("v2"), v("v3"), 0);
            }
            parts.push((filament[part], m));
        }
        out.push(Object { name: names.get(oid).context("name")?.clone(), bed: [t[9], t[10]], parts });
    }
    Ok(out)
}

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

/// [colour, vertices (u16, 1/800 mm), indices, whether the indices are u32]
fn pack(colour: usize, m: Mesh) -> Value {
    let m = simplify::simplified(m, TOLERANCE);
    let verts: Vec<u8> = m.verts.iter().flat_map(|v| v.map(|c| ((c * 800.0).round().clamp(0.0, 65535.0) as u16).to_le_bytes())).flatten().collect();
    let wide = m.verts.len() > 65535;
    let indices: Vec<u8> = m.tris.iter().flat_map(|t| t.0).flat_map(|i| if wide { i.to_le_bytes().to_vec() } else { (i as u16).to_le_bytes().to_vec() }).collect();
    json!([colour, base64(&verts), base64(&indices), wide])
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let models = root.join("models");
    let seating: HashMap<String, Vec<f64>> = serde_json::from_slice(&std::fs::read(models.join("seating.json")).context("run generate first")?)?;
    let mut pieces = Vec::new();
    let mut test = String::new();
    for e in std::fs::read_dir(&models)? {
        let name = e?.file_name().to_string_lossy().to_string();
        if let Some(id) = name.strip_prefix("test-").and_then(|n| n.strip_suffix("-water.3mf")) {
            test = id.to_string();
        }
    }
    for plate in 1.. {
        let file = models.join(format!("plate-{plate}.3mf"));
        if !file.exists() {
            break;
        }
        let water = models.join(format!("water-{plate}.3mf"));
        let mut inserts: HashMap<String, Vec<(usize, Mesh)>> = if water.exists() { load(&water)?.into_iter().map(|o| (o.name.trim_end_matches("-water").to_string(), o.parts)).collect() } else { HashMap::new() };
        for o in load(&file)? {
            let col = (o.name.as_bytes()[0] - b'A') as usize;
            let row: usize = o.name[1..].parse::<usize>()? - 1;
            let top = o.parts.iter().flat_map(|p| p.1.verts.iter().map(|v| v[2])).fold(0.0, f64::max);
            let floors = seating.get(&o.name).cloned().unwrap_or_default();
            let bodies = inserts.remove(&o.name).unwrap_or_default();
            anyhow::ensure!(floors.len() == bodies.len(), "{}: inserts do not match seating.json", o.name);
            let water: Vec<Value> = floors.into_iter().zip(bodies).map(|(f, b)| json!([f, pack(b.0, b.1)])).collect();
            let body: Vec<Value> = o.parts.into_iter().map(|p| pack(p.0, p.1)).collect();
            pieces.push(json!({"id": o.name, "plate": plate, "bed": o.bed, "at": [col as f64 * PIECE + GAP, (GRID - 1 - row) as f64 * PIECE + GAP], "top": top, "body": body, "water": water}));
        }
    }
    anyhow::ensure!(pieces.len() == GRID * GRID, "found {} pieces", pieces.len());
    let data = json!({"test": test, "colours": FILAMENTS.map(|f| f.1), "pieces": pieces});
    let page = std::fs::read_to_string(root.join("scripts/web/viewer.html"))?.replace("/*DATA*/null", &data.to_string());
    let out = models.join("viewer.html");
    std::fs::write(&out, page)?;
    println!("{} ({} MB)", out.display(), std::fs::metadata(&out)?.len() / 1_000_000);
    Ok(())
}
