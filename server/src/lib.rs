//! Serveur autoritaire d'Epicube Sport Arena : simulation à 120 Hz, état diffusé aux deux joueurs.
//! Utilisé par le serveur dédié et par le jeu lui-même quand un joueur héberge une partie.

use shared::consts::*;
use shared::protocol::*;
use shared::state::{GameState, Input};
use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Client {
    addr: SocketAddr,
    last_heard: Instant,
    queue: VecDeque<(u32, Input)>,
    last_queued: u32,
    ack: u32,
    input: Input,
}

const TIMEOUT: Duration = Duration::from_secs(5);
const SNAPSHOT_EVERY: u32 = 2;

pub struct Server {
    socket: UdpSocket,
    pub port: u16,
    /// Affiche les connexions et les débuts de match sur la sortie standard.
    pub verbose: bool,
}

impl Server {
    /// Ouvre le port UDP. Échoue si le port est déjà pris.
    pub fn bind(port: u16) -> std::io::Result<Server> {
        let socket = UdpSocket::bind(("0.0.0.0", port))?;
        socket.set_nonblocking(true)?;
        let port = socket.local_addr()?.port();
        Ok(Server { socket, port, verbose: true })
    }

    /// Fait tourner la partie jusqu'à ce que `stop` passe à vrai.
    pub fn run(self, stop: Arc<AtomicBool>) {
        let socket = self.socket;
        let log = |msg: String| {
            if self.verbose {
                println!("{msg}");
            }
        };
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1);
        let mut state = GameState::new(seed);
        let mut clients: [Option<Client>; 2] = [None, None];
        let mut buf = [0u8; 2048];
        let tick_len = Duration::from_secs_f64(1.0 / TICK_RATE as f64);
        let mut next_tick = Instant::now();

        while !stop.load(Ordering::Relaxed) {
            // --- Réception ---
            loop {
                let (len, addr) = match socket.recv_from(&mut buf) {
                    Ok(r) => r,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => continue, // p. ex. ICMP « port injoignable » d'un client parti
                };
                let Some(msg) = decode::<ClientMsg>(&buf[..len]) else { continue };
                let slot = clients.iter().position(|c| c.as_ref().is_some_and(|c| c.addr == addr));
                match (msg, slot) {
                    (ClientMsg::Hello { version }, None) => {
                        if version != PROTOCOL_VERSION {
                            continue;
                        }
                        let Some(free) = clients.iter().position(|c| c.is_none()) else {
                            let _ = socket.send_to(&encode(&ServerMsg::Full), addr);
                            continue;
                        };
                        clients[free] = Some(Client {
                            addr,
                            last_heard: Instant::now(),
                            queue: VecDeque::new(),
                            last_queued: 0,
                            ack: 0,
                            input: Input::default(),
                        });
                        state.cars[free].active = true;
                        log(format!("Joueur {} connecté depuis {addr}", free + 1));
                        let _ = socket.send_to(&encode(&ServerMsg::Welcome { player: free as u8 }), addr);
                        if clients.iter().all(|c| c.is_some()) {
                            log("Deux joueurs présents : coup d'envoi !".into());
                            state.start_match();
                        } else {
                            state.set_waiting();
                        }
                    }
                    (ClientMsg::Hello { .. }, Some(i)) => {
                        let _ = socket.send_to(&encode(&ServerMsg::Welcome { player: i as u8 }), addr);
                    }
                    (ClientMsg::Input { seq, inputs }, Some(i)) => {
                        let c = clients[i].as_mut().unwrap();
                        c.last_heard = Instant::now();
                        let n = inputs.len() as u32;
                        for (k, inp) in inputs.into_iter().enumerate() {
                            let s = seq.wrapping_sub(n - 1 - k as u32);
                            if s > c.last_queued {
                                c.queue.push_back((s, inp));
                                c.last_queued = s;
                            }
                        }
                    }
                    (ClientMsg::Bye, Some(i)) => {
                        log(format!("Joueur {} déconnecté", i + 1));
                        drop_client(&mut clients, &mut state, i);
                    }
                    _ => {}
                }
            }

            // --- Simulation ---
            let now = Instant::now();
            if now < next_tick {
                std::thread::sleep((next_tick - now).min(Duration::from_millis(1)));
                continue;
            }
            // En cas de gros retard (machine en veille…), on repart de maintenant.
            if now - next_tick > Duration::from_millis(250) {
                next_tick = now;
            }
            next_tick += tick_len;

            for i in 0..2 {
                if clients[i].as_ref().is_some_and(|c| now - c.last_heard > TIMEOUT) {
                    log(format!("Joueur {} ne répond plus", i + 1));
                    drop_client(&mut clients, &mut state, i);
                }
            }

            let mut inputs = [Input::default(); 2];
            for (i, c) in clients.iter_mut().enumerate() {
                let Some(c) = c else { continue };
                // File trop longue : le client est en avance, on rattrape.
                while c.queue.len() > 6 {
                    c.queue.pop_front();
                }
                if let Some((seq, inp)) = c.queue.pop_front() {
                    c.ack = seq;
                    c.input = inp;
                }
                inputs[i] = c.input;
            }
            state.step(&inputs);

            if state.tick % SNAPSHOT_EVERY == 0 {
                for c in clients.iter().flatten() {
                    let msg = ServerMsg::Snapshot { ack: c.ack, state: state.clone() };
                    let _ = socket.send_to(&encode(&msg), c.addr);
                }
            }
        }
    }
}

fn drop_client(clients: &mut [Option<Client>; 2], state: &mut GameState, i: usize) {
    clients[i] = None;
    state.cars[i].active = false;
    state.set_waiting();
}
