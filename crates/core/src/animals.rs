//! Les animaux d'une carte : sur Collines, lapins au sol, avec leurs terriers,
//! et oiseaux en l'air ou posés sur un arbre ou un toit ; sur Montagne,
//! marmottes qui plongent dans la neige ; dans la Grotte, chauves-souris qui
//! dorment au plafond ; sur Planètes, moutons qui font le tour de la leur ; dans
//! le Cube, souris mécaniques ; sur Boucle, un banc de poissons
//! volants ; sur Îles flottantes, des mouettes.
//!
//! Touchés, ils meurent et arrêtent la flèche : elle reste plantée dedans et
//! ils tombent ensemble. Ils font donc partie de la simulation, au bit près
//! comme le reste. Ils ne bougent que pendant qu'elle tourne : entre deux
//! tours, c'est le client qui les anime.

use crate::geom::{segment_aabb_hit, segment_circle, Aabb};
use crate::world::ObstacleLook;
use crate::{Body, Climate, Config, Event, Gravity, Rng, Shape, Vec2, World, FIRE_RADIUS};
use core::f32::consts::TAU;

/// Hauteur du centre d'un lapin au-dessus du sol (m).
pub const RABBIT_BODY: f32 = 0.42;
const RABBIT_RADIUS: f32 = 0.5;
const BIRD_RADIUS: f32 = 0.42;
/// Hauteur d'un animal mort au-dessus du sol (m).
const LYING: f32 = 0.28;

/// Marmottes d'une manche, et écart entre deux marmottes ou avec un archer (m).
const MARMOTS: usize = 3;
const MARMOT_GAP: f32 = 5.0;
/// Temps qu'il leur faut pour plonger (pas).
const DIVE: u32 = 8;

/// Chauves-souris d'une manche, et écart entre deux au départ (m).
const BATS: usize = 3;
const BAT_GAP: f32 = 9.0;
/// Distance entre le plafond et le corps d'une chauve-souris qui dort (m).
const HANGING: f32 = 0.62;
/// Une flèche qui passe plus près que ça la réveille (m).
const BAT_NEAR_MISS: f32 = 4.0;

/// Hauteur du centre d'un mouton au-dessus du sol (m). Il reste bas : une
/// flèche en orbite passe au-dessus.
pub const SHEEP_BODY: f32 = 0.5;
const SHEEP_RADIUS: f32 = 0.55;
/// Moutons d'une manche, et écarts au départ avec un autre et avec un archer (m).
const SHEEP: usize = 3;
const SHEEP_GAP: f32 = 2.5;
const SHEEP_ARCHER_GAP: f32 = 4.0;
/// Un mouton ou une souris fait demi-tour à cette distance d'un autre ou
/// d'un archer (m).
const SHEEP_ROOM: f32 = 2.2;

/// Hauteur du centre d'une souris mécanique au-dessus du sol (m).
pub const MOUSE_BODY: f32 = 0.45;
const MOUSE_RADIUS: f32 = 0.5;
/// Souris d'une manche, et écarts au départ avec une autre et avec un archer (m).
const MICE: usize = 3;
const MOUSE_GAP: f32 = 6.0;
const MOUSE_ARCHER_GAP: f32 = 5.0;
/// Une souris fait demi-tour à cette distance d'un mur (m).
const MOUSE_WALL_GAP: f32 = 1.5;

/// Façon d'aller et venir d'un animal qui marche.
struct Gait {
    /// Vitesse quand il se promène, puis quand il fuit (m/s).
    stroll: f32,
    bolt: f32,
    /// Temps passé arrêté, à marcher, puis à fuir (pas).
    rest: (f32, f32),
    walk: (f32, f32),
    flee: u32,
}

const SHEEP_GAIT: Gait = Gait {
    stroll: 0.8,
    bolt: 2.6,
    rest: (90.0, 240.0),
    walk: (120.0, 260.0),
    flee: 140,
};
const MOUSE_GAIT: Gait = Gait {
    stroll: 2.4,
    bolt: 6.0,
    rest: (50.0, 130.0),
    walk: (90.0, 240.0),
    flee: 90,
};

/// Poissons volants du banc, et écart entre deux au départ (m).
const FISH: usize = 5;
const FISH_GAP: f32 = 1.7;
const FISH_RADIUS: f32 = 0.42;
/// Vitesse du banc, et la plus grande d'un poisson qui fuit (m/s).
const FISH_CRUISE: f32 = 2.1;
const FISH_DART: f32 = 6.0;
/// Une flèche qui passe plus près que ça éparpille le banc (m).
const FISH_NEAR_MISS: f32 = 3.0;
/// Fuite d'un poisson effrayé (pas), et sa poussée (m/s²).
const FISH_FLEE: u32 = 48;
const FISH_BURST: f32 = 14.0;
/// Écarts gardés avec un îlot et avec un archer (m).
const FISH_SHORE: f32 = 2.4;
const FISH_ARCHER_GAP: f32 = 4.0;
/// Un poisson touché ne refait le tour par le haut qu'une fois.
const FISH_FALLS: u32 = 1;

/// Demi-largeur et demi-hauteur du huit que vole un oiseau (m).
const ROUND: Vec2 = Vec2::new(3.2, 0.7);
/// Durée d'un tour de ce huit (pas).
const LAP: u32 = 270;
/// Hauteur d'un oiseau au-dessus du sol (m) : au-dessus des arbres, là où
/// passent les tirs en cloche.
const BIRD_HEIGHT: (f32, f32) = (8.0, 15.0);

/// La même chose pour une mouette, qui plane en grands ronds.
const GLIDING: Vec2 = Vec2::new(6.5, 1.6);
const GULL_LAP: u32 = 540;
/// Mouettes d'une manche, et hauteur au-dessus de l'archer le plus haut (m).
const GULLS: usize = 3;
const GULL_HEIGHT: (f32, f32) = (-6.0, 7.0);
/// Écart entre sa ronde et une île, puis un archer (m).
const GULL_SHORE: f32 = 1.2;
const GULL_ARCHER_GAP: f32 = 5.0;

/// Hauteur d'un oiseau posé au-dessus de sa branche ou du faîte du toit (m).
const PERCHED: f32 = 0.33;
/// Chance de commencer la manche posé, s'il y a où se poser.
const PERCH_CHANCE: f32 = 0.6;
/// Un oiseau ne va pas se poser plus loin que ça de sa ronde (m).
const PERCH_RANGE: f32 = 24.0;
/// Vitesse moyenne pour s'envoler ou se poser (m par pas), et durée la plus
/// courte (pas).
const GLIDE: f32 = 0.11;
const SHORTEST_GLIDE: f32 = 70.0;
/// Temps passé posé, puis en l'air avant de se reposer (pas).
const PERCH_TIME: (f32, f32) = (300.0, 900.0);
const AIR_TIME: (f32, f32) = (200.0, 600.0);
/// Une flèche qui passe plus près que ça fait s'envoler un oiseau posé (m).
const NEAR_MISS: f32 = 1.8;
/// Ce qui porte une chauve-souris posée : aucun obstacle.
const NOWHERE: usize = usize::MAX;

/// Un terrier est creusé à cette distance d'un lapin (m).
const BURROW_DISTANCE: (f32, f32) = (2.5, 6.0);
/// Un lapin effrayé court vers un terrier libre jusqu'à cette distance (m).
const BURROW_RANGE: f32 = 8.0;
/// Il y entre quand il se pose à moins de ça de l'entrée (m).
const DOORSTEP: f32 = 0.35;
/// Écarts d'un terrier avec un archer et avec un autre terrier (m).
const BURROW_ARCHER_GAP: f32 = 4.0;
const BURROW_GAP: f32 = 5.0;
/// Temps passé caché (pas de simulation : un tour ou deux).
const HIDE_TIME: (f32, f32) = (200.0, 380.0);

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
    /// Debout devant son trou, elle n'en bouge pas.
    Marmot,
    /// Elle dort accrochée au plafond, et vole comme un oiseau.
    Bat,
    /// Il fait le tour de sa planète en broutant, la tête en bas s'il le faut.
    Sheep,
    /// Elle file sur le parquet et se retourne aux murs.
    Mouse,
    /// Il traverse la carte en banc et revient par l'autre bord.
    Fish,
    /// Elle plane entre les îles, sans jamais se poser.
    Gull,
}

impl AnimalKind {
    /// Vole-t-il en rond ?
    pub fn flies(self) -> bool {
        matches!(self, AnimalKind::Bird | AnimalKind::Bat | AnimalKind::Gull)
    }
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
    /// Centre du corps. Pour un oiseau vivant, c'est le milieu de sa ronde,
    /// même s'il est posé : voir [`Animal::center`].
    pub pos: Vec2,
    pub vel: Vec2,
    /// Vers sa tête : elle tourne avec un mouton autour de sa planète.
    pub up: Vec2,
    /// Où en est l'oiseau dans sa ronde au pas 0 (pas).
    phase: u32,
    /// Côté où regarde le lapin, ou l'oiseau posé (-1 ou 1).
    pub facing: f32,
    /// Pas avant le prochain bond du lapin, ou avant que l'oiseau ne se pose
    /// ou ne s'envole.
    rest: u32,
    /// Bonds de fuite qui restent au lapin, ou pas de fuite au mouton, à la souris et au poisson.
    pub fear: u32,
    /// Pas que le lapin passera encore dans son terrier, ou la marmotte sous
    /// la neige, où rien ne les touche.
    hidden: u32,
    /// Là où l'oiseau est posé, va se poser, ou d'où il s'est envolé.
    perch: Option<Perch>,
}

/// Le trajet d'un oiseau entre une branche et sa ronde.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Perch {
    /// Feuillage ou rang du bas du toit, dans `World::obstacles`.
    on: usize,
    at: Vec2,
    /// Va-t-il s'y poser (ou y est-il), ou l'a-t-il quittée ?
    landing: bool,
    /// Pas où il est parti, et durée du trajet (pas).
    since: i64,
    glide: u32,
}

impl Perch {
    /// Part du trajet faite au pas `tick`, de 0 à 1.
    fn progress(&self, tick: u64, part: f32) -> f32 {
        (((tick as i64 - self.since) as f32 + part) / self.glide as f32).clamp(0.0, 1.0)
    }

    /// De 0 (posé) à 1 (dans sa ronde).
    fn aloft(&self, tick: u64, part: f32) -> f32 {
        let u = self.progress(tick, part);
        let u = if self.landing { 1.0 - u } else { u };
        u * u * (3.0 - 2.0 * u)
    }

    /// Repart dans l'autre sens au pas `tick`, d'où il en est.
    fn turn_back(&mut self, tick: u64) {
        let left = (1.0 - self.progress(tick, 0.0)) * self.glide as f32;
        self.landing = !self.landing;
        self.since = tick as i64 - libm::roundf(left) as i64;
    }
}

impl Animal {
    fn new(kind: AnimalKind, pos: Vec2) -> Self {
        Self {
            kind,
            state: AnimalState::Alive,
            pos,
            vel: Vec2::ZERO,
            up: Vec2::new(0.0, 1.0),
            phase: 0,
            facing: 1.0,
            rest: 0,
            fear: 0,
            hidden: 0,
            perch: None,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.state == AnimalState::Alive
    }

    /// Est-il dans un terrier ? Rien ne peut l'y toucher.
    pub fn is_hidden(&self) -> bool {
        self.hidden > 0
    }

    /// Là où cet oiseau vivant est posé ou va se poser.
    pub fn perched_at(&self) -> Option<Vec2> {
        let perch = self.perch.filter(|p| p.landing && self.is_alive())?;
        Some(perch.at)
    }

    /// La branche où cet oiseau se pose, ou celle qu'il vient de quitter.
    pub fn branch(&self) -> Option<Vec2> {
        self.perch.filter(|_| self.is_alive()).map(|p| p.at)
    }

    /// Centre du corps au pas `tick` (plus une fraction `part` de pas,
    /// pour l'affichage).
    pub fn center(&self, tick: u64, part: f32) -> Vec2 {
        if !self.kind.flies() || !self.is_alive() {
            return self.pos;
        }
        let aloft = self.perch.map_or(1.0, |p| p.aloft(tick, part));
        if let Some(p) = self.perch.filter(|_| aloft == 0.0) {
            return p.at;
        }
        let a = self.turn(tick, part);
        let (size, _) = self.round();
        let round = self.pos + Vec2::new(size.x * libm::cosf(a), size.y * libm::sinf(2.0 * a));
        match self.perch {
            Some(p) if aloft < 1.0 => p.at.lerp(round, aloft),
            _ => round,
        }
    }

    /// Vitesse d'un oiseau vivant au pas `tick` (m par pas).
    pub fn heading(&self, tick: u64, part: f32) -> Vec2 {
        self.center(tick, part + 1.0) - self.center(tick, part)
    }

    /// Angle de l'oiseau dans sa ronde.
    fn turn(&self, tick: u64, part: f32) -> f32 {
        let (_, lap) = self.round();
        let step = (tick + u64::from(self.phase)) % u64::from(lap);
        (step as f32 + part) * (TAU / lap as f32)
    }

    /// Demi-taille du huit que vole l'oiseau (m), et durée d'un tour (pas).
    fn round(&self) -> (Vec2, u32) {
        if self.kind == AnimalKind::Gull {
            (GLIDING, GULL_LAP)
        } else {
            (ROUND, LAP)
        }
    }

    fn radius(&self) -> f32 {
        match self.kind {
            AnimalKind::Rabbit | AnimalKind::Marmot => RABBIT_RADIUS,
            AnimalKind::Bird | AnimalKind::Bat | AnimalKind::Gull => BIRD_RADIUS,
            AnimalKind::Sheep => SHEEP_RADIUS,
            AnimalKind::Mouse => MOUSE_RADIUS,
            AnimalKind::Fish => FISH_RADIUS,
        }
    }
}

/// Écart de hauteur du poisson `i` avec le milieu du banc (m).
fn fish_row(i: usize) -> f32 {
    (i % 3) as f32 * 1.3 - 1.3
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
        self.dig_burrows(cfg);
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
            bird.rest = rng.range(AIR_TIME.0, AIR_TIME.1) as u32;
            if rng.next_f32() < PERCH_CHANCE {
                if let Some(mut perch) = self.pick_perch(&bird, &mut rng) {
                    perch.since -= i64::from(perch.glide);
                    bird.perch = Some(perch);
                    bird.facing = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                    bird.rest = rng.range(PERCH_TIME.0, PERCH_TIME.1) as u32;
                }
            }
            self.animals.push(bird);
        }
    }

    /// Pose les marmottes, là où la pente est douce, hors de la glace.
    pub(crate) fn place_marmots(&mut self, cfg: &Config) {
        let mut rng = Rng::new(self.seed ^ 0x3A2B_0770_5E1F_C4D9);
        for _ in 0..MARMOTS {
            for _ in 0..40 {
                let x = rng.range(EDGE_GAP, cfg.map_width - EDGE_GAP);
                let ground = |x: f32| self.terrain.height_at(x);
                let flat = (ground(x + 1.0) - ground(x - 1.0)).abs() < 0.9;
                let far = |p: Vec2| (p.x - x).abs() > MARMOT_GAP;
                if flat
                    && self.rabbit_fits(x, cfg)
                    && !self.on_ice(x)
                    && !self.on_rock(x)
                    && self.animals.iter().all(|a| far(a.pos))
                    && self.archers.iter().all(|a| far(a.pos))
                {
                    let at = Vec2::new(x, ground(x) + RABBIT_BODY);
                    let mut marmot = Animal::new(AnimalKind::Marmot, at);
                    marmot.facing = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                    self.animals.push(marmot);
                    break;
                }
            }
        }
    }

    /// Accroche les chauves-souris au plafond, loin les unes des autres.
    pub(crate) fn place_bats(&mut self, cfg: &Config) {
        let mut rng = Rng::new(self.seed ^ 0x5BA7_0CA7_E1D3_2F96);
        for _ in 0..BATS {
            for _ in 0..40 {
                let x = rng.range(EDGE_GAP, cfg.map_width - EDGE_GAP);
                let round = self.under_ceiling(x);
                let mut bat = Animal::new(AnimalKind::Bat, Vec2::new(x, round));
                bat.phase = (rng.next_u64() % u64::from(LAP)) as u32;
                bat.facing = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                let Some(mut perch) = self.pick_perch(&bat, &mut rng) else {
                    continue;
                };
                let apart = |a: &Animal| {
                    let other = a.perched_at().unwrap_or(a.pos);
                    (other.x - perch.at.x).abs() > BAT_GAP
                };
                if self.animals.iter().all(apart) {
                    perch.since -= i64::from(perch.glide);
                    bat.perch = Some(perch);
                    self.animals.push(bat);
                    break;
                }
            }
        }
    }

    /// Pose les moutons : deux sur la prairie, un ailleurs que dans le désert.
    pub(crate) fn place_sheep(&mut self) {
        let mut rng = Rng::new(self.seed ^ 0x5EE9_0B1E_A7D3_4C68);
        let (mut meadows, mut others) = (Vec::new(), Vec::new());
        for (i, climate) in self.climates.iter().enumerate() {
            match climate {
                Climate::Meadow => meadows.push(i),
                Climate::Ice | Climate::Moon => others.push(i),
                Climate::Desert => {}
            }
        }
        for n in 0..SHEEP {
            let homes = if n == 1 { &others } else { &meadows };
            if homes.is_empty() {
                continue;
            }
            let home = homes[(rng.next_u64() % homes.len() as u64) as usize];
            let Shape::Disc { center, radius } = self.bodies[home].shape else {
                continue;
            };
            for _ in 0..40 {
                let up = Vec2::from_angle(rng.range(0.0, TAU));
                let pos = center + up * (radius + SHEEP_BODY);
                let far = |p: Vec2, gap: f32| (p - pos).length() > gap;
                if self.animals.iter().all(|a| far(a.pos, SHEEP_GAP))
                    && (self.archers.iter()).all(|a| far(a.pos, SHEEP_ARCHER_GAP))
                {
                    let mut sheep = Animal::new(AnimalKind::Sheep, pos);
                    sheep.up = up;
                    sheep.facing = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                    sheep.rest = rng.range(0.0, SHEEP_GAIT.rest.1) as u32;
                    self.animals.push(sheep);
                    break;
                }
            }
        }
    }

    /// Pose les souris mécaniques sur le parquet, entre les archers.
    pub(crate) fn place_mice(&mut self) {
        let mut rng = Rng::new(self.seed ^ 0x300C_E5A1_7B42_D06F);
        let (lo, hi) = self.middle(MOUSE_ARCHER_GAP);
        for _ in 0..MICE {
            for _ in 0..40 {
                let x = rng.range(lo, hi);
                let far = |p: Vec2, gap: f32| (p.x - x).abs() > gap;
                if self.animals.iter().all(|a| far(a.pos, MOUSE_GAP))
                    && (self.archers.iter()).all(|a| far(a.pos, MOUSE_ARCHER_GAP))
                    && !self.toy_at(x, MOUSE_WALL_GAP, 1.0)
                {
                    let at = Vec2::new(x, self.terrain.height_at(x) + MOUSE_BODY);
                    let mut mouse = Animal::new(AnimalKind::Mouse, at);
                    mouse.facing = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                    mouse.rest = rng.range(0.0, MOUSE_GAIT.rest.1) as u32;
                    self.animals.push(mouse);
                    break;
                }
            }
        }
    }

    /// Lâche les mouettes entre les archers, là où leur ronde ne touche ni une
    /// île ni un archer.
    pub(crate) fn place_gulls(&mut self) {
        let mut rng = Rng::new(self.seed ^ 0x6011_A5EA_2B7D_90C3);
        let top = self.archers.iter().map(|a| a.pos.y).fold(0.0, f32::max);
        let (lo, hi) = self.middle(GLIDING.x);
        for _ in 0..GULLS {
            for _ in 0..60 {
                let at = Vec2::new(
                    rng.range(lo, hi),
                    top + rng.range(GULL_HEIGHT.0, GULL_HEIGHT.1),
                );
                let mut gull = Animal::new(AnimalKind::Gull, at);
                gull.phase = (rng.next_u64() % u64::from(GULL_LAP)) as u32;
                let clear = (0..u64::from(GULL_LAP)).step_by(15).all(|tick| {
                    let p = gull.center(tick, 0.0);
                    let shore = |o: &Body| (o.surface(p).0 - p).length();
                    (self.bodies.iter()).all(|o| !o.contains(p) && shore(o) > GULL_SHORE)
                        && (self.archers.iter()).all(|a| (a.pos - p).length() > GULL_ARCHER_GAP)
                });
                let apart = |a: &Animal| {
                    let d = a.pos - at;
                    d.x.abs() > GLIDING.x || d.y.abs() > 2.0 * GLIDING.y
                };
                if clear && self.animals.iter().all(apart) {
                    self.animals.push(gull);
                    break;
                }
            }
        }
    }

    /// Hauteur où nage le banc, au milieu de la carte.
    fn fish_lane(&self, b: &Aabb) -> f32 {
        let u = Rng::new(self.seed ^ 0xF154_5C40_01A2_93BE).range(0.35, 0.6);
        b.min.y + (b.max.y - b.min.y) * u
    }

    /// Lâche le banc de poissons volants, loin des îlots et des archers.
    pub(crate) fn place_fish(&mut self) {
        let Some(b) = self.wrap else {
            return;
        };
        let mut rng = Rng::new(self.seed ^ 0x0F15_4B0C_6E27_D8A5);
        let lane = self.fish_lane(&b);
        let side = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        for _ in 0..60 {
            let head = rng.range(b.min.x, b.max.x);
            let school: Vec<Vec2> = (0..FISH)
                .map(|i| {
                    let back = i as f32 * FISH_GAP * side;
                    b.wrap(Vec2::new(head - back, lane + fish_row(i)))
                })
                .collect();
            let free = |p: &Vec2| {
                (self.bodies.iter())
                    .all(|o| !o.contains(*p) && (o.surface(*p).0 - *p).length() > 1.5)
                    && (self.archers.iter()).all(|a| (a.pos - *p).length() > FISH_ARCHER_GAP + 2.0)
            };
            if school.iter().all(free) {
                for at in school {
                    let mut fish = Animal::new(AnimalKind::Fish, at);
                    fish.facing = side;
                    fish.vel = Vec2::new(side * FISH_CRUISE, 0.0);
                    self.animals.push(fish);
                }
                return;
            }
        }
    }

    /// Un poisson suit le banc, contourne les îlots et les archers, et file
    /// loin d'une flèche qui passe près de lui.
    fn step_fish(&mut self, k: usize, cfg: &Config) {
        let Some(b) = self.wrap else {
            return;
        };
        let mut a = self.animals[k];
        let dt = cfg.dt;
        let row = k % FISH;
        let wave = libm::sinf(self.tick as f32 * dt * 0.5 + row as f32 * 0.35) * 2.5;
        let goal = self.fish_lane(&b) + fish_row(row) + wave;
        let climb = ((goal - a.pos.y) * 0.9).clamp(-3.0, 3.0);
        // Un banc qui se retourne garde son sens de départ.
        a.vel.x += (a.facing * FISH_CRUISE - a.vel.x) * 1.2 * dt;
        a.vel.y += (climb - a.vel.y) * 1.6 * dt;
        for arrow in self.arrows.iter().filter(|w| w.is_moving()) {
            let away = b.shortest(a.pos - arrow.pos);
            if away.length() < FISH_NEAR_MISS {
                a.fear = FISH_FLEE;
                a.vel += away.normalized() * (FISH_BURST * dt);
            }
        }
        a.fear = a.fear.saturating_sub(1);
        // Il passe au-dessus ou au-dessous de ce qu'il a devant lui.
        let mut avoid = |away: Vec2, gap: f32| {
            let d = away.length();
            if d < gap {
                let up = if away.y >= 0.0 { 1.0 } else { -1.0 };
                let push = away.normalized() + Vec2::new(0.0, up);
                a.vel += push * ((1.0 - d / gap) * 22.0 * dt);
            }
        };
        for body in &self.bodies {
            let (near, _) = body.surface(a.pos);
            avoid(a.pos - near, FISH_SHORE);
        }
        for archer in self.archers.iter().filter(|w| w.is_alive()) {
            avoid(a.pos - archer.pos - archer.up, FISH_ARCHER_GAP);
        }
        let speed = a.vel.length();
        if speed > FISH_DART {
            a.vel = a.vel * (FISH_DART / speed);
        }
        let mut to = a.pos + a.vel * dt;
        // Jamais dans un îlot.
        for body in &self.bodies {
            let (near, out) = body.surface(to);
            if body.contains(to) || (to - near).length() < FISH_RADIUS {
                to = near + out * FISH_RADIUS;
            }
        }
        a.pos = b.wrap(to);
        self.animals[k] = a;
    }

    /// Un mouton ou une souris s'arrête, repart, ou s'enfuit, le long du sol
    /// ou de sa planète.
    fn step_walker(&mut self, k: usize, gait: &Gait, cfg: &Config) {
        let mut a = self.animals[k];
        let walking = a.vel != Vec2::ZERO;
        let mut speed = if walking { gait.stroll } else { 0.0 };
        if a.fear > 0 {
            a.fear -= 1;
            speed = gait.bolt;
        } else if a.rest > 0 {
            a.rest -= 1;
        } else {
            let mut rng = Rng::new(self.seed ^ self.salt(k));
            let time = if walking { gait.rest } else { gait.walk };
            a.rest = rng.range(time.0, time.1) as u32;
            if !walking && rng.next_f32() < 0.35 {
                a.facing = -a.facing;
            }
            speed = gait.stroll - speed;
        }
        let right = Vec2::new(a.up.y, -a.up.x);
        let blocked = |side: f32| {
            let ahead = |p: Vec2| {
                let d = p - a.pos;
                d.length() < SHEEP_ROOM && d.dot(right) * side > 0.0
            };
            let archer = (self.archers.iter()).any(|b| b.is_alive() && ahead(b.pos));
            let next = a.pos.x + side * MOUSE_WALL_GAP;
            let wall = a.kind == AnimalKind::Mouse && (next < 0.0 || next > cfg.map_width);
            let others = self.animals.iter().enumerate();
            let toy = (self.toys.iter()).any(|t| {
                let room = t.reach() + MOUSE_WALL_GAP;
                (t.pos.x - a.pos.x) * side > 0.0
                    && (t.pos.x - a.pos.x).abs() < room
                    && t.pos.y - t.reach() < a.pos.y + MOUSE_BODY
            });
            archer || wall || toy || others.into_iter().any(|(j, b)| j != k && ahead(b.pos))
        };
        if speed > 0.0 && blocked(a.facing) {
            if blocked(-a.facing) {
                speed = 0.0;
            } else {
                a.facing = -a.facing;
            }
        }
        let dir = right * a.facing;
        a.vel = dir * speed;
        if speed > 0.0 {
            // La planète sous ses pieds est la plus proche.
            if let Some((center, radius)) = self.nearest_ground(a.pos) {
                a.up = (a.up + dir * (speed * cfg.dt / radius)).normalized();
                a.pos = center + a.up * (radius + SHEEP_BODY);
            } else {
                a.pos.x += dir.x * speed * cfg.dt;
                a.pos.y = self.terrain.height_at(a.pos.x) + MOUSE_BODY;
            }
        }
        self.animals[k] = a;
    }

    /// Centre et rayon de la planète la plus proche de `p`.
    fn nearest_ground(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let discs = self.bodies.iter().filter_map(|b| match b.shape {
            Shape::Disc { center, radius } => Some((center, radius)),
            Shape::Poly(_) => None,
        });
        let height = |d: &(Vec2, f32)| (p - d.0).length() - d.1;
        discs.min_by(|a, b| height(a).total_cmp(&height(b)))
    }

    /// Hauteur où une chauve-souris peut voler en rond autour de `x`, sous
    /// les stalactites.
    fn under_ceiling(&self, x: f32) -> f32 {
        let floor = self.terrain.height_at(x);
        let Some(ceiling) = &self.ceiling else {
            return floor + BIRD_HEIGHT.0;
        };
        let lowest = (-8..=8)
            .map(|i| ceiling.height_at(x + i as f32 * 0.5))
            .fold(f32::INFINITY, f32::min);
        (lowest - 1.5).clamp(floor + 5.0, floor + BIRD_HEIGHT.1)
    }

    /// Les endroits où dort une chauve-souris : la voûte, entre les
    /// stalactites.
    fn roosts(&self) -> Vec<(usize, Vec2)> {
        let Some(vault) = &self.vault else {
            return Vec::new();
        };
        let right = self.archers.iter().map(|a| a.pos.x).fold(0.0, f32::max) + 20.0;
        let count = (right / 2.5) as usize;
        (1..count)
            .map(|i| i as f32 * 2.5)
            .filter(|x| (self.stalactites.iter()).all(|s| (s.x - x).abs() > s.half + 0.8))
            .map(|x| (NOWHERE, Vec2::new(x, vault.height_at(x) - HANGING)))
            .collect()
    }

    /// Creuse les terriers, chacun près d'un lapin. Ils ont leur propre graine.
    fn dig_burrows(&mut self, cfg: &Config) {
        let mut rng = Rng::new(self.seed ^ 0x7E44_1E45_0B0E_55D1);
        let homes: Vec<f32> = self.animals.iter().map(|a| a.pos.x).collect();
        for &home in homes.iter().take(cfg.burrows as usize) {
            for _ in 0..30 {
                let away = rng.range(BURROW_DISTANCE.0, BURROW_DISTANCE.1);
                let x = home + if rng.next_f32() < 0.5 { -away } else { away };
                let ground = |x: f32| self.terrain.height_at(x);
                let flat = (ground(x + 1.0) - ground(x - 1.0)).abs() < 0.9;
                let far = |p: Vec2, gap: f32| (p.x - x).abs() > gap;
                if flat
                    && self.path_is_free(home, x, cfg)
                    && self.rabbit_fits(x - 1.0, cfg)
                    && self.rabbit_fits(x + 1.0, cfg)
                    && !self.on_rock(x)
                    && self.burrows.iter().all(|&b| far(b, BURROW_GAP))
                    && self.archers.iter().all(|a| far(a.pos, BURROW_ARCHER_GAP))
                    && self.target.iter().all(|t| far(t.pos, BURROW_ARCHER_GAP))
                {
                    self.burrows.push(Vec2::new(x, ground(x)));
                    break;
                }
            }
        }
    }

    /// Un lapin peut-il courir de `x0` à `x1` ?
    fn path_is_free(&self, x0: f32, x1: f32, cfg: &Config) -> bool {
        let steps = libm::ceilf((x1 - x0).abs() / 0.5).max(1.0) as u32;
        (1..=steps).all(|i| self.rabbit_fits(x0 + (x1 - x0) * i as f32 / steps as f32, cfg))
    }

    /// Le terrier libre le plus proche où peut courir le lapin `k`.
    fn refuge(&self, k: usize, cfg: &Config) -> Option<Vec2> {
        let x = self.animals[k].pos.x;
        let far = |b: &Vec2| (b.x - x).abs();
        let taken = |b: &Vec2| {
            let same = |a: &Animal| a.is_hidden() && (a.pos.x - b.x).abs() < DOORSTEP;
            self.animals.iter().any(same)
        };
        (self.burrows.iter().copied())
            .filter(|b| far(b) < BURROW_RANGE && !taken(b) && self.path_is_free(x, b.x, cfg))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Le lapin `k` disparaît dans le terrier `burrow`.
    fn hide(&mut self, k: usize, burrow: Vec2) {
        let mut rng = Rng::new(self.seed ^ self.salt(k));
        let a = &mut self.animals[k];
        a.pos = burrow + Vec2::new(0.0, RABBIT_BODY);
        a.vel = Vec2::ZERO;
        a.fear = 0;
        a.hidden = rng.range(HIDE_TIME.0, HIDE_TIME.1) as u32;
        a.rest = CALM_REST.0 as u32;
    }

    /// Un hasard propre à l'animal `k` et au pas en cours.
    fn salt(&self, k: usize) -> u64 {
        self.tick.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k as u64
    }

    /// Les endroits où un oiseau peut se poser : le haut des feuillages et le
    /// faîte du toit, tant qu'ils n'ont pas pris feu. Chacun avec l'obstacle
    /// qui le porte.
    fn perches(&self) -> Vec<(usize, Vec2)> {
        let mut all = Vec::new();
        let up = Vec2::new(0.0, PERCHED);
        // Tant qu'il n'a pas brûlé et ne brûle pas.
        let sound = |k: usize, look| {
            self.obstacles.get(k).is_some_and(|o| o.look == look) && !self.on_fire(k)
        };
        for tree in &self.trees {
            let k = tree.trunk + 1;
            if !sound(k, ObstacleLook::Foliage) {
                continue;
            }
            for side in [-1.6, 1.3] {
                let x = tree.foot.x + side * tree.size;
                if let Some((_, top)) = tree.crown_at(x) {
                    all.push((k, Vec2::new(x, top) + up));
                }
            }
        }
        for (k, o) in self.obstacles.iter().enumerate() {
            if o.look == ObstacleLook::House && sound(k + 1, ObstacleLook::Thatch) {
                all.push((k + 1, self.roof(k)[1] + up));
            }
        }
        all
    }

    /// Le feuillage ou le toit `k` brûle-t-il, ou va-t-il brûler ?
    fn on_fire(&self, k: usize) -> bool {
        self.fire.trees.iter().any(|&(j, _)| j == k)
    }

    /// Choisit où `bird` va se poser, à partir de maintenant.
    fn pick_perch(&self, bird: &Animal, rng: &mut Rng) -> Option<Perch> {
        let mut free = match bird.kind {
            AnimalKind::Bat => self.roosts(),
            _ => self.perches(),
        };
        free.retain(|&(_, at)| {
            (at - bird.pos).length() < PERCH_RANGE
                && !(self.animals.iter()).any(|a| a.perched_at() == Some(at))
        });
        if free.is_empty() {
            return None;
        }
        let (on, at) = free[(rng.next_u64() % free.len() as u64) as usize];
        let glide = ((at - bird.pos).length() / GLIDE).max(SHORTEST_GLIDE);
        Some(Perch {
            on,
            at,
            landing: true,
            since: self.tick as i64,
            glide: glide as u32,
        })
    }

    /// Un oiseau se pose, reste un moment, puis repart. Il quitte tout de
    /// suite un arbre ou un toit qui brûle, ou quand une flèche le frôle.
    fn step_bird(&mut self, k: usize) {
        let mut a = self.animals[k];
        if let Some(perch) = a.perch.filter(|p| p.landing) {
            let here = a.center(self.tick, 0.0);
            // Une chauve-souris dort tant que rien ne la réveille.
            let sleepy = a.kind == AnimalKind::Bat;
            let near = if sleepy { BAT_NEAR_MISS } else { NEAR_MISS };
            let grazed = |p: Vec2| (p - here).length() < near;
            let burning = (self.fire.trees.iter()).any(|&(j, t)| j == perch.on && t <= self.tick);
            if (a.rest == 0 && !sleepy)
                || burning
                || (self.arrows.iter()).any(|b| b.is_moving() && grazed(b.pos))
            {
                self.take_off(k);
            } else if !sleepy && perch.progress(self.tick, 0.0) == 1.0 {
                self.animals[k].rest -= 1;
            }
            return;
        }
        if a.rest > 0 {
            self.animals[k].rest -= 1;
            return;
        }
        let mut rng = Rng::new(self.seed ^ self.salt(k));
        a.perch = self.pick_perch(&a, &mut rng);
        let wait = match a.perch {
            Some(perch) => {
                let toward = perch.at.x - a.center(self.tick, 0.0).x;
                a.facing = if toward < 0.0 { -1.0 } else { 1.0 };
                PERCH_TIME
            }
            None => AIR_TIME,
        };
        a.rest = rng.range(wait.0, wait.1) as u32;
        self.animals[k] = a;
    }

    /// L'oiseau `k`, posé ou qui allait se poser, rejoint sa ronde.
    fn take_off(&mut self, k: usize) {
        let mut rng = Rng::new(self.seed ^ self.salt(k));
        let tick = self.tick;
        let a = &mut self.animals[k];
        if let Some(perch) = a.perch.as_mut().filter(|p| p.landing) {
            perch.turn_back(tick);
            a.rest = perch.glide + rng.range(AIR_TIME.0, AIR_TIME.1) as u32;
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

    /// Avance les animaux d'un pas : bonds des lapins, oiseaux qui se posent
    /// ou s'envolent, chute des morts.
    pub(crate) fn step_animals(&mut self, cfg: &Config) {
        for k in 0..self.animals.len() {
            let a = self.animals[k];
            match (a.state, a.kind) {
                (AnimalState::Alive, AnimalKind::Rabbit) => self.step_rabbit(k, cfg),
                (AnimalState::Alive, AnimalKind::Bird | AnimalKind::Bat) => self.step_bird(k),
                (AnimalState::Alive, AnimalKind::Gull) => {}
                (AnimalState::Alive, AnimalKind::Marmot) => self.step_marmot(k),
                (AnimalState::Alive, AnimalKind::Sheep) => self.step_walker(k, &SHEEP_GAIT, cfg),
                (AnimalState::Alive, AnimalKind::Mouse) => self.step_walker(k, &MOUSE_GAIT, cfg),
                (AnimalState::Alive, AnimalKind::Fish) => self.step_fish(k, cfg),
                (AnimalState::Falling, _) => self.step_fall(k, cfg),
                (AnimalState::Down, _) => {}
            }
        }
    }

    /// Une marmotte effrayée plonge, puis ressort quand c'est calme.
    fn step_marmot(&mut self, k: usize) {
        let a = &mut self.animals[k];
        if a.is_hidden() {
            a.hidden -= 1;
        } else if a.fear > 0 {
            if a.rest > 0 {
                a.rest -= 1;
            } else {
                self.dive(k);
            }
        }
    }

    /// La marmotte `k` disparaît sous la neige, sur place.
    fn dive(&mut self, k: usize) {
        let x = self.animals[k].pos.x;
        self.hide(k, Vec2::new(x, self.terrain.height_at(x)));
    }

    fn step_rabbit(&mut self, k: usize, cfg: &Config) {
        let mut a = self.animals[k];
        if a.is_hidden() {
            self.animals[k].hidden -= 1;
            return;
        }
        if a.vel == Vec2::ZERO {
            if a.rest > 0 {
                self.animals[k].rest -= 1;
                return;
            }
            // Effrayé, il court se cacher s'il y a un terrier libre.
            let refuge = (a.fear > 0).then(|| self.refuge(k, cfg)).flatten();
            let mut hop = if a.fear > 0 { SCARED_HOP } else { CALM_HOP };
            if let Some(burrow) = refuge {
                let ahead = burrow.x - a.pos.x;
                if ahead.abs() < DOORSTEP {
                    self.hide(k, burrow);
                    return;
                }
                a.facing = ahead.signum();
                // Le dernier bond tombe juste devant l'entrée.
                hop.x = hop.x.min(ahead.abs() * cfg.gravity / (2.0 * hop.y));
                a.fear += 1;
            }
            let mut rng = Rng::new(self.seed ^ self.salt(k));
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
        a.vel += self.gravity.at(from, &self.bodies, cfg) * cfg.dt;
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
        // Sur une planète, il retombe vers son centre.
        if let Some((center, radius)) = self.nearest_ground(to) {
            let up = (to - center).normalized();
            if (to - center).length() <= radius + LYING {
                to = center + up * (radius + LYING);
                a.up = up;
                a.state = AnimalState::Down;
            }
        }
        // Entre des îles, il se pose sur l'une d'elles ou tombe dans le vide.
        // Sur Boucle, il repasse d'abord une fois par le haut.
        if self.gravity == Gravity::Down && !self.bodies.is_empty() {
            let hit = (self.bodies.iter())
                .filter_map(|o| o.hit(from, to))
                .min_by(|p, q| p.0.total_cmp(&q.0));
            if let Some((t, n)) = hit {
                if n.y > 0.5 {
                    to = from.lerp(to, t) + n * LYING;
                    a.state = AnimalState::Down;
                } else {
                    // Contre un côté : il s'en écarte et tombe.
                    to = from + n * 0.02;
                    a.vel = Vec2::new(n.x, a.vel.y.min(0.0));
                }
            }
            let floor = self.bounds.map_or(f32::NEG_INFINITY, |b| b.min.y);
            match self.wrap {
                Some(b) if to.y >= floor || a.rest < FISH_FALLS => {
                    a.rest += u32::from(to.y < floor);
                    to = b.wrap(to);
                }
                Some(_) if to.y >= floor - 4.0 => {}
                None if to.y >= floor => {}
                _ => a.state = AnimalState::Down,
            }
        } else {
            to.x = to.x.clamp(self.terrain.min_x(), self.terrain.max_x());
        }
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
            if !a.is_alive() || a.is_hidden() {
                continue;
            }
            // Tri rapide, avant de calculer où en est l'oiseau.
            let reach = a.round().0.x + RABBIT_RADIUS;
            let other = a.perch.map_or(a.pos.x, |p| p.at.x);
            let (lo, hi) = (a.pos.x.min(other) - reach, a.pos.x.max(other) + reach);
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
        self.drop_animal(k, vel * CARRY);
    }

    /// L'animal `k`, poussé de `push`, saute un peu et tombe.
    fn drop_animal(&mut self, k: usize, push: Vec2) {
        let tick = self.tick;
        let a = &mut self.animals[k];
        // Jamais poussé vers le sol.
        let vel = push + a.up * (JOLT - push.dot(a.up).min(0.0));
        if a.kind.flies() {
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
            if a.is_alive() && !a.is_hidden() && r.length() <= FIRE_RADIUS + a.radius() {
                self.drop_animal(k, r.normalized() * BLOWN);
            }
        }
    }

    /// Les animaux fuient ce qui tombe près d'eux.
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
                | Event::Slide { at, .. }
                | Event::StalactiteBroken { at, .. }
                | Event::Explosion { at, .. } => at,
                _ => continue,
            };
            self.scare(at, FEAR_RADIUS);
        }
    }

    /// Les lapins à moins de `radius` de `at` s'enfuient, et les oiseaux
    /// posés s'envolent.
    pub(crate) fn scare(&mut self, at: Vec2, radius: f32) {
        for k in 0..self.animals.len() {
            let a = &mut self.animals[k];
            let near = (a.center(self.tick, 0.0) - at).length() < radius;
            if !near || !a.is_alive() {
                continue;
            }
            match a.kind {
                AnimalKind::Bird | AnimalKind::Bat => self.take_off(k),
                // Déjà caché, il attend que ça se calme.
                AnimalKind::Rabbit | AnimalKind::Marmot if a.is_hidden() => {
                    a.hidden = a.hidden.max(HIDE_TIME.0 as u32);
                }
                AnimalKind::Rabbit => {
                    a.facing = if a.pos.x < at.x { -1.0 } else { 1.0 };
                    a.fear = FEAR;
                    a.rest = a.rest.min(SCARED_REST);
                }
                AnimalKind::Marmot if a.fear == 0 => {
                    a.facing = if a.pos.x < at.x { 1.0 } else { -1.0 };
                    a.fear = 1;
                    a.rest = DIVE;
                }
                AnimalKind::Marmot | AnimalKind::Gull => {}
                AnimalKind::Fish => {
                    a.fear = FISH_FLEE;
                    a.vel += (a.pos - at).normalized() * (FISH_DART / 2.0);
                }
                AnimalKind::Sheep | AnimalKind::Mouse => {
                    let right = Vec2::new(a.up.y, -a.up.x);
                    a.facing = if (a.pos - at).dot(right) < 0.0 {
                        -1.0
                    } else {
                        1.0
                    };
                    a.fear = if a.kind == AnimalKind::Sheep {
                        SHEEP_GAIT.flee
                    } else {
                        MOUSE_GAIT.flee
                    };
                }
            }
        }
    }

    /// Fin du tour : un lapin en plein bond se pose, ou finit sa course
    /// jusqu'à son terrier ; un oiseau finit de se poser ou de s'envoler.
    pub(crate) fn settle_animals(&mut self, cfg: &Config) {
        for k in 0..self.animals.len() {
            let a = &mut self.animals[k];
            if !a.is_alive() || a.is_hidden() {
                continue;
            }
            if let Some(perch) = &mut a.perch {
                perch.since = perch.since.min(self.tick as i64 - i64::from(perch.glide));
            }
            if a.kind == AnimalKind::Fish {
                a.fear = 0;
                continue;
            }
            if matches!(a.kind, AnimalKind::Sheep | AnimalKind::Mouse) {
                a.vel = Vec2::ZERO;
                a.fear = 0;
                continue;
            }
            if a.kind == AnimalKind::Marmot && a.fear > 0 {
                self.dive(k);
                continue;
            }
            if a.kind == AnimalKind::Rabbit {
                a.pos.y = self.terrain.height_at(a.pos.x) + RABBIT_BODY;
                a.vel = Vec2::ZERO;
                if a.fear > 0 {
                    if let Some(burrow) = self.refuge(k, cfg) {
                        self.hide(k, burrow);
                    }
                }
            }
        }
    }
}
