//! Ce qui est propre à la carte Planètes : le climat et l'atmosphère de chaque
//! planète, et le coup de pouce qui aide les flèches à se mettre en orbite.
//!
//! Sans lui, une orbite est presque impossible : l'ellipse d'une flèche
//! repasse par son point de départ, donc par le tireur ou par le sol.

use crate::{Arrow, Body, Config, Gravity, Rng, Shape, Vec2, World};

/// Épaisseur de l'atmosphère d'une planète (m). Au-delà c'est l'espace, sans
/// aucun frottement.
pub const ATMOSPHERE: f32 = 2.5;
/// Frottement de l'air au ras du sol (1/m, voir `Config::air_drag`) ; il
/// diminue avec la hauteur, jusqu'à zéro en haut de l'atmosphère.
const DENSE_AIR: f32 = 0.04;

/// Une flèche est prise en orbite si sa vitesse le long de la surface vaut
/// entre tant et tant de fois celle d'une orbite ronde. Plus lente elle
/// retombe, plus rapide elle s'échappe.
const CATCH: (f32, f32) = (0.7, 1.4);
/// Elle l'est jusqu'à cette hauteur au-dessus de la surface (m).
const CATCH_HEIGHT: f32 = 9.0;
/// Une orbite passe au moins à cette hauteur : au-dessus des têtes et de
/// l'atmosphère (m).
const ORBIT_HEIGHT: f32 = ATMOSPHERE + 0.7;
/// À quelle vitesse la flèche rejoint son orbite (1/s).
const GUIDE: f32 = 2.0;
/// À quelle vitesse elle remonte jusqu'à [`ORBIT_HEIGHT`] (1/s).
const LIFT: f32 = 1.5;
/// Au bout de ce temps de vol (s), la flèche redescend à cette vitesse (m/s)
/// jusque dans l'atmosphère, qui la freine et la fait tomber.
const ORBIT_TIME: f32 = 20.0;
const DESCENT: f32 = 0.6;

/// Le climat d'une planète : seulement son allure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Climate {
    Meadow,
    Desert,
    Ice,
    Moon,
}

/// Tire un climat par planète, différents tant qu'il y en a assez. Les
/// planètes des archers viennent en premier : l'une d'elles, ou la suivante,
/// est toujours une prairie.
pub(crate) fn climates(map_seed: u64, planets: usize) -> Vec<Climate> {
    let mut rng = Rng::new(map_seed ^ 0xC11A_7E55_0F2D_9B31);
    let mut all = [
        Climate::Meadow,
        Climate::Desert,
        Climate::Ice,
        Climate::Moon,
    ];
    for i in (1..all.len()).rev() {
        all.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
    }
    if all[3] == Climate::Meadow {
        all.swap(0, 3);
    }
    (0..planets).map(|i| all[i % all.len()]).collect()
}

/// La planète la plus attirante en `p` : sa place vue de `p`, son rayon et son
/// attraction.
fn strongest(bodies: &[Body], p: Vec2) -> Option<(Vec2, f32, f32)> {
    let mut best: Option<(f32, (Vec2, f32, f32))> = None;
    for b in bodies {
        if let Shape::Disc { center, radius } = b.shape {
            let d = p - center;
            let pull = b.mu / d.dot(d);
            if best.is_none_or(|(most, _)| pull > most) {
                best = Some((pull, (d, radius, b.mu)));
            }
        }
    }
    best.map(|(_, planet)| planet)
}

impl World {
    /// Frottement de l'air en `p` (1/m).
    pub(crate) fn air(&self, p: Vec2, cfg: &Config) -> f32 {
        if self.gravity != Gravity::Planets {
            return cfg.air_drag;
        }
        let height = |b: &Body| match b.shape {
            Shape::Disc { center, radius } => (p - center).length() - radius,
            Shape::Poly(_) => f32::INFINITY,
        };
        let height = self.bodies.iter().map(height).fold(f32::INFINITY, f32::min);
        DENSE_AIR * (1.0 - height / ATMOSPHERE).clamp(0.0, 1.0)
    }

    /// Accélération qui guide la flèche en vol `a` vers une orbite ronde
    /// autour de la planète qu'elle longe, si elle a à peu près la bonne vitesse.
    pub(crate) fn orbit_guide(&self, a: &Arrow, cfg: &Config) -> Vec2 {
        if self.gravity != Gravity::Planets {
            return Vec2::ZERO;
        }
        let Some((d, radius, mu)) = strongest(&self.bodies, a.pos) else {
            return Vec2::ZERO;
        };
        let r = d.length();
        let height = r - radius;
        if height > CATCH_HEIGHT {
            return Vec2::ZERO;
        }
        let out = d * (1.0 / r);
        let round = libm::sqrtf(mu / r);
        let along = if a.vel.dot(out.perp()) < 0.0 {
            -out.perp()
        } else {
            out.perp()
        };
        let (rising, speed) = (a.vel.dot(out), a.vel.dot(along));
        if speed < CATCH.0 * round || speed > CATCH.1 * round {
            return Vec2::ZERO;
        }
        if a.age as f32 * cfg.dt > ORBIT_TIME {
            return out * ((-DESCENT - rising) * GUIDE);
        }
        let lift = (ORBIT_HEIGHT - height).max(0.0) * LIFT;
        out * ((lift - rising) * GUIDE) + along * ((round - speed) * GUIDE)
    }
}
