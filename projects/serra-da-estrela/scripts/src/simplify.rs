//! Merges the many small triangles of flat and near-flat areas, keeping the mesh watertight.
use crate::mesh::Mesh;
use meshopt::{SimplifyOptions, VertexDataAdapter};

pub fn simplified(m: Mesh, tolerance: f64) -> Mesh {
    let bytes: Vec<u8> = m.verts.iter().flat_map(|v| v.map(|c| (c as f32).to_ne_bytes())).flatten().collect();
    let Ok(adapter) = VertexDataAdapter::new(&bytes, 12, 0) else { return m };
    let indices: Vec<u32> = m.tris.iter().flat_map(|t| t.0).collect();
    let keep = meshopt::simplify(&indices, &adapter, 0, tolerance as f32, SimplifyOptions::ErrorAbsolute, None);
    let mut out = Mesh::default();
    for t in keep.chunks_exact(3) {
        out.tri(m.verts[t[0] as usize], m.verts[t[1] as usize], m.verts[t[2] as usize], 0);
    }
    if out.open_edges() == 0 { out } else { m }
}
