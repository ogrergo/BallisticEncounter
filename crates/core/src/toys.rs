//! Les gros jouets de la carte Cube : une ou deux boules et des cubes, posés
//! entre les archers. Ils arrêtent les tirs tendus, et ils ont une vraie
//! physique : une flèche les pousse, une explosion les souffle, un trou noir
//! les attire, et un archer percuté assez fort perd un PV.
//!
//! Des corps rigides à deux dimensions (disques et carrés), avec chocs et
//! frottements résolus par impulsions successives. Les archers et les murs ne
//! bougent pas. Comme tout le reste, c'est déterministe : même graine et
//! mêmes tirs donnent les mêmes positions, au bit près.

use crate::geom::{
    closest_on_segment, point_segment_distance, segment_aabb_hit, segment_circle, segment_distance,
};
use crate::world::{black_hole_pull, ArrowState, Event, EXPLOSION_RADIUS};
use crate::{Aabb, Config, Rng, Vec2, World};

/// Rayon de chacune des deux boules, et de la grosse quand elle est seule (m).
const BALL: (f32, f32) = (2.0, 2.4);
const BIG_BALL: (f32, f32) = (2.9, 3.3);
/// Côté d'un cube, dans une pile à deux étages et dans une tour (m). Tout
/// reste sous les ballons, qui volent à 7 m et plus.
const BLOCK: (f32, f32) = (2.3, 2.7);
const TOWER_BLOCK: (f32, f32) = (1.9, 2.15);
/// Masse par mètre de rayon ou de côté ; une flèche pèse 1.
const BALL_MASS: f32 = 3.2;
const BLOCK_MASS: f32 = 2.4;
/// Entre deux archers plus proches que ça, une boule seule (m).
const ROOM_FOR_THREE: f32 = 36.0;
/// Écart gardé entre un jouet et un archer au départ (m).
const ARCHER_GAP: f32 = 5.0;

/// Calculs par pas de simulation, et passes sur les contacts à chacun.
const SUBSTEPS: u32 = 4;
const PASSES: usize = 8;
/// Enfoncement toléré (m), part corrigée à chaque calcul, et vitesse la plus
/// grande de cette correction (m/s).
const SLOP: f32 = 0.005;
const PUSH_OUT: f32 = 0.2;
const PUSH_OUT_MAX: f32 = 1.5;
/// Frottement entre jouets et contre le parquet.
const FRICTION: f32 = 0.45;
/// Part de la vitesse rendue par un choc de boule ou de cube, au-delà de
/// [`BOUNCE_FROM`] m/s.
const BALL_BOUNCE: f32 = 0.4;
const BLOCK_BOUNCE: f32 = 0.1;
const BOUNCE_FROM: f32 = 1.0;
/// Une boule qui roule perd cette vitesse chaque seconde (m/s²).
const ROLLING: f32 = 0.45;
/// Vitesse et rotation les plus grandes (m/s, rad/s).
const MAX_SPEED: f32 = 12.0;
const MAX_SPIN: f32 = 6.0;

/// Tout s'arrête quand chaque jouet est resté plus lent que [`STILL`] (m/s)
/// pendant [`CALM`] pas.
const STILL: f32 = 0.12;
const CALM: u32 = 20;
/// Au-delà de ce nombre de pas dans le tour, les jouets freinent, puis
/// s'arrêtent : le tour doit finir.
const TIRED: u32 = 60 * 10;
const EXHAUSTED: u32 = 60 * 16;

/// Un archer percuté plus vite que ça par un jouet perd un PV (m/s).
pub const CRUSH_SPEED: f32 = 1.5;
/// Il est alors projeté de cette distance (m), plus une part de la vitesse.
const THROW: f32 = 2.0;
const THROW_PER_SPEED: f32 = 0.4;
/// Part de sa vitesse que garde le jouet.
const CRUSH_KEEP: f32 = 0.5;

/// Poussée d'une explosion collée à un jouet (m/s pour une masse de 10).
const BLAST: f32 = 60.0;
/// Attraction d'un trou noir sur un jouet, par rapport à une flèche ; au plus
/// [`PULL_MAX`] m/s², et pas plus de [`PULL_TIME`] pas par tour.
const PULL: f32 = 0.35;
const PULL_MAX: f32 = 20.0;
const PULL_TIME: u32 = 60 * 5;
/// Sous cette attraction (m/s²), un jouet posé ne bouge pas.
const PULL_MIN: f32 = 1.0;

/// Une flèche dont la pointe est à moins de ça d'un jouet y est plantée (m).
const SKIN: f32 = 0.06;
/// Pas entre deux [`Event::ToyBump`] du même jouet.
const BUMP_REST: u32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToyKind {
    /// Une boule : les flèches y rebondissent.
    Ball,
    /// Un cube en bois : elles s'y plantent.
    Block,
}

/// Un gros jouet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Toy {
    pub kind: ToyKind,
    /// Centre.
    pub pos: Vec2,
    pub angle: f32,
    pub vel: Vec2,
    /// Rotation (rad/s, sens trigonométrique).
    pub spin: f32,
    /// Rayon de la boule, ou demi-côté du cube (m).
    pub half: f32,
    /// Archers déjà écrasés pendant ce tour (un bit chacun).
    pub crushed: u8,
    /// Pas avant de pouvoir refaire du bruit.
    pub quiet: u32,
}

impl Toy {
    fn new(kind: ToyKind, pos: Vec2, half: f32) -> Self {
        Self {
            kind,
            pos,
            angle: 0.0,
            vel: Vec2::ZERO,
            spin: 0.0,
            half,
            crushed: 0,
            quiet: 0,
        }
    }

    pub fn mass(&self) -> f32 {
        match self.kind {
            ToyKind::Ball => BALL_MASS * self.half,
            ToyKind::Block => BLOCK_MASS * 2.0 * self.half,
        }
    }

    fn inertia(&self) -> f32 {
        let r2 = self.half * self.half;
        match self.kind {
            ToyKind::Ball => self.mass() * r2 / 2.0,
            ToyKind::Block => self.mass() * r2 * 2.0 / 3.0,
        }
    }

    /// Point `p` dans le repère du jouet, et retour.
    fn local(&self, p: Vec2) -> Vec2 {
        let (d, x) = (p - self.pos, Vec2::from_angle(self.angle));
        Vec2::new(d.dot(x), d.dot(x.perp()))
    }

    fn world(&self, p: Vec2) -> Vec2 {
        let x = Vec2::from_angle(self.angle);
        self.pos + x * p.x + x.perp() * p.y
    }

    fn square(&self) -> Aabb {
        let h = Vec2::new(self.half, self.half);
        Aabb { min: -h, max: h }
    }

    /// Coins d'un cube, dans le sens trigonométrique.
    pub fn corners(&self) -> [Vec2; 4] {
        let h = self.half;
        [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| self.world(Vec2::new(x, y)))
    }

    /// Demi-largeur (et demi-hauteur) de la place qu'il prend.
    pub fn reach(&self) -> f32 {
        match self.kind {
            ToyKind::Ball => self.half,
            ToyKind::Block => {
                let d = Vec2::from_angle(self.angle);
                self.half * (d.x.abs() + d.y.abs())
            }
        }
    }

    /// Distance de `p` au jouet (0 dedans).
    pub fn distance(&self, p: Vec2) -> f32 {
        match self.kind {
            ToyKind::Ball => ((p - self.pos).length() - self.half).max(0.0),
            ToyKind::Block => self.square().distance(self.local(p)),
        }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.distance(p) <= 0.0
    }

    /// Vitesse de sa matière au point `p`.
    pub(crate) fn velocity_at(&self, p: Vec2) -> Vec2 {
        self.vel + (p - self.pos).perp() * self.spin
    }

    /// Entrée du trajet [p0, p1] : instant (entre 0 et 1) et normale. Un
    /// trajet qui part du dedans ne compte que s'il s'enfonce.
    pub(crate) fn hit(&self, p0: Vec2, p1: Vec2) -> Option<(f32, Vec2)> {
        let (t, n) = match self.kind {
            ToyKind::Ball => {
                let t = segment_circle(p0, p1, self.pos, self.half)?;
                (t, (p0.lerp(p1, t) - self.pos).normalized())
            }
            ToyKind::Block => {
                let (a, b) = (self.local(p0), self.local(p1));
                let (t, n) = segment_aabb_hit(a, b, &self.square())?;
                (t, self.world(n) - self.pos)
            }
        };
        ((p1 - p0).dot(n) < 0.0).then_some((t, n))
    }

    /// Le point `p`, touché avec la normale `n`, ramené juste dehors.
    pub(crate) fn outside(&self, p: Vec2, n: Vec2) -> Vec2 {
        const GAP: f32 = 0.05;
        p + n * (self.half + GAP - (p - self.pos).dot(n)).max(0.0)
    }

    fn push(&mut self, at: Vec2, impulse: Vec2) {
        self.vel += impulse * (1.0 / self.mass());
        self.spin += (at - self.pos).cross(impulse) / self.inertia();
        self.limit();
    }

    fn limit(&mut self) {
        let speed = self.vel.length();
        if speed > MAX_SPEED {
            self.vel = self.vel * (MAX_SPEED / speed);
        }
        self.spin = self.spin.clamp(-MAX_SPIN, MAX_SPIN);
    }
}

/// Où en est le mouvement des jouets pendant le tour.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ToyClock {
    awake: bool,
    /// Pas passés à bouger pendant ce tour, pas de calme d'affilée, et pas
    /// passés à être attirés.
    moving: u32,
    calm: u32,
    pulled: u32,
    /// Rien ne bouge, quoi qu'il arrive : l'IA essaie des centaines de tirs,
    /// et n'a pas besoin de savoir où finissent les jouets.
    frozen: bool,
}

/// Contre quoi appuie un jouet.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Other {
    Room,
    Archer(usize),
    Toy(usize),
}

#[derive(Debug, Clone, Copy)]
struct Contact {
    toy: usize,
    other: Other,
    at: Vec2,
    /// Vers le jouet.
    n: Vec2,
    depth: f32,
}

/// Contact d'un disque avec un quadrilatère convexe : point, normale vers le
/// disque, enfoncement.
fn disc_quad(c: Vec2, r: f32, quad: &[Vec2; 4]) -> Option<(Vec2, Vec2, f32)> {
    let (sep, n, _) = deepest_face(quad, &[c]);
    if sep <= 0.0 {
        return Some((c - n * sep, n, r - sep));
    }
    let near = (0..4)
        .map(|i| closest_on_segment(c, quad[i], quad[(i + 1) % 4]))
        .reduce(|a, b| {
            if (b - c).length() < (a - c).length() {
                b
            } else {
                a
            }
        })?;
    let d = (c - near).length();
    (d < r).then(|| (near, (c - near).normalized(), r - d))
}

/// La face de `quad` la plus éloignée des `points` : écart (négatif s'ils la
/// traversent), normale vers l'extérieur et rang.
fn deepest_face(quad: &[Vec2; 4], points: &[Vec2]) -> (f32, Vec2, usize) {
    let mut best = (f32::NEG_INFINITY, Vec2::ZERO, 0);
    for i in 0..4 {
        let n = -(quad[(i + 1) % 4] - quad[i]).perp().normalized();
        let sep = (points.iter())
            .map(|&p| (p - quad[i]).dot(n))
            .fold(f32::INFINITY, f32::min);
        if sep > best.0 {
            best = (sep, n, i);
        }
    }
    best
}

/// Contacts entre deux quadrilatères convexes : point, normale de `b` vers
/// `a`, enfoncement.
fn quad_quad(a: &[Vec2; 4], b: &[Vec2; 4]) -> [Option<(Vec2, Vec2, f32)>; 2] {
    let (sep_a, na, ia) = deepest_face(a, b);
    let (sep_b, nb, ib) = deepest_face(b, a);
    if sep_a > 0.0 || sep_b > 0.0 {
        return [None; 2];
    }
    // La face de référence : celle qui sépare le mieux, plutôt `b` à égalité,
    // pour ne pas hésiter d'un calcul à l'autre.
    let (reference, i, n, incident, sign) = if sep_a > sep_b + 0.002 {
        (a, ia, na, b, -1.0)
    } else {
        (b, ib, nb, a, 1.0)
    };
    let (p, q) = (reference[i], reference[(i + 1) % 4]);
    // En face, l'arête la plus opposée.
    let facing = |j: usize| -> f32 {
        let m = -(incident[(j + 1) % 4] - incident[j]).perp().normalized();
        m.dot(n)
    };
    let j = (1..4).fold(0, |best, j| if facing(j) < facing(best) { j } else { best });
    let (mut u, mut v) = (incident[j], incident[(j + 1) % 4]);
    // On la coupe aux deux bouts de la face.
    let along = (q - p).normalized();
    for (origin, dir) in [(p, along), (q, -along)] {
        let (du, dv) = ((u - origin).dot(dir), (v - origin).dot(dir));
        if du < 0.0 && dv < 0.0 {
            return [None; 2];
        }
        if du < 0.0 {
            u = u.lerp(v, du / (du - dv));
        } else if dv < 0.0 {
            v = v.lerp(u, dv / (dv - du));
        }
    }
    [u, v].map(|c| {
        let depth = -(c - p).dot(n);
        (depth >= 0.0).then_some((c, n * sign, depth))
    })
}

impl World {
    /// Pose les jouets : entre deux archers voisins, soit une pile de cubes
    /// au milieu et une boule de chaque côté, soit une grosse boule seule.
    /// Tout est symétrique : chacun a les mêmes jouets à la même distance.
    pub(crate) fn place_toys(&mut self, map_seed: u64) {
        let mut rng = Rng::new(map_seed ^ 0x70F5_B0A7_11AB_1E55);
        let mut xs: Vec<f32> = self.archers.iter().map(|a| a.pos.x).collect();
        xs.sort_by(f32::total_cmp);
        for pair in xs.windows(2) {
            let gap = pair[1] - pair[0];
            let middle = (pair[0] + pair[1]) / 2.0;
            let floor = self.terrain.height_at(middle);
            let mut put = |kind, x: f32, y: f32, half: f32| {
                self.toys
                    .push(Toy::new(kind, Vec2::new(x, floor + y), half));
            };
            let alone = rng.next_f32() < 0.35;
            if alone || gap < ROOM_FOR_THREE {
                let room = gap / 2.0 - ARCHER_GAP;
                let r = rng.range(BIG_BALL.0, BIG_BALL.1).min(room);
                if r > 1.0 {
                    put(ToyKind::Ball, middle, r, r);
                }
                continue;
            }
            if rng.next_f32() < 0.5 {
                // Deux cubes, et un troisième dessus.
                let h = rng.range(BLOCK.0, BLOCK.1) / 2.0;
                for (x, y) in [(-1.08, 1.0), (1.08, 1.0), (0.0, 3.0)] {
                    put(ToyKind::Block, middle + x * h, y * h, h);
                }
            } else {
                let h = rng.range(TOWER_BLOCK.0, TOWER_BLOCK.1) / 2.0;
                for y in [1.0, 3.0, 5.0] {
                    put(ToyKind::Block, middle, y * h, h);
                }
            }
            let r = rng.range(BALL.0, BALL.1);
            let away = gap * rng.range(0.2, 0.25);
            for side in [-1.0, 1.0] {
                put(ToyKind::Ball, middle + side * away, r, r);
            }
        }
    }

    /// Un jouet bouge-t-il encore ?
    pub fn toys_moving(&self) -> bool {
        self.toy_clock.awake
    }

    /// Un jouet occupe-t-il le sol à moins de `gap` de l'abscisse `x` ?
    /// (Sous un jouet plus haut que `height`, on passe.)
    pub(crate) fn toy_at(&self, x: f32, gap: f32, height: f32) -> bool {
        self.toys.iter().any(|t| {
            let reach = t.reach();
            (t.pos.x - x).abs() < reach + gap
                && t.pos.y - reach < self.terrain.height_at(x) + height
        })
    }

    /// Fin du tour : on oublie qui a été écrasé.
    pub(crate) fn rest_toys(&mut self) {
        for t in &mut self.toys {
            t.crushed = 0;
            t.quiet = 0;
        }
        self.toy_clock = ToyClock::default();
    }

    /// Réveille les jouets sans les pousser : ils finissent leur mouvement, ou
    /// se reposent où ils sont.
    pub fn nudge_toys(&mut self) {
        self.wake_toys();
    }

    /// Les jouets ne bougeront plus (voir [`ToyClock`]).
    pub(crate) fn freeze_toys(&mut self) {
        self.toy_clock.frozen = true;
    }

    fn wake_toys(&mut self) {
        self.toy_clock.awake = !self.toy_clock.frozen;
        self.toy_clock.calm = 0;
    }

    /// Le jouet `k` reçoit l'impulsion `impulse` au point `at`.
    pub(crate) fn push_toy(&mut self, k: usize, at: Vec2, impulse: Vec2) {
        if self.toy_clock.frozen {
            return;
        }
        self.toys[k].push(at, impulse);
        self.wake_toys();
    }

    /// Le souffle d'une explosion en `at`.
    pub(crate) fn blow_toys(&mut self, at: Vec2) {
        for k in 0..self.toys.len() {
            let t = self.toys[k];
            let d = t.distance(at);
            if d < EXPLOSION_RADIUS {
                // Un peu vers le haut : il décolle du parquet.
                let away = (t.pos - at).normalized() + Vec2::new(0.0, 0.25);
                let near = 1.0 - d / EXPLOSION_RADIUS;
                self.push_toy(k, t.pos, away.normalized() * (BLAST * near));
            }
        }
    }

    /// Attraction des trous noirs sur le jouet `t` (m/s²). Un trou noir planté
    /// dans le jouet lui-même ne le tire pas.
    fn toy_pull(&self, t: &Toy, wells: &[(Vec2, Vec2)]) -> Vec2 {
        let mut pull = Vec2::ZERO;
        for &(tip, center) in wells {
            if t.distance(tip) > SKIN {
                pull += black_hole_pull(center, t.pos) * PULL;
            }
        }
        let strength = pull.length();
        if strength > PULL_MAX {
            pull = pull * (PULL_MAX / strength);
        }
        pull
    }

    /// Tout ce que touchent les jouets.
    fn toy_contacts(&self, cfg: &Config, out: &mut Vec<Contact>) {
        out.clear();
        let quads: Vec<[Vec2; 4]> = self.toys.iter().map(Toy::corners).collect();
        for (k, t) in self.toys.iter().enumerate() {
            let floor = self.terrain.height_at(t.pos.x);
            // Le parquet, puis les deux murs.
            for (n, d) in [
                (Vec2::new(0.0, 1.0), floor),
                (Vec2::new(1.0, 0.0), 0.0),
                (Vec2::new(-1.0, 0.0), -cfg.map_width),
            ] {
                let mut consider = |at: Vec2| {
                    let depth = d - at.dot(n);
                    if depth >= 0.0 {
                        out.push(Contact {
                            toy: k,
                            other: Other::Room,
                            at,
                            n,
                            depth,
                        });
                    }
                };
                match t.kind {
                    ToyKind::Ball => consider(t.pos - n * t.half),
                    ToyKind::Block => quads[k].into_iter().for_each(consider),
                }
            }
            for (j, a) in self.archers.iter().enumerate() {
                if a.is_alive() && (a.pos.x - t.pos.x).abs() < 2.0 * t.half + 1.0 {
                    let b = a.aabb(cfg);
                    let body = [
                        b.min,
                        Vec2::new(b.max.x, b.min.y),
                        b.max,
                        Vec2::new(b.min.x, b.max.y),
                    ];
                    self.toy_against(k, &quads[k], Other::Archer(j), &body, out);
                }
            }
            for (j, o) in self.toys.iter().enumerate().skip(k + 1) {
                let far = (o.pos - t.pos).length() > 1.5 * (o.half + t.half);
                if far {
                    continue;
                }
                match (t.kind, o.kind) {
                    (ToyKind::Ball, ToyKind::Ball) => {
                        let d = t.pos - o.pos;
                        let depth = t.half + o.half - d.length();
                        if depth >= 0.0 {
                            let n = d.normalized();
                            out.push(Contact {
                                toy: k,
                                other: Other::Toy(j),
                                at: o.pos + n * o.half,
                                n,
                                depth,
                            });
                        }
                    }
                    (ToyKind::Block, ToyKind::Ball) => {
                        self.toy_against(j, &quads[j], Other::Toy(k), &quads[k], out);
                    }
                    _ => self.toy_against(k, &quads[k], Other::Toy(j), &quads[j], out),
                }
            }
        }
    }

    /// Le jouet `k` (de coins `quad`) contre le quadrilatère `body`.
    fn toy_against(
        &self,
        k: usize,
        quad: &[Vec2; 4],
        other: Other,
        body: &[Vec2; 4],
        out: &mut Vec<Contact>,
    ) {
        let t = &self.toys[k];
        let hits = match t.kind {
            ToyKind::Ball => [disc_quad(t.pos, t.half, body), None],
            ToyKind::Block => quad_quad(quad, body),
        };
        for (at, n, depth) in hits.into_iter().flatten() {
            out.push(Contact {
                toy: k,
                other,
                at,
                n,
                depth,
            });
        }
    }

    /// Vitesse du jouet de `c` par rapport à ce qu'il touche.
    fn closing(&self, c: &Contact) -> Vec2 {
        let v = self.toys[c.toy].velocity_at(c.at);
        match c.other {
            Other::Toy(j) => v - self.toys[j].velocity_at(c.at),
            _ => v,
        }
    }

    /// Les jouets avancent d'un pas.
    pub(crate) fn step_toys(&mut self, cfg: &Config, events: &mut Vec<Event>) {
        if self.toys.is_empty() || self.toy_clock.frozen {
            return;
        }
        let wells: Vec<(Vec2, Vec2)> = (self.arrows.iter())
            .filter(|a| a.well && a.state != ArrowState::Gone)
            .map(|a| (a.pos, a.well_center(cfg)))
            .collect();
        let mut pulls = vec![Vec2::ZERO; self.toys.len()];
        if !wells.is_empty() && self.toy_clock.pulled < PULL_TIME {
            for (pull, t) in pulls.iter_mut().zip(&self.toys) {
                *pull = self.toy_pull(t, &wells);
            }
            if pulls.iter().any(|p| p.length() > PULL_MIN) {
                self.toy_clock.pulled += 1;
                self.wake_toys();
            }
        }
        if !self.toy_clock.awake {
            return;
        }
        self.toy_clock.moving += 1;
        let before = self.toys.clone();
        let tired = self.toy_clock.moving > TIRED;
        for t in &mut self.toys {
            t.quiet = t.quiet.saturating_sub(1);
            if tired {
                t.vel.x *= 0.94;
                t.spin *= 0.94;
            }
        }
        let h = cfg.dt / SUBSTEPS as f32;
        let mut contacts = Vec::new();
        for _ in 0..SUBSTEPS {
            for (t, pull) in self.toys.iter_mut().zip(&pulls) {
                t.vel += (*pull - Vec2::new(0.0, cfg.gravity)) * h;
            }
            self.toy_contacts(cfg, &mut contacts);
            self.crush_archers(&mut contacts, cfg, events);
            self.solve_toys(&contacts, h, events);
            for t in &mut self.toys {
                t.limit();
                t.pos += t.vel * h;
                t.angle += t.spin * h;
            }
        }
        // Une boule qui roule sur le parquet ralentit.
        for k in 0..self.toys.len() {
            let t = &mut self.toys[k];
            let floor = self.terrain.height_at(t.pos.x);
            if t.kind == ToyKind::Ball && t.pos.y - t.half < floor + 0.03 {
                let speed = t.vel.x.abs().max(t.spin.abs() * t.half);
                let keep = if speed > ROLLING * cfg.dt {
                    1.0 - ROLLING * cfg.dt / speed
                } else {
                    0.0
                };
                t.vel.x *= keep;
                t.spin *= keep;
            }
        }
        self.carry_arrows(&before, cfg);
        self.run_over_animals();

        let still = |t: &Toy| t.vel.length().max(t.spin.abs() * t.half) < STILL;
        self.toy_clock.calm = if self.toys.iter().all(still) {
            self.toy_clock.calm + 1
        } else {
            0
        };
        if self.toy_clock.calm >= CALM || self.toy_clock.moving >= EXHAUSTED {
            self.toy_clock.awake = false;
            self.toy_clock.calm = 0;
            for t in &mut self.toys {
                t.vel = Vec2::ZERO;
                t.spin = 0.0;
            }
        }
    }

    /// Un jouet qui arrive assez vite sur un archer lui prend un PV et le
    /// projette ; sinon il s'arrête contre lui. Un archer ne porte jamais un
    /// jouet sur sa tête : il en est chassé.
    fn crush_archers(
        &mut self,
        contacts: &mut Vec<Contact>,
        cfg: &Config,
        events: &mut Vec<Event>,
    ) {
        for c in contacts.clone() {
            let Other::Archer(j) = c.other else {
                continue;
            };
            let speed = -self.closing(&c).dot(c.n);
            let t = &mut self.toys[c.toy];
            let hurt = speed > CRUSH_SPEED && t.crushed & (1 << j) == 0;
            if !hurt && c.n.y < 0.5 {
                continue;
            }
            let from = self.archers[j].pos;
            let side = if t.vel.x.abs() > 0.5 {
                t.vel.x.signum()
            } else if from.x < t.pos.x {
                -1.0
            } else {
                1.0
            };
            let mut away = t.reach() + cfg.archer_half_width - (from.x - t.pos.x) * side;
            if hurt {
                t.crushed |= 1 << j;
                t.vel = t.vel * CRUSH_KEEP;
                t.spin *= CRUSH_KEEP;
                away = away.max(0.0) + THROW + THROW_PER_SPEED * speed;
                let dmg = &mut self.pending_damage[j];
                *dmg = dmg.saturating_add(1);
                events.push(Event::Crushed {
                    archer: j,
                    at: c.at,
                });
            }
            self.move_archer(j, from.x + side * away.max(0.0), cfg);
            if (self.archers[j].pos - from).length() > 0.05 {
                events.push(Event::Pushed { archer: j, from });
            }
            contacts.retain(|o| o.other != Other::Archer(j));
        }
    }

    /// Chocs et frottements : une impulsion par contact, corrigée plusieurs
    /// fois pour que les piles tiennent.
    fn solve_toys(&mut self, contacts: &[Contact], h: f32, events: &mut Vec<Event>) {
        // Vitesse voulue après le choc, le long de la normale.
        let goals: Vec<f32> = contacts
            .iter()
            .map(|c| {
                let speed = -self.closing(c).dot(c.n);
                let t = &mut self.toys[c.toy];
                if speed > CRUSH_SPEED && t.quiet == 0 {
                    t.quiet = BUMP_REST;
                    events.push(Event::ToyBump {
                        toy: c.toy,
                        at: c.at,
                        speed,
                    });
                }
                let bounce = match t.kind {
                    ToyKind::Ball => BALL_BOUNCE,
                    ToyKind::Block => BLOCK_BOUNCE,
                };
                let out = (PUSH_OUT / h * (c.depth - SLOP).max(0.0)).min(PUSH_OUT_MAX);
                if speed > BOUNCE_FROM {
                    out.max(speed * bounce)
                } else {
                    out
                }
            })
            .collect();
        let mut sums = vec![(0.0_f32, 0.0_f32); contacts.len()];
        for _ in 0..PASSES {
            for ((c, goal), sum) in contacts.iter().zip(&goals).zip(&mut sums) {
                let ease = |dir: Vec2| {
                    let one = |t: &Toy| {
                        let arm = (c.at - t.pos).cross(dir);
                        1.0 / t.mass() + arm * arm / t.inertia()
                    };
                    one(&self.toys[c.toy])
                        + match c.other {
                            Other::Toy(j) => one(&self.toys[j]),
                            _ => 0.0,
                        }
                };
                let tangent = c.n.perp();
                let rel = self.closing(c);
                let jn = (sum.0 + (goal - rel.dot(c.n)) / ease(c.n)).max(0.0);
                let most = FRICTION * jn;
                let jt = (sum.1 - rel.dot(tangent) / ease(tangent)).clamp(-most, most);
                let p = c.n * (jn - sum.0) + tangent * (jt - sum.1);
                *sum = (jn, jt);
                let mut give = |k: usize, p: Vec2| {
                    let t = &mut self.toys[k];
                    t.vel += p * (1.0 / t.mass());
                    t.spin += (c.at - t.pos).cross(p) / t.inertia();
                };
                give(c.toy, p);
                if let Other::Toy(j) = c.other {
                    give(j, -p);
                }
            }
        }
    }

    /// Les flèches plantées dans un jouet le suivent ; celles sur son chemin
    /// se couchent. `before` : les jouets au début du pas.
    fn carry_arrows(&mut self, before: &[Toy], cfg: &Config) {
        let old = self.arrows.clone();
        let loose = |i: usize| {
            let a = &old[i];
            a.state == ArrowState::Stuck && a.in_archer.is_none() && a.in_animal.is_none()
        };
        let floor = |p: Vec2| self.terrain.height_at(p.x);
        // Dans quel jouet est plantée chaque flèche, puis celles qui sont
        // plantées dans ces flèches-là.
        let mut rides: Vec<Option<usize>> = (0..old.len())
            .map(|i| {
                let tip = old[i].pos;
                (loose(i) && tip.y > floor(tip) + SKIN)
                    .then(|| before.iter().position(|t| t.distance(tip) < SKIN))
                    .flatten()
            })
            .collect();
        let on = |i: usize, j: usize| {
            point_segment_distance(old[i].pos, old[j].tail(cfg), old[j].pos) < SKIN
        };
        for i in 0..old.len() {
            if loose(i) && rides[i].is_none() && old[i].pos.y > floor(old[i].pos) + SKIN {
                rides[i] = (0..old.len())
                    .filter(|&j| j != i && rides[j].is_some())
                    .find(|&j| on(i, j))
                    .and_then(|j| rides[j]);
            }
        }
        let mut fallen = Vec::new();
        for i in (0..old.len()).filter(|&i| loose(i)) {
            let a = &mut self.arrows[i];
            if let Some(k) = rides[i] {
                let (was, now) = (&before[k], &self.toys[k]);
                if was.pos == now.pos && was.angle == now.angle {
                    continue;
                }
                a.pos = now.world(was.local(a.pos));
                a.angle += now.angle - was.angle;
                let tail = a.tail(cfg);
                if tail.y < self.terrain.height_at(tail.x) {
                    fallen.push(i);
                }
                continue;
            }
            let tail = a.tail(cfg);
            let flat = |p: Vec2| p.y < self.terrain.height_at(p.x) + 0.15;
            if flat(a.pos) && flat(tail) {
                continue;
            }
            if self.toys.iter().any(|t| segment_near(t, tail, a.pos)) {
                fallen.push(i);
            }
        }
        // Ce qui était planté dans une flèche couchée tombe avec elle.
        for i in (0..old.len()).filter(|&i| loose(i) && rides[i].is_none()) {
            if !fallen.contains(&i) && fallen.iter().any(|&j| j != i && on(i, j)) {
                fallen.push(i);
            }
        }
        for i in fallen {
            let at = self.arrows[i].pos;
            self.lay_flat(i, at, Vec2::new(0.0, 1.0), cfg);
        }
    }

    /// Un jouet qui passe sur une souris l'écrase.
    fn run_over_animals(&mut self) {
        for k in 0..self.animals.len() {
            let a = self.animals[k];
            if !a.is_alive() {
                continue;
            }
            let at = a.center(self.tick, 0.0);
            let over = self.toys.iter().find(|t| t.distance(at) < 0.15);
            if let Some(vel) = over.map(|t| t.vel) {
                self.kill_animal(k, vel);
            }
        }
    }
}

/// Le segment [a, b] entre-t-il dans le jouet `t` (de plus que [`SKIN`]) ?
fn segment_near(t: &Toy, a: Vec2, b: Vec2) -> bool {
    match t.kind {
        ToyKind::Ball => segment_distance(a, b, t.pos, t.pos) < t.half - SKIN,
        ToyKind::Block => (0..=4).any(|i| {
            let p = t.local(a.lerp(b, i as f32 / 4.0));
            p.x.abs().max(p.y.abs()) < t.half - SKIN
        }),
    }
}
