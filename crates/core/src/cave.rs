//! Ce que la carte Grotte ajoute à la partie : des stalactites qui tombent et
//! de gros champignons qui renvoient les flèches.
//!
//! Une stalactite touchée tremble, se décroche, tombe et se brise ; elle enlève
//! un PV à l'archer qu'elle atteint. Le plafond ([`World::ceiling`]) est la
//! voûte moins les stalactites encore accrochées.

use crate::geom::{Aabb, Vec2};
use crate::world::{Obstacle, ObstacleLook};
use crate::{ArrowState, Config, Event, Rng, Terrain, World};

/// Temps pendant lequel une stalactite touchée tremble (pas).
pub const SHAKE: u32 = 42;
/// Une explosion plus près que ça décroche une stalactite (m).
const BLAST: f32 = 4.0;
/// Marge autour d'une stalactite pour ce qui y est planté (m).
const SKIN: f32 = 0.15;

/// Hauteur du dôme d'un chapeau, en part de son rayon.
const DOME: f32 = 0.75;
/// Demi-largeur du pied, en part du rayon du chapeau.
const STEM: f32 = 0.2;
/// Rangs de boîtes d'un chapeau.
const CAP_ROWS: usize = 5;
/// Hauteur du pied et rayon du chapeau (m).
const HEIGHT: (f32, f32) = (1.5, 2.6);
const RADIUS: (f32, f32) = (1.2, 1.8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StalactiteState {
    Hanging,
    /// Touchée : elle tombera dans ce nombre de pas.
    Shaking(u32),
    Falling,
    /// En morceaux, jusqu'à la fin de la manche.
    Broken,
}

/// Une stalactite : un triangle, pointe en bas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stalactite {
    pub x: f32,
    /// Hauteur de la voûte en `x`.
    pub root: f32,
    pub length: f32,
    /// Demi-largeur en haut.
    pub half: f32,
    pub state: StalactiteState,
    /// Hauteur déjà tombée (m), et vitesse de chute (m/s).
    pub drop: f32,
    speed: f32,
}

impl Stalactite {
    /// Hauteur de la pointe.
    pub fn tip(&self) -> f32 {
        self.root - self.length - self.drop
    }

    /// Demi-largeur à la hauteur `y`, nulle sous la pointe.
    fn half_at(&self, y: f32) -> f32 {
        self.half * ((y - self.tip()) / self.length).clamp(0.0, 1.0)
    }

    /// Le point `p` est-il dedans, ou contre ?
    fn holds(&self, p: Vec2) -> bool {
        p.y > self.tip() - SKIN
            && p.y < self.root - self.drop + SKIN
            && (p.x - self.x).abs() < self.half_at(p.y) + SKIN
    }

    pub fn is_moving(&self) -> bool {
        matches!(
            self.state,
            StalactiteState::Shaking(_) | StalactiteState::Falling
        )
    }
}

/// Un gros champignon ; son pied et son chapeau sont aussi dans
/// `World::obstacles`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mushroom {
    pub foot: Vec2,
    /// Hauteur du bas du chapeau au-dessus du pied (m).
    pub height: f32,
    /// Rayon du chapeau (m).
    pub radius: f32,
}

impl Mushroom {
    /// Milieu du bas du chapeau.
    pub fn cap(&self) -> Vec2 {
        self.foot + Vec2::new(0.0, self.height)
    }

    /// Hauteur du dôme (m).
    pub fn dome(&self) -> f32 {
        self.radius * DOME
    }

    /// Tiré au sort, pas encore planté.
    pub(crate) fn draw(rng: &mut Rng) -> Self {
        Self {
            foot: Vec2::ZERO,
            height: rng.range(HEIGHT.0, HEIGHT.1),
            radius: rng.range(RADIUS.0, RADIUS.1),
        }
    }
}

impl World {
    /// Accroche au plafond `vault` les stalactites `spikes` : abscisse,
    /// longueur, demi-largeur.
    pub(crate) fn hang_stalactites(&mut self, vault: Terrain, spikes: &[(f32, f32, f32)]) {
        self.stalactites = (spikes.iter())
            .map(|&(x, length, half)| Stalactite {
                x,
                root: vault.height_at(x),
                length,
                half,
                state: StalactiteState::Hanging,
                drop: 0.0,
                speed: 0.0,
            })
            .collect();
        self.vault = Some(vault);
        self.shape_ceiling();
    }

    /// Le plafond : la voûte, et les stalactites qui y sont accrochées.
    fn shape_ceiling(&mut self) {
        let mut ceiling = self.vault.clone();
        for p in ceiling.iter_mut().flat_map(|c| &mut c.points) {
            let depth = (self.stalactites.iter())
                .filter(|s| {
                    matches!(
                        s.state,
                        StalactiteState::Hanging | StalactiteState::Shaking(_)
                    )
                })
                .map(|s| s.length * (1.0 - (p.x - s.x).abs() / s.half).max(0.0))
                .fold(0.0, f32::max);
            p.y -= depth;
        }
        self.ceiling = ceiling;
    }

    /// Décroche les stalactites touchées pendant ce pas, et fait tomber celles
    /// qui le sont déjà.
    pub(crate) fn step_stalactites(&mut self, cfg: &Config, events: &mut Vec<Event>) {
        if self.stalactites.is_empty() {
            return;
        }
        for event in events.iter() {
            let (at, reach) = match *event {
                Event::HitGround { at, .. }
                | Event::Bounce { at, .. }
                | Event::Knock { at, .. } => (at, 0.0),
                Event::Explosion { at, .. } => (at, BLAST),
                _ => continue,
            };
            // Contre la voûte, à côté d'une stalactite : rien ne bouge.
            let vault = self.vault.as_ref().map_or(at.y, |v| v.height_at(at.x));
            for s in &mut self.stalactites {
                let near = Vec2::new(s.x, at.y.clamp(s.tip(), s.root));
                let hit =
                    (at.y < vault - 2.0 * SKIN && s.holds(at)) || (near - at).length() < reach;
                if s.state == StalactiteState::Hanging && hit {
                    s.state = StalactiteState::Shaking(SHAKE);
                }
            }
        }
        for k in 0..self.stalactites.len() {
            match self.stalactites[k].state {
                StalactiteState::Shaking(0) => {
                    self.stalactites[k].state = StalactiteState::Falling;
                    self.shape_ceiling();
                }
                StalactiteState::Shaking(left) => {
                    self.stalactites[k].state = StalactiteState::Shaking(left - 1);
                }
                StalactiteState::Falling => self.drop_stalactite(k, cfg, events),
                StalactiteState::Hanging | StalactiteState::Broken => {}
            }
        }
    }

    /// La stalactite `k` tombe d'un pas, avec les flèches plantées dedans. Elle
    /// se brise sur un archer, un champignon ou le sol.
    fn drop_stalactite(&mut self, k: usize, cfg: &Config, events: &mut Vec<Event>) {
        let mut s = self.stalactites[k];
        let riders: Vec<usize> = (self.arrows.iter().enumerate())
            .filter(|(_, a)| a.state == ArrowState::Stuck && a.in_archer.is_none())
            .filter(|(_, a)| a.in_animal.is_none() && s.holds(a.pos))
            .map(|(i, _)| i)
            .collect();
        s.speed += cfg.gravity * cfg.dt;
        s.drop += s.speed * cfg.dt;
        for &i in &riders {
            self.arrows[i].pos.y -= s.speed * cfg.dt;
        }
        let mut stop = false;
        for (i, archer) in self.archers.iter().enumerate() {
            let body = archer.aabb(cfg);
            let reach = s.half_at(body.max.y) + cfg.archer_half_width;
            if archer.is_alive() && s.tip() < body.max.y && (archer.pos.x - s.x).abs() < reach {
                self.pending_damage[i] = self.pending_damage[i].saturating_add(1);
                events.push(Event::Crushed {
                    archer: i,
                    at: Vec2::new(archer.pos.x, body.max.y),
                });
                stop = true;
            }
        }
        let floor = (self.obstacles.iter())
            .filter(|o| o.is_solid() && s.x > o.aabb.min.x && s.x < o.aabb.max.x)
            .map(|o| o.aabb.max.y)
            .fold(self.terrain.height_at(s.x), f32::max);
        if stop || s.tip() <= floor {
            s.state = StalactiteState::Broken;
            let at = Vec2::new(s.x, s.tip().max(floor));
            events.push(Event::StalactiteBroken { stalactite: k, at });
        }
        self.stalactites[k] = s;
        if s.state == StalactiteState::Broken {
            for i in riders {
                let at = self.arrows[i].pos;
                self.lay_flat(i, at, Vec2::new(0.0, 1.0), cfg);
            }
        }
    }

    /// Plante `mushroom` en `x` : son pied, puis son chapeau en rangs.
    pub(crate) fn plant_mushroom(&mut self, mut mushroom: Mushroom, x: f32) {
        let half = mushroom.radius * STEM;
        let base = self.lowest_ground(x - half, x + half);
        mushroom.foot = Vec2::new(x, base);
        let cap = mushroom.cap();
        self.obstacles.push(Obstacle {
            aabb: Aabb {
                min: Vec2::new(x - half, base - 0.3),
                max: Vec2::new(x + half, cap.y),
            },
            look: ObstacleLook::Stem,
        });
        let row = mushroom.dome() / CAP_ROWS as f32;
        for j in 0..CAP_ROWS {
            let u = (j as f32 + 0.5) / CAP_ROWS as f32;
            let half = mushroom.radius * libm::sqrtf(1.0 - u * u);
            let y = cap.y + j as f32 * row;
            self.obstacles.push(Obstacle {
                aabb: Aabb {
                    min: Vec2::new(x - half, y),
                    max: Vec2::new(x + half, y + row),
                },
                look: ObstacleLook::Cap,
            });
        }
        self.mushrooms.push(mushroom);
    }

    /// Normale du chapeau touché en `at` : celle du dôme, pas celle `n` de la
    /// boîte, sauf par-dessous.
    pub(crate) fn cap_normal(&self, at: Vec2, n: Vec2) -> Vec2 {
        if n.y < 0.0 {
            return n;
        }
        let near = (self.mushrooms.iter())
            .min_by(|a, b| (a.cap() - at).length().total_cmp(&(b.cap() - at).length()));
        near.map_or(n, |m| {
            let d = at - m.cap();
            let (w, h) = (m.radius * m.radius, m.dome() * m.dome());
            Vec2::new(d.x / w, d.y.max(0.0) / h).normalized()
        })
    }
}
