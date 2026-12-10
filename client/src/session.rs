//! Partie en cours côté client : hors ligne, ou en ligne avec prédiction et réconciliation.

use glam::Vec3;
use shared::bot::bot_input;
use shared::protocol::*;
use shared::state::{GameState, Input};
use std::collections::VecDeque;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

pub enum Mode {
    /// Match contre le bot.
    Offline,
    /// Seul sur le terrain.
    Freeplay,
    Online(String),
    /// Aucune voiture : fond animé de l'écran titre.
    Spectate,
}

struct Net {
    socket: UdpSocket,
    welcomed: bool,
    last_hello: Instant,
    last_snapshot: Instant,
    pending: VecDeque<(u32, Input)>,
    seq: u32,
    newest_tick: u32,
}

pub struct Session {
    /// État prédit, affiché à l'écran.
    pub state: GameState,
    pub me: usize,
    net: Option<Net>,
    vs_bot: bool,
    pub autopilot: bool,
    /// Écarts visuels résorbés en douceur après une correction du serveur (voitures, ballon).
    pub offsets: [Vec3; 3],
    pub status: Option<&'static str>,
}

impl Session {
    pub fn new(mode: Mode, autopilot: bool) -> Session {
        let mut state = GameState::new(0x5EED_1234);
        let mut net = None;
        let mut vs_bot = false;
        let mut status = None;
        match mode {
            Mode::Offline => {
                state.cars[0].active = true;
                state.cars[1].active = true;
                state.start_match();
                vs_bot = true;
            }
            Mode::Freeplay => {
                state.cars[0].active = true;
                state.set_waiting();
            }
            Mode::Spectate => state.set_waiting(),
            Mode::Online(addr) => {
                let socket = UdpSocket::bind("0.0.0.0:0").expect("ouverture du socket UDP");
                socket.set_nonblocking(true).expect("socket non bloquant");
                match socket.connect(&addr) {
                    Ok(()) => println!("Connexion à {addr}…"),
                    Err(e) => eprintln!("Adresse de serveur invalide ({addr}) : {e}"),
                }
                net = Some(Net {
                    socket,
                    welcomed: false,
                    last_hello: Instant::now() - Duration::from_secs(1),
                    last_snapshot: Instant::now(),
                    pending: VecDeque::new(),
                    seq: 0,
                    newest_tick: 0,
                });
                status = Some("CONNEXION AU SERVEUR...");
            }
        }
        Session { state, me: 0, net, vs_bot, autopilot, offsets: [Vec3::ZERO; 3], status }
    }

    pub fn online(&self) -> bool {
        self.net.is_some()
    }

    fn positions(&self) -> [Vec3; 3] {
        [self.state.cars[0].pos, self.state.cars[1].pos, self.state.ball.pos]
    }

    /// Lit le réseau et recale la prédiction sur le dernier état du serveur.
    pub fn poll(&mut self) {
        let Some(net) = self.net.as_mut() else { return };
        let mut buf = [0u8; 2048];
        let mut newest: Option<(u32, GameState)> = None;
        while let Ok(len) = net.socket.recv(&mut buf) {
            match decode::<ServerMsg>(&buf[..len]) {
                Some(ServerMsg::Welcome { player }) => {
                    if !net.welcomed {
                        println!("Connecté : vous êtes le joueur {}", player + 1);
                    }
                    net.welcomed = true;
                    net.last_snapshot = Instant::now();
                    self.me = player as usize;
                    self.status = None;
                }
                Some(ServerMsg::Snapshot { ack, state }) => {
                    let fresh = state.tick.wrapping_sub(net.newest_tick) < u32::MAX / 2;
                    if net.welcomed && (fresh || net.newest_tick == 0) {
                        net.newest_tick = state.tick;
                        newest = Some((ack, state));
                    }
                }
                Some(ServerMsg::Full) => self.status = Some("SERVEUR COMPLET"),
                None => {}
            }
        }

        if let Some((ack, state)) = newest {
            net.last_snapshot = Instant::now();
            self.status = None;
            let old = [self.state.cars[0].pos, self.state.cars[1].pos, self.state.ball.pos];
            self.state = state;
            while net.pending.front().is_some_and(|(s, _)| *s <= ack) {
                net.pending.pop_front();
            }
            // Rejoue les commandes que le serveur n'a pas encore traitées.
            for (_, inp) in net.pending.iter() {
                let mut inputs = [self.state.cars[0].last_input, self.state.cars[1].last_input];
                inputs[self.me] = *inp;
                self.state.step(&inputs);
            }
            let new = self.positions();
            for i in 0..3 {
                self.offsets[i] += old[i] - new[i];
                if self.offsets[i].length() > 400.0 {
                    self.offsets[i] = Vec3::ZERO;
                }
            }
        } else if net.welcomed && net.last_snapshot.elapsed() > Duration::from_secs(3) {
            self.status = Some("CONNEXION PERDUE");
            net.welcomed = false;
            net.newest_tick = 0;
            net.pending.clear();
        }
        let net = self.net.as_mut().unwrap();
        if !net.welcomed && net.last_hello.elapsed() > Duration::from_millis(500) {
            net.last_hello = Instant::now();
            let _ = net.socket.send(&encode(&ClientMsg::Hello { version: PROTOCOL_VERSION }));
        }
    }

    /// Avance d'un tick avec la commande du joueur local. Faux tant que le serveur n'a pas répondu.
    pub fn tick(&mut self, mut input: Input) -> bool {
        if self.autopilot {
            input = bot_input(&self.state, self.me);
        }
        let mut inputs = [self.state.cars[0].last_input, self.state.cars[1].last_input];
        inputs[self.me] = input;
        match self.net.as_mut() {
            None => {
                if self.vs_bot {
                    inputs[1 - self.me] = bot_input(&self.state, 1 - self.me);
                }
                self.state.step(&inputs);
            }
            Some(net) => {
                if !net.welcomed {
                    return false;
                }
                net.seq += 1;
                net.pending.push_back((net.seq, input));
                while net.pending.len() > 90 {
                    net.pending.pop_front();
                }
                let n = net.pending.len().min(INPUT_REDUNDANCY);
                let recent: Vec<Input> = net.pending.iter().skip(net.pending.len() - n).map(|(_, i)| *i).collect();
                let _ = net.socket.send(&encode(&ClientMsg::Input { seq: net.seq, inputs: recent }));
                self.state.step(&inputs);
            }
        }
        true
    }

    pub fn decay_offsets(&mut self, dt: f32) {
        let k = (-12.0 * dt).exp();
        for o in self.offsets.iter_mut() {
            *o *= k;
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(net) = &self.net {
            let _ = net.socket.send(&encode(&ClientMsg::Bye));
        }
    }
}
