//! Epicube Sport Arena : fenêtre, écran titre, boucle de jeu, scène et interface.

mod camera;
mod gfx;
mod hud;
mod input;
mod menu;
mod meshes;
mod session;

use camera::Camera;
use gfx::*;
use glam::{Mat4, Vec3};
use hud::Hud;
use input::Controls;
use menu::{Choice, Menu, ITEMS};
use session::{Mode, Session};
use shared::arena::PADS;
use shared::consts::*;
use shared::protocol::DEFAULT_PORT;
use shared::state::Phase;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const BLUE: [f32; 4] = [0.06, 0.28, 1.0, 1.0];
const ORANGE: [f32; 4] = [1.0, 0.36, 0.04, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

struct Opts {
    /// `None` : le jeu s'ouvre sur l'écran titre.
    mode: Option<Mode>,
    autopilot: bool,
    ball_cam: bool,
    shot: Option<String>,
    shot_ticks: u32,
    /// Héberge une partie dès le lancement.
    host: bool,
}

fn parse_args() -> Opts {
    let mut o = Opts { mode: None, autopilot: false, ball_cam: true, shot: None, shot_ticks: 240, host: false };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--connect" | "-c" => {
                let mut addr = args.next().unwrap_or_else(|| "127.0.0.1".into());
                if !addr.contains(':') {
                    addr = format!("{addr}:{DEFAULT_PORT}");
                }
                o.mode = Some(Mode::Online(addr));
            }
            "--offline" => o.mode = Some(Mode::Offline),
            "--freeplay" => o.mode = Some(Mode::Freeplay),
            "--host" => o.host = true,
            "--autopilot" => o.autopilot = true,
            "--no-ballcam" => o.ball_cam = false,
            "--shot" => o.shot = args.next(),
            "--shot-ticks" => o.shot_ticks = args.next().and_then(|v| v.parse().ok()).unwrap_or(240),
            "--version" | "-V" => {
                println!("epicube-sport-arena {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Usage : epicube-sport-arena [options]\n\
                     \x20 (sans option)        écran titre\n\
                     \x20 --connect IP[:PORT]  se connecte à un serveur (port {DEFAULT_PORT} par défaut)\n\
                     \x20 --offline            match contre le bot\n\
                     \x20 --freeplay           jeu libre, seul sur le terrain\n\
                     \x20 --host               héberge une partie (port {DEFAULT_PORT})\n\
                     \x20 --autopilot          laisse le bot conduire votre voiture\n\
                     \x20 --no-ballcam         démarre sans la caméra ballon\n\
                     \x20 --shot F.png         enregistre une capture puis quitte (--shot-ticks N)\n\
                     \x20 --version            affiche la version"
                );
                std::process::exit(0);
            }
            _ => eprintln!("Argument ignoré : {a}"),
        }
    }
    o
}

struct Particle {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max: f32,
    size: f32,
    color: [f32; 3],
    drag: f32,
}

struct Particles {
    list: Vec<Particle>,
    rng: u32,
}

impl Particles {
    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn dir(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(self.rand() * 2.0 - 1.0, self.rand() * 2.0 - 1.0, self.rand() * 2.0 - 1.0);
            if v.length_squared() <= 1.0 && v.length_squared() > 0.01 {
                return v;
            }
        }
    }

    fn burst(&mut self, pos: Vec3, color: [f32; 3], count: usize, speed: f32, size: f32, life: f32) {
        for _ in 0..count {
            let vel = self.dir() * speed * (0.3 + 0.7 * self.rand());
            let max = life * (0.5 + 0.5 * self.rand());
            self.list.push(Particle { pos, vel, life: max, max, size, color, drag: 1.5 });
        }
    }

    fn update(&mut self, dt: f32) {
        for p in self.list.iter_mut() {
            p.pos += p.vel * dt;
            p.vel *= 1.0 - p.drag * dt;
            p.life -= dt;
        }
        self.list.retain(|p| p.life > 0.0);
    }
}

struct Running {
    gfx: Gfx,
    session: Session,
    controls: Controls,
    camera: Camera,
    particles: Particles,
    last: Instant,
    acc: f32,
    time: f32,
    ticks: u32,
    prev_phase: Phase,
    phase_age: f32,
    prev_demo: [bool; 2],
    menu: Option<Menu>,
    /// Signal d'arrêt du serveur hébergé par ce jeu, s'il y en a un.
    host: Option<Arc<AtomicBool>>,
    host_ip: Option<String>,
    cursor: (f32, f32),
    ball_cam_default: bool,
    autopilot: bool,
    quit: bool,
}

/// Fichier où le jeu retient la dernière adresse saisie, à côté de l'exécutable.
fn config_path() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("epicube-sport-arena.cfg"))
}

fn load_address() -> String {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("adresse=").map(|s| s.trim().to_string())))
        .unwrap_or_default()
}

fn save_address(addr: &str) {
    if let Some(p) = config_path() {
        let _ = std::fs::write(p, format!("adresse={addr}\n"));
    }
}

/// Adresse de cette machine sur le réseau local, à donner à l'adversaire.
/// `connect` sur un socket UDP choisit seulement la route : aucun paquet n'est envoyé.
fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

impl Running {
    fn stop_host(&mut self) {
        if let Some(stop) = self.host.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.host_ip = None;
    }

    /// Démarre une partie et quitte l'écran titre.
    fn start(&mut self, choice: Choice) {
        let mode = match choice {
            Choice::Quit => {
                self.quit = true;
                return;
            }
            Choice::Bot => Mode::Offline,
            Choice::Freeplay => Mode::Freeplay,
            Choice::Join => {
                let Some(menu) = self.menu.as_mut() else { return };
                if !menu.entering {
                    menu.entering = true;
                    menu.error = None;
                    return;
                }
                let mut addr = menu.address.trim().to_string();
                if addr.is_empty() {
                    menu.error = Some("SAISISSEZ L'ADRESSE DU SERVEUR".into());
                    return;
                }
                save_address(&addr);
                if !addr.contains(':') {
                    addr = format!("{addr}:{DEFAULT_PORT}");
                }
                Mode::Online(addr)
            }
            Choice::Host => {
                self.stop_host();
                match arena_server::Server::bind(DEFAULT_PORT) {
                    Ok(mut server) => {
                        server.verbose = false;
                        let stop = Arc::new(AtomicBool::new(false));
                        let flag = stop.clone();
                        let port = server.port;
                        std::thread::spawn(move || server.run(flag));
                        self.host = Some(stop);
                        self.host_ip = local_ip();
                        Mode::Online(format!("127.0.0.1:{port}"))
                    }
                    Err(_) => {
                        if let Some(menu) = self.menu.as_mut() {
                            menu.error = Some(format!("LE PORT {DEFAULT_PORT} EST DEJA UTILISE SUR CETTE MACHINE"));
                        }
                        return;
                    }
                }
            }
        };
        if choice != Choice::Host {
            self.stop_host();
        }
        self.session = Session::new(mode, self.autopilot);
        self.reset_game();
        self.menu = None;
    }

    fn reset_game(&mut self) {
        self.acc = 0.0;
        self.ticks = 0;
        self.prev_phase = self.session.state.phase;
        self.phase_age = 0.0;
        self.prev_demo = [false; 2];
        self.particles.list.clear();
        self.camera = Camera::new(self.ball_cam_default);
        self.controls.release_all();
    }

    fn back_to_menu(&mut self) {
        self.stop_host();
        self.session = Session::new(Mode::Spectate, false);
        self.reset_game();
        self.menu = Some(Menu::new(load_address()));
    }

    /// Caméra de l'écran titre : tour lent de l'arène ; le ballon est relancé de temps en temps.
    fn menu_scene(&mut self) {
        let t = self.ticks as f32 * DT * 0.06;
        self.camera.pos = Vec3::new(t.sin() * 2700.0, t.cos() * 3700.0, 1050.0);
        self.camera.look = Vec3::new(0.0, 0.0, 250.0);
        self.camera.fov = 70f32.to_radians();
        let a = self.particles.rand() * std::f32::consts::TAU;
        let up = self.particles.rand();
        let ball = &mut self.session.state.ball;
        if ball.vel.length() < 40.0 && ball.pos.z < BALL_R + 5.0 {
            ball.vel = Vec3::new(a.cos() * 1400.0, a.sin() * 1400.0, 900.0 + 600.0 * up);
        }
    }

    fn menu_key(&mut self, code: KeyCode, text: Option<&str>) {
        let Some(menu) = self.menu.as_mut() else { return };
        if menu.entering {
            match code {
                KeyCode::Escape => {
                    menu.entering = false;
                    menu.error = None;
                }
                KeyCode::Enter | KeyCode::NumpadEnter => self.start(Choice::Join),
                KeyCode::Backspace => {
                    menu.address.pop();
                }
                _ => {
                    for c in text.unwrap_or("").chars() {
                        if (c.is_ascii_alphanumeric() || ".:-".contains(c)) && menu.address.len() < 40 {
                            menu.address.push(c.to_ascii_lowercase());
                        }
                    }
                }
            }
            return;
        }
        match code {
            KeyCode::Escape => self.quit = true,
            KeyCode::ArrowUp | KeyCode::KeyW => menu.move_sel(-1),
            KeyCode::ArrowDown | KeyCode::KeyS => menu.move_sel(1),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                let c = ITEMS[menu.sel].0;
                self.start(c);
            }
            KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4 | KeyCode::Digit5 => {
                let i = match code {
                    KeyCode::Digit1 => 0,
                    KeyCode::Digit2 => 1,
                    KeyCode::Digit3 => 2,
                    KeyCode::Digit4 => 3,
                    _ => 4,
                };
                menu.sel = i;
                self.start(ITEMS[i].0);
            }
            _ => {}
        }
    }

    /// Navigation à la manette, lue une fois par image.
    fn pad_menu(&mut self) {
        let [up, down, ok, back, pause] = std::mem::take(&mut self.controls.pad_menu);
        match self.menu.as_mut() {
            Some(menu) if menu.entering => {
                if ok {
                    self.start(Choice::Join);
                } else if back {
                    menu.entering = false;
                }
            }
            Some(menu) => {
                if up {
                    menu.move_sel(-1);
                }
                if down {
                    menu.move_sel(1);
                }
                if ok {
                    let c = ITEMS[menu.sel].0;
                    self.start(c);
                }
            }
            None => {
                if pause {
                    self.back_to_menu();
                }
            }
        }
    }

    /// Un pas de simulation et les effets visuels qui en découlent.
    fn sim_tick(&mut self) {
        let input = self.controls.sample();
        if self.controls.pad_toggle_cam {
            self.camera.ball_cam = !self.camera.ball_cam;
        }
        if !self.session.tick(input) {
            return;
        }
        self.ticks += 1;
        let s = &self.session.state;

        if s.phase != self.prev_phase {
            if s.phase == Phase::GoalScored {
                let c = if s.last_scorer == 0 { BLUE } else { ORANGE };
                let pos = s.ball.pos;
                self.particles.burst(pos, [c[0] * 2.0, c[1] * 2.0, c[2] * 2.0], 500, 2600.0, 70.0, 1.6);
                self.particles.burst(pos, [2.0, 2.0, 2.0], 120, 1200.0, 110.0, 0.7);
            }
            self.prev_phase = s.phase;
            self.phase_age = 0.0;
        }
        self.phase_age += DT;

        for (i, car) in s.cars.iter().enumerate() {
            if !car.active {
                continue;
            }
            if car.demolished && !self.prev_demo[i] {
                self.particles.burst(car.pos, [2.0, 1.2, 0.4], 200, 900.0, 60.0, 1.0);
            }
            self.prev_demo[i] = car.demolished;
            if car.demolished {
                continue;
            }
            let (f, l) = (car.forward(), car.left());
            if car.boosting {
                for _ in 0..2 {
                    let jitter = self.particles.dir() * 70.0;
                    let pos = car.pos - f * 64.0 + self.particles.dir() * 5.0;
                    let hot = self.particles.rand();
                    self.particles.list.push(Particle {
                        pos,
                        vel: car.vel - f * 650.0 + jitter,
                        life: 0.28,
                        max: 0.28,
                        size: 26.0,
                        color: [1.6, 0.55 + 0.5 * hot, 0.12 + 0.3 * hot],
                        drag: 3.0,
                    });
                }
            }
            if car.supersonic && car.on_ground {
                for side in [-1.0f32, 1.0] {
                    self.particles.list.push(Particle {
                        pos: car.pos - f * 45.0 + l * (side * 36.0) - car.up() * 28.0,
                        vel: Vec3::ZERO,
                        life: 0.45,
                        max: 0.45,
                        size: 11.0,
                        color: [0.7, 0.85, 1.3],
                        drag: 0.0,
                    });
                }
            }
        }
        self.particles.update(DT);
    }

    fn update_camera(&mut self, alpha: f32, dt: f32) {
        let s = &self.session.state;
        let me = self.session.me;
        let car = &s.cars[me];
        let pos = car.pos + car.vel * (alpha * DT) + self.session.offsets[me];
        let ball = s.ball.pos + self.session.offsets[2];
        self.camera.update(pos, car.forward(), car.vel.length(), ball, dt);
    }

    fn build_frame(&self, alpha: f32) -> Frame {
        let s = &self.session.state;
        let ex = alpha * DT;
        let mut draws = vec![Draw {
            mesh: MESH_ARENA,
            model: Mat4::IDENTITY,
            color: WHITE,
            params: [KIND_ARENA, 0.0, 0.0, 0.0],
            shadow: false,
        }];

        for (i, pad) in PADS.iter().enumerate() {
            let on = s.pad_timers[i] <= 0.0;
            let (r, h) = if pad.big { (95.0, 9.0) } else { (48.0, 5.0) };
            let glow = if on { 1.5 } else { 0.12 };
            draws.push(Draw {
                mesh: MESH_DISC,
                model: Mat4::from_scale_rotation_translation(
                    Vec3::new(r, r, h),
                    glam::Quat::IDENTITY,
                    Vec3::new(pad.x, pad.y, 0.0),
                ),
                color: [1.0, 0.62, 0.1, 1.0],
                params: [KIND_GLOW, glow, 0.0, 0.0],
                shadow: false,
            });
            if pad.big && on {
                let bob = 85.0 + 10.0 * (self.time * 2.5 + i as f32).sin();
                draws.push(Draw {
                    mesh: MESH_SPHERE,
                    model: Mat4::from_scale_rotation_translation(
                        Vec3::splat(40.0),
                        glam::Quat::IDENTITY,
                        Vec3::new(pad.x, pad.y, bob),
                    ),
                    color: [1.0, 0.7, 0.15, 1.0],
                    params: [KIND_GLOW, 1.8, 0.0, 0.0],
                    shadow: true,
                });
            }
        }

        for (i, car) in s.cars.iter().enumerate() {
            if !car.playing() {
                continue;
            }
            let pos = car.pos + car.vel * ex + self.session.offsets[i];
            draws.push(Draw {
                mesh: MESH_CAR,
                model: Mat4::from_rotation_translation(car.rot, pos),
                color: if car.team == 0 { BLUE } else { ORANGE },
                params: [KIND_LIT, 0.0, 0.0, 0.0],
                shadow: true,
            });
        }

        if s.phase != Phase::GoalScored {
            let live = matches!(s.phase, Phase::Waiting | Phase::Playing);
            let pos = s.ball.pos + if live { s.ball.vel * ex } else { Vec3::ZERO } + self.session.offsets[2];
            draws.push(Draw {
                mesh: MESH_BALL,
                model: Mat4::from_scale_rotation_translation(Vec3::splat(BALL_R), s.ball.rot, pos),
                color: WHITE,
                params: [KIND_LIT, 0.0, 0.0, 0.0],
                shadow: true,
            });
        }

        let particles = self
            .particles
            .list
            .iter()
            .map(|p| {
                let a = (p.life / p.max).clamp(0.0, 1.0);
                ParticleInst {
                    pos_size: [p.pos.x, p.pos.y, p.pos.z, p.size * (0.4 + 0.6 * a)],
                    color: [p.color[0], p.color[1], p.color[2], a],
                }
            })
            .collect();

        let (w, h) = self.gfx.size();
        let view = self.camera.view();
        Frame {
            view_proj: self.camera.proj(w / h) * view,
            cam_pos: self.camera.pos,
            cam_right: view.row(0).truncate(),
            cam_up: view.row(1).truncate(),
            time: self.time,
            draws,
            particles,
            hud: match &self.menu {
                Some(m) => m.hud(w, h, self.time, env!("CARGO_PKG_VERSION")),
                None => self.build_hud(w, h),
            },
        }
    }

    fn build_hud(&self, w: f32, h: f32) -> Vec<HudInst> {
        let s = &self.session.state;
        let me = &s.cars[self.session.me];
        let k = h / 720.0;
        let cx = w * 0.5;
        let mut hud = Hud::new();

        // Bandeau du score
        let dark = [0.02, 0.025, 0.04, 0.8];
        hud.rect(cx - 160.0 * k, 12.0 * k, 90.0 * k, 54.0 * k, [BLUE[0], BLUE[1], BLUE[2], 0.92]);
        hud.rect(cx + 70.0 * k, 12.0 * k, 90.0 * k, 54.0 * k, [ORANGE[0], ORANGE[1], ORANGE[2], 0.92]);
        hud.rect(cx - 70.0 * k, 12.0 * k, 140.0 * k, 54.0 * k, dark);
        hud.text_centered(&s.score[0].to_string(), cx - 115.0 * k, 22.0 * k, 5.0 * k, WHITE);
        hud.text_centered(&s.score[1].to_string(), cx + 115.0 * k, 22.0 * k, 5.0 * k, WHITE);
        let clock = if s.overtime {
            "PROL.".to_string()
        } else {
            let t = s.time_left.ceil() as u32;
            format!("{}:{:02}", t / 60, t % 60)
        };
        hud.text_centered(&clock, cx, 25.0 * k, 4.0 * k, WHITE);

        // Jauge de boost
        let (gx, gy, gr) = (w - 125.0 * k, h - 125.0 * k, 85.0 * k);
        hud.gauge(gx, gy, gr, me.boost / 100.0, [1.0, 0.6, 0.08, 1.0]);
        hud.text_centered(&format!("{}", me.boost.round() as u32), gx, gy - 24.0 * k, 6.0 * k, WHITE);
        hud.text_centered("BOOST", gx, gy + 26.0 * k, 2.0 * k, [1.0, 0.8, 0.5, 0.9]);
        if me.supersonic {
            hud.text_centered("SUPERSONIQUE", gx, gy - gr - 22.0 * k, 2.0 * k, [0.7, 0.9, 1.0, 1.0]);
        }

        // Messages au centre
        let my = h * 0.27;
        if let Some(status) = self.session.status {
            hud.text_centered(status, cx, my, 5.0 * k, WHITE);
        } else {
            match s.phase {
                Phase::Waiting => {
                    let msg = if self.session.online() { "EN ATTENTE D'UN ADVERSAIRE" } else { "JEU LIBRE" };
                    hud.text_centered(msg, cx, 84.0 * k, 2.5 * k, [1.0, 1.0, 1.0, 0.85]);
                    if self.host.is_some() {
                        let ip = self.host_ip.as_deref().unwrap_or("ADRESSE INCONNUE");
                        hud.text_centered(
                            &format!("ADRESSE A DONNER A L'ADVERSAIRE : {ip}"),
                            cx,
                            112.0 * k,
                            2.5 * k,
                            [1.0, 0.8, 0.4, 1.0],
                        );
                    }
                }
                Phase::Countdown => {
                    if s.overtime {
                        hud.text_centered("PROLONGATION", cx, my - 70.0 * k, 6.0 * k, [1.0, 0.85, 0.3, 1.0]);
                    }
                    let n = s.phase_timer.ceil().max(1.0) as u32;
                    hud.text_centered(&n.to_string(), cx, my - 40.0 * k, 13.0 * k, WHITE);
                }
                Phase::Playing => {
                    if self.phase_age < 0.8 && s.time_left < MATCH_TIME + 1.0 {
                        hud.text_centered("GO!", cx, my - 40.0 * k, 13.0 * k, [0.5, 1.0, 0.5, 1.0 - self.phase_age]);
                    }
                }
                Phase::GoalScored => {
                    let c = if s.last_scorer == 0 { BLUE } else { ORANGE };
                    hud.text_centered("BUT !", cx, my, 18.0 * k, [c[0] + 0.3, c[1] + 0.3, c[2] + 0.3, 1.0]);
                }
                Phase::Finished => {
                    let blue_won = s.score[0] > s.score[1];
                    let (msg, c) = if blue_won { ("VICTOIRE BLEUE", BLUE) } else { ("VICTOIRE ORANGE", ORANGE) };
                    hud.text_centered(msg, cx, my, 10.0 * k, [c[0] + 0.3, c[1] + 0.3, c[2] + 0.3, 1.0]);
                    let won = blue_won == (me.team == 0);
                    hud.text_centered(if won { "BIEN JOUE !" } else { "DEFAITE" }, cx, my + 100.0 * k, 5.0 * k, WHITE);
                }
            }
            if me.demolished {
                hud.text_centered("DEMOLITION !", cx, h * 0.55, 6.0 * k, [1.0, 0.5, 0.3, 1.0]);
            }
        }

        // Indicateur de ballon hors écran : un repère sur le bord, dans sa direction.
        if s.phase != Phase::GoalScored {
            let vp = self.camera.proj(w / h) * self.camera.view();
            let clip = vp * (s.ball.pos + self.session.offsets[2]).extend(1.0);
            let mut ndc = glam::Vec2::new(clip.x, clip.y) / clip.w.abs().max(1e-3);
            if clip.w < 0.0 || ndc.x.abs() > 1.0 || ndc.y.abs() > 1.0 {
                if clip.w < 0.0 {
                    ndc.y = ndc.y.min(-1.0);
                }
                let edge = ndc / ndc.x.abs().max(ndc.y.abs()).max(1e-3) * 0.9;
                let (px, py) = ((edge.x * 0.5 + 0.5) * w, (0.5 - edge.y * 0.5) * h);
                for (r, c) in [(17.0, [0.0, 0.0, 0.0, 0.7]), (13.0, WHITE), (7.0, [0.3, 0.34, 0.42, 1.0])] {
                    let r = r * k;
                    hud.items.push(HudInst { rect: [px - r, py - r, r * 2.0, r * 2.0], color: c, params: [2.0, 0.0, 0.0, 0.0] });
                }
            }
        }

        let hint = "ECHAP : MENU";
        hud.text(hint, w - Hud::text_width(hint, 2.0 * k) - 20.0 * k, 20.0 * k, 2.0 * k, [1.0, 1.0, 1.0, 0.45]);
        if self.camera.ball_cam {
            hud.text("CAM BALLON", 24.0 * k, h - 40.0 * k, 2.5 * k, [1.0, 1.0, 1.0, 0.8]);
        }
        hud.items
    }
}

struct App {
    opts: Opts,
    run: Option<Running>,
}

impl App {
    fn frame(&mut self, el: &ActiveEventLoop) {
        let Some(r) = self.run.as_mut() else { return };
        let now = Instant::now();
        let dt = (now - r.last).as_secs_f32().min(0.1);
        r.last = now;
        r.time += dt;
        r.session.poll();

        let shooting = self.opts.shot.is_some();
        if shooting && !r.session.online() {
            // Capture hors ligne : on avance la simulation d'un coup.
            while r.ticks < self.opts.shot_ticks {
                r.sim_tick();
                if r.menu.is_some() {
                    r.menu_scene();
                } else {
                    r.update_camera(0.0, DT);
                }
            }
            r.acc = 0.0;
        } else {
            r.acc += dt;
            while r.acc >= DT {
                r.sim_tick();
                r.acc -= DT;
            }
            r.session.decay_offsets(dt);
            if r.menu.is_some() {
                r.menu_scene();
            } else {
                r.update_camera(r.acc / DT, dt);
            }
        }
        r.pad_menu();
        if r.quit {
            el.exit();
            return;
        }

        let frame = r.build_frame(r.acc / DT);
        if shooting && r.ticks >= self.opts.shot_ticks {
            r.gfx.render(&frame, self.opts.shot.take().as_deref());
            el.exit();
        } else {
            r.gfx.render(&frame, None);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.run.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Epicube Sport Arena")
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(el.create_window(attrs).expect("création de la fenêtre"));
        let gfx = pollster::block_on(Gfx::new(window));
        println!("Epicube Sport Arena {} - rendu : {}", env!("CARGO_PKG_VERSION"), gfx.backend);
        let mode = self.opts.mode.take();
        let in_menu = mode.is_none();
        let session = Session::new(mode.unwrap_or(Mode::Spectate), self.opts.autopilot);
        let phase = session.state.phase;
        self.run = Some(Running {
            gfx,
            session,
            controls: Controls::new(),
            camera: Camera::new(self.opts.ball_cam),
            particles: Particles { list: Vec::new(), rng: 12345 },
            last: Instant::now(),
            acc: 0.0,
            time: 0.0,
            ticks: 0,
            prev_phase: phase,
            phase_age: 0.0,
            prev_demo: [false; 2],
            menu: in_menu.then(|| Menu::new(load_address())),
            host: None,
            host_ip: None,
            cursor: (0.0, 0.0),
            ball_cam_default: self.opts.ball_cam,
            autopilot: self.opts.autopilot,
            quit: false,
        });
        if self.opts.host {
            let r = self.run.as_mut().unwrap();
            r.menu.get_or_insert_with(|| Menu::new(String::new()));
            r.start(Choice::Host);
            if let Some(e) = r.menu.as_ref().and_then(|m| m.error.clone()) {
                eprintln!("{e}");
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(r) = self.run.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => r.gfx.resize(size.width, size.height),
            WindowEvent::Focused(false) => r.controls.release_all(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if r.menu.is_some() {
                        if event.state == ElementState::Pressed {
                            r.menu_key(code, event.text.as_deref());
                        }
                        if r.quit {
                            el.exit();
                        }
                        return;
                    }
                    if event.state == ElementState::Pressed {
                        if !event.repeat {
                            match code {
                                KeyCode::Escape => {
                                    r.back_to_menu();
                                    return;
                                }
                                KeyCode::KeyF | KeyCode::Tab => r.camera.ball_cam = !r.camera.ball_cam,
                                _ => {}
                            }
                        }
                        r.controls.keys.insert(code);
                    } else {
                        r.controls.keys.remove(&code);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                r.cursor = (position.x as f32, position.y as f32);
                let (w, h) = r.gfx.size();
                if let Some(menu) = r.menu.as_mut() {
                    if let (false, Some(i)) = (menu.entering, Menu::hit(r.cursor.0, r.cursor.1, w, h)) {
                        menu.sel = i;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if r.menu.is_some() {
                    let (w, h) = r.gfx.size();
                    let entering = r.menu.as_ref().is_some_and(|m| m.entering);
                    if down && button == MouseButton::Left && !entering {
                        if let Some(i) = Menu::hit(r.cursor.0, r.cursor.1, w, h) {
                            r.start(ITEMS[i].0);
                            if r.quit {
                                el.exit();
                            }
                        }
                    }
                    return;
                }
                match button {
                    MouseButton::Left => r.controls.mouse_left = down,
                    MouseButton::Right => r.controls.mouse_right = down,
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                self.frame(el);
                if let Some(r) = self.run.as_ref() {
                    r.gfx.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(r) = self.run.as_ref() {
            r.gfx.window.request_redraw();
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("error")).init();
    let opts = parse_args();
    println!(
        "Commandes : W/S accélérer-reculer, A/D tourner, Espace sauter, Maj gauche (ou clic gauche) boost,\n\
         Ctrl gauche (ou C) dérapage et tonneau libre, Q/E tonneau, F caméra ballon, Échap menu.\n\
         Flip : direction + saut une seconde fois en l'air. Manette prise en charge."
    );
    let event_loop = EventLoop::new().expect("boucle d'événements");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App { opts, run: None };
    event_loop.run_app(&mut app).expect("exécution");
}
