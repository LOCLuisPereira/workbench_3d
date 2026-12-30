//! Water as separate flat strips that glue into grooves cut into the terrain.
use crate::{mesh::Mesh, piece::fill_corners};

pub const DEPTH: f64 = 0.8; // groove depth below the terrain
pub const THICK: f64 = 0.6; // strip thickness; the 0.2 left over is room for glue
const CLEAR: f64 = 0.1; // each side, between strip and groove wall
const RES: f64 = 0.15; // strip raster
const MIN_LENGTH: f64 = 4.0; // shorter bits are left out
const MIN_AREA: f64 = 4.0; // mm2

type Pt = (f64, f64);
/// Water in puzzle millimetres: centre lines with their groove half-width, and lake outlines.
pub struct Water { pub lines: Vec<(Vec<Pt>, f64)>, pub lakes: Vec<Vec<Pt>> }

pub struct PieceWater {
    n: usize,
    keep: Vec<bool>, // strip cells, row 0 = south
    pub strips: usize,
}

fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn in_poly(p: Pt, poly: &[Pt]) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            inside = !inside;
        }
    }
    inside
}

impl PieceWater {
    /// The strips of one piece whose south-west corner is `origin`.
    pub fn new(water: &Water, origin: Pt, size: f64) -> PieceWater {
        let n = (size / RES) as usize;
        let mut mask = vec![false; n * n];
        let centre = |k: usize| (origin.0 + (k % n) as f64 * RES + RES / 2.0, origin.1 + (k / n) as f64 * RES + RES / 2.0);
        let mut mark = |min: Pt, max: Pt, hit: &dyn Fn(Pt) -> bool| {
            let cell = |v: f64| ((v / RES).floor().max(0.0) as usize).min(n);
            for j in cell(min.1 - origin.1)..cell(max.1 - origin.1 + RES) {
                for i in cell(min.0 - origin.0)..cell(max.0 - origin.0 + RES) {
                    let inner = i > 0 && j > 0 && i < n - 1 && j < n - 1; // stay off the piece edge
                    if inner && !mask[j * n + i] && hit(centre(j * n + i)) {
                        mask[j * n + i] = true;
                    }
                }
            }
        };
        for (line, half) in &water.lines {
            let r = half - CLEAR;
            for s in line.windows(2) {
                let min = (s[0].0.min(s[1].0) - r, s[0].1.min(s[1].1) - r);
                let max = (s[0].0.max(s[1].0) + r, s[0].1.max(s[1].1) + r);
                mark(min, max, &|p| seg_dist(p, s[0], s[1]) <= r);
            }
        }
        for lake in &water.lakes {
            let min = lake.iter().fold((f64::MAX, f64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
            let max = lake.iter().fold((f64::MIN, f64::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
            mark(min, max, &|p| in_poly(p, lake));
        }
        // drop connected bits that are too small to print and handle
        let mut seen = vec![false; n * n];
        let mut keep = vec![false; n * n];
        let mut strips = 0;
        for start in 0..n * n {
            if !mask[start] || seen[start] {
                continue;
            }
            seen[start] = true;
            let (mut cells, mut i) = (vec![start], 0);
            while i < cells.len() {
                let k = cells[i];
                for next in [k + 1, k - 1, k + n, k - n] {
                    if mask[next] && !seen[next] {
                        seen[next] = true;
                        cells.push(next);
                    }
                }
                i += 1;
            }
            let span = |f: &dyn Fn(usize) -> usize| (cells.iter().map(|&k| f(k)).max().unwrap() - cells.iter().map(|&k| f(k)).min().unwrap()) as f64 * RES;
            if span(&|k| k % n).hypot(span(&|k| k / n)) >= MIN_LENGTH && cells.len() as f64 * RES * RES >= MIN_AREA {
                cells.iter().for_each(|&k| keep[k] = true);
                strips += 1;
            }
        }
        fill_corners(&mut keep, n);
        PieceWater { n, keep, strips }
    }

    pub fn is_empty(&self) -> bool {
        !self.keep.contains(&true)
    }

    /// How far the terrain is lowered at a point in piece coordinates: full depth under the
    /// strip plus clearance, so the groove floor is never narrower than the strip.
    pub fn carve(&self, p: Pt) -> f64 {
        let reach = CLEAR + 0.24; // half a terrain cell beyond the clearance
        let r = (reach / RES).ceil() as i64;
        let (ci, cj) = ((p.0 / RES).floor() as i64, (p.1 / RES).floor() as i64);
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                if i >= 0 && j >= 0 && (i as usize) < self.n && (j as usize) < self.n && self.keep[j as usize * self.n + i as usize] {
                    let c = ((i as f64 + 0.5) * RES, (j as f64 + 0.5) * RES);
                    if (c.0 - p.0).hypot(c.1 - p.1) <= reach {
                        return DEPTH;
                    }
                }
            }
        }
        0.0
    }

    pub fn mesh(&self) -> Mesh {
        Mesh::slab(&self.keep, self.n, RES, (0.0, 0.0), 0.0, THICK)
    }
}

/// A small tag with the raised piece ID, printed next to its strips.
pub fn tag(id: &str, at: Pt) -> Mesh {
    const PX: f64 = 0.3;
    const S: usize = 3; // raster cells per font pixel, 0.9 mm
    let (w, h) = ((id.len() * 6 + 1) * S, 9 * S);
    let mut text = vec![false; w * h];
    for (n, ch) in id.chars().enumerate() {
        for (y, row) in gardunha::glyph(ch).iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '#' {
                    for d in 0..S * S {
                        text[((7 - y) * S + d / S) * w + (1 + n * 6 + x) * S + d % S] = true;
                    }
                }
            }
        }
    }
    fill_corners(&mut text, w);
    // one solid: every cell is 0.6 high, text cells 1.2 high
    let height: Vec<f64> = text.iter().map(|&t| if t { 1.2 } else { 0.6 }).collect();
    Mesh::relief(&height, w, PX, at)
}
