//! Les animaux d'une carte : lapins au sol, oiseaux en l'air.
//!
//! Touchés, ils meurent et arrêtent la flèche : elle reste plantée dedans et
//! ils tombent ensemble. Ils font donc partie de la simulation, au bit près
//! comme le reste. Ils ne bougent que pendant qu'elle tourne : entre deux
//! tours, c'est le client qui les anime.

use crate::geom::{segment_aabb_hit, segment_circle};
use crate::{Config, Event, Rng, Vec2, World, FIRE_RADIUS};
use core::f32::consts::TAU;

/// Hauteur du centre d'un lapin au-dessus du sol (m).
const RABBIT_BODY: f32 = 0.42;
const RABBIT_RADIUS: f32 = 0.5;
const BIRD_RADIUS: f32 = 0.42;
/// Hauteur d'un animal mort au-dessus du sol (m).
const LYING: f32 = 0.28;

/// Demi-largeur et demi-hauteur du huit que vole un oiseau (m).
const ROUND: Vec2 = Vec2::new(3.2, 0.7);
/// Durée d'un tour de ce huit (pas).
const LAP: u32 = 270;
/// Hauteur d'un oiseau au-dessus du sol (m) : au-dessus des arbres, là où
/// passent les tirs en cloche.
const BIRD_HEIGHT: (f32, f32) = (8.0, 15.0);

/// Bond d'un lapin tranquille, puis d'un lapin qui fuit (m/s).
const CALM_HOP: Vec2 = Vec2::new(1.3, 2.0);
const SCARED_HOP: Vec2 = Vec2::new(3.3, 2.5);
/// Pause entre deux bonds d'un lapin tranquille (pas).
const CALM_REST: (f32, f32) = (40.0, 170.0);
/// Pause d'un lapin qui fuit (pas).
const SCARED_REST: u32 = 3;
/// Bonds d'un lapin effrayé avant de se calmer.
const FEAR: u32 = 4;
/// Un impact plus près que ça fait fuir un lapin (m).
const FEAR_RADIUS: f32 = 8.0;
/// Écart gardé avec un archer, un obstacle et le bord de la carte (m).
const ARCHER_GAP: f32 = 2.5;
const OBSTACLE_GAP: f32 = 0.75;
const EDGE_GAP: f32 = 2.0;

/// Part de la vitesse de la flèche donnée à l'animal qu'elle touche.
const CARRY: f32 = 0.12;
/// Petit saut d'un animal touché (m/s).
const JOLT: f32 = 2.0;
/// Vitesse d'un animal soufflé par une explosion (m/s).
const BLOWN: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimalKind {
    Rabbit,
    Bird,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimalState {
    Alive,
    /// Touché, il tombe avec la flèche qui l'a touché.
    Falling,
    /// Mort, par terre jusqu'à la fin de la manche.
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animal {
    pub kind: AnimalKind,
    pub state: AnimalState,
    /// Centre du corps. Pour un oiseau vivant, c'est le milieu de sa ronde :
    /// voir [`Animal::center`].
    pub pos: Vec2,
    pub vel: Vec2,
    /// Où en est l'oiseau dans sa ronde au pas 0 (pas).
    phase: u32,
    /// Côté où regarde le lapin (-1 ou 1).
    pub facing: f32,
    /// Pas avant le prochain bond du lapin.
    rest: u32,
    /// Bonds de fuite qui restent au lapin.
    pub fear: u32,
}

impl Animal {
    fn new(kind: AnimalKind, pos: Vec2) -> Self {
        Self {
            kind,
            state: AnimalState::Alive,
            pos,
            vel: Vec2::ZERO,
            phase: 0,
            facing: 1.0,
            rest: 0,
            fear: 0,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.state == AnimalState::Alive
    }

    /// Centre du corps au pas `tick` (plus une fraction `part` de pas,
    /// pour l'affichage).
    pub fn center(&self, tick: u64, part: f32) -> Vec2 {
        if self.kind == AnimalKind::Rabbit || !self.is_alive() {
            return self.pos;
        }
        let a = self.turn(tick, part);
        self.pos + Vec2::new(ROUND.x * libm::cosf(a), ROUND.y * libm::sinf(2.0 * a))
    }

    /// Vitesse d'un oiseau vivant au pas `tick` (m par pas).
    pub fn heading(&self, tick: u64, part: f32) -> Vec2 {
        let a = self.turn(tick, part);
        Vec2::new(
            -ROUND.x * libm::sinf(a),
            2.0 * ROUND.y * libm::cosf(2.0 * a),
        ) * (TAU / LAP as f32)
    }

    /// Angle de l'oiseau dans sa ronde.
    fn turn(&self, tick: u64, part: f32) -> f32 {
        let step = (tick + u64::from(self.phase)) % u64::from(LAP);
        (step as f32 + part) * (TAU / LAP as f32)
    }

    fn radius(&self) -> f32 {
        match self.kind {
            AnimalKind::Rabbit => RABBIT_RADIUS,
            AnimalKind::Bird => BIRD_RADIUS,
        }
    }
}

impl World {
    /// Pose les animaux de la manche. Ils ont leur propre graine : le reste
    /// de la carte ne change pas.
    pub(crate) fn place_animals(&mut self, cfg: &Config) {
        let mut rng = Rng::new(self.seed ^ 0x1A91_0B12_D5C4_77E3);
        for _ in 0..cfg.rabbits {
            for _ in 0..30 {
                let x = rng.range(EDGE_GAP, cfg.map_width - EDGE_GAP);
                let alone = self.animals.iter().all(|a| (a.pos.x - x).abs() > 5.0);
                let far = self.archers.iter().all(|a| (a.pos.x - x).abs() > 6.0);
                if alone && far && self.rabbit_fits(x, cfg) {
                    let at = Vec2::new(x, self.terrain.height_at(x) + RABBIT_BODY);
                    let mut rabbit = Animal::new(AnimalKind::Rabbit, at);
                    rabbit.facing = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                    rabbit.rest = rng.range(0.0, CALM_REST.1) as u32;
                    self.animals.push(rabbit);
                    break;
                }
            }
        }
        // Les oiseaux se partagent le ciel entre les archers (ou jusqu'à la
        // cible, à l'entraînement).
        let (lo, mut hi) = self.middle(6.0);
        if let Some(target) = &self.target {
            hi = target.pos.x - 6.0;
        }
        let share = (hi - lo) / cfg.birds.max(1) as f32;
        for i in 0..cfg.birds {
            let x = lo + (i as f32 + rng.range(0.2, 0.8)) * share;
            let y = self.terrain.height_at(x) + rng.range(BIRD_HEIGHT.0, BIRD_HEIGHT.1);
            let mut bird = Animal::new(AnimalKind::Bird, Vec2::new(x, y));
            bird.phase = (rng.next_u64() % u64::from(LAP)) as u32;
            self.animals.push(bird);
        }
    }

    /// Un lapin peut-il se poser en `x` ?
    fn rabbit_fits(&self, x: f32, cfg: &Config) -> bool {
        let top = self.terrain.height_at(x) + 2.0 * RABBIT_BODY;
        x > EDGE_GAP
            && x < cfg.map_width - EDGE_GAP
            && !self.pond.is_some_and(|p| p.near(x, OBSTACLE_GAP))
            && !self.obstacles.iter().any(|o| {
                o.is_solid()
                    && o.aabb.min.y < top
                    && x > o.aabb.min.x - OBSTACLE_GAP
                    && x < o.aabb.max.x + OBSTACLE_GAP
            })
            && !self
                .archers
                .iter()
                .any(|a| a.is_alive() && (a.pos.x - x).abs() < ARCHER_GAP)
            && !self.target.iter().any(|t| (t.pos.x - x).abs() < ARCHER_GAP)
    }

    /// Avance les animaux d'un pas : bonds des lapins, chute des morts.
    pub(crate) fn step_animals(&mut self, cfg: &Config) {
        for k in 0..self.animals.len() {
            let a = self.animals[k];
            match (a.state, a.kind) {
                (AnimalState::Alive, AnimalKind::Rabbit) => self.step_rabbit(k, cfg),
                (AnimalState::Falling, _) => self.step_fall(k, cfg),
                _ => {}
            }
        }
    }

    fn step_rabbit(&mut self, k: usize, cfg: &Config) {
        let mut a = self.animals[k];
        if a.vel == Vec2::ZERO {
            if a.rest > 0 {
                self.animals[k].rest -= 1;
                return;
            }
            let hop = if a.fear > 0 { SCARED_HOP } else { CALM_HOP };
            let salt = self.tick.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k as u64;
            let mut rng = Rng::new(self.seed ^ salt);
            if a.fear == 0 && rng.next_f32() < 0.4 {
                a.facing = -a.facing;
            }
            // Pas de place devant : demi-tour ; ni derrière : un bond sur place.
            let reach = hop.x * 2.0 * hop.y / cfg.gravity;
            let free = |side: f32| {
                self.rabbit_fits(a.pos.x + side * reach, cfg)
                    && self.rabbit_fits(a.pos.x + side * reach * 0.5, cfg)
            };
            let mut push = hop.x;
            if !free(a.facing) {
                if free(-a.facing) {
                    a.facing = -a.facing;
                } else {
                    push = 0.0;
                }
            }
            a.vel = Vec2::new(a.facing * push, hop.y);
            a.rest = if a.fear > 1 {
                SCARED_REST
            } else {
                rng.range(CALM_REST.0, CALM_REST.1) as u32
            };
            a.fear = a.fear.saturating_sub(1);
        }
        a.vel.y -= cfg.gravity * cfg.dt;
        a.pos += a.vel * cfg.dt;
        let floor = self.terrain.height_at(a.pos.x) + RABBIT_BODY;
        if a.pos.y <= floor {
            a.pos.y = floor;
            if a.vel.y <= 0.0 {
                a.vel = Vec2::ZERO;
            }
        }
        self.animals[k] = a;
    }

    /// Un animal mort tombe jusqu'au sol ou sur un obstacle ; les flèches
    /// plantées dedans le suivent.
    fn step_fall(&mut self, k: usize, cfg: &Config) {
        let mut a = self.animals[k];
        let from = a.pos;
        a.vel.y -= cfg.gravity * cfg.dt;
        let mut to = from + a.vel * cfg.dt;
        let hit = self
            .obstacles
            .iter()
            .filter(|o| o.is_solid())
            .filter_map(|o| segment_aabb_hit(from, to, &o.aabb))
            .min_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((t, n)) = hit {
            if n.y > 0.5 {
                to = from.lerp(to, t);
                a.state = AnimalState::Down;
            } else {
                // Contre un côté : il glisse le long.
                to.x = from.x;
                a.vel.x = 0.0;
            }
        }
        to.x = to.x.clamp(self.terrain.min_x(), self.terrain.max_x());
        // Dans la mare, il flotte.
        let ground = self.terrain.height_at(to.x);
        let floor = match self.pond {
            Some(p) if p.near(to.x, 0.0) => p.level.max(ground),
            _ => ground + LYING,
        };
        if to.y <= floor {
            to.y = floor;
            a.state = AnimalState::Down;
        }
        if a.state == AnimalState::Down {
            a.vel = Vec2::ZERO;
        }
        a.pos = to;
        self.animals[k] = a;
        for arrow in &mut self.arrows {
            if arrow.in_animal == Some(k) {
                arrow.pos += to - from;
            }
        }
    }

    /// Premier animal vivant touché sur le trajet [p0, p1].
    pub(crate) fn animal_hit(&self, p0: Vec2, p1: Vec2) -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        for (k, a) in self.animals.iter().enumerate() {
            if !a.is_alive() {
                continue;
            }
            // Tri rapide, avant de calculer où en est l'oiseau.
            let reach = ROUND.x + BIRD_RADIUS;
            let (lo, hi) = (a.pos.x - reach, a.pos.x + reach);
            if (p0.x < lo && p1.x < lo) || (p0.x > hi && p1.x > hi) {
                continue;
            }
            if let Some(t) = segment_circle(p0, p1, a.center(self.tick, 0.0), a.radius()) {
                if best.is_none_or(|(b, _)| t < b) {
                    best = Some((t, k));
                }
            }
        }
        best
    }

    /// L'animal `k` est touché par une flèche de vitesse `vel`.
    pub(crate) fn kill_animal(&mut self, k: usize, vel: Vec2) {
        let push = vel * CARRY;
        self.drop_animal(k, Vec2::new(push.x, push.y.max(0.0) + JOLT));
    }

    fn drop_animal(&mut self, k: usize, vel: Vec2) {
        let tick = self.tick;
        let a = &mut self.animals[k];
        if a.kind == AnimalKind::Bird {
            let ahead = a.heading(tick, 0.0).x;
            a.facing = if ahead < 0.0 { -1.0 } else { 1.0 };
        }
        a.pos = a.center(tick, 0.0);
        a.vel = vel;
        a.state = AnimalState::Falling;
    }

    /// Une explosion en `at` tue les animaux pris dans son feu.
    pub(crate) fn blow_animals(&mut self, at: Vec2) {
        for k in 0..self.animals.len() {
            let a = self.animals[k];
            let r = a.center(self.tick, 0.0) - at;
            if a.is_alive() && r.length() <= FIRE_RADIUS + a.radius() {
                let away = r.normalized() * BLOWN;
                self.drop_animal(k, Vec2::new(away.x, away.y.max(0.0) + JOLT));
            }
        }
    }

    /// Les lapins fuient ce qui tombe près d'eux.
    pub(crate) fn scare_animals(&mut self, events: &[Event]) {
        for event in events {
            let at = match *event {
                Event::HitGround { at, .. }
                | Event::HitTarget { at, .. }
                | Event::HitArcher { at, .. }
                | Event::HitArrow { at, .. }
                | Event::HitObstacle { at, .. }
                | Event::HitAnimal { at, .. }
                | Event::Splash { at, .. }
                | Event::WallBroken { at, .. }
                | Event::Knock { at, .. }
                | Event::Bounce { at, .. }
                | Event::Explosion { at, .. } => at,
                _ => continue,
            };
            self.scare(at, FEAR_RADIUS);
        }
    }

    /// Les lapins à moins de `radius` de `at` s'enfuient.
    pub(crate) fn scare(&mut self, at: Vec2, radius: f32) {
        for a in &mut self.animals {
            let near = (a.pos - at).length() < radius;
            if a.kind == AnimalKind::Rabbit && a.is_alive() && near {
                a.facing = if a.pos.x < at.x { -1.0 } else { 1.0 };
                a.fear = FEAR;
                a.rest = a.rest.min(SCARED_REST);
            }
        }
    }

    /// Fin du tour : un lapin en plein bond se pose.
    pub(crate) fn settle_animals(&mut self) {
        for a in &mut self.animals {
            if a.kind == AnimalKind::Rabbit && a.is_alive() {
                a.pos.y = self.terrain.height_at(a.pos.x) + RABBIT_BODY;
                a.vel = Vec2::ZERO;
            }
        }
    }
}
