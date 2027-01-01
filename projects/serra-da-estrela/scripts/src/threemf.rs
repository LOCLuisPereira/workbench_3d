use crate::mesh::Mesh;
use anyhow::Result;
use std::{fmt::Write as _, fs::File, io::Write, path::Path};
use zip::write::SimpleFileOptions;

pub struct Piece { pub id: String, pub x: f64, pub y: f64, pub parts: Vec<(u8, Mesh)> } // (filament 1-4, mesh)

pub fn write(path: &Path, pieces: &[Piece], settings: &str) -> Result<()> {
    let paint = ["", "4", "8", "0C", "1C"]; // Bambu per-triangle filament codes
    let (mut res, mut build, mut cfg) = (String::new(), String::new(), String::new());
    let mut next = 1;
    for p in pieces {
        let mut comps = String::new();
        let mut parts = String::new();
        for (fil, m) in &p.parts {
            write!(res, "<object id=\"{next}\" type=\"model\"><mesh><vertices>")?;
            for v in &m.verts {
                write!(res, "<vertex x=\"{:.5}\" y=\"{:.5}\" z=\"{:.5}\"/>", v[0], v[1], v[2])?;
            }
            res.push_str("</vertices><triangles>");
            for (t, c) in &m.tris {
                write!(res, "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"", t[0], t[1], t[2])?;
                if *c != 0 {
                    write!(res, " paint_color=\"{}\"", paint[*c as usize])?;
                }
                res.push_str("/>");
            }
            res.push_str("</triangles></mesh></object>\n");
            write!(comps, "<component objectid=\"{next}\"/>")?;
            write!(parts, "<part id=\"{next}\" subtype=\"normal_part\"><metadata key=\"name\" value=\"{}-{}\"/><metadata key=\"extruder\" value=\"{fil}\"/></part>", p.id, crate_name(*fil))?;
            next += 1;
        }
        writeln!(res, "<object id=\"{next}\" type=\"model\"><components>{comps}</components></object>")?;
        writeln!(build, "<item objectid=\"{next}\" transform=\"1 0 0 0 1 0 0 0 1 {} {} 0\" printable=\"1\"/>", p.x, p.y)?;
        writeln!(cfg, "<object id=\"{next}\"><metadata key=\"name\" value=\"{}\"/><metadata key=\"extruder\" value=\"1\"/>{parts}</object>", p.id)?;
        next += 1;
    }
    let model = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n<metadata name=\"Application\">BambuStudio-02.09.02.65</metadata>\n<resources>\n{res}</resources>\n<build>\n{build}</build>\n</model>\n");
    let mut z = zip::ZipWriter::new(File::create(path)?);
    let o = SimpleFileOptions::default();
    for (name, body) in [
        ("[Content_Types].xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>".to_string()),
        ("_rels/.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>".to_string()),
        ("3D/3dmodel.model", model),
        ("Metadata/project_settings.config", settings.to_string()),
        ("Metadata/model_settings.config", format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n{cfg}</config>\n")),
    ] {
        z.start_file(name, o)?;
        z.write_all(body.as_bytes())?;
    }
    z.finish()?;
    Ok(())
}

fn crate_name(f: u8) -> &'static str {
    crate::piece::FILAMENTS[f as usize - 1].0
}
