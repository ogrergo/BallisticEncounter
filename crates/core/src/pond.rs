//! La petite mare de la carte Collines. Une flèche qui y tombe fait plouf :
//! elle perd son élan et son pouvoir, puis coule jusqu'au fond.

use crate::{Rng, Terrain};
use core::f32::consts::PI;

/// Largeur creusée (m) ; l'eau en occupe un peu moins.
const WIDTH: (f32, f32) = (6.0, 9.0);
const DEPTH: f32 = 1.1;
/// L'eau est un peu plus basse que la rive la plus basse (m).
const FREEBOARD: f32 = 0.12;
/// Écart avec un archer (m).
const ARCHER_GAP: f32 = 5.0;
/// Pente la plus forte où l'on creuse encore (m d'écart entre les rives).
const MAX_SLOPE: f32 = 1.0;
/// Part des manches qui ont une mare.
const CHANCE: f32 = 0.65;
const TRIES: usize = 40;

/// Part de la vitesse gardée par une flèche qui entre dans l'eau.
pub(crate) const SPLASH_KEEP: f32 = 0.3;
/// Part de la vitesse gardée à chaque pas sous l'eau.
pub(crate) const WATER_DRAG: f32 = 0.92;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pond {
    /// Rives : là où l'eau touche le sol.
    pub min_x: f32,
    pub max_x: f32,
    /// Hauteur de l'eau.
    pub level: f32,
}

impl Pond {
    /// Creuse une mare à l'endroit le plus plat trouvé entre les archers.
    /// Pas de mare une manche sur trois, ou si tout est trop en pente.
    pub(crate) fn dig(terrain: &mut Terrain, seed: u64, xs: &[f32]) -> Option<Self> {
        let mut rng = Rng::new(seed ^ 0x9A4E_0DD5_11C7_3B02);
        if rng.next_f32() >= CHANCE {
            return None;
        }
        // Entre les archers, là où tombent les tirs trop courts.
        let lo = xs.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut best: Option<(f32, f32, f32)> = None;
        for _ in 0..TRIES {
            let width = rng.range(WIDTH.0, WIDTH.1);
            let a = rng.range(
                lo + ARCHER_GAP,
                (hi - ARCHER_GAP - width).max(lo + ARCHER_GAP),
            );
            // Les rives sont des points du terrain : elles gardent leur hauteur.
            let snap = |x: f32| terrain.points[terrain.points.partition_point(|p| p.x < x)].x;
            let (a, b) = (snap(a), snap(a + width));
            if xs.iter().any(|&x| x > a - ARCHER_GAP && x < b + ARCHER_GAP) {
                continue;
            }
            let (ya, yb) = (terrain.height_at(a), terrain.height_at(b));
            let hump = (terrain.height_at((a + b) / 2.0) - ya.min(yb)).max(0.0);
            let score = (ya - yb).abs().max(hump);
            if best.is_none_or(|(s, ..)| score < s) {
                best = Some((score, a, b));
            }
        }
        let (_, a, b) = best.filter(|&(score, ..)| score < MAX_SLOPE)?;
        let level = terrain.height_at(a).min(terrain.height_at(b)) - FREEBOARD;
        for p in &mut terrain.points {
            if p.x > a && p.x < b {
                let k = (p.x - a) / (b - a);
                p.y = p.y.min(level - DEPTH * libm::sinf(PI * k));
            }
        }
        // Les rives : là où le sol creusé passe sous l'eau, puis en ressort.
        let mut banks = terrain
            .segments_between(a, b)
            .filter(|(p, q)| p.x >= a && q.x <= b)
            .filter(|(p, q)| (p.y < level) != (q.y < level))
            .map(|(p, q)| p.x + (q.x - p.x) * (level - p.y) / (q.y - p.y));
        let min_x = banks.next()?;
        let max_x = banks.last()?;
        Some(Self {
            min_x,
            max_x,
            level,
        })
    }

    /// L'abscisse `x` est-elle au-dessus de l'eau, ou à moins de `margin` ?
    pub fn near(&self, x: f32, margin: f32) -> bool {
        x > self.min_x - margin && x < self.max_x + margin
    }
}
