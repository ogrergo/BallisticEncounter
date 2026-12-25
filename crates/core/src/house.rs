//! La petite maison au toit de chaume de la carte Collines. Les flèches s'y
//! plantent ; une flèche en feu ou une explosion brûle le toit, et il ne
//! reste que les murs (voir `fire`).

use crate::world::ObstacleLook;
use crate::{Aabb, Config, MapKind, Obstacle, Rng, Vec2, World};

/// Demi-largeur et hauteur des murs (m).
const HALF_WIDTH: f32 = 1.5;
const WALLS: f32 = 1.75;
/// Le toit : ce qui dépasse des murs de chaque côté, et sa hauteur, un peu
/// plus bas que le haut des murs (m).
const EAVES: f32 = 0.45;
const ROOF: f32 = 2.0;
const ROOF_DROP: f32 = 0.25;
/// Le toit est fait de rangs de chaume empilés, de plus en plus étroits.
const THATCH_ROWS: usize = 7;
/// Écart avec un archer, et avec un arbre, un rocher ou l'eau (m).
const ARCHER_GAP: f32 = 8.0;
const GAP: f32 = 2.5;
/// Dénivelé le plus fort sous la maison (m).
const MAX_SLOPE: f32 = 0.9;
/// Part des manches qui ont une maison.
const CHANCE: f32 = 0.5;
const TRIES: usize = 30;

impl World {
    /// Pose une maison entre les archers, une manche sur deux environ, à
    /// l'endroit le plus plat trouvé. À appeler avant de poser les autres
    /// obstacles, qui l'évitent. Vrai s'il y en a une.
    pub(crate) fn place_house(&mut self, seed: u64, cfg: &Config) -> bool {
        let mut rng = Rng::new(seed ^ 0x5B0A_77E1_C0FF_1E27);
        if !cfg.house || cfg.map != MapKind::Hills || rng.next_f32() >= CHANCE {
            return false;
        }
        let xs = self.archers.iter().map(|a| a.pos.x);
        let xs: Vec<f32> = xs.chain(self.target.iter().map(|t| t.pos.x)).collect();
        let lo = xs.iter().copied().fold(f32::INFINITY, f32::min) + ARCHER_GAP;
        let hi = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max) - ARCHER_GAP;
        if lo >= hi {
            return false;
        }
        let mut best: Option<(f32, f32)> = None;
        for _ in 0..TRIES {
            let x = rng.range(lo, hi);
            if xs.iter().any(|a| (a - x).abs() < ARCHER_GAP)
                || self.pond.is_some_and(|p| p.near(x, HALF_WIDTH + GAP))
            {
                continue;
            }
            let ground = |k: f32| self.terrain.height_at(x + k * HALF_WIDTH);
            let sides = [ground(-1.0), ground(0.0), ground(1.0)];
            let low = sides.iter().copied().fold(f32::INFINITY, f32::min);
            let high = sides.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if best.is_none_or(|(slope, _)| high - low < slope) {
                best = Some((high - low, x));
            }
        }
        match best {
            Some((slope, x)) if slope < MAX_SLOPE => {
                self.build_house(x);
                true
            }
            _ => false,
        }
    }

    /// Construit la maison centrée en `x` : ses murs, puis les rangs de son
    /// toit de bas en haut.
    pub fn build_house(&mut self, x: f32) {
        let floor = self.terrain.height_at(x);
        let (x0, x1) = (x - HALF_WIDTH, x + HALF_WIDTH);
        let base = self.lowest_ground(x0, x1) - 0.3;
        let top = floor + WALLS;
        self.obstacles.push(Obstacle {
            aabb: Aabb {
                min: Vec2::new(x0, base),
                max: Vec2::new(x1, top),
            },
            look: ObstacleLook::House,
        });
        let row = ROOF / THATCH_ROWS as f32;
        for i in 0..THATCH_ROWS {
            let y = top - ROOF_DROP + i as f32 * row;
            // La largeur du toit au milieu du rang.
            let half = (HALF_WIDTH + EAVES) * (1.0 - (i as f32 + 0.5) / THATCH_ROWS as f32);
            self.obstacles.push(Obstacle {
                aabb: Aabb {
                    min: Vec2::new(x - half, y),
                    max: Vec2::new(x + half, y + row),
                },
                look: ObstacleLook::Thatch,
            });
        }
    }

    /// Le toit de la maison dont les murs sont l'obstacle `k` : son bord
    /// gauche, son faîte et son bord droit.
    pub fn roof(&self, k: usize) -> [Vec2; 3] {
        let walls = self.obstacles[k].aabb;
        let (x, y) = (walls.center().x, walls.max.y - ROOF_DROP);
        let half = HALF_WIDTH + EAVES;
        [
            Vec2::new(x - half, y),
            Vec2::new(x, y + ROOF),
            Vec2::new(x + half, y),
        ]
    }
}
