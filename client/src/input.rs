//! Clavier, souris et manette → commandes de jeu.

use gilrs::{Axis, Button, Gilrs};
use shared::state::Input;
use std::collections::HashSet;
use winit::keyboard::KeyCode;

pub struct Controls {
    pub keys: HashSet<KeyCode>,
    pub mouse_left: bool,
    pub mouse_right: bool,
    gilrs: Option<Gilrs>,
    pad_cam_prev: bool,
    /// Vrai une fois quand la manette demande de basculer la caméra ballon.
    pub pad_toggle_cam: bool,
    pad_menu_prev: [bool; 5],
    /// Appuis manette pour le menu (haut, bas, valider, retour, pause), cumulés jusqu'à lecture.
    pub pad_menu: [bool; 5],
}

fn dead(v: f32) -> f32 {
    if v.abs() < 0.12 {
        0.0
    } else {
        v
    }
}

impl Controls {
    pub fn new() -> Self {
        Controls {
            keys: HashSet::new(),
            mouse_left: false,
            mouse_right: false,
            gilrs: Gilrs::new().ok(),
            pad_cam_prev: false,
            pad_toggle_cam: false,
            pad_menu_prev: [false; 5],
            pad_menu: [false; 5],
        }
    }

    pub fn release_all(&mut self) {
        self.keys.clear();
        self.mouse_left = false;
        self.mouse_right = false;
    }

    fn key(&self, k: KeyCode) -> bool {
        self.keys.contains(&k)
    }

    fn axis(&self, neg: &[KeyCode], pos: &[KeyCode]) -> f32 {
        let n = neg.iter().any(|k| self.key(*k)) as i32;
        let p = pos.iter().any(|k| self.key(*k)) as i32;
        (p - n) as f32
    }

    pub fn sample(&mut self) -> Input {
        use KeyCode::*;
        let throttle = self.axis(&[KeyS, ArrowDown], &[KeyW, ArrowUp]);
        let steer = self.axis(&[KeyA, ArrowLeft], &[KeyD, ArrowRight]);
        let modifier = self.key(ControlLeft) || self.key(KeyC);
        let roll_keys = self.axis(&[KeyQ], &[KeyE]);
        let mut inp = Input {
            throttle,
            steer,
            pitch: throttle,
            yaw: if modifier { 0.0 } else { steer },
            roll: (roll_keys + if modifier { steer } else { 0.0 }).clamp(-1.0, 1.0),
            jump: self.key(Space) || self.mouse_right,
            boost: self.key(ShiftLeft) || self.mouse_left,
            handbrake: modifier,
        };

        if let Some(g) = self.gilrs.as_mut() {
            while g.next_event().is_some() {}
            if let Some((_, pad)) = g.gamepads().next() {
                let trig = |b: Button| pad.button_data(b).map(|d| d.value()).unwrap_or(0.0);
                let sx = dead(pad.value(Axis::LeftStickX));
                let sy = dead(pad.value(Axis::LeftStickY));
                let thr = trig(Button::RightTrigger2) - trig(Button::LeftTrigger2);
                let air_roll = pad.is_pressed(Button::West);
                let bumpers = pad.is_pressed(Button::RightTrigger) as i32 - pad.is_pressed(Button::LeftTrigger) as i32;
                if thr.abs() > 0.05 {
                    inp.throttle = thr;
                }
                if sx != 0.0 {
                    inp.steer = sx;
                    inp.yaw = if air_roll { 0.0 } else { sx };
                    if air_roll {
                        inp.roll = sx;
                    }
                }
                if sy != 0.0 {
                    inp.pitch = sy;
                }
                if bumpers != 0 {
                    inp.roll = bumpers as f32;
                }
                inp.jump |= pad.is_pressed(Button::South);
                inp.boost |= pad.is_pressed(Button::East);
                inp.handbrake |= air_roll;
                let cam = pad.is_pressed(Button::North);
                self.pad_toggle_cam = cam && !self.pad_cam_prev;
                self.pad_cam_prev = cam;
                let now = [
                    pad.is_pressed(Button::DPadUp) || pad.value(Axis::LeftStickY) > 0.6,
                    pad.is_pressed(Button::DPadDown) || pad.value(Axis::LeftStickY) < -0.6,
                    pad.is_pressed(Button::South),
                    pad.is_pressed(Button::East),
                    pad.is_pressed(Button::Start),
                ];
                for i in 0..5 {
                    self.pad_menu[i] |= now[i] && !self.pad_menu_prev[i];
                }
                self.pad_menu_prev = now;
            }
        }
        inp
    }
}
