//! Visée par glisser-relâcher, comme un lance-pierre.

use crate::sound::{self, Sound};
use ballistic_core::Shot;
use macroquad::prelude::*;

/// Glisser plus loin que cette fraction de la hauteur d'écran = puissance max.
const MAX_DRAG_FRACTION: f32 = 0.3;
/// En dessous de cette puissance, relâcher annule le tir.
const MIN_POWER: f32 = 0.05;

#[derive(Debug, Default)]
pub struct Aim {
    /// Point d'appui de la souris (pixels), pendant un glisser.
    press: Option<Vec2>,
    /// Dernier réglage, gardé à l'écran entre deux tirs.
    last: Option<Shot>,
    /// Puissance au dernier craquement de l'arc.
    creaked: f32,
}

/// L'arc craque chaque fois que la puissance a changé de ça.
const CREAK: f32 = 0.08;

impl Aim {
    /// Met à jour la visée. Renvoie le tir quand le joueur relâche.
    pub fn update(&mut self) -> Option<Shot> {
        let mouse = Vec2::from(mouse_position());

        if is_mouse_button_pressed(MouseButton::Left) && !crate::mobile::on_back(mouse) {
            self.press = Some(mouse);
            self.creaked = 0.0;
        }
        if is_mouse_button_pressed(MouseButton::Right) || is_key_pressed(KeyCode::Escape) {
            self.press = None;
        }

        let press = self.press?;
        let shot = shot_from_drag(press, mouse);
        self.last = Some(shot);
        if (shot.power - self.creaked).abs() > CREAK {
            // Seulement quand il se tend, pas quand on le relâche.
            if shot.power > self.creaked {
                sound::play(Sound::Draw, shot.power);
            }
            self.creaked = shot.power;
        }

        if is_mouse_button_released(MouseButton::Left) {
            self.press = None;
            if shot.power >= MIN_POWER {
                return Some(shot);
            }
        }
        None
    }

    /// Vrai pendant un glisser.
    pub fn dragging(&self) -> bool {
        self.press.is_some()
    }

    /// Dernier réglage vu (il part si le chrono expire avant le relâcher).
    pub fn last(&self) -> Option<Shot> {
        self.last
    }

    /// Réglage à afficher (arc bandé) : en cours de glisser, sinon le dernier.
    pub fn current(&self) -> Option<Shot> {
        match self.press {
            Some(press) => Some(shot_from_drag(press, Vec2::from(mouse_position()))),
            None => self.last.map(|s| Shot { power: 0.0, ..s }),
        }
    }
}

/// On tire à l'opposé du glisser ; la longueur du glisser donne la puissance.
fn shot_from_drag(press: Vec2, mouse: Vec2) -> Shot {
    let pull = press - mouse;
    let max_drag = screen_height() * MAX_DRAG_FRACTION;
    // L'écran a l'axe Y vers le bas, le monde vers le haut.
    let angle = (-pull.y).atan2(pull.x);
    Shot {
        angle: if pull.length() > 1.0 { angle } else { 0.0 },
        power: (pull.length() / max_drag).clamp(0.0, 1.0),
    }
}
