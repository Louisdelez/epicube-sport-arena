//! Messages échangés en UDP entre le client et le serveur.

use crate::state::{GameState, Input};
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 1;
pub const DEFAULT_PORT: u16 = 47800;
/// Nombre de commandes récentes renvoyées à chaque paquet (tolérance aux pertes).
pub const INPUT_REDUNDANCY: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ClientMsg {
    Hello { version: u16 },
    /// `seq` est le numéro de la dernière commande ; les précédentes la précèdent dans `inputs`.
    Input { seq: u32, inputs: Vec<Input> },
    Bye,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome { player: u8 },
    /// `ack` : dernière commande de ce joueur déjà appliquée dans `state`.
    Snapshot { ack: u32, state: GameState },
    Full,
}

pub fn encode<T: Serialize>(msg: &T) -> Vec<u8> {
    bincode::serialize(msg).expect("encodage")
}

pub fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Option<T> {
    bincode::deserialize(bytes).ok()
}
