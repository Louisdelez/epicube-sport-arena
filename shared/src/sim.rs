//! Boucle de simulation : collisions entre objets, pastilles, buts et déroulement du match.

use crate::arena::PADS;
use crate::ball::update_ball;
use crate::car::update_car;
use crate::consts::*;
use crate::state::*;
use glam::Vec3;

const KICKOFFS: [(f32, f32); 5] =
    [(-1600.0, -2700.0), (1600.0, -2700.0), (-300.0, -3300.0), (300.0, -3300.0), (0.0, -3900.0)];

impl GameState {
    pub fn new(seed: u32) -> Self {
        let mut s = GameState {
            tick: 0,
            cars: [Car::new(0), Car::new(1)],
            ball: Ball::new(),
            pad_timers: [0.0; NUM_PADS],
            phase: Phase::Waiting,
            phase_timer: 0.0,
            time_left: MATCH_TIME,
            score: [0, 0],
            overtime: false,
            last_scorer: 0,
            rng: seed | 1,
        };
        s.reset_kickoff();
        s
    }

    fn rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// Replace voitures, ballon et pastilles pour un engagement.
    pub fn reset_kickoff(&mut self) {
        let (x, y) = KICKOFFS[(self.rand() % 5) as usize];
        self.cars[0].place(x, y);
        self.cars[1].place(-x, -y);
        self.ball = Ball::new();
        self.pad_timers = [0.0; NUM_PADS];
    }

    pub fn start_match(&mut self) {
        self.score = [0, 0];
        self.time_left = MATCH_TIME;
        self.overtime = false;
        self.reset_kickoff();
        self.phase = Phase::Countdown;
        self.phase_timer = COUNTDOWN_TIME;
    }

    pub fn set_waiting(&mut self) {
        self.score = [0, 0];
        self.time_left = MATCH_TIME;
        self.overtime = false;
        self.reset_kickoff();
        self.phase = Phase::Waiting;
    }

    fn kickoff_countdown(&mut self) {
        self.reset_kickoff();
        self.phase = Phase::Countdown;
        self.phase_timer = COUNTDOWN_TIME;
    }

    /// Avance la simulation d'un tick.
    pub fn step(&mut self, inputs: &[Input; 2]) {
        self.tick = self.tick.wrapping_add(1);
        let frozen = matches!(self.phase, Phase::Countdown | Phase::Finished);

        for i in 0..2 {
            if !self.cars[i].active {
                continue;
            }
            self.cars[i].last_input = inputs[i];
            if self.cars[i].demolished {
                self.cars[i].respawn_timer -= DT;
                if self.cars[i].respawn_timer <= 0.0 {
                    let x = if self.rand() & 1 == 0 { -1900.0 } else { 1900.0 };
                    let y = if self.cars[i].team == 0 { -3300.0 } else { 3300.0 };
                    self.cars[i].place(x, y);
                }
                continue;
            }
            let inp = if frozen { Input::default() } else { inputs[i] };
            update_car(&mut self.cars[i], &inp);
        }

        {
            let (a, b) = self.cars.split_at_mut(1);
            if a[0].playing() && b[0].playing() {
                car_car(&mut a[0], &mut b[0]);
            }
        }

        let ball_live = matches!(self.phase, Phase::Waiting | Phase::Playing);
        if ball_live {
            update_ball(&mut self.ball);
            for car in self.cars.iter_mut() {
                if car.playing() {
                    car_ball(car, &mut self.ball);
                }
            }
        }

        // Pastilles de boost
        for (i, pad) in PADS.iter().enumerate() {
            if self.pad_timers[i] > 0.0 {
                self.pad_timers[i] = (self.pad_timers[i] - DT).max(0.0);
                continue;
            }
            let r = if pad.big { PAD_BIG_R } else { PAD_SMALL_R };
            for car in self.cars.iter_mut() {
                if !car.playing() || car.boost >= 100.0 || car.pos.z > PAD_HEIGHT {
                    continue;
                }
                let (dx, dy) = (car.pos.x - pad.x, car.pos.y - pad.y);
                if dx * dx + dy * dy < r * r {
                    car.boost = if pad.big { 100.0 } else { (car.boost + PAD_SMALL_AMOUNT).min(100.0) };
                    self.pad_timers[i] = if pad.big { PAD_BIG_RESPAWN } else { PAD_SMALL_RESPAWN };
                    break;
                }
            }
        }

        // But : le ballon a entièrement franchi la ligne.
        let goal = if ball_live && self.ball.pos.y.abs() > ARENA_HY + BALL_R {
            Some(if self.ball.pos.y > 0.0 { 0u8 } else { 1u8 })
        } else {
            None
        };

        match self.phase {
            Phase::Waiting => {
                if goal.is_some() {
                    self.ball = Ball::new();
                }
            }
            Phase::Countdown => {
                self.phase_timer -= DT;
                if self.phase_timer <= 0.0 {
                    self.phase = Phase::Playing;
                }
            }
            Phase::Playing => {
                if let Some(team) = goal {
                    self.score[team as usize] = self.score[team as usize].saturating_add(1);
                    self.last_scorer = team;
                    self.phase = Phase::GoalScored;
                    self.phase_timer = GOAL_PAUSE;
                    // Le souffle du but repousse les voitures.
                    let c = self.ball.pos;
                    for car in self.cars.iter_mut() {
                        let d = car.pos - c;
                        let dist = d.length();
                        if car.playing() && dist < 2000.0 {
                            let dir = (d + Vec3::Z * (0.4 * dist + 50.0)).normalize();
                            car.vel += dir * (1600.0 * (1.0 - dist / 2000.0));
                        }
                    }
                } else if !self.overtime {
                    self.time_left = (self.time_left - DT).max(0.0);
                    // À 0:00, le jeu continue jusqu'à ce que le ballon touche le sol.
                    if self.time_left <= 0.0 && self.ball.pos.z < BALL_R + 20.0 {
                        if self.score[0] != self.score[1] {
                            self.phase = Phase::Finished;
                            self.phase_timer = FINISH_PAUSE;
                        } else {
                            self.overtime = true;
                            self.kickoff_countdown();
                        }
                    }
                }
            }
            Phase::GoalScored => {
                self.phase_timer -= DT;
                if self.phase_timer <= 0.0 {
                    if self.overtime || (self.time_left <= 0.0 && self.score[0] != self.score[1]) {
                        self.phase = Phase::Finished;
                        self.phase_timer = FINISH_PAUSE;
                    } else {
                        if self.time_left <= 0.0 {
                            self.overtime = true;
                        }
                        self.kickoff_countdown();
                    }
                }
            }
            Phase::Finished => {
                self.phase_timer -= DT;
                if self.phase_timer <= 0.0 {
                    self.start_match();
                }
            }
        }
    }
}

/// Puissance supplémentaire donnée au ballon selon la vitesse d'impact.
fn hit_scale(dv: f32) -> f32 {
    if dv <= 500.0 {
        0.65
    } else if dv <= 2300.0 {
        0.65 - 0.10 * (dv - 500.0) / 1800.0
    } else {
        0.55 - 0.25 * ((dv - 2300.0) / 2300.0).min(1.0)
    }
}

fn car_ball(car: &mut Car, ball: &mut Ball) {
    let h = Vec3::from(CAR_HALF);
    let local = car.rot.inverse() * (ball.pos - car.pos);
    let cl = local.clamp(-h, h);
    let diff = local - cl;
    let dist = diff.length();
    if dist >= BALL_R {
        return;
    }
    let n = if dist > 1e-3 {
        car.rot * (diff / dist)
    } else {
        (ball.pos - car.pos).try_normalize().unwrap_or(Vec3::Z)
    };
    let r = car.rot * cl;
    let rel = ball.vel - (car.vel + car.ang_vel.cross(r));
    let vn = rel.dot(n);
    ball.pos += n * (BALL_R - dist);
    if vn >= 0.0 {
        return;
    }
    // Choc physique
    let j = -vn / (1.0 / BALL_MASS + 1.0 / CAR_MASS);
    ball.vel += n * (j / BALL_MASS);
    car.vel -= n * (j / CAR_MASS);
    // Frottement : permet de porter le ballon et lui donne de l'effet.
    let rb = -n * BALL_R;
    let slip = (rel - n * vn) + ball.ang_vel.cross(rb);
    let sl = slip.length();
    if sl > 0.01 {
        let k = (2.0f32 / 7.0).min(2.0 * (j / BALL_MASS) / sl);
        let dv = -slip * k;
        ball.vel += dv;
        ball.ang_vel += rb.cross(dv) * (2.5 / (BALL_R * BALL_R));
    }
    // Impulsion de frappe, orientée depuis le centre de la voiture.
    let dv = rel.length().min(4600.0);
    let f = car.forward();
    let mut d = ball.pos - car.pos;
    d.z *= 0.35;
    let d = d.try_normalize().unwrap_or(n);
    let d = (d - f * (0.35 * d.dot(f))).try_normalize().unwrap_or(n);
    ball.vel += d * (dv * hit_scale(dv));
}

/// Teste les coins de `a` dans la boîte de `b`. Retourne vrai s'il y a contact.
fn corners_in_box(a: &mut Car, b: &mut Car) -> bool {
    let h = Vec3::from(CAR_HALF);
    let mut hit = false;
    for i in 0..8 {
        let c = Vec3::new(
            if i & 1 == 0 { h.x } else { -h.x },
            if i & 2 == 0 { h.y } else { -h.y },
            if i & 4 == 0 { h.z } else { -h.z },
        );
        let p = a.pos + a.rot * c;
        let q = b.rot.inverse() * (p - b.pos);
        let pen = h - q.abs();
        if pen.min_element() <= 0.0 {
            continue;
        }
        hit = true;
        let axis = if pen.x <= pen.y && pen.x <= pen.z {
            Vec3::X * q.x.signum()
        } else if pen.y <= pen.z {
            Vec3::Y * q.y.signum()
        } else {
            Vec3::Z * q.z.signum()
        };
        let n = b.rot * axis;
        let depth = pen.min_element();
        let vn = (a.vel - b.vel).dot(n);
        if vn < 0.0 {
            let j = -1.2 * vn * 0.5;
            a.vel += n * j;
            b.vel -= n * j;
        }
        a.pos += n * (depth * 0.5);
        b.pos -= n * (depth * 0.5);
    }
    hit
}

fn car_car(a: &mut Car, b: &mut Car) {
    if (a.pos - b.pos).length_squared() > 160.0 * 160.0 {
        return;
    }
    // Vitesses avant le choc, pour juger d'une démolition.
    let dir = (b.pos - a.pos).try_normalize().unwrap_or(Vec3::X);
    let closing_a = a.vel.dot(dir);
    let closing_b = -b.vel.dot(dir);
    let (a_super, b_super) = (a.supersonic, b.supersonic);
    let hit = corners_in_box(a, b) | corners_in_box(b, a);
    if !hit || a.team == b.team {
        return;
    }
    if a_super && closing_a > 1800.0 && closing_a > closing_b {
        b.demolished = true;
        b.respawn_timer = DEMO_RESPAWN;
    } else if b_super && closing_b > 1800.0 {
        a.demolished = true;
        a.respawn_timer = DEMO_RESPAWN;
    }
}
