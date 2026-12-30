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
