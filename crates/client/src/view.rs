//! Caméra : ce que montre l'écran, en mètres.

use ballistic_core::{Config, Gravity, MapKind, Side, World, CUBE_WALL};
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

    /// Toute la largeur de la map, avec de la place au-dessus pour les tirs en cloche.
    pub fn whole_map(world: &World, cfg: &Config) -> Self {
        if !world.bodies.is_empty() {
            return Self::around_bodies(world, cfg);
        }
        // Le cube se voit en entier, murs compris.
        let width = match world.map {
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

    /// Tous les corps solides (planètes, îles) et les archers,
    /// avec de la marge pour les tirs en cloche.
    fn around_bodies(world: &World, cfg: &Config) -> Self {
        if let Some(b) = world.wrap {
            // Carte Boucle : toute la boîte, juste ses bords en plus.
            let (lo, hi) = (vec2(b.min.x, b.min.y), vec2(b.max.x, b.max.y));
            let size = (hi - lo) * 1.04;
            return Self {
                center: (lo + hi) / 2.0,
                width: size.x.max(size.y * aspect()),
            };
        }
        let (mut lo, mut hi) = (
            vec2(f32::INFINITY, f32::INFINITY),
            vec2(f32::NEG_INFINITY, f32::NEG_INFINITY),
        );
        let mut add = |p: ballistic_core::Vec2| {
            lo = lo.min(vec2(p.x, p.y));
            hi = hi.max(vec2(p.x, p.y));
        };
        for b in &world.bodies {
            let bb = b.bounds();
            add(bb.min);
            add(bb.max);
        }
        for a in &world.archers {
            add(a.pos + a.up * (cfg.archer_height + 2.0));
        }
        // Marge : avec la gravité vers le bas (îles), un peu sur les côtés et
        // plus au-dessus (les tirs montent) ; sinon les tirs partent dans
        // tous les sens, donc la même marge partout.
        let (below, above) = match world.gravity {
            Gravity::Down => (vec2(6.0, 4.0), vec2(6.0, 10.0)),
            _ => (vec2(12.0, 12.0), vec2(12.0, 12.0)),
        };
        let (lo, hi) = (lo - below, hi + above);
        let size = hi - lo;
        let width = size.x.max(size.y * aspect());
        Self {
            center: (lo + hi) / 2.0,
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
