use std::collections::HashMap;

#[derive(Default)]
pub struct Mesh {
    pub verts: Vec<[f64; 3]>,
    pub tris: Vec<([u32; 3], u8)>, // indices, paint filament (0 = part colour)
    index: HashMap<[i64; 3], u32>,
}

impl Mesh {
    fn v(&mut self, p: [f64; 3]) -> u32 {
        let key = p.map(|c| (c * 1e5).round() as i64);
        let n = self.verts.len() as u32;
        let id = *self.index.entry(key).or_insert(n);
        if id == n {
            self.verts.push(p);
        }
        id
    }
    pub fn tri(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3], paint: u8) {
        let t = [self.v(a), self.v(b), self.v(c)];
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            self.tris.push((t, paint));
        }
    }
    /// Convex polygon, counter-clockwise seen from outside.
    pub fn fan(&mut self, p: &[[f64; 3]], paint: u8) {
        for i in 1..p.len().saturating_sub(1) {
            self.tri(p[0], p[i], p[i + 1], paint);
        }
    }
    /// Watertight extrusion of the set cells of a raster (`width` cells per row).
    pub fn slab(mask: &[bool], width: usize, cell: f64, at: (f64, f64), lo: f64, hi: f64) -> Mesh {
        let height: Vec<f64> = mask.iter().map(|&m| if m { hi - lo } else { 0.0 }).collect();
        Mesh::relief(&height, width, cell, at)
    }

    /// Solid with a flat underside at z = 0 and the given height per cell (0 = no material).
    pub fn relief(height: &[f64], width: usize, cell: f64, at: (f64, f64)) -> Mesh {
        let mut m = Mesh::default();
        let rows = height.len() / width;
        let h = |i: isize, j: isize| if i < 0 || j < 0 || i >= width as isize || j >= rows as isize { 0.0 } else { height[j as usize * width + i as usize] };
        let p = |i: isize, j: isize, z: f64| [at.0 + i as f64 * cell, at.1 + j as f64 * cell, z];
        let mut levels = height.to_vec();
        levels.push(0.0);
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        for j in 0..rows as isize {
            for i in 0..width as isize {
                let z = h(i, j);
                if z <= 0.0 {
                    continue;
                }
                m.fan(&[p(i, j, z), p(i + 1, j, z), p(i + 1, j + 1, z), p(i, j + 1, z)], 0);
                m.fan(&[p(i, j, 0.0), p(i, j + 1, 0.0), p(i + 1, j + 1, 0.0), p(i + 1, j, 0.0)], 0);
                // walls down to lower neighbours, split at every level so edges match
                for (di, dj, a, b) in [(1, 0, (i + 1, j), (i + 1, j + 1)), (-1, 0, (i, j + 1), (i, j)), (0, 1, (i + 1, j + 1), (i, j + 1)), (0, -1, (i, j), (i + 1, j))] {
                    let n = h(i + di, j + dj);
                    for s in levels.windows(2).filter(|s| s[0] >= n && s[1] <= z) {
                        m.fan(&[p(a.0, a.1, s[0]), p(b.0, b.1, s[0]), p(b.0, b.1, s[1]), p(a.0, a.1, s[1])], 0);
                    }
                }
            }
        }
        m
    }

    /// Number of directed edges without exactly one opposite partner. 0 means watertight.
    pub fn open_edges(&self) -> usize {
        let mut e: HashMap<(u32, u32), u32> = HashMap::new();
        for (t, _) in &self.tris {
            for k in 0..3 {
                *e.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
            }
        }
        e.iter().filter(|(&(a, b), &n)| n != 1 || e.get(&(b, a)) != Some(&1)).count()
    }
}
