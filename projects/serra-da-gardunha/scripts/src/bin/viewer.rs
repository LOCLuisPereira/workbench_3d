//! Puzzle viewer. Reads the generated 3MF plates, so it shows exactly what will be printed.
use anyhow::{Context, Result};
use gardunha::*;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

type V = [f32; 3];
struct Piece { id: String, plate: usize, plate_pos: [f32; 2], tris: Vec<([V; 3], u8)>, height: f32 }

/// Terrain heights of a piece on its vertex grid, to lay the water strips into the grooves.
fn heights(p: &Piece) -> (Vec<f32>, f32) {
    let step = (PIECE - 2.0 * GAP) as f32 / 124.0;
    let mut h = vec![0.0f32; 125 * 125];
    for v in p.tris.iter().flat_map(|t| t.0) {
        let k = |a: f32| ((a / step).round() as usize).min(124);
        let cell = &mut h[k(v[1]) * 125 + k(v[0])];
        *cell = cell.max(v[2]);
    }
    (h, step)
}

fn drape(piece: &Piece, strips: &Piece) -> Vec<([V; 3], u8)> {
    let (h, step) = heights(piece);
    let at = |x: f32, y: f32| {
        let (fx, fy) = ((x / step).clamp(0.0, 123.999), (y / step).clamp(0.0, 123.999));
        let (i, j, u, v) = (fx as usize, fy as usize, fx.fract(), fy.fract());
        let g = |i: usize, j: usize| h[j * 125 + i];
        (g(i, j) * (1.0 - u) + g(i + 1, j) * u) * (1.0 - v) + (g(i, j + 1) * (1.0 - u) + g(i + 1, j + 1) * u) * v
    };
    strips.tris.iter().map(|(t, c)| (t.map(|q| [q[0], q[1], at(q[0], q[1]) + q[2]]), *c)).collect()
}

fn entry(z: &mut zip::ZipArchive<File>, name: &str) -> Result<String> {
    let mut s = String::new();
    z.by_name(name)?.read_to_string(&mut s)?;
    Ok(s)
}

fn load(path: &Path, plate: usize) -> Result<Vec<Piece>> {
    let mut z = zip::ZipArchive::new(File::open(path).with_context(|| format!("{} (run generate first)", path.display()))?)?;
    let model = entry(&mut z, "3D/3dmodel.model")?;
    let cfg = entry(&mut z, "Metadata/model_settings.config")?;
    let (model, cfg) = (roxmltree::Document::parse(&model)?, roxmltree::Document::parse(&cfg)?);
    let meta = |n: roxmltree::Node, key: &str| n.children().find(|c| c.attribute("key") == Some(key)).and_then(|c| c.attribute("value")).map(str::to_string);
    let extruder: HashMap<&str, u8> = cfg.descendants().filter(|n| n.has_tag_name("part"))
        .filter_map(|p| Some((p.attribute("id")?, meta(p, "extruder")?.parse().ok()?))).collect();
    let names: HashMap<&str, String> = cfg.descendants().filter(|n| n.has_tag_name("object"))
        .filter_map(|o| Some((o.attribute("id")?, meta(o, "name")?))).collect();
    let objects: HashMap<&str, roxmltree::Node> = model.descendants().filter(|n| n.has_tag_name("object"))
        .filter_map(|o| Some((o.attribute("id")?, o))).collect();
    let mut out = Vec::new();
    for item in model.descendants().filter(|n| n.has_tag_name("item")) {
        let oid = item.attribute("objectid").context("item")?;
        let t: Vec<f32> = item.attribute("transform").context("transform")?.split(' ').filter_map(|v| v.parse().ok()).collect();
        let mut piece = Piece { id: names.get(oid).context("name")?.clone(), plate, plate_pos: [t[9], t[10]], tris: vec![], height: 0.0 };
        for comp in objects[oid].descendants().filter(|n| n.has_tag_name("component")) {
            let part = comp.attribute("objectid").context("component")?;
            let mesh = objects[part];
            let num = |n: roxmltree::Node, a: &str| n.attribute(a).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            let verts: Vec<V> = mesh.descendants().filter(|n| n.has_tag_name("vertex")).map(|n| [num(n, "x"), num(n, "y"), num(n, "z")]).collect();
            for tri in mesh.descendants().filter(|n| n.has_tag_name("triangle")) {
                let idx = |a: &str| tri.attribute(a).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                let colour = match tri.attribute("paint_color") {
                    Some("4") => 1,
                    Some("8") => 2,
                    Some("0C") => 3,
                    Some("1C") => 4,
                    _ => extruder[part],
                };
                let p = [verts[idx("v1")], verts[idx("v2")], verts[idx("v3")]];
                piece.height = p.iter().fold(piece.height, |h, v| h.max(v[2]));
                piece.tris.push((p, colour - 1));
            }
        }
        out.push(piece);
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { Assembled, Plates, Single }

struct View { mode: Mode, yaw: f32, tilt: f32, zoom: f32, pan: [f32; 2], flipped: bool, explode: f32, selected: usize, labels: bool, inlays: bool }

struct Frame { w: usize, h: usize, px: Vec<u32>, depth: Vec<f32>, ids: Vec<u8> }

impl Frame {
    fn new(w: usize, h: usize) -> Frame {
        Frame { w, h, px: vec![0; w * h], depth: vec![0.0; w * h], ids: vec![0; w * h] }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in y.max(0)..(y + h).min(self.h as i32) {
            for i in x.max(0)..(x + w).min(self.w as i32) {
                self.px[j as usize * self.w + i as usize] = c;
            }
        }
    }
    fn label(&mut self, cx: f32, cy: f32, text: &str) {
        let s = 2;
        let w = text.len() as i32 * 6 * s - s;
        let (x0, y0) = (cx as i32 - w / 2, cy as i32 - 7 * s / 2);
        self.rect(x0 - 3, y0 - 3, w + 6, 7 * s + 6, 0x101418);
        for (n, ch) in text.chars().enumerate() {
            for (j, row) in glyph(ch).iter().enumerate() {
                for (i, c) in row.chars().enumerate() {
                    if c == '#' {
                        self.rect(x0 + (n as i32 * 6 + i as i32) * s, y0 + j as i32 * s, s, s, 0xFFFFFF);
                    }
                }
            }
        }
    }
    fn triangle(&mut self, p: [V; 3], colour: u32, id: u8) {
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area >= 0.0 {
            return; // back face (screen y points down)
        }
        let min = |k: usize| p[0][k].min(p[1][k]).min(p[2][k]);
        let max = |k: usize| p[0][k].max(p[1][k]).max(p[2][k]);
        let (x0, x1) = (min(0).max(0.0) as usize, (max(0).ceil().max(0.0) as usize).min(self.w));
        let (y0, y1) = (min(1).max(0.0) as usize, (max(1).ceil().max(0.0) as usize).min(self.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: V, b: V| ((b[0] - a[0]) * (fy - a[1]) - (b[1] - a[1]) * (fx - a[0])) / area;
                let (w2, w0, w1) = (edge(p[0], p[1]), edge(p[1], p[2]), edge(p[2], p[0]));
                if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                    let z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                    let k = y * self.w + x;
                    if z > self.depth[k] {
                        (self.depth[k], self.px[k], self.ids[k]) = (z, colour, id);
                    }
                }
            }
        }
    }
}

fn render(f: &mut Frame, pieces: &[Piece], loose: &[Piece], draped: &[Vec<([V; 3], u8)>], v: &View) {
    f.px.fill(0x2B3038);
    f.depth.fill(f32::MIN);
    f.ids.fill(0);
    let plates = pieces.iter().chain(loose).map(|p| p.plate + 1).max().unwrap_or(1);
    // print plates are shown three to a row
    let plate_at = |n: usize| [(n % 3) as f32 * 276.0, -((n / 3) as f32) * 276.0];
    let half = GRID as f32 * PIECE as f32 / 2.0;
    // world position of each shown piece's corner, and the centre of the scene
    let (place, centre, span): (Vec<Option<[f32; 2]>>, [f32; 2], f32) = match v.mode {
        Mode::Assembled => (pieces.iter().map(|p| {
            let (col, row) = ((p.id.as_bytes()[0] - b'A') as f32, (p.id.as_bytes()[1] - b'1') as f32);
            let at = |i: f32| i * PIECE as f32 * (1.0 + v.explode) + GAP as f32;
            Some([at(col), at(GRID as f32 - 1.0 - row)])
        }).collect(), [half * (1.0 + v.explode) - v.explode * PIECE as f32 / 2.0; 2], half * 2.0 * (1.0 + v.explode)),
        Mode::Plates => (pieces.iter().map(|p| Some([p.plate_pos[0] + plate_at(p.plate)[0], p.plate_pos[1] + plate_at(p.plate)[1]])).collect(), [404.0, 128.0 - 138.0 * ((plates - 1) / 3) as f32], 820.0),
        Mode::Single => (pieces.iter().enumerate().map(|(i, _)| (i == v.selected).then_some([0.0, 0.0])).collect(), [PIECE as f32 / 2.0; 2], PIECE as f32 * 1.2),
    };
    let fit = if v.mode == Mode::Plates { f.w.min(f.h * 3 / 2) } else { f.w.min(f.h) };
    let scale = (fit as f32 * 0.9 / span) * v.zoom;
    let (sy, cy) = v.yaw.sin_cos();
    let (st, ct) = v.tilt.sin_cos();
    let (w, h) = (f.w as f32, f.h as f32);
    // model space to screen x, y and depth (larger is nearer)
    let project = |p: V| -> V {
        let (mut x, y, mut z) = (p[0] - centre[0], p[1] - centre[1], p[2] - 10.0);
        if v.flipped {
            (x, z) = (-x, -z);
        }
        let (x, y) = (x * cy - y * sy, x * sy + y * cy);
        let (y, z) = (y * ct + z * st, z * ct - y * st);
        [w / 2.0 + x * scale + v.pan[0], h / 2.0 - y * scale + v.pan[1], z]
    };
    if v.mode == Mode::Plates {
        for n in 0..plates {
            let c = |x: f32, y: f32| project([x + plate_at(n)[0], y + plate_at(n)[1], -0.2]);
            let (a, b, cc, d) = (c(0.0, 0.0), c(256.0, 0.0), c(256.0, 256.0), c(0.0, 256.0));
            f.triangle([a, b, cc], 0x3A414C, 0);
            f.triangle([a, cc, d], 0x3A414C, 0);
        }
    }
    let mut draw: Vec<(usize, [f32; 2], &[([V; 3], u8)])> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        let Some(at) = place[i] else { continue };
        draw.push((i, at, &p.tris));
        if v.inlays && v.mode != Mode::Plates {
            draw.push((i, at, &draped[i]));
        }
    }
    if v.mode == Mode::Plates {
        for p in loose {
            let o = plate_at(p.plate);
            draw.push((usize::MAX - usize::from(p.id.ends_with("-tag")), [p.plate_pos[0] + o[0], p.plate_pos[1] + o[1]], &p.tris));
        }
    }
    for (i, at, tris) in draw {
        for (t, c) in tris {
            let world = t.map(|q| [q[0] + at[0], q[1] + at[1], q[2]]);
            let s = world.map(&project);
            // flat shading from the screen-space normal
            let e = |a: usize| [(s[a][0] - s[0][0]) / scale, -(s[a][1] - s[0][1]) / scale, s[a][2] - s[0][2]];
            let (a, b) = (e(1), e(2));
            let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            let light = 0.35 + 0.65 * ((-0.4 * n[0] + 0.5 * n[1] + 0.75 * n[2]) / len).max(0.0);
            let boost = if i == v.selected && v.mode != Mode::Single { 1.18 } else { 1.0 };
            // darken the engraved recess so it shows when seen straight on
            let recess = if (v.flipped || i == usize::MAX - 1) && t.iter().all(|q| (q[2] - 0.6).abs() < 0.01) { 0.45 } else { 1.0 };
            let rgb = FILAMENTS[*c as usize].1.map(|k| (k as f32 * light * boost * recess).min(255.0) as u32);
            f.triangle(s, rgb[0] << 16 | rgb[1] << 8 | rgb[2], if i < pieces.len() { i as u8 + 1 } else { 0 });
        }
    }
    if v.labels && !v.flipped {
        for (i, p) in pieces.iter().enumerate() {
            let Some(at) = place[i] else { continue };
            let s = project([at[0] + PIECE as f32 / 2.0, at[1] + PIECE as f32 / 2.0, if v.flipped { 0.0 } else { p.height }]);
            f.label(s[0], s[1], &p.id);
        }
    }
}

const HELP: &str = "Drag: rotate | right-drag: pan | scroll: zoom | click: select
1 assembled | 2 plates | 3 single piece | arrows: previous/next piece
B flip to underside | I river strips on/off | L labels | E/R explode more/less | T top view | Esc quit";

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("models");
    let mut pieces = Vec::new();
    for n in 0.. {
        let path = root.join(format!("plate-{}.3mf", n + 1));
        if n > 0 && !path.exists() {
            break;
        }
        pieces.extend(load(&path, n)?);
    }
    pieces.sort_by_key(|p| (p.id.as_bytes()[1], p.id.as_bytes()[0]));
    let mut loose = Vec::new();
    let terrain_plates = pieces.iter().map(|p| p.plate + 1).max().unwrap_or(0);
    for n in 0.. {
        let path = root.join(format!("rivers-{}.3mf", n + 1));
        if !path.exists() {
            break;
        }
        loose.extend(load(&path, terrain_plates + n)?);
    }
    let draped: Vec<_> = pieces.iter().map(|p| loose.iter().find(|w| w.id == format!("{}-water", p.id)).map(|w| drape(p, w)).unwrap_or_default()).collect();
    let mut v = View { mode: Mode::Assembled, yaw: 0.0, tilt: 0.75, zoom: 1.0, pan: [0.0; 2], flipped: false, explode: 0.0, selected: 0, labels: true, inlays: true };

    // `viewer --snapshot out.png [assembled|underside|plates|single ID]`
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--snapshot") {
        match args.get(2).map(String::as_str) {
            Some("underside") => (v.flipped, v.tilt) = (true, 0.0),
            Some("plates") => (v.mode, v.tilt) = (Mode::Plates, 0.0),
            Some("single") => {
                v.mode = Mode::Single;
                v.selected = pieces.iter().position(|p| Some(&p.id) == args.get(3)).context("unknown piece")?;
                (v.flipped, v.tilt, v.labels) = (args.get(4).is_some(), 0.0, false);
            }
            _ => v.labels = false,
        }
        let mut f = Frame::new(1400, 1000);
        render(&mut f, &pieces, &loose, &draped, &v);
        let mut enc = png::Encoder::new(File::create(args.get(1).context("output path")?)?, 1400, 1000);
        enc.set_color(png::ColorType::Rgb);
        let data: Vec<u8> = f.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        enc.write_header()?.write_image_data(&data)?;
        return Ok(());
    }

    println!("{HELP}");
    let mut win = Window::new("Gardunha puzzle", 1200, 850, WindowOptions { resize: true, ..Default::default() })?;
    win.set_target_fps(60);
    let mut f = Frame::new(1, 1);
    let (mut last, mut down, mut moved, mut dirty) = (None::<(f32, f32)>, false, 0.0, true);
    while win.is_open() && !win.is_key_down(Key::Escape) {
        let (w, h) = win.get_size();
        if (w, h) != (f.w, f.h) && w > 0 && h > 0 {
            f = Frame::new(w, h);
            dirty = true;
        }
        for k in win.get_keys_pressed(KeyRepeat::Yes) {
            dirty = true;
            let n = pieces.len();
            match k {
                Key::Key1 => v.mode = Mode::Assembled,
                Key::Key2 => (v.mode, v.tilt, v.yaw) = (Mode::Plates, 0.0, 0.0),
                Key::Key3 => v.mode = Mode::Single,
                Key::Right | Key::Down => v.selected = (v.selected + 1) % n,
                Key::Left | Key::Up => v.selected = (v.selected + n - 1) % n,
                Key::B => v.flipped = !v.flipped,
                Key::L => v.labels = !v.labels,
                Key::I => v.inlays = !v.inlays,
                Key::E => v.explode = (v.explode + 0.1).min(0.6),
                Key::R => v.explode = (v.explode - 0.1).max(0.0),
                Key::T => (v.yaw, v.tilt, v.zoom, v.pan) = (0.0, 0.0, 1.0, [0.0; 2]),
                _ => {}
            }
        }
        if let Some((_, s)) = win.get_scroll_wheel() {
            if s != 0.0 {
                v.zoom = (v.zoom * (1.0 + s.signum() * 0.08)).clamp(0.2, 12.0);
                dirty = true;
            }
        }
        let mouse = win.get_mouse_pos(MouseMode::Pass);
        let (left, right) = (win.get_mouse_down(MouseButton::Left), win.get_mouse_down(MouseButton::Right));
        if let (Some(m), Some(l)) = (mouse, last) {
            let (dx, dy) = (m.0 - l.0, m.1 - l.1);
            if (left || right) && (dx != 0.0 || dy != 0.0) {
                moved += dx.abs() + dy.abs();
                if right {
                    v.pan = [v.pan[0] + dx, v.pan[1] + dy];
                } else {
                    v.yaw += dx * 0.008;
                    v.tilt = (v.tilt - dy * 0.008).clamp(0.0, 1.45);
                }
                dirty = true;
            }
        }
        if down && !left && moved < 4.0 {
            if let Some((x, y)) = mouse.filter(|m| m.0 >= 0.0 && m.1 >= 0.0 && (m.0 as usize) < f.w && (m.1 as usize) < f.h) {
                let id = f.ids[y as usize * f.w + x as usize];
                if id > 0 {
                    v.selected = id as usize - 1;
                    dirty = true;
                }
            }
        }
        if !left {
            moved = 0.0;
        }
        (down, last) = (left, mouse);
        if dirty {
            render(&mut f, &pieces, &loose, &draped, &v);
            let p = &pieces[v.selected];
            win.set_title(&format!("Gardunha puzzle | piece {} | plate {} | {:.1} mm tall", p.id, p.plate + 1, p.height));
            dirty = false;
        }
        win.update_with_buffer(&f.px, f.w, f.h)?;
    }
    Ok(())
}
