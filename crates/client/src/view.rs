//! Caméra : ce que montre l'écran, en mètres.

use ballistic_core::{Config, MapKind, Side, World, CUBE_WALL};
use macroquad::prelude::*;

/// Largeur visible pendant la visée (m).
const AIM_VIEW_WIDTH: f32 = 25.0;
/// Vitesse de transition entre deux cadrages (plus grand = plus rapide).
const SMOOTHING: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
pub struct View {
    /// Centre de l'écran dans le monde (m).
    pub center: Vec2,
    /// Largeur visible (m).
    pub width: f32,
}

impl View {
    /// Cadrage serré autour de l'archer `who`, un peu décalé vers l'adversaire.
    pub fn aiming(world: &World, who: usize, cfg: &Config) -> Self {
        let archer = &world.archers[who];
        let bow = archer.shoulder(cfg);
        let ahead = match archer.side {
            Side::Left => AIM_VIEW_WIDTH * 0.2,
            Side::Right => -AIM_VIEW_WIDTH * 0.2,
        };
        Self {
            center: vec2(bow.x + ahead, bow.y + 2.0),
            width: AIM_VIEW_WIDTH,
        }
    }

    /// Toute la largeur de la map, avec de la place au-dessus pour les tirs en cloche.
    pub fn whole_map(_world: &World, cfg: &Config) -> Self {
        // Le cube se voit en entier, murs compris.
        let width = match cfg.map {
            MapKind::Cube => (cfg.map_width + 2.0 * CUBE_WALL) * 1.04,
            _ => cfg.map_width * 1.05,
        };
        let height = width / aspect();
        // Bas de l'écran un peu sous le creux le plus profond possible du terrain.
        let bottom = cfg.ground_base - cfg.hill_amplitude * 2.0 - 3.0;
        Self {
            center: vec2(cfg.map_width / 2.0, bottom + height / 2.0),
            width,
        }
    }

    /// Rapproche le cadrage de `goal`, de façon fluide.
    pub fn approach(&mut self, goal: View, dt: f32) {
        let k = 1.0 - (-SMOOTHING * dt).exp();
        self.center += (goal.center - self.center) * k;
        self.width += (goal.width - self.width) * k;
    }

    pub fn camera(&self) -> Camera2D {
        let height = self.width / aspect();
        Camera2D {
            target: self.center,
            // macroquad retourne l'axe Y de l'écran : un zoom Y négatif
            // remet l'axe Y du monde vers le haut.
            zoom: vec2(2.0 / self.width, -2.0 / height),
            ..Default::default()
        }
    }
}

fn aspect() -> f32 {
    screen_width() / screen_height().max(1.0)
}
