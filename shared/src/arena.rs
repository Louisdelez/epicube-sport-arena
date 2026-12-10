//! Géométrie de l'arène, décrite par un champ de distance signé (négatif à l'intérieur).

use crate::consts::*;
use glam::{Vec2, Vec3};

fn main_sdf(p: Vec3) -> f32 {
    let qx = p.x.abs() - (ARENA_HX - CORNER_R);
    let qy = p.y.abs() - (ARENA_HY - CORNER_R);
    let dxy = Vec2::new(qx.max(0.0), qy.max(0.0)).length() + qx.max(qy).min(0.0) - CORNER_R;
    let dz = (p.z - ARENA_H * 0.5).abs() - ARENA_H * 0.5;
    let ux = dxy + RAMP_R;
    let uz = dz + RAMP_R;
    Vec2::new(ux.max(0.0), uz.max(0.0)).length() + ux.max(uz).min(0.0) - RAMP_R
}

fn goal_sdf(p: Vec3) -> f32 {
    let cy = ARENA_HY + (GOAL_DEPTH - GOAL_EXT) * 0.5;
    let hy = (GOAL_DEPTH + GOAL_EXT) * 0.5;
    let q = Vec3::new(
        p.x.abs() - GOAL_HW,
        (p.y.abs() - cy).abs() - hy,
        (p.z - GOAL_H * 0.5).abs() - GOAL_H * 0.5,
    );
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0)
}

/// Distance signée à la surface : négative dans le volume jouable.
pub fn sdf(p: Vec3) -> f32 {
    main_sdf(p).min(goal_sdf(p))
}

/// Normale de la surface la plus proche, orientée vers l'intérieur du terrain.
pub fn normal(p: Vec3) -> Vec3 {
    const E: f32 = 2.0;
    let g = Vec3::new(
        sdf(p + Vec3::X * E) - sdf(p - Vec3::X * E),
        sdf(p + Vec3::Y * E) - sdf(p - Vec3::Y * E),
        sdf(p + Vec3::Z * E) - sdf(p - Vec3::Z * E),
    );
    (-g).try_normalize().unwrap_or(Vec3::Z)
}

/// Lancer de rayon depuis l'intérieur. Retourne (distance, normale).
pub fn raycast(origin: Vec3, dir: Vec3, max: f32) -> Option<(f32, Vec3)> {
    let mut t = 0.0;
    for _ in 0..24 {
        let p = origin + dir * t;
        let clear = -sdf(p);
        if clear < 0.25 {
            return Some((t, normal(p)));
        }
        t += clear;
        if t > max {
            return None;
        }
    }
    None
}

#[derive(Clone, Copy)]
pub struct Pad {
    pub x: f32,
    pub y: f32,
    pub big: bool,
}

const fn pad(x: f32, y: f32, big: bool) -> Pad {
    Pad { x, y, big }
}

pub const PADS: [Pad; NUM_PADS] = [
    // Grosses pastilles
    pad(-2900.0, 0.0, true),
    pad(2900.0, 0.0, true),
    pad(-2700.0, -3500.0, true),
    pad(2700.0, -3500.0, true),
    pad(-2700.0, 3500.0, true),
    pad(2700.0, 3500.0, true),
    // Petites pastilles
    pad(0.0, -3700.0, false),
    pad(0.0, 3700.0, false),
    pad(0.0, -2400.0, false),
    pad(0.0, 2400.0, false),
    pad(0.0, -1000.0, false),
    pad(0.0, 1000.0, false),
    pad(-1000.0, -3200.0, false),
    pad(1000.0, -3200.0, false),
    pad(-1000.0, 3200.0, false),
    pad(1000.0, 3200.0, false),
    pad(-1800.0, -2300.0, false),
    pad(1800.0, -2300.0, false),
    pad(-1800.0, 2300.0, false),
    pad(1800.0, 2300.0, false),
    pad(-2000.0, -800.0, false),
    pad(2000.0, -800.0, false),
    pad(-2000.0, 800.0, false),
    pad(2000.0, 800.0, false),
    pad(-1100.0, 0.0, false),
    pad(1100.0, 0.0, false),
    pad(-2900.0, -1800.0, false),
    pad(2900.0, -1800.0, false),
    pad(-2900.0, 1800.0, false),
    pad(2900.0, 1800.0, false),
];
