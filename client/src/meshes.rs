//! Maillages générés par le code : arène, voiture, ballon, pastilles.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use shared::arena;
use shared::consts::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// alpha = 1 : la couleur est teintée par celle de l'instance (couleur d'équipe).
    pub color: [f32; 4],
}

#[derive(Default)]
pub struct MeshData {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

impl MeshData {
    fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4], c: [f32; 4]) {
        let b = self.verts.len() as u32;
        for i in 0..4 {
            self.verts.push(Vertex { pos: p[i].to_array(), normal: n[i].to_array(), color: c });
        }
        self.idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    fn add_box(&mut self, c: Vec3, h: Vec3, color: [f32; 4]) {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for a in 0..3 {
            let (u, v) = (axes[(a + 1) % 3], axes[(a + 2) % 3]);
            for s in [-1.0f32, 1.0] {
                let n = axes[a] * s;
                let o = c + n * h.dot(axes[a]);
                let (hu, hv) = (u * h.dot(u), v * h.dot(v));
                self.quad([o - hu - hv, o + hu - hv, o + hu + hv, o - hu + hv], [n; 4], color);
            }
        }
    }

    /// Cylindre d'axe `axis` (0 = X, 1 = Y, 2 = Z) centré en `c`.
    fn add_cylinder(&mut self, c: Vec3, axis: usize, radius: f32, half: f32, seg: usize, color: [f32; 4]) {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let (a, u, v) = (axes[axis], axes[(axis + 1) % 3], axes[(axis + 2) % 3]);
        let dir = |i: usize| {
            let t = i as f32 / seg as f32 * std::f32::consts::TAU;
            u * t.cos() + v * t.sin()
        };
        for i in 0..seg {
            let (d0, d1) = (dir(i), dir(i + 1));
            let (p0, p1) = (c + d0 * radius, c + d1 * radius);
            self.quad([p0 - a * half, p1 - a * half, p1 + a * half, p0 + a * half], [d0, d1, d1, d0], color);
            for s in [-1.0f32, 1.0] {
                let o = c + a * (half * s);
                self.quad([o, p0 + a * (half * s), p1 + a * (half * s), o], [a * s; 4], color);
            }
        }
    }
}

const TINT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// Voiture : avant vers +X, gauche +Y, haut +Z, centrée sur sa boîte de collision.
pub fn car() -> MeshData {
    let mut m = MeshData::default();
    let dark = [0.05, 0.055, 0.07, 0.0];
    let glass = [0.10, 0.16, 0.22, 0.0];
    // Châssis et capot
    m.add_box(Vec3::new(0.0, 0.0, -6.0), Vec3::new(58.0, 38.0, 9.0), TINT);
    m.add_box(Vec3::new(38.0, 0.0, 1.0), Vec3::new(20.0, 34.0, 5.0), TINT);
    // Habitacle
    m.add_box(Vec3::new(-10.0, 0.0, 9.0), Vec3::new(27.0, 30.0, 8.0), glass);
    m.add_box(Vec3::new(-10.0, 0.0, 17.5), Vec3::new(22.0, 27.0, 0.8), TINT);
    // Aileron
    m.add_box(Vec3::new(-54.0, 0.0, 14.0), Vec3::new(5.0, 37.0, 1.5), TINT);
    m.add_box(Vec3::new(-54.0, 26.0, 8.0), Vec3::new(2.0, 2.0, 5.0), dark);
    m.add_box(Vec3::new(-54.0, -26.0, 8.0), Vec3::new(2.0, 2.0, 5.0), dark);
    // Phares et feux
    m.add_box(Vec3::new(58.5, 24.0, -3.0), Vec3::new(0.6, 8.0, 3.0), [1.6, 1.5, 1.2, 0.0]);
    m.add_box(Vec3::new(58.5, -24.0, -3.0), Vec3::new(0.6, 8.0, 3.0), [1.6, 1.5, 1.2, 0.0]);
    m.add_box(Vec3::new(-58.5, 0.0, -2.0), Vec3::new(0.6, 30.0, 2.0), [1.4, 0.08, 0.05, 0.0]);
    // Bas de caisse et roues
    m.add_box(Vec3::new(0.0, 0.0, -15.5), Vec3::new(54.0, 34.0, 1.5), dark);
    for (wx, wy) in WHEELS {
        let side = wy.signum();
        m.add_cylinder(Vec3::new(wx, side * 37.0, -18.0), 1, 16.0, 7.0, 16, dark);
        m.add_cylinder(Vec3::new(wx, side * 44.2, -18.0), 1, 8.0, 0.5, 12, [0.6, 0.62, 0.66, 0.0]);
    }
    m
}

/// Sphère de rayon 1. `patterned` : panneaux contrastés pour voir la rotation du ballon.
pub fn sphere(patterned: bool) -> MeshData {
    let mut m = MeshData::default();
    let (stacks, slices) = (20usize, 32usize);
    let pt = |i: usize, j: usize| {
        let th = i as f32 / stacks as f32 * std::f32::consts::PI;
        let ph = j as f32 / slices as f32 * std::f32::consts::TAU;
        Vec3::new(th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos())
    };
    for i in 0..stacks {
        for j in 0..slices {
            let color = if !patterned {
                TINT
            } else if (i * 4 / stacks + j * 8 / slices) % 2 == 0 {
                [0.92, 0.93, 0.96, 0.0]
            } else {
                [0.30, 0.34, 0.42, 0.0]
            };
            let p = [pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1)];
            m.quad(p, p, color);
        }
    }
    m
}

/// Disque d'axe Z, rayon 1, de z = 0 à z = 1.
pub fn disc() -> MeshData {
    let mut m = MeshData::default();
    m.add_cylinder(Vec3::new(0.0, 0.0, 0.5), 2, 1.0, 0.5, 32, TINT);
    m
}

/// Surface de l'arène extraite du champ de distance (méthode « surface nets »).
pub fn arena() -> MeshData {
    const CELL: f32 = 50.0;
    let pad = CELL * 2.37;
    let min = Vec3::new(-ARENA_HX - pad, -(ARENA_HY + GOAL_DEPTH) - pad, -pad);
    let max = Vec3::new(ARENA_HX + pad, ARENA_HY + GOAL_DEPTH + pad, ARENA_H + pad);
    let dims = ((max - min) / CELL).ceil();
    let (nx, ny, nz) = (dims.x as usize + 1, dims.y as usize + 1, dims.z as usize + 1);
    let at = |i: usize, j: usize, k: usize| min + Vec3::new(i as f32, j as f32, k as f32) * CELL;
    let gi = |i: usize, j: usize, k: usize| (k * ny + j) * nx + i;
    let ci = |i: usize, j: usize, k: usize| (k * (ny - 1) + j) * (nx - 1) + i;

    let mut f = vec![0.0f32; nx * ny * nz];
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                f[gi(i, j, k)] = arena::sdf(at(i, j, k));
            }
        }
    }

    let mut m = MeshData::default();
    let mut cell_vert = vec![u32::MAX; (nx - 1) * (ny - 1) * (nz - 1)];
    const EDGES: [(usize, usize); 12] =
        [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    for k in 0..nz - 1 {
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let corner = |c: usize| (i + (c & 1), j + ((c >> 1) & 1), k + ((c >> 2) & 1));
                let mut sum = Vec3::ZERO;
                let mut count = 0.0;
                for (a, b) in EDGES {
                    let (ca, cb) = (corner(a), corner(b));
                    let (fa, fb) = (f[gi(ca.0, ca.1, ca.2)], f[gi(cb.0, cb.1, cb.2)]);
                    if (fa < 0.0) != (fb < 0.0) {
                        let t = fa / (fa - fb);
                        sum += at(ca.0, ca.1, ca.2).lerp(at(cb.0, cb.1, cb.2), t);
                        count += 1.0;
                    }
                }
                if count > 0.0 {
                    let p = sum / count;
                    cell_vert[ci(i, j, k)] = m.verts.len() as u32;
                    m.verts.push(Vertex {
                        pos: p.to_array(),
                        normal: arena::normal(p).to_array(),
                        color: [1.0, 1.0, 1.0, 0.0],
                    });
                }
            }
        }
    }

    let quad = |m: &mut MeshData, c: [usize; 4]| {
        let v = c.map(|c| cell_vert[c]);
        if v.iter().all(|&v| v != u32::MAX) {
            m.idx.extend_from_slice(&[v[0], v[1], v[2], v[0], v[2], v[3]]);
        }
    };
    for k in 1..nz - 1 {
        for j in 1..ny - 1 {
            for i in 1..nx - 1 {
                let s = f[gi(i, j, k)] < 0.0;
                if s != (f[gi(i + 1, j, k)] < 0.0) {
                    quad(&mut m, [ci(i, j - 1, k - 1), ci(i, j, k - 1), ci(i, j, k), ci(i, j - 1, k)]);
                }
                if s != (f[gi(i, j + 1, k)] < 0.0) {
                    quad(&mut m, [ci(i - 1, j, k - 1), ci(i, j, k - 1), ci(i, j, k), ci(i - 1, j, k)]);
                }
                if s != (f[gi(i, j, k + 1)] < 0.0) {
                    quad(&mut m, [ci(i - 1, j - 1, k), ci(i, j - 1, k), ci(i, j, k), ci(i - 1, j, k)]);
                }
            }
        }
    }
    m
}
