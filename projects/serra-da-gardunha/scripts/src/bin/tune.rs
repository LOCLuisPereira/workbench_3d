//! Slices copies of generated 3MF files with changed settings and reports time and filament.
//! Usage: tune <file.3mf>... [-- key=value ...]   (no overrides: compares the built-in variants)
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::{fs, io::{Read, Write}, path::Path, process::Command};

const BAMBU: &str = "/Applications/BambuStudio.app/Contents/MacOS/BambuStudio";
const SETTINGS: &str = "Metadata/project_settings.config";

fn variant(src: &Path, dst: &Path, set: &[(&str, &str)]) -> Result<()> {
    let mut zin = zip::ZipArchive::new(fs::File::open(src)?)?;
    let mut zout = zip::ZipWriter::new(fs::File::create(dst)?);
    for i in 0..zin.len() {
        let mut f = zin.by_index(i)?;
        let name = f.name().to_string();
        let mut body = Vec::new();
        f.read_to_end(&mut body)?;
        if name == SETTINGS {
            let mut s: Value = serde_json::from_slice(&body)?;
            for (k, v) in set.iter().filter(|s| !s.0.starts_with("--")) {
                let old = s.get(*k).with_context(|| format!("unknown setting {k}"))?;
                s[*k] = match old {
                    // "a,b,c" sets each element, a single value fills the array
                    Value::Array(a) if v.contains(',') => json!(v.split(',').collect::<Vec<_>>()),
                    Value::Array(a) => json!(vec![v; a.len()]),
                    _ => json!(v),
                };
            }
            body = serde_json::to_vec(&s)?;
        }
        zout.start_file(name, zip::write::SimpleFileOptions::default())?;
        zout.write_all(&body)?;
    }
    zout.finish()?;
    Ok(())
}

struct Stats { minutes: f64, grams: f64, changes: usize }

fn slice(file: &Path, dir: &Path) -> Result<Stats> {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir)?;
    let out = Command::new(BAMBU).args(["--slice", "0", "--outputdir"]).arg(dir).arg(file).output()?;
    anyhow::ensure!(out.status.success(), "slicing failed ({})", out.status);
    let g = fs::read_to_string(dir.join("plate_1.gcode"))?;
    fs::remove_dir_all(dir)?;
    let line = |p: &str| g.lines().find_map(|l| l.split_once(p).map(|x| x.1.trim().to_string())).with_context(|| format!("no {p}"));
    let minutes = line("total estimated time:")?.split_whitespace().map(|t| {
        let n: f64 = t[..t.len() - 1].parse().unwrap_or(0.0);
        match t.chars().last() { Some('d') => n * 1440.0, Some('h') => n * 60.0, Some('m') => n, _ => n / 60.0 }
    }).sum();
    let grams = line("total filament weight [g] :")?.split(',').filter_map(|v| v.parse::<f64>().ok()).sum();
    let changes = g.lines().filter(|l| l.trim_start().starts_with("M620 S") && l.trim_end().ends_with('A')).count();
    Ok(Stats { minutes, grams, changes })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cut = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let custom: Vec<(&str, &str)> = args.iter().skip(cut + 1).filter_map(|a| a.split_once('=')).collect();
    let variants: Vec<(&str, Vec<(&str, &str)>)> = if !custom.is_empty() {
        vec![("current", vec![]), ("custom", custom)]
    } else {
        vec![
            ("current", vec![]),
            ("gyroid 15% infill", vec![("sparse_infill_pattern", "gyroid"), ("sparse_infill_density", "15%")]),
            ("no purge into infill", vec![("flush_into_infill", "0")]),
            ("layer 0.24 mm", vec![("layer_height", "0.24")]),
            ("layer 0.28 mm", vec![("layer_height", "0.28")]),
        ]
    };
    if let Some(("--save", dir)) = variants.last().and_then(|v| v.1.iter().find(|s| s.0 == "--save").copied()) {
        let set: Vec<_> = variants.last().map(|v| v.1.iter().filter(|s| s.0 != "--save").copied().collect()).unwrap_or_default();
        fs::create_dir_all(dir)?;
        for f in &args[..cut] {
            let dst = Path::new(dir).join(Path::new(f).file_name().context("file name")?);
            variant(Path::new(f), &dst, &set)?;
            println!("{}", dst.display());
        }
        return Ok(());
    }
    let tmp = std::env::temp_dir().join("gardunha-tune");
    fs::create_dir_all(&tmp)?;
    println!("{:24} {:>9} {:>8} {:>8}", "variant", "time", "grams", "changes");
    for (name, set) in variants {
        let (mut t, mut g, mut c) = (0.0, 0.0, 0);
        let result = args[..cut].iter().try_for_each(|f| -> Result<()> {
            let copy = tmp.join("v.3mf");
            variant(Path::new(f), &copy, &set)?;
            let s = slice(&copy, &tmp.join("out"))?;
            (t, g, c) = (t + s.minutes, g + s.grams, c + s.changes);
            Ok(())
        });
        match result {
            Ok(()) => println!("{name:24} {:>6}h{:02} {g:>8.1} {c:>8}", t as u32 / 60, t as u32 % 60),
            Err(e) => println!("{name:24} {e}"),
        }
    }
    fs::remove_dir_all(tmp)?;
    Ok(())
}
