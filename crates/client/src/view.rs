//! Caméra : ce que montre l'écran, en mètres.

use ballistic_core::{Config, Side, World};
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
        // Décalé vers l'adversaire (à l'horizontale de l'écran) et au-dessus
        // de la tête, le long de `up` (tourné sur une planète).
        let up = archer.up;
        let facing = match archer.side {
            Side::Left => ballistic_core::Vec2::new(up.y, -up.x),
            Side::Right => ballistic_core::Vec2::new(-up.y, up.x),
        };
        let ahead = if facing.x >= 0.0 { 1.0 } else { -1.0 } * AIM_VIEW_WIDTH * 0.2;
        let c = bow + ballistic_core::Vec2::new(ahead, 0.0) + up * 2.0;
        Self {
            center: vec2(c.x, c.y),
            width: AIM_VIEW_WIDTH,
        }
    }

    /// Toute la carte, avec de la place au-dessus pour les tirs en cloche.
    /// La zone à montrer vient du cœur : les ballons sont toujours dedans.
    pub fn whole_map(world: &World, cfg: &Config) -> Self {
        let b = world.overview(cfg);
        let (lo, hi) = (vec2(b.min.x, b.min.y), vec2(b.max.x, b.max.y));
        let size = hi - lo;
        let mut width = size.x.max(size.y * aspect());
        if world.wrap.is_some() {
            // On voit un peu du monde répété autour de la boîte.
            width *= 1.08;
        }
        let mut center = (lo + hi) / 2.0;
        if world.bodies.is_empty() {
            // Le sol reste en bas de l'écran ; la place en plus va au ciel.
            center.y = lo.y + width / aspect() / 2.0;
        }
        Self { center, width }
    }

    /// Rapproche le cadrage de `goal`, de façon fluide.
    pub fn approach(&mut self, goal: View, dt: f32) {
        let k = 1.0 - (-SMOOTHING * dt).exp();
        self.center += (goal.center - self.center) * k;
        self.width += (goal.width - self.width) * k;
    }

    /// Taille d'un pixel (m), pour garder des traits lisibles de loin.
    pub fn px(&self) -> f32 {
        self.width / screen_width().max(1.0)
    }

    /// Abscisses des bords gauche et droit de l'écran (m).
    pub fn span(&self) -> (f32, f32) {
        let half = self.width / 2.0;
        (self.center.x - half, self.center.x + half)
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
