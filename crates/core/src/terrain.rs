use crate::{Config, MapKind, Rng, Vec2};
use core::f32::consts::TAU;

/// Hauteur libre au plus bas sous le plafond de la grotte (m).
pub const CAVE_MIN_CLEAR: f32 = 10.0;
/// Hauteur libre au plus bas au-dessus d'un archer, dans la grotte (m).
pub const CAVE_ARCHER_CLEAR: f32 = 14.0;

/// Sol : une polyligne de gauche à droite, à pas régulier.
///
/// Elle couvre la map plus `terrain_extension` de chaque côté.
#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    pub points: Vec<Vec2>,
}

impl Terrain {
    /// Sol de la carte, généré depuis la graine : plat dans le cube, sinon
    /// vallonné (somme de trois sinus). Les montagnes sont ajoutées après le
    /// placement des archers (voir `World::duel`).
    pub fn generate(rng: &mut Rng, cfg: &Config) -> Self {
        if cfg.map == MapKind::Cube {
            return Self::flat(cfg, cfg.ground_base);
        }
        let waves: Vec<(f32, f32, f32)> = (0..3)
            .map(|i| {
                // Longueurs d'onde de plus en plus courtes, amplitudes décroissantes.
                let wavelength = cfg.map_width / rng.range(0.6, 1.6) / (i + 1) as f32;
                let amplitude = cfg.hill_amplitude / (i + 1) as f32 * rng.range(0.5, 1.0);
                let phase = rng.range(0.0, TAU);
                (wavelength, amplitude, phase)
            })
            .collect();

        Self::from_fn(cfg, |x| {
            let hills: f32 = waves
                .iter()
                .map(|&(wl, amp, ph)| amp * libm::sinf(TAU * x / wl + ph))
                .sum();
            cfg.ground_base + hills
        })
    }

    /// Plafond de la grotte, au-dessus du sol `ground` : une voûte irrégulière
    /// vers 20 à 24 m au-dessus du sol moyen, et des stalactites (abscisse,
    /// longueur, demi-largeur) à y accrocher. Le plafond reste toujours à
    /// `CAVE_MIN_CLEAR` m au moins au-dessus du sol, et plus haut au-dessus des archers (`archer_xs`).
    /// Mêmes points que le sol mais plus serrés, pour des pointes nettes.
    pub fn cave_vault(
        rng: &mut Rng,
        cfg: &Config,
        ground: &Terrain,
        archer_xs: &[f32],
    ) -> (Self, Vec<(f32, f32, f32)>) {
        let base = cfg.ground_base + rng.range(20.0, 23.0);
        let waves: Vec<(f32, f32, f32)> = (0..2)
            .map(|i| {
                let wavelength = cfg.map_width / rng.range(0.8, 2.0) / (i * 2 + 1) as f32;
                let amplitude = rng.range(1.0, 2.5) / (i + 1) as f32;
                (wavelength, amplitude, rng.range(0.0, TAU))
            })
            .collect();
        let vault = |x: f32| {
            let v: f32 = waves
                .iter()
                .map(|&(wl, amp, ph)| amp * libm::sinf(TAU * x / wl + ph))
                .sum();
            (base + v).max(ground.height_at(x) + 14.0)
        };
        // Hauteur libre au plus bas sous une stalactite : au-dessus des
        // archers, assez pour un tir en cloche ; ailleurs, les ballons
        // (jusqu'à 18 m) peuvent être dessous mais elles descendent bas.
        let clear_at = |x: f32| {
            let near = archer_xs.iter().any(|&a| (a - x).abs() < 4.0);
            if near {
                CAVE_ARCHER_CLEAR
            } else {
                CAVE_MIN_CLEAR
            }
        };
        let count = 6 + (rng.next_u64() % 5) as usize;
        // Une au-dessus de chaque archer, qu'on peut viser pour la faire
        // tomber sur lui, et les autres n'importe où.
        let spikes: Vec<(f32, f32, f32)> = (0..count + archer_xs.len())
            .filter_map(|i| {
                let x = match archer_xs.get(i) {
                    Some(x) => x + rng.range(-0.6, 0.6),
                    None => rng.range(-5.0, cfg.map_width + 5.0),
                };
                let length = rng.range(3.0, 9.0);
                let half = length * rng.range(0.15, 0.25);
                // Raccourcie si elle descendrait trop près du sol.
                let mut lowest_room = f32::INFINITY;
                let mut s = x - half;
                while s <= x + half {
                    lowest_room = lowest_room.min(vault(s) - ground.height_at(s) - clear_at(s));
                    s += 0.25;
                }
                let length = length.min(lowest_room);
                (length >= 1.5).then_some((x, length, half))
            })
            .collect();
        let step = 0.25;
        let start = -cfg.terrain_extension;
        let end = cfg.map_width + cfg.terrain_extension;
        let n = libm::ceilf((end - start) / step) as usize;
        let points = (0..=n)
            .map(|i| {
                let x = (start + i as f32 * step).min(end);
                Vec2::new(x, vault(x))
            })
            .collect();
        (Self { points }, spikes)
    }

    /// Terrain plat à la hauteur `height` (utile pour les tests).
    pub fn flat(cfg: &Config, height: f32) -> Self {
        Self::from_fn(cfg, |_| height)
    }

    fn from_fn(cfg: &Config, f: impl Fn(f32) -> f32) -> Self {
        let start = -cfg.terrain_extension;
        let end = cfg.map_width + cfg.terrain_extension;
        let n = libm::ceilf((end - start) / cfg.terrain_step) as usize;
        let points = (0..=n)
            .map(|i| {
                let x = (start + i as f32 * cfg.terrain_step).min(end);
                Vec2::new(x, f(x))
            })
            .collect();
        Self { points }
    }

    /// Ajoute une montagne en cloche (gaussienne) de hauteur `height`,
    /// centrée en `x`, d'écart type `spread`.
    pub fn add_peak(&mut self, x: f32, height: f32, spread: f32) {
        for p in &mut self.points {
            let d = (p.x - x) / spread;
            p.y += height * libm::expf(-0.5 * d * d);
        }
    }

    /// Abscisse du premier point.
    pub fn min_x(&self) -> f32 {
        self.points[0].x
    }

    /// Abscisse du dernier point.
    pub fn max_x(&self) -> f32 {
        self.points[self.points.len() - 1].x
    }

    /// Hauteur du sol à l'abscisse `x` (interpolation linéaire, bornée à la map).
    pub fn height_at(&self, x: f32) -> f32 {
        let first = self.points[0];
        let last = self.points[self.points.len() - 1];
        if x <= first.x {
            return first.y;
        }
        if x >= last.x {
            return last.y;
        }
        let i = self.points.partition_point(|p| p.x <= x);
        let (a, b) = (self.points[i - 1], self.points[i]);
        a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
    }

    /// Segments successifs du sol.
    pub fn segments(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        self.points.windows(2).map(|w| (w[0], w[1]))
    }

    /// Segments du sol qui recouvrent l'intervalle [x0, x1] (dans n'importe quel ordre).
    pub fn segments_between(&self, x0: f32, x1: f32) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let first = self.points.partition_point(|p| p.x < lo).saturating_sub(1);
        let last = self
            .points
            .partition_point(|p| p.x <= hi)
            .min(self.points.len() - 1);
        self.points[first..=last.max(first)]
            .windows(2)
            .map(|w| (w[0], w[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_extends_past_the_map() {
        let cfg = Config::default();
        let t = Terrain::generate(&mut Rng::new(1), &cfg);
        assert_eq!(t.min_x(), -cfg.terrain_extension);
        assert_eq!(t.max_x(), cfg.map_width + cfg.terrain_extension);
    }

    #[test]
    fn segments_between_covers_the_interval() {
        let cfg = Config::default();
        let t = Terrain::generate(&mut Rng::new(2), &cfg);
        let segs: Vec<_> = t.segments_between(10.3, 12.7).collect();
        assert!(segs.first().unwrap().0.x <= 10.3);
        assert!(segs.last().unwrap().1.x >= 12.7);
        assert!(segs.len() <= 4);
        // Intervalle donné à l'envers, ou réduit à un point.
        assert_eq!(t.segments_between(12.7, 10.3).count(), segs.len());
        assert_eq!(t.segments_between(5.5, 5.5).count(), 1);
    }

    #[test]
    fn hills_stay_within_bounds() {
        let cfg = Config::default();
        // Somme des amplitudes maximales : A + A/2 + A/3.
        let max_dev = cfg.hill_amplitude * (1.0 + 0.5 + 1.0 / 3.0);
        for seed in 0..200 {
            let t = Terrain::generate(&mut Rng::new(seed), &cfg);
            for p in &t.points {
                assert!((p.y - cfg.ground_base).abs() <= max_dev + 1e-3);
            }
        }
    }

    #[test]
    fn the_cube_is_flat_and_peaks_rise() {
        let cfg = Config {
            map: MapKind::Cube,
            ..Config::default()
        };
        let mut t = Terrain::generate(&mut Rng::new(3), &cfg);
        assert!(t.points.iter().all(|p| p.y == cfg.ground_base));
        t.add_peak(50.0, 20.0, 6.0);
        assert!((t.height_at(50.0) - cfg.ground_base - 20.0).abs() < 1e-3);
        assert!(t.height_at(80.0) - cfg.ground_base < 0.1);
    }

    #[test]
    fn height_is_interpolated() {
        let cfg = Config::default();
        let t = Terrain::from_fn(&cfg, |x| x);
        assert!((t.height_at(10.5) - 10.5).abs() < 1e-5);
        assert_eq!(t.height_at(-1000.0), t.min_x());
    }
}
