//! Ballons bonus : où ils apparaissent et comment ils se déplacent entre deux
//! tours.
//!
//! Deux règles : un ballon est toujours bien à l'écran en vue d'ensemble
//! ([`World::overview`]), et il ne favorise personne : ses deux archers les
//! plus proches en sont à la même distance, et chacun a un ballon aussi près
//! de lui que les autres.

use crate::{Aabb, Balloon, Body, Config, Gravity, MapKind, Rng, Vec2, World, CUBE_WALL};
use core::f32::consts::TAU;

/// Rayon d'un ballon (m).
const RADIUS: f32 = 0.7;
/// Hauteur au-dessus du sol d'un ballon qui apparaît (m).
const HEIGHT: (f32, f32) = (9.0, 18.0);
/// Hauteurs permises à un ballon qui se déplace (m).
const DRIFT_HEIGHT: (f32, f32) = (7.0, 19.0);
/// Déplacement d'un ballon entre deux tours (m).
const DRIFT: (f32, f32) = (1.0, 4.0);
/// Écart de distance entre archers encore équitable (m) : laisse un peu de
/// hasard, sinon les ballons seraient toujours pile au milieu.
const FAIR_GAP: f32 = 4.0;
/// Un ballon n'est jamais si près d'un archer (m), si la carte le permet.
const ARCHER_GAP: f32 = 8.0;
/// Écart entre deux ballons (m).
const BALLOON_GAP: f32 = 4.0;
/// Écart entre un ballon et la surface d'une planète ou d'une île (m).
const BODY_GAP: f32 = 3.0;
/// Écart entre un ballon et le bord de l'écran (m).
const EDGE_GAP: f32 = 4.0;
/// Places essayées pour un ballon ; la première qui respecte tout est prise,
/// sinon la meilleure.
const TRIES: usize = 200;
/// Ensembles de ballons essayés avant de garder le plus équitable.
const SETS: usize = 8;

/// Écran le plus large pris en compte (largeur / hauteur) : téléphone couché.
const WIDEST_SCREEN: f32 = 2.6;
/// Place gardée au-dessus du plus haut sommet du terrain (m), pour les
/// ballons et les tirs en cloche.
const SKY: f32 = 24.0;
/// Part du haut de l'écran prise par le score et le chrono.
const HUD: f32 = 0.12;

impl World {
    /// Zone que la vue d'ensemble montre toujours en entier, quel que soit le
    /// format de l'écran (jusqu'à [`WIDEST_SCREEN`]).
    pub fn overview(&self, cfg: &Config) -> Aabb {
        if let Some(b) = self.wrap {
            // Carte Boucle : toute la boîte, juste ses bords en plus.
            let margin = (b.max - b.min) * 0.02;
            return Aabb {
                min: b.min - margin,
                max: b.max + margin,
            };
        }
        if self.bodies.is_empty() {
            return self.ground_overview(cfg);
        }
        // Tous les corps solides (planètes, îles) et les archers.
        let heads = self
            .archers
            .iter()
            .map(|a| a.pos + a.up * (cfg.archer_height + 2.0));
        let b = self
            .bodies
            .iter()
            .map(Body::bounds)
            .chain(heads.map(|p| Aabb { min: p, max: p }))
            .reduce(|a, b| Aabb {
                min: Vec2::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
                max: Vec2::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
            })
            .expect("au moins un corps");
        // Marge : avec la gravité vers le bas (îles), un peu sur les côtés et
        // plus au-dessus (les tirs montent) ; sinon les tirs partent dans
        // tous les sens, donc la même marge partout.
        let (below, above) = match self.gravity {
            Gravity::Down => (Vec2::new(6.0, 4.0), Vec2::new(6.0, 10.0)),
            Gravity::Planets => (Vec2::new(12.0, 12.0), Vec2::new(12.0, 12.0)),
        };
        Aabb {
            min: b.min - below,
            max: b.max + above,
        }
    }

    /// Carte à sol : toute la largeur, et assez de ciel au-dessus du plus
    /// haut sommet (Montagne).
    fn ground_overview(&self, cfg: &Config) -> Aabb {
        // Le cube se voit en entier, murs compris.
        let width = match self.map {
            MapKind::Cube => (cfg.map_width + 2.0 * CUBE_WALL) * 1.04,
            _ => cfg.map_width * 1.05,
        };
        // Un peu sous le creux le plus profond possible du terrain.
        let bottom = cfg.ground_base - cfg.hill_amplitude * 2.0 - 3.0;
        let peak = self
            .terrain
            .segments_between(0.0, cfg.map_width)
            .map(|(a, b)| a.y.max(b.y))
            .fold(cfg.ground_base, f32::max);
        let height = (width / WIDEST_SCREEN).max(peak + SKY - bottom);
        let x = cfg.map_width / 2.0;
        Aabb {
            min: Vec2::new(x - width / 2.0, bottom),
            max: Vec2::new(x + width / 2.0, bottom + height),
        }
    }

    /// Zone où peut être le centre d'un ballon : bien à l'écran, sous le score.
    pub fn balloon_area(&self, cfg: &Config) -> Aabb {
        let b = self.overview(cfg);
        let margin = RADIUS + EDGE_GAP;
        Aabb {
            min: b.min + Vec2::new(margin, margin),
            max: Vec2::new(
                b.max.x - margin,
                b.max.y - margin - (b.max.y - b.min.y) * HUD,
            ),
        }
    }

    /// Complète les ballons jusqu'à `cfg.balloons`.
    pub(crate) fn spawn_balloons(&mut self, rng: &mut Rng, cfg: &Config) {
        let kept = self.balloons.len();
        let count = cfg.balloons as usize;
        if kept >= count {
            return;
        }
        let area = self.balloon_area(cfg);
        // On part de places au hasard, puis on replace chaque ballon deux fois
        // en connaissant les autres. Si l'ensemble reste injuste (surtout à
        // 3-4 joueurs), on recommence d'un autre départ.
        let mut best = (f32::INFINITY, Vec::new());
        for _ in 0..SETS {
            self.balloons.truncate(kept);
            for _ in kept..count {
                let pos = self.sky_spot(area, rng);
                self.balloons.push(Balloon {
                    pos,
                    radius: RADIUS,
                });
            }
            let mut total = 0.0;
            for _ in 0..2 {
                total = 0.0;
                for i in kept..count {
                    let (cost, pos) = self.best_spot(i, area, rng, |w, rng| w.sky_spot(area, rng));
                    self.balloons[i].pos = pos;
                    total += cost;
                }
            }
            if total < best.0 {
                best = (total, self.balloons.clone());
            }
            if total <= 0.0 {
                break;
            }
        }
        self.balloons = best.1;
    }

    /// Entre deux tours : chaque ballon se déplace un peu, sans devenir plus
    /// proche d'un archer que des autres.
    pub(crate) fn drift_balloons(&mut self, rng: &mut Rng, cfg: &Config) {
        let area = self.balloon_area(cfg);
        for i in 0..self.balloons.len() {
            let from = self.balloons[i].pos;
            (_, self.balloons[i].pos) = self.best_spot(i, area, rng, |_, rng| {
                from + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(DRIFT.0, DRIFT.1)
            });
        }
    }

    /// Place au hasard dans le ciel, entre les archers.
    fn sky_spot(&self, area: Aabb, rng: &mut Rng) -> Vec2 {
        if !self.bodies.is_empty() {
            return Vec2::new(
                rng.range(area.min.x, area.max.x),
                rng.range(area.min.y, area.max.y),
            );
        }
        let xs = self.archers.iter().map(|a| a.pos.x);
        let lo = xs.clone().fold(f32::INFINITY, f32::min);
        let hi = xs.fold(f32::NEG_INFINITY, f32::max);
        let x = rng.range(lo, hi);
        let y = self.terrain.height_at(x) + rng.range(HEIGHT.0, HEIGHT.1);
        Vec2::new(x, y.min(self.ceiling_at(x)))
    }

    /// Plus haut centre possible d'un ballon sous le plafond de la grotte (et
    /// ses stalactites).
    fn ceiling_at(&self, x: f32) -> f32 {
        self.ceiling.as_ref().map_or(f32::INFINITY, |c| {
            (-2..=2)
                .map(|k| c.height_at(x + k as f32 * RADIUS))
                .fold(f32::INFINITY, f32::min)
                - RADIUS
                - 1.0
        })
    }

    /// Meilleure place parmi celles que tire `pick`, pour le ballon `moving`,
    /// avec son défaut (0 = rien à redire).
    fn best_spot(
        &self,
        moving: usize,
        area: Aabb,
        rng: &mut Rng,
        pick: impl Fn(&Self, &mut Rng) -> Vec2,
    ) -> (f32, Vec2) {
        let others: Vec<Vec2> = self
            .balloons
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != moving)
            .map(|(_, b)| b.pos)
            .collect();
        let mut best = (f32::INFINITY, Vec2::ZERO);
        for _ in 0..TRIES {
            let p = pick(self, rng);
            // Hors de l'écran ou dans le décor : bien pire qu'injuste.
            let cost = self.balloon_misfit(p, area) * 100.0 + self.unfairness(p, &others);
            if cost < best.0 {
                best = (cost, p);
            }
            if cost <= 0.0 {
                break;
            }
        }
        best
    }

    /// De combien (m) un ballon en `p` sort de l'écran ou touche le décor ;
    /// 0 si la place est libre.
    fn balloon_misfit(&self, p: Vec2, area: Aabb) -> f32 {
        let over = |v: f32| v.max(0.0);
        let out = over(area.min.x - p.x)
            + over(p.x - area.max.x)
            + over(area.min.y - p.y)
            + over(p.y - area.max.y);
        if self.bodies.is_empty() {
            let height = p.y - self.terrain.height_at(p.x);
            return out
                + over(DRIFT_HEIGHT.0 - height)
                + over(height - DRIFT_HEIGHT.1)
                + over(p.y - self.ceiling_at(p.x));
        }
        self.bodies.iter().fold(out, |sum, b| {
            let d = (b.surface(p).0 - p).length();
            sum + over(BODY_GAP - if b.contains(p) { -d } else { d })
        })
    }

    /// À quel point un ballon en `p` favorise un archer, connaissant les
    /// `others` ballons (m) ; 0 si c'est équitable. Sur la carte Boucle, on
    /// compte aussi en ligne droite : un ballon près du bord serait à égale
    /// distance en passant par l'autre côté, mais paraîtrait injuste.
    fn unfairness(&self, p: Vec2, others: &[Vec2]) -> f32 {
        let alive = || self.archers.iter().filter(|a| a.is_alive());
        let (mut first, mut second) = (f32::INFINITY, f32::INFINITY);
        // Distance de chaque archer à son ballon le plus proche.
        let (mut luckiest, mut unluckiest) = (f32::INFINITY, 0.0_f32);
        for a in alive() {
            let d = (a.pos - p).length();
            if d < first {
                (first, second) = (d, first);
            } else {
                second = second.min(d);
            }
            let nearest = others
                .iter()
                .map(|&o| (a.pos - o).length())
                .fold(d, f32::min);
            luckiest = luckiest.min(nearest);
            unluckiest = unluckiest.max(nearest);
        }
        if !second.is_finite() {
            return 0.0;
        }
        let over = |v: f32| v.max(0.0);
        let crowd: f32 = others
            .iter()
            .map(|&o| over(BALLOON_GAP - (o - p).length()))
            .sum();
        over(second - first - FAIR_GAP)
            + over(unluckiest - luckiest - FAIR_GAP)
            + over(ARCHER_GAP - first) * 4.0
            + crowd * 2.0
    }
}
