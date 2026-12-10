//! Constantes de gameplay. Unités : 1 unité ≈ 1 cm, secondes, radians.

pub const TICK_RATE: u32 = 120;
pub const DT: f32 = 1.0 / TICK_RATE as f32;
pub const GRAVITY: f32 = 650.0;

// --- Arène (axe Z vers le haut, buts aux extrémités ±Y) ---
pub const ARENA_HX: f32 = 3400.0;
pub const ARENA_HY: f32 = 4400.0;
pub const ARENA_H: f32 = 1900.0;
/// Rayon des coins arrondis (vue de dessus).
pub const CORNER_R: f32 = 1100.0;
/// Rayon des transitions sol/mur et mur/plafond.
pub const RAMP_R: f32 = 320.0;
pub const GOAL_HW: f32 = 900.0;
pub const GOAL_H: f32 = 640.0;
pub const GOAL_DEPTH: f32 = 820.0;
/// Prolongement du volume du but vers l'intérieur (coupe la rampe devant le but).
pub const GOAL_EXT: f32 = 400.0;

// --- Ballon ---
pub const BALL_R: f32 = 92.0;
pub const BALL_MASS: f32 = 30.0;
pub const BALL_MAX_SPEED: f32 = 6000.0;
pub const BALL_MAX_SPIN: f32 = 6.0;
pub const BALL_RESTITUTION: f32 = 0.6;
pub const BALL_FRICTION: f32 = 0.285;
pub const BALL_DRAG: f32 = 0.03;

// --- Voiture ---
pub const CAR_MASS: f32 = 180.0;
/// Demi-dimensions de la boîte de collision (avant, côté, haut).
pub const CAR_HALF: [f32; 3] = [59.0, 42.0, 18.0];
pub const CAR_REST_Z: f32 = 34.0;
pub const WHEELS: [(f32, f32); 4] = [(48.0, 32.0), (48.0, -32.0), (-42.0, 32.0), (-42.0, -32.0)];
pub const SUSP_LEN: f32 = 39.0;
pub const SUSP_K: f32 = 42.0;
pub const SUSP_C: f32 = 7.0;
pub const STICKY_ACCEL: f32 = 325.0;

pub const CAR_MAX_SPEED: f32 = 2300.0;
pub const THROTTLE_MAX_SPEED: f32 = 1410.0;
pub const BRAKE_ACCEL: f32 = 3500.0;
pub const COAST_DECEL: f32 = 525.0;
pub const BOOST_ACCEL: f32 = 991.67;
pub const BOOST_USE_RATE: f32 = 33.3;
pub const BOOST_START: f32 = 33.3;
pub const SUPERSONIC_ON: f32 = 2200.0;
pub const SUPERSONIC_OFF: f32 = 2100.0;
pub const CAR_MAX_SPIN: f32 = 5.5;

pub const JUMP_IMPULSE: f32 = 292.0;
pub const JUMP_HOLD_ACCEL: f32 = 1458.0;
pub const JUMP_HOLD_TIME: f32 = 0.2;
pub const FLIP_WINDOW: f32 = 1.25;
pub const FLIP_TORQUE_TIME: f32 = 0.65;
pub const FLIP_SPIN: f32 = 5.5;
pub const DODGE_DEADZONE: f32 = 0.5;

pub const AIR_PITCH_ACCEL: f32 = 12.46;
pub const AIR_YAW_ACCEL: f32 = 9.11;
pub const AIR_ROLL_ACCEL: f32 = 36.08;
pub const AIR_PITCH_DAMP: f32 = 2.8;
pub const AIR_YAW_DAMP: f32 = 1.89;
pub const AIR_ROLL_DAMP: f32 = 4.47;
pub const AIR_THROTTLE_ACCEL: f32 = 66.67;

// --- Boost ---
pub const NUM_PADS: usize = 30;
pub const PAD_SMALL_AMOUNT: f32 = 12.0;
pub const PAD_SMALL_RESPAWN: f32 = 4.0;
pub const PAD_BIG_RESPAWN: f32 = 10.0;
pub const PAD_SMALL_R: f32 = 144.0;
pub const PAD_BIG_R: f32 = 208.0;
pub const PAD_HEIGHT: f32 = 165.0;

// --- Match ---
pub const MATCH_TIME: f32 = 300.0;
pub const COUNTDOWN_TIME: f32 = 3.0;
pub const GOAL_PAUSE: f32 = 3.0;
pub const FINISH_PAUSE: f32 = 8.0;
pub const DEMO_RESPAWN: f32 = 3.0;
