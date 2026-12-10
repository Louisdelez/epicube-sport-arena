//! Écran titre : choix du mode de jeu et saisie de l'adresse d'un serveur.

use crate::gfx::HudInst;
use crate::hud::Hud;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Bot,
    Freeplay,
    Host,
    Join,
    Quit,
}

pub const ITEMS: [(Choice, &str); 5] = [
    (Choice::Bot, "JOUER CONTRE LE BOT"),
    (Choice::Freeplay, "JEU LIBRE"),
    (Choice::Host, "HEBERGER UNE PARTIE"),
    (Choice::Join, "REJOINDRE UNE PARTIE"),
    (Choice::Quit, "QUITTER"),
];

pub struct Menu {
    pub sel: usize,
    /// Vrai pendant la saisie de l'adresse du serveur.
    pub entering: bool,
    pub address: String,
    pub error: Option<String>,
}

const ORANGE: [f32; 4] = [1.0, 0.45, 0.08, 1.0];
const BLUE: [f32; 4] = [0.15, 0.4, 1.0, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

impl Menu {
    pub fn new(address: String) -> Menu {
        Menu { sel: 0, entering: false, address, error: None }
    }

    fn scale(h: f32) -> f32 {
        h / 720.0
    }

    /// Rectangle (x, y, largeur, hauteur) de chaque entrée, en pixels.
    pub fn item_rect(i: usize, w: f32, h: f32) -> [f32; 4] {
        let k = Self::scale(h);
        let (iw, ih) = (460.0 * k, 46.0 * k);
        [w * 0.5 - iw * 0.5, h * 0.40 + i as f32 * 58.0 * k, iw, ih]
    }

    pub fn hit(x: f32, y: f32, w: f32, h: f32) -> Option<usize> {
        (0..ITEMS.len()).find(|&i| {
            let r = Self::item_rect(i, w, h);
            x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
        })
    }

    pub fn move_sel(&mut self, d: i32) {
        let n = ITEMS.len() as i32;
        self.sel = (self.sel as i32 + d).rem_euclid(n) as usize;
    }

    pub fn hud(&self, w: f32, h: f32, time: f32, version: &str) -> Vec<HudInst> {
        let k = Self::scale(h);
        let cx = w * 0.5;
        let mut hud = Hud::new();
        hud.rect(0.0, 0.0, w, h, [0.0, 0.01, 0.03, 0.45]);

        // Titre
        hud.text_centered("EPICUBE", cx, h * 0.10, 4.0 * k, [1.0, 1.0, 1.0, 0.85]);
        let tw = Hud::text_width("SPORT ARENA", 11.0 * k);
        let tx = cx - tw * 0.5;
        hud.text("SPORT", tx + 5.0 * k, h * 0.10 + 46.0 * k, 11.0 * k, [0.0, 0.0, 0.0, 0.6]);
        hud.text("SPORT", tx, h * 0.10 + 40.0 * k, 11.0 * k, BLUE);
        let ax = tx + Hud::text_width("SPORT ", 11.0 * k) + 11.0 * k;
        hud.text("ARENA", ax + 5.0 * k, h * 0.10 + 46.0 * k, 11.0 * k, [0.0, 0.0, 0.0, 0.6]);
        hud.text("ARENA", ax, h * 0.10 + 40.0 * k, 11.0 * k, ORANGE);

        if self.entering {
            let y = h * 0.42;
            hud.text_centered("ADRESSE DU SERVEUR", cx, y, 3.0 * k, WHITE);
            let (bw, bh) = (560.0 * k, 60.0 * k);
            hud.rect(cx - bw * 0.5, y + 40.0 * k, bw, bh, [0.02, 0.03, 0.06, 0.9]);
            hud.rect(cx - bw * 0.5, y + 40.0 * k + bh - 3.0 * k, bw, 3.0 * k, ORANGE);
            let caret = if (time * 2.0).fract() < 0.5 { "_" } else { " " };
            hud.text_centered(&format!("{}{caret}", self.address), cx, y + 58.0 * k, 4.0 * k, WHITE);
            hud.text_centered(
                "EXEMPLE : 192.168.1.20   OU   192.168.1.20:47800",
                cx,
                y + 120.0 * k,
                2.0 * k,
                [1.0, 1.0, 1.0, 0.6],
            );
            hud.text_centered("ENTREE : REJOINDRE    ECHAP : RETOUR", cx, y + 150.0 * k, 2.0 * k, [1.0, 1.0, 1.0, 0.6]);
        } else {
            for (i, (_, label)) in ITEMS.iter().enumerate() {
                let r = Self::item_rect(i, w, h);
                let on = i == self.sel;
                let bg = if on { ORANGE } else { [0.03, 0.04, 0.08, 0.78] };
                hud.rect(r[0], r[1], r[2], r[3], bg);
                if on {
                    hud.rect(r[0] - 8.0 * k, r[1], 4.0 * k, r[3], ORANGE);
                }
                hud.text_centered(label, cx, r[1] + r[3] * 0.5 - 10.5 * k, 3.0 * k, WHITE);
            }
            hud.text_centered(
                "FLECHES ET ENTREE, SOURIS OU MANETTE   -   ECHAP : QUITTER",
                cx,
                h - 52.0 * k,
                2.0 * k,
                [1.0, 1.0, 1.0, 0.55],
            );
        }
        if let Some(e) = &self.error {
            hud.text_centered(e, cx, h * 0.33, 2.5 * k, [1.0, 0.45, 0.35, 1.0]);
        }
        hud.text(&format!("V{version}"), 16.0 * k, h - 28.0 * k, 2.0 * k, [1.0, 1.0, 1.0, 0.4]);
        hud.items
    }
}
