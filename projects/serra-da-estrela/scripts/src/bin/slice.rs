//! Slices every file in models/ with the Bambu Studio CLI and writes time and filament to docs/slicing.md.
use anyhow::{Context, Result};
use std::{fmt::Write as _, fs, path::Path, process::Command};

const BAMBU: &str = "/Applications/BambuStudio.app/Contents/MacOS/BambuStudio";

fn slice(file: &Path, dir: &Path) -> Result<(f64, f64, usize)> {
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
    Ok((minutes, grams, changes))
}

fn time(m: f64) -> String {
    format!("{} h {:02}", m as u32 / 60, m as u32 % 60)
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files: Vec<_> = fs::read_dir(root.join("models"))?.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "3mf")).collect();
    // natural order: plate-2 before plate-10
    files.sort_by_key(|p| {
        let n = p.file_stem().unwrap().to_string_lossy().to_string();
        let (a, b) = n.rsplit_once('-').unwrap_or((&n, ""));
        (a.to_string(), b.parse::<u32>().unwrap_or(0), n.clone())
    });
    let tmp = std::env::temp_dir().join("estrela-slice");
    let mut report = String::from("# Slicer estimates\n\nBambu Studio CLI, A1, 0.20 mm.\n\n| File | Time | Filament | Filament changes |\n|---|---|---|---|\n");
    let (mut t, mut g, mut c) = (0.0, 0.0, 0);
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy();
        match slice(f, &tmp) {
            Ok((m, grams, changes)) => {
                println!("{name}: {} {grams:.1} g {changes} changes", time(m));
                writeln!(report, "| `{name}` | {} | {grams:.1} g | {changes} |", time(m))?;
                if !name.starts_with("test-") {
                    (t, g, c) = (t + m, g + grams, c + changes);
                }
            }
            Err(e) => {
                println!("{name}: FAILED {e}");
                writeln!(report, "| `{name}` | failed: {e} | | |")?;
            }
        }
        use std::io::Write as _;
        std::io::stdout().flush()?;
    }
    writeln!(report, "\nFull set without tests: {}, {g:.0} g, {c} filament changes.", time(t))?;
    println!("SET {} {g:.0} g {c} changes", time(t));
    fs::create_dir_all(root.join("docs"))?;
    fs::write(root.join("docs/slicing.md"), report)?;
    Ok(())
}
