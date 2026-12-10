use shared::consts::*;
use shared::glam::Vec3;
use shared::state::*;

fn solo() -> GameState {
    let mut s = GameState::new(7);
    s.cars[0].active = true;
    s.cars[0].place(0.0, -2000.0);
    s.ball.pos = Vec3::new(1500.0, 0.0, BALL_R);
    s
}

fn run(s: &mut GameState, inp: Input, ticks: u32) {
    for _ in 0..ticks {
        s.step(&[inp, Input::default()]);
    }
}

#[test]
fn car_settles_at_rest() {
    let mut s = solo();
    run(&mut s, Input::default(), 240);
    let c = &s.cars[0];
    println!("repos: z={:.2} vel={:.2} up.z={:.3}", c.pos.z, c.vel.length(), c.up().z);
    assert!(c.on_ground);
    assert!((c.pos.z - 33.0).abs() < 4.0);
    assert!(c.vel.length() < 5.0);
    assert!(c.up().z > 0.999);
}

#[test]
fn throttle_reaches_top_speed_and_boost_goes_supersonic() {
    let mut s = solo();
    s.cars[0].place(500.0, -3500.0);
    run(&mut s, Input { throttle: 1.0, ..Default::default() }, 360);
    let v = s.cars[0].vel.length();
    println!("vitesse après 3 s plein gaz: {v:.0}");
    assert!(v > 1300.0 && v < 1420.0);
    s.cars[0].boost = 100.0;
    s.pad_timers = [99.0; NUM_PADS]; // pas de recharge pendant la mesure
    run(&mut s, Input { throttle: 1.0, boost: true, ..Default::default() }, 150);
    println!("avec boost: {:.0} supersonique={}", s.cars[0].vel.length(), s.cars[0].supersonic);
    assert!(s.cars[0].supersonic);
    assert!(s.cars[0].boost < 70.0);
}

#[test]
fn steering_turns_the_car() {
    let mut s = solo();
    run(&mut s, Input { throttle: 1.0, ..Default::default() }, 120);
    let f0 = s.cars[0].forward();
    run(&mut s, Input { throttle: 1.0, steer: 1.0, ..Default::default() }, 60);
    let f1 = s.cars[0].forward();
    let cross = f0.cross(f1).z;
    println!("virage à droite: angle={:.1}°", f0.angle_between(f1).to_degrees());
    assert!(cross < -0.3, "doit tourner à droite");
    assert!(s.cars[0].up().z > 0.97);
}

#[test]
fn jump_and_double_jump_heights() {
    let mut s = solo();
    run(&mut s, Input::default(), 60);
    let hold = Input { jump: true, ..Default::default() };
    let mut peak: f32 = 0.0;
    for _ in 0..240 {
        s.step(&[hold, Input::default()]);
        peak = peak.max(s.cars[0].pos.z);
    }
    println!("saut simple: sommet z={peak:.0}");
    assert!(peak > 180.0 && peak < 320.0);
    assert!(s.cars[0].on_ground);

    // Double saut
    run(&mut s, Input::default(), 30);
    run(&mut s, hold, 24);
    run(&mut s, Input::default(), 2);
    let mut peak2: f32 = 0.0;
    for _ in 0..300 {
        s.step(&[hold, Input::default()]);
        peak2 = peak2.max(s.cars[0].pos.z);
    }
    println!("double saut: sommet z={peak2:.0}");
    assert!(peak2 > peak + 100.0);
}

#[test]
fn front_flip_gives_speed_and_lands_on_wheels() {
    let mut s = solo();
    run(&mut s, Input { throttle: 1.0, ..Default::default() }, 120);
    let v0 = s.cars[0].vel.length();
    run(&mut s, Input { throttle: 1.0, jump: true, ..Default::default() }, 6);
    run(&mut s, Input { throttle: 1.0, ..Default::default() }, 3);
    run(&mut s, Input { throttle: 1.0, pitch: 1.0, jump: true, ..Default::default() }, 2);
    assert!(s.cars[0].flipping);
    let v1 = s.cars[0].vel.length();
    run(&mut s, Input { throttle: 1.0, ..Default::default() }, 300);
    let c = &s.cars[0];
    println!("flip avant: {v0:.0} -> {v1:.0}, au sol={} up.z={:.2}", c.on_ground, c.up().z);
    assert!(v1 > v0 + 300.0);
    assert!(c.on_ground && c.up().z > 0.95);
}

#[test]
fn car_drives_up_the_wall() {
    let mut s = solo();
    s.cars[0].place(1000.0, 0.0);
    s.cars[0].rot = shared::glam::Quat::IDENTITY; // face au mur +X
    s.cars[0].boost = 100.0;
    let mut max_z: f32 = 0.0;
    for _ in 0..300 {
        s.step(&[Input { throttle: 1.0, boost: true, ..Default::default() }, Input::default()]);
        max_z = max_z.max(s.cars[0].pos.z);
    }
    println!("montée au mur: z max={max_z:.0}");
    assert!(max_z > 900.0);
}

#[test]
fn ball_bounces_and_comes_to_rest() {
    let mut s = solo();
    s.ball.pos = Vec3::new(0.0, 0.0, 1000.0);
    s.ball.vel = Vec3::new(300.0, 0.0, 0.0);
    let mut peak_after: f32 = 0.0;
    let mut bounced = false;
    for _ in 0..(120 * 30) {
        s.step(&[Input::default(); 2]);
        if s.ball.pos.z < BALL_R + 5.0 {
            bounced = true;
        }
        if bounced {
            peak_after = peak_after.max(s.ball.pos.z);
        }
        assert!(shared::arena::sdf(s.ball.pos) < -BALL_R + 2.0, "ballon hors de l'arène");
    }
    println!("rebond: sommet {peak_after:.0}, vitesse finale {:.1}", s.ball.vel.length());
    assert!(peak_after > 300.0 && peak_after < 600.0);
    assert!(s.ball.vel.length() < 30.0);
}

#[test]
fn car_hits_ball_and_scores() {
    let mut s = GameState::new(3);
    s.cars[0].active = true;
    s.cars[1].active = true;
    s.start_match();
    // Place la voiture bleue derrière le ballon, face au but orange (+Y).
    s.cars[0].place(0.0, -1500.0);
    s.cars[1].place(3000.0, 3000.0);
    let drive = Input { throttle: 1.0, boost: true, ..Default::default() };
    let mut max_ball: f32 = 0.0;
    let mut saw_goal = false;
    for _ in 0..(120 * 14) {
        s.step(&[drive, Input::default()]);
        max_ball = max_ball.max(s.ball.vel.length());
        if s.phase == Phase::GoalScored {
            saw_goal = true;
        }
    }
    println!("frappe: vitesse max du ballon {max_ball:.0}, score {:?}, phase {:?}", s.score, s.phase);
    assert!(max_ball > 1500.0);
    assert!(saw_goal && s.score[0] >= 1);
}

#[test]
fn boost_pads_refill() {
    let mut s = solo();
    s.cars[0].place(-2900.0, 0.0);
    s.cars[0].boost = 0.0;
    run(&mut s, Input::default(), 2);
    assert_eq!(s.cars[0].boost, 100.0);
    assert!(s.pad_timers[0] > 9.0);
}

#[test]
fn bots_play_a_stable_match() {
    let mut s = GameState::new(11);
    s.cars[0].active = true;
    s.cars[1].active = true;
    s.start_match();
    for _ in 0..(120 * 120) {
        let i = [shared::bot::bot_input(&s, 0), shared::bot::bot_input(&s, 1)];
        s.step(&i);
        for c in &s.cars {
            assert!(c.pos.is_finite() && c.vel.is_finite());
            assert!(c.demolished || shared::arena::sdf(c.pos) < 30.0, "voiture hors de l'arène: {:?}", c.pos);
        }
        assert!(s.ball.pos.is_finite());
    }
    println!("2 min de match entre bots: score {:?}, temps restant {:.0}", s.score, s.time_left);
}

#[test]
fn state_roundtrips_over_the_wire() {
    let s = GameState::new(5);
    let bytes = shared::protocol::encode(&shared::protocol::ServerMsg::Snapshot { ack: 9, state: s });
    println!("taille d'un instantané: {} octets", bytes.len());
    assert!(bytes.len() < 1200);
    assert!(shared::protocol::decode::<shared::protocol::ServerMsg>(&bytes).is_some());
}
