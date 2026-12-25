//! Le feu de la carte Collines. Une flèche qui traverse une flamme (torche,
//! herbe en feu) s'allume. Là où elle tombe, l'herbe brûle de touffe en
//! touffe, les arbres perdent leur feuillage et la maison son toit : les
//! flèches passent alors à travers. Le feu ne blesse personne ; une flèche enflammée enlève 1 PV,
//! comme une autre (choix de Louis).

use crate::geom::segment_distance;
use crate::world::ObstacleLook;
use crate::{AnimalState, FIRE_RADIUS};
use crate::{Arrow, ArrowKind, ArrowState, Config, Event, MapKind, Rng, Side, Vec2, World};

/// Hauteur du milieu de la flamme d'une torche au-dessus du sol (m).
pub const TORCH_FLAME: f32 = 2.8;
/// Une flèche qui passe à moins de ça du milieu de la flamme s'allume (m).
const FLAME_RADIUS: f32 = 0.65;
/// Distance entre un archer et sa torche (m) : un tir tendu passe dedans.
const TORCH_DISTANCE: (f32, f32) = (5.0, 8.5);
/// Part des manches qui ont des torches.
const TORCH_CHANCE: f32 = 0.67;

/// Écart moyen entre deux touffes d'herbe (m).
pub const TUFT_STEP: f32 = 1.25;
/// Hauteur des flammes d'une touffe, et durée pendant laquelle elles allument
/// une flèche (m, pas).
const GRASS_FLAME: f32 = 0.9;
const GRASS_BURN: u64 = 150;
/// Vitesse du feu dans l'herbe (m par pas), et part que le vent (m/s²) lui
/// ajoute ou lui enlève.
const SPREAD: f32 = 3.5 / 60.0;
const WIND_HELP: f32 = 0.15;
/// Une flèche en feu allume l'herbe autour d'elle (m).
const SPARK: f32 = 0.9;
/// Le feu passe de l'herbe à un arbre, et d'un arbre à l'herbe, à cette
/// distance du tronc (m), après ce délai (pas).
const TREE_REACH: f32 = 1.6;
const TREE_DELAY: u64 = 40;
/// Temps que met le feuillage d'un arbre à brûler (pas).
const TREE_BURN: u64 = 110;
/// Temps que met le toit de la maison à brûler (pas).
const ROOF_BURN: u64 = 210;
/// Un lapin fuit une touffe qui prend feu à cette distance (m).
const HEAT: f32 = 2.5;

/// Ce qui brûle ou a brûlé pendant la manche. Rien n'est jamais retiré, et
/// l'herbe ne repousse pas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fire {
    /// Pieds des torches.
    pub torches: Vec<Vec2>,
    /// Touffes (voir [`World::tuft`]) et pas où chacune prend feu, parfois
    /// dans le futur : le feu avance.
    pub grass: Vec<(i32, u64)>,
    /// Feuillages et toits (indice du rang du bas dans `World::obstacles`) et
    /// pas où ils prennent feu.
    pub trees: Vec<(usize, u64)>,
    /// Les premières touffes de la liste, éteintes depuis un tour précédent.
    cold: usize,
}

/// Temps que met un obstacle à disparaître dans les flammes (pas), s'il
/// brûle.
fn burn_time(look: ObstacleLook) -> Option<u64> {
    match look {
        ObstacleLook::Foliage => Some(TREE_BURN),
        ObstacleLook::Thatch => Some(ROOF_BURN),
        _ => None,
    }
}

/// Petit hasard fixe, de 0 à 1.
pub fn hash(i: i32, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65536.0
}

impl World {
    /// Abscisse de la touffe d'herbe numéro `i`, s'il y en a une : elles
    /// poussent par groupes, avec des trous entre eux qui arrêtent le feu.
    pub fn tuft(&self, i: i32) -> Option<f32> {
        if self.map != MapKind::Hills {
            return None;
        }
        let clump = libm::sinf(i as f32 * 0.42 + hash(self.seed as i32, 41) * 9.0);
        let x = (i as f32 + hash(i, 42) * 0.7) * TUFT_STEP;
        let stony = self.rock_zones.iter().any(|&(a, b)| x > a && x < b);
        let wet = self.pond.is_some_and(|p| p.near(x, 0.2));
        (clump >= -0.1 && !stony && !wet).then_some(x)
    }

    /// Plante une torche devant chaque archer, ou aucune. Elles ont leur
    /// propre graine : le reste de la carte ne change pas.
    pub(crate) fn place_torches(&mut self, seed: u64) {
        let mut rng = Rng::new(seed ^ 0x70C4_F1A3_3E5D_0B67);
        if self.target.is_none() && rng.next_f32() >= TORCH_CHANCE {
            return;
        }
        for k in 0..self.archers.len() {
            let from = self.archers[k].pos.x;
            let toward = match self.archers[k].side {
                Side::Left => 1.0,
                Side::Right => -1.0,
            };
            for _ in 0..20 {
                let x = from + toward * rng.range(TORCH_DISTANCE.0, TORCH_DISTANCE.1);
                if self.torch_fits(x) {
                    let foot = Vec2::new(x, self.terrain.height_at(x));
                    self.fire.torches.push(foot);
                    break;
                }
            }
        }
    }

    fn torch_fits(&self, x: f32) -> bool {
        let far = |p: Vec2, gap: f32| (p.x - x).abs() > gap;
        !self.pond.is_some_and(|p| p.near(x, 1.0))
            && self
                .obstacles
                .iter()
                .all(|o| x < o.aabb.min.x - 1.0 || x > o.aabb.max.x + 1.0)
            && self.archers.iter().all(|a| far(a.pos, 3.0))
            && self.target.iter().all(|t| far(t.pos, 3.0))
            && self.fire.torches.iter().all(|&t| far(t, 3.0))
            && self.burrows.iter().all(|&b| far(b, 2.0))
    }

    /// Une flèche dont la pointe va de `p0` à `p1` traverse-t-elle une flamme ?
    pub(crate) fn crosses_flame(&self, p0: Vec2, p1: Vec2) -> bool {
        let torch = |foot: &Vec2| {
            let c = *foot + Vec2::new(0.0, TORCH_FLAME);
            segment_distance(p0, p1, c, c) < FLAME_RADIUS
        };
        let tuft = |&(i, since): &(i32, u64)| {
            (since..since + GRASS_BURN).contains(&self.tick)
                && self.tuft(i).is_some_and(|x| {
                    let foot = Vec2::new(x, self.terrain.height_at(x));
                    let top = foot + Vec2::new(0.0, GRASS_FLAME);
                    segment_distance(p0, p1, foot, top) < 0.3
                })
        };
        self.fire.torches.iter().any(torch) || self.fire.grass[self.fire.cold..].iter().any(tuft)
    }

    /// Le feu à la fin d'un pas : les flèches allumées et les explosions
    /// mettent le feu là où elles touchent, puis les feuillages brûlés
    /// disparaissent.
    pub(crate) fn step_fire(&mut self, events: &[Event]) {
        for event in events {
            match *event {
                Event::HitGround { arrow, at }
                | Event::HitObstacle { arrow, at }
                | Event::HitArrow { arrow, at, .. }
                | Event::Knock { arrow, at }
                | Event::Bounce { arrow, at }
                    if self.arrows[arrow].lit =>
                {
                    self.ignite(at, SPARK)
                }
                Event::Explosion { at, .. } => self.ignite(at, FIRE_RADIUS),
                _ => {}
            }
        }
        for n in self.fire.cold..self.fire.grass.len() {
            let (i, since) = self.fire.grass[n];
            if since == self.tick {
                if let Some(x) = self.tuft(i) {
                    self.scare(Vec2::new(x, self.terrain.height_at(x)), HEAT);
                }
            }
        }
        for n in 0..self.fire.trees.len() {
            let (k, since) = self.fire.trees[n];
            let look = self.obstacles[k].look;
            let end = burn_time(look).map(|t| since + t);
            if end.is_some_and(|end| self.tick >= end) {
                self.bare(k);
                // Tous les rangs du toit ou du feuillage ensemble.
                let mut next = k + 1;
                while (self.obstacles.get(next)).is_some_and(|o| o.look == look) {
                    self.bare(next);
                    next += 1;
                }
            }
        }
    }

    /// Un feuillage ou un toit brûle-t-il encore ? Le tour attend qu'il ait
    /// disparu.
    pub(crate) fn still_burning(&self) -> bool {
        (self.fire.trees.iter()).any(|&(k, _)| burn_time(self.obstacles[k].look).is_some())
    }

    /// Fin du tour : l'herbe s'éteint.
    pub(crate) fn settle_fire(&mut self) {
        self.fire.cold = self.fire.grass.len();
    }

    /// Met le feu à ce qui se trouve à moins de `radius` de `at`.
    fn ignite(&mut self, at: Vec2, radius: f32) {
        let first = libm::floorf((at.x - radius) / TUFT_STEP) as i32 - 1;
        let last = libm::ceilf((at.x + radius) / TUFT_STEP) as i32;
        for i in first..=last {
            let near = |x: f32| {
                (x - at.x).abs() < radius && at.y - self.terrain.height_at(x) < radius.max(1.0)
            };
            if self.tuft(i).is_some_and(near) {
                self.burn_grass(i, self.tick);
            }
        }
        for k in 0..self.obstacles.len() {
            let o = &self.obstacles[k];
            let wood = matches!(
                o.look,
                ObstacleLook::Trunk
                    | ObstacleLook::Foliage
                    | ObstacleLook::House
                    | ObstacleLook::Thatch
            );
            if wood && o.aabb.distance(at) < radius.min(FIRE_RADIUS) * 0.5 {
                self.burn_wood(k, self.tick);
            }
        }
    }

    /// La touffe `start` prend feu au pas `since`, et le feu gagne ses
    /// voisines jusqu'au prochain trou, plus vite dans le sens du vent.
    fn burn_grass(&mut self, start: i32, since: u64) {
        if !self.catch(start, since) {
            return;
        }
        for toward in [-1, 1] {
            let speed = SPREAD * (1.0 + WIND_HELP * self.wind * toward as f32).clamp(0.5, 1.6);
            let (mut i, mut at) = (start, since);
            while let (Some(x), Some(next)) = (self.tuft(i), self.tuft(i + toward)) {
                i += toward;
                at += libm::roundf((next - x).abs() / speed) as u64;
                if !self.catch(i, at) {
                    break;
                }
            }
        }
    }

    /// La touffe `i` prend feu au pas `since`, avec l'arbre à côté. Faux si
    /// elle brûlait déjà avant.
    fn catch(&mut self, i: i32, since: u64) -> bool {
        let Some(x) = self.tuft(i) else {
            return false;
        };
        match self.fire.grass.iter_mut().find(|(j, _)| *j == i) {
            Some((_, was)) if *was <= since => return false,
            Some((_, was)) => *was = since,
            None => self.fire.grass.push((i, since)),
        }
        for k in 0..self.obstacles.len() {
            let o = self.obstacles[k];
            let foot = matches!(o.look, ObstacleLook::Trunk | ObstacleLook::House);
            if foot && (o.aabb.center().x - x).abs() < self.reach(k) {
                self.burn_wood(k, since + TREE_DELAY);
            }
        }
        true
    }

    /// L'arbre ou la maison dont l'obstacle `k` fait partie prend feu au pas
    /// `since`.
    fn burn_wood(&mut self, k: usize, since: u64) {
        let look = |k: usize| self.obstacles.get(k).map(|o| o.look);
        // Un tronc est toujours suivi des rangs de son feuillage, et les murs
        // de la maison, de ceux de son toit. Le feu est noté sur celui du bas.
        let mut top = match look(k) {
            Some(ObstacleLook::Trunk | ObstacleLook::House) => k + 1,
            _ => k,
        };
        let burns = look(top).is_some_and(|l| burn_time(l).is_some());
        while burns && top > 0 && look(top - 1) == look(top) {
            top -= 1;
        }
        if !burns || self.fire.trees.iter().any(|&(j, _)| j == top) {
            return;
        }
        self.fire.trees.push((top, since));
        let reach = self.reach(top.saturating_sub(1));
        let x = self.obstacles[top.saturating_sub(1)].aabb.center().x;
        let near = libm::floorf(x / TUFT_STEP) as i32;
        for i in near - 3..=near + 3 {
            if self.tuft(i).is_some_and(|t| (t - x).abs() < reach) {
                self.burn_grass(i, since + TREE_DELAY);
            }
        }
    }

    /// Distance au milieu de l'obstacle `k` (tronc ou murs) à laquelle le feu
    /// passe entre lui et l'herbe.
    fn reach(&self, k: usize) -> f32 {
        let o = self.obstacles[k].aabb;
        TREE_REACH + (o.max.x - o.min.x) / 2.0 - 0.25
    }

    /// Le feuillage ou le rang de chaume `k` a fini de brûler : ce qui tenait
    /// dedans tombe.
    fn bare(&mut self, k: usize) {
        self.obstacles[k].look = match self.obstacles[k].look {
            ObstacleLook::Thatch => ObstacleLook::BurntThatch,
            _ => ObstacleLook::BurntFoliage,
        };
        let was = self.obstacles[k].aabb;
        let held = |a: &Arrow| {
            a.state == ArrowState::Stuck
                && a.in_archer.is_none()
                && a.in_animal.is_none()
                && was.distance(a.pos) < 0.05
        };
        for a in self.arrows.iter_mut().filter(|a| held(a)) {
            if a.kind == ArrowKind::Explosive {
                // Elle a déjà explosé.
                a.kind = ArrowKind::Normal;
            }
            a.vel = Vec2::ZERO;
            a.spin = if a.angle.abs() < 1.57 { -1.5 } else { 1.5 };
            a.state = ArrowState::Falling;
            a.armed = true;
        }
        for a in &mut self.animals {
            if a.state == AnimalState::Down && was.distance(a.pos) < 0.4 {
                a.state = AnimalState::Falling;
            }
        }
    }
}

impl Config {
    /// La carte a-t-elle des torches ?
    pub(crate) fn has_torches(&self) -> bool {
        self.torches && self.map == MapKind::Hills
    }
}
