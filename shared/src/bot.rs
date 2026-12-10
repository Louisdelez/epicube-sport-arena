//! Petit adversaire automatique pour s'entraîner hors ligne.

use crate::consts::*;
use crate::state::{GameState, Input};
use glam::Vec3;

pub fn bot_input(s: &GameState, idx: usize) -> Input {
    let car = &s.cars[idx];
    let ball = &s.ball;
    let attack = if car.team == 0 { 1.0 } else { -1.0 };
    let goal = Vec3::new(0.0, attack * ARENA_HY, 0.0);
    let d = goal - ball.pos;
    let to_goal = Vec3::new(d.x, d.y, 0.0).try_normalize().unwrap_or(Vec3::Y);
    let behind = (ball.pos.y - car.pos.y) * attack > -50.0;
    let target = if behind {
        ball.pos - to_goal * 130.0
    } else {
        let side = if car.pos.x > ball.pos.x { 500.0 } else { -500.0 };
        ball.pos - to_goal * 900.0 + Vec3::new(side, 0.0, 0.0)
    };
    let local = car.rot.inverse() * (target - car.pos);
    let ang = (-local.y).atan2(local.x);
    let dist = (local.x * local.x + local.y * local.y).sqrt();
    let steer = (ang * 2.5).clamp(-1.0, 1.0);
    Input {
        throttle: 1.0,
        steer,
        pitch: 0.0,
        yaw: steer,
        roll: 0.0,
        jump: behind && dist < 350.0 && ball.pos.z > 180.0 && ball.pos.z < 500.0 && car.on_ground && s.tick % 30 < 10,
        boost: ang.abs() < 0.25 && dist > 900.0,
        handbrake: ang.abs() > 1.8 && car.vel.length() > 600.0,
    }
}
