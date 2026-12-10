//! Serveur dédié d'Epicube Sport Arena.

use arena_server::Server;
use shared::consts::TICK_RATE;
use shared::protocol::DEFAULT_PORT;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn main() {
    let mut port = DEFAULT_PORT;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" | "-p" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT),
            "--version" | "-V" => {
                println!("epicube-sport-arena-server {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!("Usage : epicube-sport-arena-server [--port {DEFAULT_PORT}]");
                return;
            }
            _ => eprintln!("Argument ignoré : {a}"),
        }
    }
    let server = match Server::bind(port) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Impossible d'ouvrir le port UDP {port} : {e}");
            std::process::exit(1);
        }
    };
    println!(
        "Serveur Epicube Sport Arena {} en écoute sur le port UDP {} ({TICK_RATE} ticks/s)",
        env!("CARGO_PKG_VERSION"),
        server.port
    );
    server.run(Arc::new(AtomicBool::new(false)));
}
