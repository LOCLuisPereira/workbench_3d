//! Bambu project settings: a template exported by Bambu Studio, overlaid with the fully
//! resolved system profiles (the export leaves inherited values at their defaults).
use anyhow::{Context, Result};
use serde_json::{json, Map, Value};
use std::{fs, path::Path};

const PROFILES: &str = "/Applications/BambuStudio.app/Contents/Resources/profiles/BBL";
const META: [&str; 10] = ["type", "name", "inherits", "include", "from", "setting_id", "instantiation", "description", "filament_id", "compatible_printers"];

/// Purge volumes (mm3) from slot (row) to slot (column): blue, white, orange, red.
/// Going to a light colour needs more than going to a dark one.
const FLUSH: &str = "0,280,220,180,140,0,140,120,200,300,0,140,240,340,220,0";

/// A preset with its parents and includes applied; the child wins.
fn resolve(kind: &str, name: &str) -> Result<Map<String, Value>> {
    let p: Map<String, Value> = serde_json::from_slice(&fs::read(format!("{PROFILES}/{kind}/{name}.json")).with_context(|| name.to_string())?)?;
    let mut out = match p.get("inherits").and_then(Value::as_str) {
        Some(parent) => resolve(kind, parent)?,
        None => Map::new(),
    };
    for inc in p.get("include").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        out.extend(resolve(kind, inc)?);
    }
    out.extend(p);
    Ok(out)
}

pub fn project(template: &Path, tower: (f64, f64)) -> Result<String> {
    let mut s: Map<String, Value> = serde_json::from_slice(&fs::read(template)?)?;
    for (kind, name) in [("machine", "Bambu Lab A1 0.4 nozzle"), ("process", "0.20mm Standard @BBL A1")] {
        s.extend(resolve(kind, name)?.into_iter().filter(|(k, _)| !META.contains(&k.as_str())));
    }
    for (k, v) in resolve("filament", "Bambu PLA Basic @BBL A1")? {
        if !META.contains(&k.as_str()) {
            let v = match v {
                Value::Array(a) if a.len() == 1 => Value::Array(vec![a[0].clone(); 4]),
                v => v,
            };
            s.insert(k, v);
        }
    }
    let colours: Vec<String> = crate::piece::FILAMENTS.iter().map(|(_, c)| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).collect();
    s.insert("printer_settings_id".into(), json!("Bambu Lab A1 0.4 nozzle"));
    s.insert("print_settings_id".into(), json!("0.20mm Standard @BBL A1"));
    s.insert("filament_settings_id".into(), json!(vec!["Bambu PLA Basic @BBL A1"; 4]));
    s.insert("filament_colour".into(), json!(colours));
    s.insert("filament_map".into(), json!(["1", "1", "1", "1"]));
    s.insert("curr_bed_type".into(), json!("Textured PEI Plate"));
    s.insert("enable_prime_tower".into(), json!("1"));
    // half the default prime: 12.5 g to 10.5 g on a single test piece (measured with `tune`)
    s.insert("filament_prime_volume".into(), json!(["15", "15", "15", "15"]));
    s.insert("wipe_tower_x".into(), json!([tower.0.to_string()]));
    s.insert("wipe_tower_y".into(), json!([tower.1.to_string()]));
    // Saves about 27% filament over the Standard profile (measured with `tune`)
    s.insert("sparse_infill_pattern".into(), json!("lightning"));
    s.insert("sparse_infill_density".into(), json!("10%"));
    s.insert("flush_into_infill".into(), json!("1"));
    s.insert("flush_volumes_matrix".into(), json!(FLUSH.split(',').collect::<Vec<_>>()));
    Ok(serde_json::to_string_pretty(&s)?)
}
