//! Caméra poursuite, avec mode « caméra ballon ».

use glam::{Mat4, Vec3};
use shared::arena;

const DIST: f32 = 290.0;
const HEIGHT: f32 = 115.0;

pub struct Camera {
    pub pos: Vec3,
    pub look: Vec3,
    pub ball_cam: bool,
    pub fov: f32,
    heading: Vec3,
    init: bool,
}

impl Camera {
    pub fn new(ball_cam: bool) -> Self {
        Camera { pos: Vec3::ZERO, look: Vec3::X, ball_cam, fov: 75f32.to_radians(), heading: Vec3::Y, init: false }
    }

    pub fn update(&mut self, car: Vec3, forward: Vec3, speed: f32, ball: Vec3, dt: f32) {
        // Cap horizontal : vers le ballon (caméra ballon) ou vers l'avant de la voiture.
        let aim = if self.ball_cam { ball - car } else { forward };
        let flat = Vec3::new(aim.x, aim.y, 0.0);
        if flat.length() > if self.ball_cam { 120.0 } else { 0.2 } {
            self.heading = flat.normalize();
        }
        // Inclinaison limitée : la caméra reste derrière la voiture même si le ballon est au-dessus.
        let elev = if self.ball_cam {
            (aim.z / flat.length().max(1.0)).atan().clamp(-0.5, 1.0)
        } else {
            (forward.z * 0.5).clamp(-0.4, 0.6)
        };
        let dir = self.heading * elev.cos() + Vec3::Z * elev.sin();
        let want_pos = car - self.heading * DIST + Vec3::Z * (HEIGHT - 70.0 * elev.max(0.0));
        let want_look = car + Vec3::Z * 70.0 + dir * 420.0;
        if !self.init || (want_pos - self.pos).length() > 3000.0 {
            self.pos = want_pos;
            self.look = want_look;
            self.init = true;
        } else {
            self.pos = self.pos.lerp(want_pos, 1.0 - (-9.0 * dt).exp());
            self.look = self.look.lerp(want_look, 1.0 - (-12.0 * dt).exp());
        }
        // La caméra ne traverse pas les murs.
        for _ in 0..4 {
            let d = arena::sdf(self.pos);
            if d > -30.0 {
                self.pos += arena::normal(self.pos) * (d + 30.0);
            }
        }
        let want_fov = (75.0 + 9.0 * (speed / 2300.0).min(1.0)).to_radians();
        self.fov += (want_fov - self.fov) * (1.0 - (-4.0 * dt).exp());
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.pos, self.look, Vec3::Z)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov, aspect, 10.0, 30000.0)
    }
}
