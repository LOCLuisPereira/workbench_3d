use crate::mesh::Mesh;

pub const CELLS: usize = 124; // about 0.4 mm
pub const BASE_TOP: f64 = 2.4; // blue slab, full footprint
pub const ENGRAVE: f64 = 0.6;

type P = [f64; 3]; // x, y, terrain height

/// Keep the part of a polygon where height >= level (above) or <= level.
fn clip(poly: &[P], level: f64, above: bool) -> Vec<P> {
    let inside = |p: &P| if above { p[2] >= level } else { p[2] <= level };
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if inside(&a) {
            out.push(a);
        }
        if inside(&a) != inside(&b) {
            // canonical order so both neighbouring triangles get the identical point
            let (u, v) = if (a[0], a[1]) < (b[0], b[1]) { (a, b) } else { (b, a) };
            let t = (level - u[2]) / (v[2] - u[2]);
            out.push([u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t, level]);
        }
    }
    out
}

pub struct Grid { pub size: f64, pub h: Vec<f64> } // (CELLS+1)^2 heights, row 0 = south

impl Grid {
    pub fn xy(&self, i: usize, j: usize) -> (f64, f64) {
        (i as f64 * self.size / CELLS as f64, j as f64 * self.size / CELLS as f64)
    }
    fn p(&self, i: usize, j: usize) -> P {
        let (x, y) = self.xy(i, j);
        [x, y, self.h[j * (CELLS + 1) + i]]
    }
    /// Terrain triangles, counter-clockwise from above.
    pub fn triangles(&self) -> impl Iterator<Item = [P; 3]> + '_ {
        (0..CELLS).flat_map(move |j| (0..CELLS).flat_map(move |i| {
            let (a, b, c, d) = (self.p(i, j), self.p(i + 1, j), self.p(i + 1, j + 1), self.p(i, j + 1));
            [[a, b, c], [a, c, d]]
        }))
    }

    /// Solid between heights lo and hi under the terrain. `paint` colours the real terrain surface.
    pub fn band(&self, lo: f64, hi: f64, paint: &dyn Fn(f64, f64) -> u8) -> Mesh {
        let mut m = Mesh::default();
        let s = self.size;
        let on_side = |a: &P, b: &P| (0..2).any(|k| (a[k] < 1e-9 && b[k] < 1e-9) || (a[k] > s - 1e-9 && b[k] > s - 1e-9));
        for t in self.triangles() {
            let region = clip(&t, lo, true);
            if region.len() < 3 {
                continue;
            }
            let c = |k: usize| (t[0][k] + t[1][k] + t[2][k]) / 3.0;
            m.fan(&clip(&region, hi, false), paint(c(0), c(1)));
            let flat: Vec<P> = clip(&region, hi, true).iter().map(|p| [p[0], p[1], hi]).collect();
            m.fan(&flat, 0);
            // bottom and side walls use the same cut points as the top
            let mut cut = Vec::new();
            for i in 0..region.len() {
                let (a, b) = (region[i], region[(i + 1) % region.len()]);
                cut.push(a);
                if (a[2] - hi) * (b[2] - hi) < 0.0 {
                    let (u, v) = if (a[0], a[1]) < (b[0], b[1]) { (a, b) } else { (b, a) };
                    let f = (hi - u[2]) / (v[2] - u[2]);
                    cut.push([u[0] + (v[0] - u[0]) * f, u[1] + (v[1] - u[1]) * f, hi]);
                }
            }
            let bottom: Vec<P> = cut.iter().rev().map(|p| [p[0], p[1], lo]).collect();
            m.fan(&bottom, 0);
            for i in 0..cut.len() {
                let (a, b) = (cut[i], cut[(i + 1) % cut.len()]);
                if on_side(&a, &b) {
                    m.fan(&[[a[0], a[1], lo], [b[0], b[1], lo], [b[0], b[1], b[2].min(hi)], [a[0], a[1], a[2].min(hi)]], 0);
                }
            }
        }
        m
    }

    /// The blue slab, with the glyph mask recessed into its underside.
    pub fn base(&self, mask: &[bool]) -> Mesh {
        let mut m = Mesh::default();
        let z = |i: usize, j: usize| if mask[j * CELLS + i] { ENGRAVE } else { 0.0 };
        let q = |i: usize, j: usize, z: f64| { let (x, y) = self.xy(i, j); [x, y, z] };
        for j in 0..CELLS {
            for i in 0..CELLS {
                let h = z(i, j);
                m.fan(&[q(i, j, BASE_TOP), q(i + 1, j, BASE_TOP), q(i + 1, j + 1, BASE_TOP), q(i, j + 1, BASE_TOP)], 0);
                m.fan(&[q(i, j, h), q(i, j + 1, h), q(i + 1, j + 1, h), q(i + 1, j, h)], 0);
                // step walls towards the east and north neighbours, facing into the recess
                if i + 1 < CELLS && z(i + 1, j) != h {
                    let (a, b) = (q(i + 1, j, 0.0), q(i + 1, j + 1, 0.0));
                    let up = |p: P| [p[0], p[1], ENGRAVE];
                    if h > 0.0 { m.fan(&[b, a, up(a), up(b)], 0) } else { m.fan(&[a, b, up(b), up(a)], 0) }
                }
                if j + 1 < CELLS && z(i, j + 1) != h {
                    let (a, b) = (q(i, j + 1, 0.0), q(i + 1, j + 1, 0.0));
                    let up = |p: P| [p[0], p[1], ENGRAVE];
                    if h > 0.0 { m.fan(&[a, b, up(b), up(a)], 0) } else { m.fan(&[b, a, up(a), up(b)], 0) }
                }
            }
        }
        // outer walls
        for k in 0..CELLS {
            for (a, b) in [((k, 0), (k + 1, 0)), ((CELLS, k), (CELLS, k + 1)), ((k + 1, CELLS), (k, CELLS)), ((0, k + 1), (0, k))] {
                m.fan(&[q(a.0, a.1, 0.0), q(b.0, b.1, 0.0), q(b.0, b.1, BASE_TOP), q(a.0, a.1, BASE_TOP)], 0);
            }
        }
        m
    }
}

/// ID text on the underside: mirrored so it reads correctly once flipped, underline = south.
pub fn id_mask(id: &str) -> Vec<bool> {
    const PX: usize = 4; // cells per font pixel, about 1.6 mm
    let mut mask = vec![false; CELLS * CELLS];
    let width = id.len() * 6 - 1;
    let (ox, top) = ((CELLS - width * PX) / 2, CELLS / 2 + 5 * PX);
    let mut set = |x: usize, y: usize| {
        for dy in 0..PX {
            for dx in 0..PX {
                let col = CELLS - 1 - (ox + x * PX + dx); // mirror
                mask[(top - y * PX - dy) * CELLS + col] = true;
            }
        }
    };
    for (n, ch) in id.chars().enumerate() {
        for (y, row) in gardunha::glyph(ch).iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '#' {
                    set(n * 6 + x, y);
                }
            }
        }
    }
    for x in 0..width {
        set(x, 9);
    }
    fill_corners(&mut mask, CELLS);
    mask
}

/// Cells touching only at a corner would make a mesh non-manifold: join them.
pub fn fill_corners(mask: &mut [bool], width: usize) {
    loop {
        let mut changed = false;
        for j in 0..mask.len() / width - 1 {
            for i in 0..width - 1 {
                let k = j * width + i;
                let (a, b, c, d) = (mask[k], mask[k + 1], mask[k + width], mask[k + width + 1]);
                if a == d && b == c && a != b {
                    mask[if a { k + 1 } else { k }] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            return;
        }
    }
}
