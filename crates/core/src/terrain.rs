use crate::{Config, Rng, Vec2};
use core::f32::consts::TAU;

/// Sol de la map : une polyligne de gauche à droite, à pas régulier.
#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    pub points: Vec<Vec2>,
}

impl Terrain {
    /// Terrain vallonné généré depuis la graine : somme de trois sinus.
    pub fn generate(rng: &mut Rng, cfg: &Config) -> Self {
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

    /// Terrain plat à la hauteur `height` (utile pour les tests).
    pub fn flat(cfg: &Config, height: f32) -> Self {
        Self::from_fn(cfg, |_| height)
    }

    fn from_fn(cfg: &Config, f: impl Fn(f32) -> f32) -> Self {
        let n = libm::ceilf(cfg.map_width / cfg.terrain_step) as usize;
        let points = (0..=n)
            .map(|i| {
                let x = (i as f32 * cfg.terrain_step).min(cfg.map_width);
                Vec2::new(x, f(x))
            })
            .collect();
        Self { points }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_spans_the_map() {
        let cfg = Config::default();
        let t = Terrain::generate(&mut Rng::new(1), &cfg);
        assert_eq!(t.points.first().unwrap().x, 0.0);
        assert_eq!(t.points.last().unwrap().x, cfg.map_width);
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
    fn height_is_interpolated() {
        let cfg = Config::default();
        let t = Terrain::from_fn(&cfg, |x| x);
        assert!((t.height_at(10.5) - 10.5).abs() < 1e-5);
        assert_eq!(t.height_at(-5.0), 0.0);
    }
}
