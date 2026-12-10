use crate::geom::{segment_aabb, segment_segment};
use crate::{Aabb, Config, Rng, Terrain, Vec2};

/// Ce que le joueur choisit : la seule entrée du jeu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Angle de tir (radians, sens trigonométrique depuis +X).
    pub angle: f32,
    /// Puissance entre 0 et 1.
    pub power: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Archer {
    /// Position des pieds, posés sur le sol.
    pub pos: Vec2,
}

impl Archer {
    /// Point d'où partent les flèches.
    pub fn bow(&self, cfg: &Config) -> Vec2 {
        self.pos + Vec2::new(0.0, cfg.bow_height)
    }
}

/// Cible d'entraînement (remplacée par le second archer au jalon 2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// Milieu de la base, posé sur le sol.
    pub pos: Vec2,
    pub half_width: f32,
    pub height: f32,
}

impl Target {
    pub fn aabb(&self) -> Aabb {
        Aabb {
            min: Vec2::new(self.pos.x - self.half_width, self.pos.y),
            max: Vec2::new(self.pos.x + self.half_width, self.pos.y + self.height),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowState {
    Flying,
    /// Plantée dans le sol, la cible ou une autre flèche. Reste comme obstacle.
    Stuck,
    /// Sortie de la map.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    /// Position de la pointe.
    pub pos: Vec2,
    pub vel: Vec2,
    /// Orientation (radians) : suit la vitesse en vol, figée une fois plantée.
    pub angle: f32,
    pub state: ArrowState,
}

impl Arrow {
    /// Position de l'empennage (arrière de la flèche).
    pub fn tail(&self, cfg: &Config) -> Vec2 {
        self.pos - Vec2::from_angle(self.angle) * cfg.arrow_length
    }
}

/// Ce qui s'est passé pendant un pas, pour les effets côté client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    HitGround {
        arrow: usize,
        at: Vec2,
    },
    HitTarget {
        arrow: usize,
        at: Vec2,
    },
    /// La flèche s'est plantée dans une flèche déjà plantée.
    HitArrow {
        arrow: usize,
        other: usize,
        at: Vec2,
    },
    OutOfBounds {
        arrow: usize,
    },
}

/// État complet d'une partie d'entraînement.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub seed: u64,
    pub terrain: Terrain,
    pub archer: Archer,
    pub target: Target,
    pub arrows: Vec<Arrow>,
    pub hits: u32,
    pub tick: u64,
}

impl World {
    /// Nouvelle map et nouvelles positions, entièrement déterminées par la graine.
    pub fn new(seed: u64, cfg: &Config) -> Self {
        let mut rng = Rng::new(seed);
        let terrain = Terrain::generate(&mut rng, cfg);

        // L'archer est à gauche, la cible à droite, à distance tirée au hasard.
        let max_archer_x =
            (cfg.map_width - cfg.edge_margin - cfg.target_distance_max).max(cfg.edge_margin);
        let archer_x = rng.range(cfg.edge_margin, max_archer_x);
        let distance = rng.range(cfg.target_distance_min, cfg.target_distance_max);
        let target_x = (archer_x + distance).min(cfg.map_width - cfg.edge_margin);

        Self::with_terrain(seed, terrain, archer_x, target_x, cfg)
    }

    /// Monde construit sur un terrain donné (utile pour les tests).
    pub fn with_terrain(
        seed: u64,
        terrain: Terrain,
        archer_x: f32,
        target_x: f32,
        cfg: &Config,
    ) -> Self {
        let archer = Archer {
            pos: Vec2::new(archer_x, terrain.height_at(archer_x)),
        };
        let target = Target {
            pos: Vec2::new(target_x, terrain.height_at(target_x)),
            half_width: cfg.target_half_width,
            height: cfg.target_height,
        };
        Self {
            seed,
            terrain,
            archer,
            target,
            arrows: Vec::new(),
            hits: 0,
            tick: 0,
        }
    }

    /// Tire une flèche depuis l'arc de l'archer. Renvoie son indice.
    pub fn fire(&mut self, shot: Shot, cfg: &Config) -> usize {
        let dir = Vec2::from_angle(shot.angle);
        self.arrows.push(Arrow {
            pos: self.archer.bow(cfg),
            vel: dir * cfg.arrow_speed(shot.power),
            angle: shot.angle,
            state: ArrowState::Flying,
        });
        self.arrows.len() - 1
    }

    /// Vrai quand plus aucune flèche n'est en vol.
    pub fn is_idle(&self) -> bool {
        self.arrows.iter().all(|a| a.state != ArrowState::Flying)
    }

    /// Retire les flèches plantées ou sorties.
    pub fn clear_arrows(&mut self) {
        self.arrows.retain(|a| a.state == ArrowState::Flying);
    }

    /// Avance la simulation d'un pas `cfg.dt`.
    pub fn step(&mut self, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;

        for i in 0..self.arrows.len() {
            if self.arrows[i].state != ArrowState::Flying {
                continue;
            }
            let old = self.arrows[i];

            // Euler semi-implicite : vitesse d'abord, puis position.
            let vel = old.vel + Vec2::new(0.0, -cfg.gravity * cfg.dt);
            let new_pos = old.pos + vel * cfg.dt;

            match self.first_impact(i, old.pos, new_pos, cfg) {
                Some((t, hit)) => {
                    let at = old.pos.lerp(new_pos, t);
                    let arrow = &mut self.arrows[i];
                    arrow.pos = at;
                    arrow.vel = Vec2::ZERO;
                    arrow.angle = vel.angle();
                    arrow.state = ArrowState::Stuck;
                    events.push(match hit {
                        Hit::Ground => Event::HitGround { arrow: i, at },
                        Hit::Target => {
                            self.hits += 1;
                            Event::HitTarget { arrow: i, at }
                        }
                        Hit::Arrow(other) => Event::HitArrow {
                            arrow: i,
                            other,
                            at,
                        },
                    });
                }
                None => {
                    let arrow = &mut self.arrows[i];
                    arrow.pos = new_pos;
                    arrow.vel = vel;
                    arrow.angle = vel.angle();
                    let outside = new_pos.x < self.terrain.min_x()
                        || new_pos.x > self.terrain.max_x()
                        || new_pos.y < cfg.kill_y;
                    if outside {
                        arrow.state = ArrowState::Gone;
                        events.push(Event::OutOfBounds { arrow: i });
                    }
                }
            }
        }
        events
    }

    /// Premier obstacle touché par le segment parcouru pendant le pas.
    ///
    /// Tester le segment entier (et pas seulement la nouvelle position) empêche
    /// une flèche rapide de traverser un obstacle fin.
    fn first_impact(&self, me: usize, p0: Vec2, p1: Vec2, cfg: &Config) -> Option<(f32, Hit)> {
        let mut best: Option<(f32, Hit)> = None;
        let mut consider = |t: f32, hit: Hit| {
            if best.is_none_or(|(bt, _)| t < bt) {
                best = Some((t, hit));
            }
        };

        for (a, b) in self.terrain.segments_between(p0.x, p1.x) {
            if let Some(t) = segment_segment(p0, p1, a, b) {
                consider(t, Hit::Ground);
            }
        }
        if let Some(t) = segment_aabb(p0, p1, &self.target.aabb()) {
            consider(t, Hit::Target);
        }
        for (j, other) in self.arrows.iter().enumerate() {
            if j == me || other.state != ArrowState::Stuck {
                continue;
            }
            if let Some(t) = segment_segment(p0, p1, other.tail(cfg), other.pos) {
                consider(t, Hit::Arrow(j));
            }
        }
        best
    }
}

#[derive(Debug, Clone, Copy)]
enum Hit {
    Ground,
    Target,
    Arrow(usize),
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::FRAC_PI_4;

    /// Simule jusqu'à ce que toutes les flèches soient arrêtées.
    fn run(world: &mut World, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..60 * 30 {
            events.extend(world.step(cfg));
            if world.is_idle() {
                return events;
            }
        }
        panic!("la flèche vole encore après 30 s");
    }

    fn flat_world(cfg: &Config, target_x: f32) -> World {
        World::with_terrain(0, Terrain::flat(cfg, 0.0), 5.0, target_x, cfg)
    }

    #[test]
    fn range_matches_ballistic_formula() {
        let cfg = Config {
            map_width: 200.0,
            ..Config::default()
        };
        // Cible hors de portée, au bord de la map.
        let mut w = flat_world(&cfg, 199.0);
        w.fire(
            Shot {
                angle: FRAC_PI_4,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        let Some(Event::HitGround { at, .. }) = events.last().copied() else {
            panic!("la flèche devrait finir au sol : {events:?}");
        };

        // Portée théorique avec une hauteur de départ h.
        let v = cfg.arrow_speed(1.0);
        let (s, c) = (libm::sinf(FRAC_PI_4), libm::cosf(FRAC_PI_4));
        let g = cfg.gravity;
        let h = cfg.bow_height;
        let expected = v * c / g * (v * s + libm::sqrtf(v * s * v * s + 2.0 * g * h));
        let simulated = at.x - w.archer.pos.x;
        let error = (simulated - expected).abs() / expected;
        assert!(error < 0.02, "portée {simulated} m, attendue {expected} m");
    }

    #[test]
    fn arrow_sticks_in_ground_and_stays() {
        let cfg = Config::default();
        let mut w = World::new(3, &cfg);
        // Tir vers la gauche, loin de la cible.
        w.fire(
            Shot {
                angle: 2.0,
                power: 0.1,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        let Some(Event::HitGround { at, .. }) = events.last().copied() else {
            panic!("la flèche devrait finir au sol : {events:?}");
        };
        assert!((at.y - w.terrain.height_at(at.x)).abs() < 1e-3);
        assert_eq!(w.arrows[0].state, ArrowState::Stuck);

        // Elle reste plantée pendant les pas suivants.
        w.step(&cfg);
        assert_eq!(w.arrows[0].pos, at);
    }

    #[test]
    fn fast_arrow_does_not_tunnel_through_thin_target() {
        let cfg = Config {
            target_half_width: 0.02,
            ..Config::default()
        };
        let mut w = flat_world(&cfg, 15.0);
        // Tir tendu à vitesse max : environ 0,58 m par pas, la cible fait 4 cm.
        w.fire(
            Shot {
                angle: 0.0,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(
            matches!(events.last(), Some(Event::HitTarget { .. })),
            "{events:?}"
        );
        assert_eq!(w.hits, 1);
    }

    #[test]
    fn some_shot_hits_the_target() {
        let cfg = Config::default();
        let base = World::new(11, &cfg);
        let hit = (0..90).any(|deg| {
            let mut w = base.clone();
            w.fire(
                Shot {
                    angle: (deg as f32).to_radians(),
                    power: 1.0,
                },
                &cfg,
            );
            run(&mut w, &cfg);
            w.hits == 1
        });
        assert!(hit, "aucun angle ne touche la cible");
    }

    #[test]
    fn arrow_can_stick_into_a_stuck_arrow() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 90.0);
        // Une flèche plantée à la verticale devant l'archer, de 0,5 à 1,4 m.
        w.arrows.push(Arrow {
            pos: Vec2::new(10.0, 0.5),
            vel: Vec2::ZERO,
            angle: -core::f32::consts::FRAC_PI_2,
            state: ArrowState::Stuck,
        });
        // Tir tendu : la flèche passe vers 1 m de haut à x = 10 m.
        w.fire(
            Shot {
                angle: 0.0,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(
            matches!(events.last(), Some(Event::HitArrow { other: 0, .. })),
            "{events:?}"
        );
    }

    #[test]
    fn arrow_leaving_the_map_is_gone() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 90.0);
        w.archer.pos = Vec2::new(1.0, 0.0);
        // Terrain prolongé de 50 m seulement : un tir à 45° vers la gauche
        // (portée d'environ 125 m) en sort.
        let cfg = Config {
            terrain_extension: 50.0,
            ..cfg
        };
        w.terrain = Terrain::flat(&cfg, 0.0);
        w.fire(
            Shot {
                angle: 3.0 * core::f32::consts::FRAC_PI_4,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(matches!(
            events.last(),
            Some(Event::OutOfBounds { arrow: 0 })
        ));
        assert_eq!(w.arrows[0].state, ArrowState::Gone);
    }

    #[test]
    fn long_shot_lands_beyond_the_map_edge() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 50.0);
        w.archer.pos = Vec2::new(cfg.map_width - 10.0, 0.0);
        w.fire(
            Shot {
                angle: FRAC_PI_4,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        let Some(Event::HitGround { at, .. }) = events.last().copied() else {
            panic!("la flèche devrait se planter dans le prolongement : {events:?}");
        };
        assert!(at.x > cfg.map_width);
    }

    #[test]
    fn same_seed_and_shots_give_identical_worlds() {
        let cfg = Config::default();
        let shots = [
            Shot {
                angle: 0.7,
                power: 0.9,
            },
            Shot {
                angle: 0.4,
                power: 0.6,
            },
            Shot {
                angle: 1.1,
                power: 1.0,
            },
        ];
        let play = || {
            let mut w = World::new(1234, &cfg);
            for s in shots {
                w.fire(s, &cfg);
                run(&mut w, &cfg);
            }
            w
        };
        let (a, b) = (play(), play());
        assert_eq!(a, b);
        // Comparaison bit à bit des positions, au-delà de l'égalité flottante.
        for (x, y) in a.arrows.iter().zip(&b.arrows) {
            assert_eq!(x.pos.x.to_bits(), y.pos.x.to_bits());
            assert_eq!(x.pos.y.to_bits(), y.pos.y.to_bits());
        }
    }

    #[test]
    fn placement_is_valid_for_many_seeds() {
        let cfg = Config::default();
        for seed in 0..1000 {
            let w = World::new(seed, &cfg);
            let (a, t) = (w.archer.pos, w.target.pos);
            assert!(a.x >= cfg.edge_margin && t.x <= cfg.map_width - cfg.edge_margin);
            let d = t.x - a.x;
            assert!(
                d >= cfg.target_distance_min - 1e-3 && d <= cfg.target_distance_max + 1e-3,
                "graine {seed} : distance {d}"
            );
            assert!((a.y - w.terrain.height_at(a.x)).abs() < 1e-4);
            assert!((t.y - w.terrain.height_at(t.x)).abs() < 1e-4);
        }
    }
}
