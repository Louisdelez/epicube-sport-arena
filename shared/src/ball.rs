use crate::arena;
use crate::consts::*;
use crate::state::Ball;
use glam::Quat;

pub fn update_ball(b: &mut Ball) {
    let dt = DT;
    b.vel.z -= GRAVITY * dt;
    b.vel *= 1.0 - BALL_DRAG * dt;
    let speed = b.vel.length();
    if speed > BALL_MAX_SPEED {
        b.vel *= BALL_MAX_SPEED / speed;
    }
    let spin = b.ang_vel.length();
    if spin > BALL_MAX_SPIN {
        b.ang_vel *= BALL_MAX_SPIN / spin;
    }
    b.pos += b.vel * dt;
    b.rot = (Quat::from_scaled_axis(b.ang_vel * dt) * b.rot).normalize();

    let pen = arena::sdf(b.pos) + BALL_R;
    if pen > 0.0 {
        let n = arena::normal(b.pos);
        b.pos += n * pen;
        let vn = b.vel.dot(n);
        if vn < 0.0 {
            // Les petits rebonds sont absorbés pour que le ballon finisse par rouler.
            let e = if vn > -60.0 { 0.0 } else { BALL_RESTITUTION };
            let jn = -(1.0 + e) * vn;
            b.vel += n * jn;
            // Frottement : convertit le glissement en rotation.
            let r = -n * BALL_R;
            let slip = (b.vel - n * b.vel.dot(n)) + b.ang_vel.cross(r);
            let sl = slip.length();
            if sl > 0.01 {
                let k = (2.0f32 / 7.0).min(BALL_FRICTION * jn / sl);
                let dv = -slip * k;
                b.vel += dv;
                b.ang_vel += r.cross(dv) * (2.5 / (BALL_R * BALL_R));
            }
            // Résistance au roulement
            let sp = b.vel.length();
            if sp > 1.0 {
                b.vel *= (sp - 25.0 * dt).max(0.0) / sp;
            }
        }
    }
}
