//! Physique de la voiture : suspension, conduite, saut, flips, contrôle aérien, boost.

use crate::arena;
use crate::consts::*;
use crate::state::{Car, Input};
use glam::{Quat, Vec3};

/// Inertie par unité de masse (tonneau, tangage, lacet).
const INERTIA: Vec3 = Vec3::new(1400.0, 2500.0, 3500.0);

fn inv_inertia(rot: Quat, w: Vec3) -> Vec3 {
    rot * ((rot.inverse() * w) / INERTIA)
}

fn throttle_accel(v: f32) -> f32 {
    if v < 1400.0 {
        1600.0 - 1440.0 * v / 1400.0
    } else if v < THROTTLE_MAX_SPEED {
        160.0 * (THROTTLE_MAX_SPEED - v) / 10.0
    } else {
        0.0
    }
}

/// Courbure de virage maximale selon la vitesse : plus on va vite, moins on tourne.
fn curvature(v: f32) -> f32 {
    const T: [(f32, f32); 6] = [
        (0.0, 0.0069),
        (500.0, 0.00398),
        (1000.0, 0.00235),
        (1500.0, 0.001375),
        (1750.0, 0.0011),
        (2300.0, 0.00088),
    ];
    for w in T.windows(2) {
        if v <= w[1].0 {
            let t = (v - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + (w[1].1 - w[0].1) * t;
        }
    }
    T[5].1
}

pub fn update_car(car: &mut Car, inp: &Input) {
    let dt = DT;
    let rot = car.rot;
    let f = rot * Vec3::X;
    let l = rot * Vec3::Y;
    let u = rot * Vec3::Z;
    let jump_edge = inp.jump && !car.prev_jump;
    car.prev_jump = inp.jump;

    // --- Suspension : un rayon par roue ---
    let mut contacts = 0u8;
    let mut nsum = Vec3::ZERO;
    for (wx, wy) in WHEELS {
        let anchor = rot * Vec3::new(wx, wy, 0.0);
        if let Some((t, n)) = arena::raycast(car.pos + anchor, -u, SUSP_LEN) {
            contacts += 1;
            nsum += n;
            let r = anchor - u * t;
            let vp = car.vel + car.ang_vel.cross(r);
            let a = (SUSP_K * (SUSP_LEN - t) - SUSP_C * vp.dot(n)).max(0.0);
            let imp = n * (a * dt);
            car.vel += imp;
            car.ang_vel += inv_inertia(rot, r.cross(imp));
        }
    }
    car.wheel_contacts = contacts;
    let n = if contacts > 0 { nsum.try_normalize().unwrap_or(u) } else { u };
    let grounded = contacts >= 3 && !(car.jumped && car.jump_time < 0.15);
    car.on_ground = grounded;
    if grounded {
        car.jumped = false;
        car.jumping = false;
        car.flip_used = false;
        car.flipping = false;
        car.since_jump_end = 0.0;
    }
    // Force d'adhérence : colle la voiture aux murs tant que les roues touchent.
    if contacts > 0 && !car.jumped {
        car.vel -= n * (STICKY_ACCEL * dt);
    }

    // --- Boost ---
    car.boosting = inp.boost && car.boost > 0.0;
    if car.boosting {
        car.vel += f * (BOOST_ACCEL * dt);
        car.boost = (car.boost - BOOST_USE_RATE * dt).max(0.0);
    }

    if grounded {
        // --- Conduite au sol ---
        let fp = (f - n * f.dot(n)).try_normalize().unwrap_or(f);
        let lp = n.cross(fp);
        let vf = car.vel.dot(fp);
        let thr = if car.boosting { 1.0 } else { inp.throttle };
        let dvf = if thr.abs() > 0.01 {
            if vf * thr < -20.0 {
                thr.signum() * BRAKE_ACCEL * dt
            } else {
                thr * throttle_accel(vf.abs()) * dt
            }
        } else {
            let d = COAST_DECEL * dt;
            -vf.clamp(-d, d)
        };
        car.vel += fp * dvf;

        // Dérapage (frein à main) : l'adhérence latérale chute progressivement.
        let target = if inp.handbrake { 1.0 } else { 0.0 };
        car.slide += (target - car.slide).clamp(-2.0 * dt, 5.0 * dt);
        let vl = car.vel.dot(lp);
        let slip = vl.abs() / (vl.abs() + vf.abs() + 1.0);
        let grip = (1.0 - 0.8 * slip) * (1.0 - 0.92 * car.slide);
        car.vel -= lp * (vl * (grip * 25.0 * dt).min(1.0));

        // Direction
        let want = -inp.steer * curvature(vf.abs()) * vf * (1.0 + car.slide);
        let wn = car.ang_vel.dot(n);
        let rate = 0.25 - 0.15 * car.slide;
        car.ang_vel += n * ((want - wn) * rate);
        car.turtle_time = 0.0;
    } else {
        // --- Contrôle aérien ---
        car.slide = 0.0;
        let mut w = rot.inverse() * car.ang_vel;
        if car.flipping && car.flip_time < FLIP_TORQUE_TIME {
            w.x = car.flip_axis.x * FLIP_SPIN;
            w.y = car.flip_axis.y * FLIP_SPIN;
        } else {
            w.x += (inp.roll * AIR_ROLL_ACCEL - AIR_ROLL_DAMP * w.x) * dt;
            w.y += (inp.pitch * AIR_PITCH_ACCEL - AIR_PITCH_DAMP * (1.0 - inp.pitch.abs()) * w.y) * dt;
            w.z += (-inp.yaw * AIR_YAW_ACCEL - AIR_YAW_DAMP * (1.0 - inp.yaw.abs()) * w.z) * dt;
        }
        // Voiture retournée et immobile : elle se remet d'elle-même sur ses roues.
        if car.turtle_time > 0.4 {
            let sn = arena::normal(car.pos);
            w.x += if l.dot(sn) > 0.0 { -45.0 } else { 45.0 } * dt;
        }
        car.ang_vel = rot * w;
        car.vel += f * (inp.throttle * AIR_THROTTLE_ACCEL * dt);
    }

    // --- Saut, double saut et flip ---
    if car.jumped {
        car.jump_time += dt;
        if !car.jumping {
            car.since_jump_end += dt;
        }
    }
    if jump_edge && grounded {
        car.vel += u * JUMP_IMPULSE;
        car.jumped = true;
        car.jumping = true;
        car.jump_time = 0.0;
        car.since_jump_end = 0.0;
        car.flip_used = false;
        car.on_ground = false;
    } else if jump_edge && !grounded && !car.flip_used && (!car.jumped || car.since_jump_end < FLIP_WINDOW) {
        car.flip_used = true;
        car.jumping = false;
        let fwd = inp.pitch;
        let side = (inp.yaw + inp.roll).clamp(-1.0, 1.0);
        let mag = (fwd * fwd + side * side).sqrt();
        if mag < DODGE_DEADZONE {
            car.vel += u * JUMP_IMPULSE;
        } else {
            let (df, ds) = (fwd / mag, side / mag);
            let fh = Vec3::new(f.x, f.y, 0.0).try_normalize().unwrap_or(Vec3::X);
            let rh = Vec3::new(fh.y, -fh.x, 0.0);
            let s = car.vel.dot(fh).abs() / CAR_MAX_SPEED;
            let imp_f = if df > 0.0 { 500.0 * df } else { 533.0 * (1.0 + 1.5 * s) * df };
            let imp_s = 500.0 * (1.0 + 0.9 * s) * ds;
            car.vel += fh * imp_f + rh * imp_s;
            car.flipping = true;
            car.flip_time = 0.0;
            car.flip_axis = Vec3::new(ds, df, 0.0);
        }
    }
    if car.jumping {
        if inp.jump && car.jump_time < JUMP_HOLD_TIME {
            car.vel += u * (JUMP_HOLD_ACCEL * dt);
        } else {
            car.jumping = false;
        }
    }
    if car.flipping {
        car.flip_time += dt;
        if car.flip_time > 0.15 && car.flip_time < 0.21 {
            car.vel.z *= 0.65;
        }
        if car.flip_time >= FLIP_TORQUE_TIME {
            car.flipping = false;
        }
    }

    // --- Intégration ---
    car.vel.z -= GRAVITY * dt;
    let speed = car.vel.length();
    if speed > CAR_MAX_SPEED {
        car.vel *= CAR_MAX_SPEED / speed;
    }
    let spin = car.ang_vel.length();
    if spin > CAR_MAX_SPIN {
        car.ang_vel *= CAR_MAX_SPIN / spin;
    }
    car.supersonic = speed >= if car.supersonic { SUPERSONIC_OFF } else { SUPERSONIC_ON };
    car.pos += car.vel * dt;
    car.rot = (Quat::from_scaled_axis(car.ang_vel * dt) * car.rot).normalize();

    let touching = collide_world(car);
    if touching && !grounded && car.vel.length() < 400.0 {
        car.turtle_time += dt;
    } else {
        car.turtle_time = 0.0;
    }
}

/// Collision de la carrosserie avec l'arène, testée aux 8 coins de la boîte.
fn collide_world(car: &mut Car) -> bool {
    let h = Vec3::from(CAR_HALF);
    let mut touching = false;
    for i in 0..8 {
        let c = Vec3::new(
            if i & 1 == 0 { h.x } else { -h.x },
            if i & 2 == 0 { h.y } else { -h.y },
            if i & 4 == 0 { h.z } else { -h.z },
        );
        let r = car.rot * c;
        let p = car.pos + r;
        let d = arena::sdf(p);
        if d <= 0.0 {
            continue;
        }
        touching = true;
        let n = arena::normal(p);
        let vn = (car.vel + car.ang_vel.cross(r)).dot(n);
        if vn < 0.0 {
            let rn = r.cross(n);
            let k = 1.0 + inv_inertia(car.rot, rn).cross(r).dot(n);
            let j = -vn / k;
            car.vel += n * j;
            car.ang_vel += inv_inertia(car.rot, rn) * j;
            // Frottement
            let vp = car.vel + car.ang_vel.cross(r);
            let vt = vp - n * vp.dot(n);
            let vtl = vt.length();
            if vtl > 1.0 {
                let t = vt / vtl;
                let rt = r.cross(t);
                let kt = 1.0 + inv_inertia(car.rot, rt).cross(r).dot(t);
                let jt = (vtl / kt).min(0.3 * j);
                car.vel -= t * jt;
                car.ang_vel -= inv_inertia(car.rot, rt) * jt;
            }
        }
        car.pos += n * d;
    }
    touching
}
