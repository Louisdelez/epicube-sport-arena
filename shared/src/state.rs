use crate::consts::*;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Commandes d'un joueur pour un tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Input {
    /// -1 (marche arrière / frein) .. 1 (accélérateur)
    pub throttle: f32,
    /// -1 (gauche) .. 1 (droite)
    pub steer: f32,
    /// En l'air : 1 = nez vers le bas, -1 = nez vers le haut
    pub pitch: f32,
    /// En l'air : 1 = droite
    pub yaw: f32,
    /// En l'air : 1 = tonneau à droite
    pub roll: f32,
    pub jump: bool,
    pub boost: bool,
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Car {
    pub active: bool,
    pub team: u8,
    pub pos: Vec3,
    pub vel: Vec3,
    pub ang_vel: Vec3,
    pub rot: Quat,
    pub boost: f32,
    pub on_ground: bool,
    pub wheel_contacts: u8,
    /// Vrai entre un saut et l'atterrissage.
    pub jumped: bool,
    /// Vrai tant que la poussée du premier saut est maintenue.
    pub jumping: bool,
    pub jump_time: f32,
    pub since_jump_end: f32,
    pub flip_used: bool,
    pub flipping: bool,
    pub flip_time: f32,
    /// Axe local du flip (x = tonneau, y = tangage).
    pub flip_axis: Vec3,
    pub prev_jump: bool,
    pub slide: f32,
    pub boosting: bool,
    pub supersonic: bool,
    pub demolished: bool,
    pub respawn_timer: f32,
    pub turtle_time: f32,
    pub last_input: Input,
}

impl Car {
    pub fn new(team: u8) -> Self {
        Car {
            active: false,
            team,
            pos: Vec3::new(0.0, 0.0, CAR_REST_Z),
            vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            rot: Quat::IDENTITY,
            boost: BOOST_START,
            on_ground: false,
            wheel_contacts: 0,
            jumped: false,
            jumping: false,
            jump_time: 0.0,
            since_jump_end: 0.0,
            flip_used: false,
            flipping: false,
            flip_time: 0.0,
            flip_axis: Vec3::ZERO,
            prev_jump: false,
            slide: 0.0,
            boosting: false,
            supersonic: false,
            demolished: false,
            respawn_timer: 0.0,
            turtle_time: 0.0,
            last_input: Input::default(),
        }
    }

    /// Replace la voiture à l'arrêt, tournée vers le centre du terrain.
    pub fn place(&mut self, x: f32, y: f32) {
        let (active, team) = (self.active, self.team);
        *self = Car::new(team);
        self.active = active;
        self.pos = Vec3::new(x, y, CAR_REST_Z);
        self.rot = Quat::from_rotation_z((-y).atan2(-x));
    }

    pub fn forward(&self) -> Vec3 {
        self.rot * Vec3::X
    }
    pub fn left(&self) -> Vec3 {
        self.rot * Vec3::Y
    }
    pub fn up(&self) -> Vec3 {
        self.rot * Vec3::Z
    }
    pub fn playing(&self) -> bool {
        self.active && !self.demolished
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Ball {
    pub pos: Vec3,
    pub vel: Vec3,
    pub ang_vel: Vec3,
    pub rot: Quat,
}

impl Ball {
    pub fn new() -> Self {
        Ball { pos: Vec3::new(0.0, 0.0, BALL_R + 1.0), vel: Vec3::ZERO, ang_vel: Vec3::ZERO, rot: Quat::IDENTITY }
    }
}

impl Default for Ball {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Jeu libre en attendant un adversaire.
    Waiting,
    Countdown,
    Playing,
    GoalScored,
    Finished,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameState {
    pub tick: u32,
    pub cars: [Car; 2],
    pub ball: Ball,
    /// Temps restant avant réapparition de chaque pastille (0 = disponible).
    pub pad_timers: [f32; NUM_PADS],
    pub phase: Phase,
    pub phase_timer: f32,
    pub time_left: f32,
    pub score: [u8; 2],
    pub overtime: bool,
    pub last_scorer: u8,
    pub rng: u32,
}
