use crate::geom::{segment_aabb, segment_distance, segment_segment};
use crate::{Aabb, Config, Rng, Terrain, Vec2};

/// Distance épaule-poignée quand le bras est tendu (m).
const BOW_REACH: f32 = 0.55;
/// Courbure de l'arc au repos et en plus à pleine puissance (m).
const BOW_BEND: f32 = 0.15;
const BOW_BEND_POWER: f32 = 0.2;
/// Écart entre la corde au repos et les pointes de l'arc (m).
const NOCK_GAP: f32 = 0.05;
/// Recul de la corde à pleine puissance (m).
const DRAW_LENGTH: f32 = 0.5;

/// Géométrie de l'arc tendu, partagée entre la physique et le dessin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BowPose {
    pub shoulder: Vec2,
    /// Direction du tir (unitaire).
    pub dir: Vec2,
    /// Poignée de l'arc, au bout du bras tendu.
    pub grip: Vec2,
    /// Courbure de l'arc (m), qui augmente avec la puissance.
    pub bend: f32,
    /// Encoche : arrière de la flèche, sur la corde.
    pub nock: Vec2,
    /// Pointe de la flèche encochée : c'est de là que la flèche part.
    pub tip: Vec2,
}

/// Ce que le joueur choisit : la seule entrée du jeu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Angle de tir (radians, sens trigonométrique depuis +X).
    pub angle: f32,
    /// Puissance entre 0 et 1.
    pub power: f32,
}

/// Côté de la map où se tient un archer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Archer {
    /// Position des pieds, posés sur le sol.
    pub pos: Vec2,
    pub side: Side,
    /// Points de vie restants.
    pub hp: u8,
}

impl Archer {
    /// Épaule de l'archer, d'où partent les bras qui tiennent l'arc.
    pub fn shoulder(&self, cfg: &Config) -> Vec2 {
        self.pos + Vec2::new(0.0, cfg.shoulder_height)
    }

    /// Position de l'arc et de la flèche encochée pour un tir donné. Le client
    /// dessine l'arc avec, et la flèche part exactement d'où elle est dessinée.
    pub fn bow_pose(&self, angle: f32, power: f32, cfg: &Config) -> BowPose {
        let power = power.clamp(0.0, 1.0);
        let dir = Vec2::from_angle(angle);
        let shoulder = self.shoulder(cfg);
        let grip = shoulder + dir * BOW_REACH;
        let bend = BOW_BEND + BOW_BEND_POWER * power;
        let nock = grip - dir * (bend + NOCK_GAP + DRAW_LENGTH * power);
        BowPose {
            shoulder,
            dir,
            grip,
            bend,
            nock,
            tip: nock + dir * cfg.arrow_length,
        }
    }

    /// Boîte de collision, de la taille du stickman.
    pub fn aabb(&self, cfg: &Config) -> Aabb {
        Aabb {
            min: Vec2::new(self.pos.x - cfg.archer_half_width, self.pos.y),
            max: Vec2::new(
                self.pos.x + cfg.archer_half_width,
                self.pos.y + cfg.archer_height,
            ),
        }
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }
}

/// Cible du mode Entraînement.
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
    /// A percuté une autre flèche : tombe sans blesser personne.
    Falling,
    /// Plantée dans le sol, une cible, un archer ou une autre flèche.
    /// Reste comme obstacle pendant la manche.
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
    /// Indice de l'archer qui l'a tirée.
    pub owner: usize,
    /// Faux tant que la flèche n'est pas sortie de la boîte de son tireur :
    /// elle ne peut pas le toucher au départ.
    pub armed: bool,
    /// Archer dans lequel la flèche est plantée. Une telle flèche reste
    /// affichée mais n'arrête plus rien : sinon, plantée en travers du corps,
    /// elle bloquerait les tirs de l'archer touché.
    pub in_archer: Option<usize>,
}

impl Arrow {
    /// Position de l'empennage (arrière de la flèche).
    pub fn tail(&self, cfg: &Config) -> Vec2 {
        self.pos - Vec2::from_angle(self.angle) * cfg.arrow_length
    }

    /// Vrai si la flèche bouge encore (en vol ou en chute).
    pub fn is_moving(&self) -> bool {
        matches!(self.state, ArrowState::Flying | ArrowState::Falling)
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
    /// Une flèche touche un archer. Les dégâts sont appliqués à la fin du tour.
    HitArcher {
        arrow: usize,
        archer: usize,
        at: Vec2,
    },
    /// La flèche s'est plantée dans une flèche déjà plantée.
    HitArrow {
        arrow: usize,
        other: usize,
        at: Vec2,
    },
    /// Deux flèches en vol se sont percutées : elles tombent toutes les deux.
    ArrowsCollided {
        a: usize,
        b: usize,
        at: Vec2,
    },
    OutOfBounds {
        arrow: usize,
    },
}

/// Résultat d'un tour complet, calculé d'un coup par [`World::play_turn`].
#[derive(Debug, Clone, PartialEq)]
pub struct TurnResult {
    /// Événements avec le numéro du pas (depuis le tir) où ils ont eu lieu.
    pub events: Vec<(u32, Event)>,
    /// Points de vie de chaque archer après le tour.
    pub hp: Vec<u8>,
}

/// État complet d'une manche : terrain, archers, flèches.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub seed: u64,
    pub terrain: Terrain,
    pub archers: Vec<Archer>,
    /// Cible du mode Entraînement (absente en duel).
    pub target: Option<Target>,
    pub arrows: Vec<Arrow>,
    /// Touches sur la cible (mode Entraînement).
    pub hits: u32,
    /// Dégâts reçus pendant le tour en cours, appliqués par [`World::end_turn`].
    pub pending_damage: Vec<u8>,
    pub tick: u64,
    /// Vent de la manche : accélération horizontale des flèches en vol (m/s²,
    /// positif vers la droite).
    pub wind: f32,
}

impl World {
    /// Mode Entraînement : un archer à gauche, une cible à droite.
    pub fn training(seed: u64, cfg: &Config) -> Self {
        let mut rng = Rng::new(seed);
        let terrain = Terrain::generate(&mut rng, cfg);
        let (left_x, right_x) = place_pair(&mut rng, cfg);
        Self::training_on(seed, terrain, left_x, right_x, cfg)
    }

    /// Mode Entraînement sur un terrain donné (utile pour les tests).
    pub fn training_on(
        seed: u64,
        terrain: Terrain,
        archer_x: f32,
        target_x: f32,
        cfg: &Config,
    ) -> Self {
        let archer = make_archer(&terrain, archer_x, Side::Left, cfg);
        let target = Target {
            pos: Vec2::new(target_x, terrain.height_at(target_x)),
            half_width: cfg.target_half_width,
            height: cfg.target_height,
        };
        Self::assemble(seed, terrain, vec![archer], Some(target))
    }

    /// Duel : un archer de chaque côté, à 40-80 m l'un de l'autre.
    pub fn duel(seed: u64, cfg: &Config) -> Self {
        let mut rng = Rng::new(seed);
        let terrain = Terrain::generate(&mut rng, cfg);
        let (left_x, right_x) = place_pair(&mut rng, cfg);
        let mut world = Self::duel_on(seed, terrain, left_x, right_x, cfg);
        if cfg.wind_max > 0.0 {
            // Tirage à part : le terrain et les positions restent ceux de la graine.
            let mut wind_rng = Rng::new(seed ^ 0x57_1D_57_1D);
            world.wind = wind_rng.range(-cfg.wind_max, cfg.wind_max);
        }
        world
    }

    /// Duel sur un terrain donné (utile pour les tests).
    pub fn duel_on(seed: u64, terrain: Terrain, left_x: f32, right_x: f32, cfg: &Config) -> Self {
        let archers = vec![
            make_archer(&terrain, left_x, Side::Left, cfg),
            make_archer(&terrain, right_x, Side::Right, cfg),
        ];
        Self::assemble(seed, terrain, archers, None)
    }

    fn assemble(seed: u64, terrain: Terrain, archers: Vec<Archer>, target: Option<Target>) -> Self {
        let n = archers.len();
        Self {
            seed,
            terrain,
            archers,
            target,
            arrows: Vec::new(),
            hits: 0,
            pending_damage: vec![0; n],
            tick: 0,
            wind: 0.0,
        }
    }

    /// Tire une flèche depuis l'arc de l'archer `owner`. Renvoie son indice.
    pub fn fire(&mut self, owner: usize, shot: Shot, cfg: &Config) -> usize {
        let dir = Vec2::from_angle(shot.angle);
        let mut pos = self.archers[owner]
            .bow_pose(shot.angle, shot.power, cfg)
            .tip;
        // Tir vers ses pieds : la pointe démarrerait sous le sol et ne le
        // croiserait jamais. On la pose juste au-dessus, elle s'y plante aussitôt.
        let ground = self.terrain.height_at(pos.x);
        if pos.y < ground + 0.01 {
            pos.y = ground + 0.01;
        }
        self.arrows.push(Arrow {
            pos,
            vel: dir * cfg.arrow_speed(shot.power),
            angle: shot.angle,
            state: ArrowState::Flying,
            owner,
            armed: false,
            in_archer: None,
        });
        self.arrows.len() - 1
    }

    /// Vrai quand plus aucune flèche ne bouge.
    pub fn is_idle(&self) -> bool {
        self.arrows.iter().all(|a| !a.is_moving())
    }

    /// Retire les flèches qui ne bougent plus.
    pub fn clear_arrows(&mut self) {
        self.arrows.retain(|a| a.is_moving());
    }

    /// Applique d'un coup les dégâts reçus pendant le tour.
    pub fn end_turn(&mut self) {
        for (archer, dmg) in self.archers.iter_mut().zip(&mut self.pending_damage) {
            archer.hp = archer.hp.saturating_sub(*dmg);
            *dmg = 0;
        }
    }

    /// Joue un tour entier : chaque archer vivant tire (ou non), la simulation
    /// tourne jusqu'à ce que tout soit arrêté, puis les dégâts sont appliqués.
    pub fn play_turn(&mut self, shots: &[Option<Shot>], cfg: &Config) -> TurnResult {
        for (owner, shot) in shots.iter().enumerate() {
            if let Some(shot) = shot {
                if self.archers[owner].is_alive() {
                    self.fire(owner, *shot, cfg);
                }
            }
        }
        let mut events = Vec::new();
        let mut step = 0u32;
        // Garde-fou : une flèche finit toujours au sol ou hors map bien avant.
        while !self.is_idle() && step < 60 * 60 {
            step += 1;
            events.extend(self.step(cfg).into_iter().map(|e| (step, e)));
        }
        self.end_turn();
        TurnResult {
            events,
            hp: self.archers.iter().map(|a| a.hp).collect(),
        }
    }

    /// Trajet prévu d'un tir de `owner`, de l'arc jusqu'au premier impact,
    /// sur une copie du monde (pour l'aperçu de trajectoire).
    pub fn predict(&self, owner: usize, shot: Shot, cfg: &Config) -> Vec<Vec2> {
        let mut sim = self.clone();
        sim.arrows.retain(|a| a.state == ArrowState::Stuck);
        let i = sim.fire(owner, shot, cfg);
        let mut points = vec![sim.arrows[i].pos];
        for _ in 0..60 * 20 {
            sim.step(cfg);
            points.push(sim.arrows[i].pos);
            if !sim.arrows[i].is_moving() {
                break;
            }
        }
        points
    }

    /// Avance la simulation d'un pas `cfg.dt`.
    pub fn step(&mut self, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;

        // 1. Déplacements prévus pendant ce pas.
        let moves: Vec<Option<(Vec2, Vec2)>> = self
            .arrows
            .iter()
            .map(|a| {
                a.is_moving().then(|| {
                    // Le vent ne pousse que les flèches en vol : une flèche
                    // qui tombe après un choc tombe droit.
                    let wind = if a.state == ArrowState::Flying {
                        self.wind
                    } else {
                        0.0
                    };
                    // Euler semi-implicite : vitesse d'abord, puis position.
                    let vel = a.vel + Vec2::new(wind * cfg.dt, -cfg.gravity * cfg.dt);
                    (vel, a.pos + vel * cfg.dt)
                })
            })
            .collect();

        // 2. Collisions entre flèches en vol : les deux tombent.
        let mut collided = vec![false; self.arrows.len()];
        for i in 0..self.arrows.len() {
            for j in i + 1..self.arrows.len() {
                let (a, b) = (self.arrows[i], self.arrows[j]);
                if a.state != ArrowState::Flying || b.state != ArrowState::Flying {
                    continue;
                }
                if collided[i] || collided[j] {
                    continue;
                }
                let (Some(ma), Some(mb)) = (moves[i], moves[j]) else {
                    continue;
                };
                let (pa, pb) = (ma.1, mb.1);
                if let Some(t) = arrows_collide(&a, ma, &b, mb, cfg) {
                    collided[i] = true;
                    collided[j] = true;
                    let at = a.pos.lerp(pa, t);
                    for (k, p) in [(i, a.pos.lerp(pa, t)), (j, b.pos.lerp(pb, t))] {
                        let arrow = &mut self.arrows[k];
                        arrow.pos = p;
                        // Plus de vitesse horizontale : la flèche tombe.
                        arrow.vel = Vec2::new(0.0, arrow.vel.y.min(0.0));
                        arrow.state = ArrowState::Falling;
                    }
                    events.push(Event::ArrowsCollided { a: i, b: j, at });
                }
            }
        }

        // 3. Chaque flèche avance jusqu'à son premier obstacle.
        for i in 0..self.arrows.len() {
            if collided[i] {
                continue;
            }
            let Some((vel, new_pos)) = moves[i] else {
                continue;
            };
            let old = self.arrows[i];
            let falling = old.state == ArrowState::Falling;

            match self.first_impact(i, old.pos, new_pos, falling, cfg) {
                Some((t, hit)) => {
                    let at = old.pos.lerp(new_pos, t);
                    let arrow = &mut self.arrows[i];
                    arrow.pos = at;
                    arrow.vel = Vec2::ZERO;
                    if !falling {
                        arrow.angle = vel.angle();
                    }
                    arrow.state = ArrowState::Stuck;
                    events.push(match hit {
                        Hit::Ground => Event::HitGround { arrow: i, at },
                        Hit::Target => {
                            self.hits += 1;
                            Event::HitTarget { arrow: i, at }
                        }
                        Hit::Archer(archer) => {
                            arrow.in_archer = Some(archer);
                            self.pending_damage[archer] += 1;
                            Event::HitArcher {
                                arrow: i,
                                archer,
                                at,
                            }
                        }
                        Hit::Arrow(other) => Event::HitArrow {
                            arrow: i,
                            other,
                            at,
                        },
                    });
                }
                None => {
                    let owner_box = self.archers[old.owner].aabb(cfg);
                    let arrow = &mut self.arrows[i];
                    arrow.pos = new_pos;
                    arrow.vel = vel;
                    if !falling {
                        arrow.angle = vel.angle();
                    }
                    if !owner_box.contains(new_pos) {
                        arrow.armed = true;
                    }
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
    /// une flèche rapide de traverser un obstacle fin. Une flèche qui tombe ne
    /// blesse personne : seuls le sol et les flèches plantées l'arrêtent.
    fn first_impact(
        &self,
        me: usize,
        p0: Vec2,
        p1: Vec2,
        falling: bool,
        cfg: &Config,
    ) -> Option<(f32, Hit)> {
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
        for (j, other) in self.arrows.iter().enumerate() {
            if j == me || other.state != ArrowState::Stuck || other.in_archer.is_some() {
                continue;
            }
            if let Some(t) = segment_segment(p0, p1, other.tail(cfg), other.pos) {
                consider(t, Hit::Arrow(j));
            }
        }
        if falling {
            return best;
        }
        if let Some(target) = &self.target {
            if let Some(t) = segment_aabb(p0, p1, &target.aabb()) {
                consider(t, Hit::Target);
            }
        }
        let arrow = &self.arrows[me];
        for (k, archer) in self.archers.iter().enumerate() {
            if !archer.is_alive() || (k == arrow.owner && !arrow.armed) {
                continue;
            }
            if let Some(t) = segment_aabb(p0, p1, &archer.aabb(cfg)) {
                consider(t, Hit::Archer(k));
            }
        }
        best
    }
}

/// Deux positions à 40-80 m l'une de l'autre, dans la map.
fn place_pair(rng: &mut Rng, cfg: &Config) -> (f32, f32) {
    let max_left = (cfg.map_width - cfg.edge_margin - cfg.target_distance_max).max(cfg.edge_margin);
    let left = rng.range(cfg.edge_margin, max_left);
    let distance = rng.range(cfg.target_distance_min, cfg.target_distance_max);
    let right = (left + distance).min(cfg.map_width - cfg.edge_margin);
    (left, right)
}

fn make_archer(terrain: &Terrain, x: f32, side: Side, cfg: &Config) -> Archer {
    Archer {
        pos: Vec2::new(x, terrain.height_at(x)),
        side,
        hp: cfg.archer_hp,
    }
}

/// Instant (entre 0 et 1) où deux flèches en vol se percutent pendant ce pas.
///
/// On se place dans le repère de chaque flèche : la pointe de l'autre s'y
/// déplace en ligne droite, et on teste ce trajet contre son corps. Ça attrape
/// les flèches face à face qui se traverseraient entre deux pas. On teste aussi
/// les corps aux nouvelles positions.
fn arrows_collide(
    a: &Arrow,
    (va, pa): (Vec2, Vec2),
    b: &Arrow,
    (vb, pb): (Vec2, Vec2),
    cfg: &Config,
) -> Option<f32> {
    let (da, db) = (pa - a.pos, pb - b.pos);
    let tip_vs_body = |tip: Vec2, rel: Vec2, body: &Arrow| {
        segment_segment(tip, tip + rel, body.tail(cfg), body.pos)
    };
    let swept = [
        tip_vs_body(a.pos, da - db, b),
        tip_vs_body(b.pos, db - da, a),
    ]
    .into_iter()
    .flatten()
    .reduce(f32::min);
    // Épaisseur : on échantillonne le pas et on compare la distance entre les
    // corps à deux rayons. 8 sous-pas suffisent : le déplacement relatif par
    // sous-pas (≤ 0.15 m) reste sous la portée du choc.
    let reach = 2.0 * cfg.arrow_radius;
    let body = |arrow: &Arrow, end: Vec2, vel: Vec2, t: f32| {
        let pos = arrow.pos.lerp(end, t);
        let dir = Vec2::from_angle(arrow.vel.lerp(vel, t).angle());
        (pos - dir * cfg.arrow_length, pos)
    };
    let thick = (1..=SUBSTEPS)
        .map(|k| k as f32 / SUBSTEPS as f32)
        .find(|&t| {
            let (ta, ha) = body(a, pa, va, t);
            let (tb, hb) = body(b, pb, vb, t);
            segment_distance(ta, ha, tb, hb) <= reach
        });
    match (swept, thick) {
        (Some(s), Some(t)) => Some(s.min(t)),
        (s, t) => s.or(t),
    }
}

/// Nombre d'échantillons par pas pour le choc entre flèches épaisses.
const SUBSTEPS: u32 = 8;

#[derive(Debug, Clone, Copy)]
enum Hit {
    Ground,
    Target,
    Archer(usize),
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
        World::training_on(0, Terrain::flat(cfg, 0.0), 5.0, target_x, cfg)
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
            0,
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
        // La flèche part de la pointe de l'arc tendu, pas des pieds.
        let start = w.archers[0].bow_pose(FRAC_PI_4, 1.0, &cfg).tip;
        let h = start.y - w.terrain.height_at(start.x);
        let expected = v * c / g * (v * s + libm::sqrtf(v * s * v * s + 2.0 * g * h));
        let simulated = at.x - start.x;
        let error = (simulated - expected).abs() / expected;
        assert!(error < 0.02, "portée {simulated} m, attendue {expected} m");
    }

    #[test]
    fn arrow_leaves_from_the_drawn_bow() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 60.0);
        let shot = Shot {
            angle: 0.4,
            power: 0.7,
        };
        let i = w.fire(0, shot, &cfg);
        let pose = w.archers[0].bow_pose(shot.angle, shot.power, &cfg);
        assert_eq!(w.arrows[i].pos, pose.tip);
        // La pointe est devant l'archer, au-dessus de son épaule.
        assert!(pose.tip.x > w.archers[0].pos.x + cfg.archer_half_width);
        assert!(pose.tip.y > w.archers[0].shoulder(&cfg).y);
    }

    #[test]
    fn a_shot_at_ones_feet_sticks_in_the_ground() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 60.0);
        w.fire(
            0,
            Shot {
                angle: -1.3,
                power: 0.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(
            matches!(events.last(), Some(Event::HitGround { .. })),
            "{events:?}"
        );
    }

    #[test]
    fn arrow_sticks_in_ground_and_stays() {
        let cfg = Config::default();
        let mut w = World::training(3, &cfg);
        // Tir vers la gauche, loin de la cible.
        w.fire(
            0,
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
            0,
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
        let base = World::training(11, &cfg);
        let hit = (0..90).any(|deg| {
            let mut w = base.clone();
            w.fire(
                0,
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
            owner: 0,
            armed: true,
            in_archer: None,
        });
        // Tir tendu : la flèche passe vers 1 m de haut à x = 10 m.
        w.fire(
            0,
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
        w.archers[0].pos = Vec2::new(1.0, 0.0);
        // Terrain prolongé de 50 m seulement : un tir à 45° vers la gauche
        // (portée d'environ 125 m) en sort.
        let cfg = Config {
            terrain_extension: 50.0,
            ..cfg
        };
        w.terrain = Terrain::flat(&cfg, 0.0);
        w.fire(
            0,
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
        w.archers[0].pos = Vec2::new(cfg.map_width - 10.0, 0.0);
        w.fire(
            0,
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
            let mut w = World::training(1234, &cfg);
            for s in shots {
                w.fire(0, s, &cfg);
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
    fn wind_pushes_arrows_downwind() {
        let cfg = Config {
            map_width: 200.0,
            ..Config::default()
        };
        let shot = Shot {
            angle: FRAC_PI_4,
            power: 0.8,
        };
        let landing = |wind: f32| {
            let mut w = flat_world(&cfg, 199.0);
            w.wind = wind;
            w.fire(0, shot, &cfg);
            run(&mut w, &cfg);
            w.arrows[0].pos.x
        };
        let calm = landing(0.0);
        assert!(landing(2.0) > calm + 1.0);
        assert!(landing(-2.0) < calm - 1.0);
    }

    #[test]
    fn duel_wind_is_random_but_keeps_the_map() {
        let calm = Config::default();
        let windy = Config {
            wind_max: 2.5,
            ..Config::default()
        };
        let winds: Vec<f32> = (0..20).map(|s| World::duel(s, &windy).wind).collect();
        assert!(winds.iter().all(|w| w.abs() <= 2.5));
        assert!(winds.iter().any(|&w| w > 0.5) && winds.iter().any(|&w| w < -0.5));
        let (a, b) = (World::duel(7, &calm), World::duel(7, &windy));
        assert_eq!(a.terrain, b.terrain);
        assert_eq!(a.archers, b.archers);
        assert_eq!(a.wind, 0.0);
    }

    #[test]
    fn prediction_matches_the_real_shot() {
        let cfg = Config {
            wind_max: 2.5,
            ..Config::default()
        };
        let mut w = World::duel(5, &cfg);
        let shot = Shot {
            angle: 0.6,
            power: 0.7,
        };
        let path = w.predict(0, shot, &cfg);
        w.fire(0, shot, &cfg);
        run(&mut w, &cfg);
        assert_eq!(path.last().copied(), Some(w.arrows[0].pos));
    }

    #[test]
    fn placement_is_valid_for_many_seeds() {
        let cfg = Config::default();
        for seed in 0..1000 {
            let w = World::training(seed, &cfg);
            let (a, t) = (w.archers[0].pos, w.target.unwrap().pos);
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
