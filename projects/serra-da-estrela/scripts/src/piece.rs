//! One puzzle piece as columns on a fine grid: terrain on top, vertical-walled water slots with a
//! flat floor, the ID engraved underneath. The water insert is built from the same columns.
use crate::mesh::Mesh;

pub const FILAMENTS: [(&str, [u8; 3]); 4] = [
    ("blue", [0x1F, 0xA8, 0xC9]),
    ("white", [0xF2, 0xF2, 0xEE]),
    ("orange", [0xFF, 0x8A, 0x1F]),
    ("red", [0xD6, 0x20, 0x20]),
];
pub const GRID: usize = 24; // GRID x GRID pieces
pub const PIECE: f64 = 500.0 / GRID as f64; // mm, nominal
pub const GAP: f64 = 0.15; // mm trimmed from each side
pub const N: usize = 137; // cells per side, 0.15 mm, which is also the insert clearance
pub const BASE_TOP: f64 = 2.4; // blue slab
pub const ENGRAVE: f64 = 0.6;
pub const SLOT_UNDER: f64 = 2.0; // slot floor this far under the lowest ground along the water
pub const RECESS: f64 = 0.3; // water surface below the banks
const ID_PX: usize = 6; // cells per font pixel, 0.9 mm
const MIN_WATER_MM: f64 = 4.0; // shorter bits of water are left out
const MIN_WIDTH: f64 = 0.75; // narrowest insert, nearly two nozzle widths

pub fn cell() -> f64 {
    (PIECE - 2.0 * GAP) / N as f64
}

/// Column letter west to east, row number north to south.
pub fn piece_id(col: usize, row: usize) -> String {
    format!("{}{}", (b'A' + col as u8) as char, row + 1)
}

/// Columns over a square grid. `floor` replaces the vertex heights in slot cells.
pub struct Columns {
    pub present: Vec<bool>,
    pub floor: Vec<Option<f64>>,
    pub engraved: Vec<bool>,
    pub h: Vec<f64>, // (N+1)^2 vertex heights, row 0 = south
}

type P = [f64; 3];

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
            out.push(cross(a, b, level));
        }
    }
    out
}

/// Point of edge a-b at a height, identical whichever way round the edge is given.
fn cross(a: P, b: P, level: f64) -> P {
    let (u, v) = if (a[0], a[1]) < (b[0], b[1]) { (a, b) } else { (b, a) };
    let t = (level - u[2]) / (v[2] - u[2]);
    [u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t, level]
}

impl Columns {
    fn neighbour(&self, i: usize, j: usize, di: isize, dj: isize) -> Option<usize> {
        let (a, b) = (i as isize + di, j as isize + dj);
        (a >= 0 && b >= 0 && a < N as isize && b < N as isize).then(|| b as usize * N + a as usize).filter(|&k| self.present[k])
    }

    /// Slot floor touching a grid vertex, if any.
    fn vertex_floor(&self, x: f64, y: f64) -> Option<f64> {
        let (i, j) = ((x / cell()).round() as usize, (y / cell()).round() as usize);
        [(i, j), (i.wrapping_sub(1), j), (i, j.wrapping_sub(1)), (i.wrapping_sub(1), j.wrapping_sub(1))]
            .iter().filter(|c| c.0 < N && c.1 < N).find_map(|c| self.floor[c.1 * N + c.0])
    }

    /// Vertical face under the edge a-b (heights are its top, clamped to hi), facing right of a -> b.
    fn wall(&self, m: &mut Mesh, a: P, b: P, bottom: f64, hi: f64) {
        let x = ((a[2] - hi) * (b[2] - hi) < 0.0).then(|| cross(a, b, hi));
        let (mut a, mut b) = (a, b);
        (a[2], b[2]) = (a[2].min(hi), b[2].min(hi));
        let (za, zb) = (a[2], b[2]);
        // top edge from b back to a
        let top: Vec<P> = [Some(b), x, Some(a)].into_iter().flatten().collect();
        let face = |m: &mut Mesh, before: &[P], after: &[P]| m.fan(&[before, &top, after].concat(), 0);
        if za.max(zb) <= bottom {
            return;
        }
        // Where a slot floor meets this vertical edge, the edge needs a vertex there too
        let on_grid = |x: f64| (x / cell() - (x / cell()).round()).abs() < 1e-6;
        let mid = |p: P, top: f64| self.vertex_floor(p[0], p[1]).filter(|&f| on_grid(p[0]) && on_grid(p[1]) && f > bottom + 1e-9 && f < top - 1e-9);
        let (a0, b0) = ([a[0], a[1], bottom], [b[0], b[1], bottom]);
        match (mid(a, za), mid(b, zb)) {
            (Some(fa), Some(fb)) => {
                m.fan(&[a0, b0, [b[0], b[1], fb], [a[0], a[1], fa]], 0);
                face(m, &[[a[0], a[1], fa], [b[0], b[1], fb]], &[]);
            }
            (Some(fa), None) => face(m, &[b0], &[[a[0], a[1], fa], a0]),
            (None, Some(fb)) => face(m, &[a0, b0, [b[0], b[1], fb]], &[]),
            (None, None) => face(m, &[a0, b0], &[]),
        }
    }

    /// The solid between heights lo and hi. lo = 0 is the underside and carries the engraving.
    pub fn band(&self, lo: f64, hi: f64) -> Mesh {
        let mut m = Mesh::default();
        let c = cell();
        let z0 = |k: usize| if lo == 0.0 && self.engraved[k] { ENGRAVE } else { lo };
        for j in 0..N {
            for i in 0..N {
                let k = j * N + i;
                if !self.present[k] {
                    continue;
                }
                let v = |di: usize, dj: usize| -> P {
                    let z = self.floor[k].unwrap_or(self.h[(j + dj) * (N + 1) + i + di]);
                    [(i + di) as f64 * c, (j + dj) as f64 * c, z]
                };
                let (sw, se, ne, nw) = (v(0, 0), v(1, 0), v(1, 1), v(0, 1));
                let lo_here = z0(k);
                for t in [[sw, se, ne], [sw, ne, nw]] {
                    let region = clip(&t, lo_here, true);
                    if region.len() < 3 {
                        continue;
                    }
                    m.fan(&clip(&region, hi, false), 0);
                    let flat: Vec<P> = clip(&region, hi, true).iter().map(|p| [p[0], p[1], hi]).collect();
                    m.fan(&flat, 0);
                    let bottom: Vec<P> = region.iter().rev().map(|p| [p[0], p[1], lo_here]).collect();
                    m.fan(&bottom, 0);
                    for n in 0..region.len() {
                        let (a, b) = (region[n], region[(n + 1) % region.len()]);
                        // which side of the cell this edge lies on, if any
                        let on = |axis: usize, at: usize| (a[axis] - at as f64 * c).abs() < 1e-7 && (b[axis] - at as f64 * c).abs() < 1e-7;
                        let side = [(on(1, j), 0, -1), (on(0, i + 1), 1, 0), (on(1, j + 1), 0, 1), (on(0, i), -1, 0)].into_iter().find(|s| s.0);
                        let Some((_, di, dj)) = side else { continue };
                        match self.neighbour(i, j, di, dj) {
                            None => self.wall(&mut m, a, b, lo_here, hi),
                            Some(o) => {
                                if z0(o) > lo_here {
                                    let at = |p: P| [p[0], p[1], z0(o)];
                                    m.fan(&[[a[0], a[1], lo_here], [b[0], b[1], lo_here], at(b), at(a)], 0);
                                }
                                if let (None, Some(f)) = (self.floor[k], self.floor[o]) {
                                    let bottom = f.max(lo_here);
                                    self.wall(&mut m, a, b, bottom, hi);
                                }
                            }
                        }
                    }
                }
            }
        }
        m
    }
}

/// Cells touching only at a corner would make a mesh non-manifold: join them.
pub fn fill_corners(mask: &mut [bool]) {
    loop {
        let mut changed = false;
        for j in 0..N - 1 {
            for i in 0..N - 1 {
                let k = j * N + i;
                let (a, b, c, d) = (mask[k], mask[k + 1], mask[k + N], mask[k + N + 1]);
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

/// Edge-connected groups of set cells.
pub fn groups(mask: &[bool]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; N * N];
    let mut out = Vec::new();
    for start in 0..N * N {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut cells, mut n) = (vec![start], 0);
        while n < cells.len() {
            let (i, j) = (cells[n] % N, cells[n] / N);
            for (a, b) in [(i + 1, j), (i.wrapping_sub(1), j), (i, j + 1), (i, j.wrapping_sub(1))] {
                if a < N && b < N && mask[b * N + a] && !seen[b * N + a] {
                    seen[b * N + a] = true;
                    cells.push(b * N + a);
                }
            }
            n += 1;
        }
        out.push(cells);
    }
    out
}

/// Cells at least one cell inside the slot (the piece edge does not count as a bank),
/// without bits too short to handle.
pub fn insert_cells(slot: &[bool]) -> Vec<bool> {
    let mut eroded: Vec<bool> = (0..N * N).map(|k| {
        let (i, j) = ((k % N) as isize, (k / N) as isize);
        (-1..=1).all(|dj| (-1..=1).all(|di| {
            let (a, b) = (i + di, j + dj);
            a < 0 || b < 0 || a >= N as isize || b >= N as isize || slot[b as usize * N + a as usize]
        }))
    }).collect();
    // Only what a MIN_WIDTH square fits in: thinner parts, mostly water clipping a piece edge, cannot be printed
    let side = (MIN_WIDTH / cell()).ceil() as usize;
    let mut wide = vec![false; N * N];
    for j in 0..=N - side {
        for i in 0..=N - side {
            let square = || (0..side * side).map(|s| (j + s / side) * N + i + s % side);
            if square().all(|k| eroded[k]) {
                square().for_each(|k| wide[k] = true);
            }
        }
    }
    fill_corners(&mut wide);
    let mut keep = vec![false; N * N];
    for g in groups(&wide) {
        let span = |f: fn(usize) -> usize| (g.iter().map(|&k| f(k)).max().unwrap() - g.iter().map(|&k| f(k)).min().unwrap()) as f64 * cell();
        if span(|k| k % N).hypot(span(|k| k / N)) >= MIN_WATER_MM {
            g.iter().for_each(|&k| keep[k] = true);
        }
    }
    keep
}

fn glyph(c: char) -> [u8; 7] {
    const F: [(char, [u8; 7]); 34] = [
        ('A', [14, 17, 17, 31, 17, 17, 17]), ('B', [30, 17, 17, 30, 17, 17, 30]), ('C', [15, 16, 16, 16, 16, 16, 15]),
        ('D', [30, 17, 17, 17, 17, 17, 30]), ('E', [31, 16, 16, 30, 16, 16, 31]), ('F', [31, 16, 16, 30, 16, 16, 16]),
        ('G', [15, 16, 16, 23, 17, 17, 14]), ('H', [17, 17, 17, 31, 17, 17, 17]), ('I', [14, 4, 4, 4, 4, 4, 14]),
        ('J', [7, 2, 2, 2, 2, 18, 12]), ('K', [17, 18, 20, 24, 20, 18, 17]), ('L', [16, 16, 16, 16, 16, 16, 31]),
        ('M', [17, 27, 21, 21, 17, 17, 17]), ('N', [17, 25, 21, 19, 17, 17, 17]), ('O', [14, 17, 17, 17, 17, 17, 14]),
        ('P', [30, 17, 17, 30, 16, 16, 16]), ('Q', [14, 17, 17, 17, 21, 18, 13]), ('R', [30, 17, 17, 30, 20, 18, 17]),
        ('S', [15, 16, 16, 14, 1, 1, 30]), ('T', [31, 4, 4, 4, 4, 4, 4]), ('U', [17, 17, 17, 17, 17, 17, 14]),
        ('V', [17, 17, 17, 17, 17, 10, 4]), ('W', [17, 17, 17, 21, 21, 21, 10]), ('X', [17, 17, 10, 4, 10, 17, 17]),
        ('0', [14, 17, 19, 21, 25, 17, 14]), ('1', [4, 12, 4, 4, 4, 4, 14]), ('2', [30, 1, 1, 14, 16, 16, 31]),
        ('3', [30, 1, 1, 14, 1, 1, 30]), ('4', [17, 17, 17, 31, 1, 1, 1]), ('5', [31, 16, 16, 30, 1, 1, 30]),
        ('6', [14, 16, 16, 30, 17, 17, 14]), ('7', [31, 1, 2, 4, 8, 8, 8]), ('8', [14, 17, 17, 14, 17, 17, 14]),
        ('9', [14, 17, 17, 15, 1, 1, 14]),
    ];
    F.iter().find(|g| g.0 == c).map_or([0; 7], |g| g.1)
}

/// ID on the underside: mirrored so it reads correctly once flipped, underline = south.
pub fn id_mask(id: &str) -> Vec<bool> {
    let mut mask = vec![false; N * N];
    let width = id.len() * 6 - 1;
    let (ox, top) = ((N - width * ID_PX) / 2, N / 2 + 5 * ID_PX);
    let mut set = |x: usize, y: usize| {
        for dy in 0..ID_PX {
            for dx in 0..ID_PX {
                mask[(top - y * ID_PX - dy) * N + N - 1 - (ox + x * ID_PX + dx)] = true;
            }
        }
    };
    for (n, ch) in id.chars().enumerate() {
        for (y, row) in glyph(ch).iter().enumerate() {
            for x in 0..5 {
                if row & (16 >> x) != 0 {
                    set(n * 6 + x, y);
                }
            }
        }
    }
    (0..width).for_each(|x| set(x, 9));
    fill_corners(&mut mask);
    mask
}
