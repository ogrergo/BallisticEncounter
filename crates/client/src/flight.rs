//! Animation d'un tour : fait avancer un `World` à pas fixe et interpole
//! l'affichage des flèches entre deux pas.

use crate::animals::Shown;
use crate::effects::Effects;
use crate::sound;
use crate::view::View;
use ballistic_core::{
    Animal, AnimalKind, Arrow, ArrowState, Config, Event, Shot, Toy, Vec2 as V, World, RABBIT_BODY,
};
use ballistic_proto::timing;
use std::f32::consts::PI;

/// Au-delà de ce déplacement (m) en un pas, c'est un saut d'un bord à l'autre.
const WRAP_JUMP: f32 = 8.0;
/// Un animal rejoint en douceur la place que lui donne la simulation : durée
/// caractéristique (s).
const CATCH_UP: f32 = 0.3;
/// Entre deux tours, il y va à cette vitesse au plus (m/s) : un lapin court
/// jusqu'à son terrier, un oiseau vole jusqu'à sa branche.
const RUN: f32 = 5.0;
const FLY: f32 = 9.0;
/// Longueur et hauteur des bonds de ce lapin (m).
const LEAP: f32 = 1.6;
const LEAP_HEIGHT: f32 = 0.4;
/// Temps que met un lapin à entrer dans son terrier ou à en sortir (s).
const BURROW_TIME: f32 = 0.2;
/// Pas de simulation par seconde.
const TICK_RATE: f32 = 60.0;

pub struct Flight {
    pub world: World,
    /// Flèches au pas précédent, pour interpoler l'affichage.
    prev: Vec<Arrow>,
    /// Trajet de chaque flèche tirée pendant ce tour.
    pub trails: Vec<(usize, Vec<V>)>,
    /// Temps d'affichage depuis le tir (s).
    shown: f32,
    /// Pas simulés depuis le tir.
    ticks: u32,
    /// Temps simulé à montrer, en avance sur `ticks` (s) : sert à interpoler.
    accumulator: f32,
    /// Depuis combien de temps chaque flèche s'est plantée (s), pour la faire
    /// vibrer ; infini si elle vole, ou si elle est là depuis longtemps.
    planted: Vec<f32>,
    /// Depuis combien de temps chaque flèche ne bouge plus (s) : sa flamme
    /// s'éteint peu à peu.
    resting_for: Vec<f32>,
    /// Animaux au pas précédent, pour interpoler l'affichage.
    prev_animals: Vec<Animal>,
    /// Boules et cubes au pas précédent, de même.
    prev_toys: Vec<Toy>,
    /// Depuis combien de temps la simulation est arrêtée (s) : les oiseaux
    /// continuent à voler.
    resting: f32,
    /// Écart entre la place montrée de chaque animal et sa vraie place (m),
    /// qui s'efface : la simulation repart sans attendre où en est l'oiseau.
    drift: Vec<V>,
    /// Vitesse que ça lui donne à l'écran (m par pas).
    slide: Vec<V>,
    /// À quel point chaque lapin est rentré dans son terrier (0 à 1).
    hidden: Vec<f32>,
    /// Depuis combien de temps chaque animal est mort (s).
    dead_for: Vec<f32>,
    /// Pierres qui tombent, éclaboussures.
    pub effects: Effects,
}

/// Vibration d'une flèche plantée depuis `age` secondes : angle à ajouter
/// (rad), qui s'éteint en une seconde.
fn quiver(age: f32) -> f32 {
    if age > 1.5 {
        return 0.0;
    }
    0.13 * (-4.5 * age).exp() * (age * 48.0).sin()
}

impl Flight {
    pub fn new(world: World) -> Self {
        let prev = world.arrows.clone();
        let prev_animals = world.animals.clone();
        let prev_toys = world.toys.clone();
        let drift = vec![V::ZERO; world.animals.len()];
        let slide = drift.clone();
        let hidden = (world.animals.iter())
            .map(|a| if a.is_hidden() { 1.0 } else { 0.0 })
            .collect();
        let dead_for = (world.animals.iter())
            .map(|a| if a.is_alive() { 0.0 } else { f32::INFINITY })
            .collect();
        Self {
            world,
            prev,
            trails: Vec::new(),
            shown: 0.0,
            ticks: 0,
            accumulator: 0.0,
            planted: Vec::new(),
            resting_for: Vec::new(),
            prev_animals,
            prev_toys,
            resting: 0.0,
            drift,
            slide,
            hidden,
            dead_for,
            effects: Effects::default(),
        }
    }

    /// À appeler à chaque image, même quand plus rien ne vole : fait vibrer
    /// les flèches qui viennent de se planter, et vivre les animaux.
    pub fn animate(&mut self, frame_dt: f32) {
        self.effects.update(frame_dt, &self.world);
        sound::ambience(sound::surroundings(
            &self.world,
            &self.effects,
            self.resting,
        ));
        let idle = self.world.is_idle();
        if idle {
            self.resting += frame_dt;
        }
        let keep = (-frame_dt / CATCH_UP).exp();
        for (i, a) in self.world.animals.iter().enumerate() {
            let was = self.drift[i];
            let mut step = was * (1.0 - keep);
            let fastest = match a.kind {
                AnimalKind::Rabbit | AnimalKind::Marmot | AnimalKind::Sheep | AnimalKind::Mouse => {
                    RUN
                }
                AnimalKind::Bird | AnimalKind::Bat | AnimalKind::Fish | AnimalKind::Gull => FLY,
            } * frame_dt;
            if idle && a.is_alive() && step.length() > fastest {
                step = step.normalized() * fastest;
            }
            self.drift[i] = was - step;
            self.slide[i] = step * (-1.0 / (frame_dt.max(1e-3) * TICK_RATE));
            // Il ne rentre qu'une fois arrivé.
            let inside = a.is_hidden() && self.drift[i].x.abs() < 0.2;
            let toward = if inside { 1.0 } else { -1.0 };
            let hidden = self.hidden[i] + toward * frame_dt / BURROW_TIME;
            self.hidden[i] = hidden.clamp(0.0, 1.0);
        }
        for (age, a) in self.dead_for.iter_mut().zip(&self.world.animals) {
            if !a.is_alive() {
                *age += frame_dt;
            }
        }
        for age in self.planted.iter_mut().chain(&mut self.resting_for) {
            *age += frame_dt;
        }
    }

    /// Pousse les nuages et la brume ; `view` = ce que montre l'écran.
    pub fn stir(&mut self, frame_dt: f32, view: View) {
        self.effects.sky.update(frame_dt, &self.world, view);
    }

    /// Tire (avec la rafale éventuelle) et commence la trace de la flèche.
    pub fn fire(&mut self, owner: usize, shot: Shot, cfg: &Config) {
        let known = self.world.arrows.len();
        self.smoothly(|f| {
            f.world.launch(owner, shot, cfg);
            f.resting = 0.0;
            f.restart_clock();
        });
        sound::shot(&self.world, known);
        self.prev = self.world.arrows.clone();
        // Une flèche shotgun en lance plusieurs : une trace pour chacune.
        for i in known..self.world.arrows.len() {
            self.trails.push((i, vec![self.world.arrows[i].pos]));
        }
    }

    fn restart_clock(&mut self) {
        self.shown = 0.0;
        self.ticks = 0;
        self.accumulator = 0.0;
    }

    pub fn is_idle(&self) -> bool {
        self.world.is_idle()
    }

    /// PV à afficher : ceux de l'archer moins les coups déjà reçus pendant ce
    /// tour (la simulation, elle, ne les retire qu'à la fin du tour).
    pub fn displayed_hp(&self, archer: usize) -> u8 {
        let hit = self.world.pending_damage[archer];
        self.world.archers[archer].hp.saturating_sub(hit)
    }

    /// Avance la simulation du temps écoulé. Renvoie les événements survenus.
    pub fn update(&mut self, frame_dt: f32, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        // Pas fixe : la simulation ne dépend pas du nombre d'images par
        // seconde. La lecture accélère sur les longs vols (voir `timing`).
        self.shown += frame_dt.min(0.25);
        let target = timing::flight_sim_at(self.shown);
        self.accumulator = target - self.ticks as f32 * cfg.dt;
        while self.accumulator >= cfg.dt && !self.world.is_idle() {
            self.accumulator -= cfg.dt;
            self.ticks += 1;
            self.prev.clone_from(&self.world.arrows);
            self.prev_animals.clone_from(&self.world.animals);
            self.prev_toys.clone_from(&self.world.toys);
            let known = self.world.arrows.len();
            let known_events = events.len();
            events.extend(self.world.step(cfg));
            for event in &events[known_events..] {
                self.effects.add(event, &self.world);
                sound::event(event, &self.world);
            }
            sound::whistles(&self.prev, &self.world);
            sound::take_offs(&self.prev_animals, &self.world);
            sound::shot(&self.world, known);
            self.planted.resize(self.world.arrows.len(), f32::INFINITY);
            self.resting_for
                .resize(self.world.arrows.len(), f32::INFINITY);
            for (i, was) in self.prev.iter().enumerate() {
                let now = self.world.arrows[i].state;
                if was.is_moving() && now == ArrowState::Stuck {
                    self.resting_for[i] = 0.0;
                }
                if was.state == ArrowState::Flying && now == ArrowState::Stuck {
                    self.planted[i] = 0.0;
                }
            }
            // Flèches parties pendant ce pas (rafale) : leur trace commence.
            for i in known..self.world.arrows.len() {
                self.trails.push((i, Vec::new()));
            }
            for (i, trail) in &mut self.trails {
                let a = &self.world.arrows[*i];
                // Plantée dans un cube, elle bouge avec lui sans laisser de trace.
                let landed = self.prev.get(*i).is_none_or(Arrow::is_moving);
                if a.is_moving() || (landed && trail.last() != Some(&a.pos)) {
                    trail.push(a.pos);
                }
            }
        }
        if self.world.is_idle() {
            self.prev.clone_from(&self.world.arrows);
            self.prev_animals.clone_from(&self.world.animals);
            self.prev_toys.clone_from(&self.world.toys);
            self.restart_clock();
        }
        events
    }

    /// Flèches à afficher, interpolées entre le pas précédent et le pas courant.
    ///
    /// La simulation tourne à 60 pas/s alors que l'écran peut rafraîchir plus
    /// vite ou de façon irrégulière : sans interpolation, la flèche saccade.
    pub fn displayed_arrows(&self, cfg: &Config) -> Vec<Arrow> {
        let alpha = (self.accumulator / cfg.dt).clamp(0.0, 1.0);
        self.world
            .arrows
            .iter()
            .enumerate()
            .map(|(i, cur)| match self.prev.get(i) {
                // Carte Boucle : la flèche vient de passer d'un bord à
                // l'autre, on ne la fait pas traverser l'écran.
                Some(prev) if (cur.pos - prev.pos).length() > WRAP_JUMP => *cur,
                Some(prev) if cur.state == ArrowState::Flying => {
                    let dir = V::from_angle(prev.angle).lerp(V::from_angle(cur.angle), alpha);
                    Arrow {
                        pos: prev.pos.lerp(cur.pos, alpha),
                        angle: dir.angle(),
                        ..*cur
                    }
                }
                Some(prev) if cur.state == ArrowState::Falling => {
                    // Une flèche qui tournoie : on interpole aussi l'angle,
                    // par le plus court chemin.
                    let turn = (V::from_angle(cur.angle - prev.angle)).angle();
                    Arrow {
                        pos: prev.pos.lerp(cur.pos, alpha),
                        angle: prev.angle + turn * alpha,
                        ..*cur
                    }
                }
                prev => {
                    let age = self.planted.get(i).copied().unwrap_or(f32::INFINITY);
                    // Plantée dans un animal, elle tombe avec lui ; dans une
                    // planète, elle recule avec elle.
                    let pos = match prev {
                        Some(p) if p.in_animal.is_some() => self.between(p.pos, cur.pos, alpha),
                        _ => cur.pos + self.effects.sinking.at(&self.world, cur.pos),
                    };
                    // Dans un cube qui bouge, elle le suit sans à-coups.
                    let (pos, angle) = match prev {
                        Some(p) if p.state == ArrowState::Stuck && self.world.toys_moving() => {
                            let turn = V::from_angle(cur.angle - p.angle).angle();
                            (p.pos.lerp(cur.pos, alpha), p.angle + turn * alpha)
                        }
                        _ => (pos, cur.angle),
                    };
                    Arrow {
                        pos,
                        angle: angle + quiver(age),
                        ..*cur
                    }
                }
            })
            .collect()
    }

    /// Flammes des flèches affichées `arrows` : pointe et taille (0 à 1).
    pub fn arrow_flames(&self, arrows: &[Arrow]) -> Vec<(V, f32)> {
        let size = |i: usize, a: &Arrow| match a.state {
            ArrowState::Gone => 0.0,
            ArrowState::Stuck => {
                let age = self.resting_for.get(i).copied().unwrap_or(f32::INFINITY);
                (1.6 - age / 2.0).clamp(0.0, 1.0)
            }
            _ => 1.0,
        };
        (arrows.iter().enumerate())
            .filter(|(_, a)| a.lit)
            .map(|(i, a)| (a.pos, size(i, a)))
            .filter(|f| f.1 > 0.0)
            .collect()
    }

    /// Animaux à afficher, interpolés comme les flèches.
    pub fn displayed_animals(&self) -> Vec<Shown> {
        let tick = self.world.tick;
        let idle = self.world.is_idle();
        let alpha = (self.accumulator * TICK_RATE).clamp(0.0, 1.0);
        let shown = |i: usize, a: &Animal, tick: u64, part: f32| Shown {
            hidden: self.hidden[i],
            dead_for: self.dead_for[i],
            ..Shown::new(a, tick, part, self.drift[i], self.slide[i])
        };
        (self.world.animals.iter().enumerate())
            .map(|(i, a)| {
                if !idle {
                    let now = shown(i, a, tick, 0.0);
                    let from = self.prev_animals[i].center(tick.saturating_sub(1), 0.0);
                    return Shown {
                        at: self.between(from, a.center(tick, 0.0), alpha) + self.drift[i],
                        ..now
                    };
                }
                let steps = self.resting * TICK_RATE;
                let mut now = shown(i, a, tick + steps as u64, steps.fract());
                if a.kind == AnimalKind::Rabbit && a.is_hidden() && self.hidden[i] == 0.0 {
                    // Il court jusqu'à son terrier, en suivant le sol.
                    let floor = self.world.terrain.height_at(now.at.x) + RABBIT_BODY;
                    let leap = (now.at.x / LEAP * PI).sin().abs();
                    // Le premier et le dernier bond sont plus petits.
                    let near = (self.drift[i].x.abs() / LEAP).min(1.0);
                    now.at.y = floor + LEAP_HEIGHT * leap * near;
                    now.running = true;
                }
                now
            })
            .collect()
    }

    /// Boules et cubes à afficher, interpolés comme les flèches.
    pub fn displayed_toys(&self) -> Vec<Toy> {
        let alpha = (self.accumulator * TICK_RATE).clamp(0.0, 1.0);
        (self.world.toys.iter().zip(&self.prev_toys))
            .map(|(cur, prev)| Toy {
                pos: prev.pos.lerp(cur.pos, alpha),
                angle: prev.angle + (cur.angle - prev.angle) * alpha,
                ..*cur
            })
            .collect()
    }

    /// Entre `a` et `b` ; sur Boucle, par-dessus le bord s'il le faut.
    fn between(&self, a: V, b: V, alpha: f32) -> V {
        let step = b - a;
        a + self.world.wrap.map_or(step, |w| w.shortest(step)) * alpha
    }

    /// Fait `change` sans que les animaux ne sautent à l'écran : ils glissent
    /// vers leur nouvelle place.
    fn smoothly(&mut self, change: impl FnOnce(&mut Self)) {
        let before = self.displayed_animals();
        change(self);
        let after = self.displayed_animals();
        for (d, (b, a)) in self.drift.iter_mut().zip(before.iter().zip(&after)) {
            let gap = b.at - a.at;
            *d += self.world.wrap.map_or(gap, |w| w.shortest(gap));
        }
    }

    /// Prend `world`. Dans la même manche, les animaux restent où on les voit.
    fn take(&mut self, world: World) {
        let same = world.seed == self.world.seed && world.animals.len() == self.drift.len();
        if same {
            self.smoothly(|f| {
                f.prev_animals.clone_from(&world.animals);
                f.prev_toys.clone_from(&world.toys);
                f.world = world;
                f.resting = 0.0;
                f.restart_clock();
            });
        } else {
            let planted = std::mem::take(&mut self.planted);
            let resting_for = std::mem::take(&mut self.resting_for);
            let trails = std::mem::take(&mut self.trails);
            *self = Self {
                planted,
                resting_for,
                trails,
                ..Self::new(world)
            };
        }
    }

    /// Entraînement, sans tour à finir : les lapins en plein bond se posent.
    pub fn settle(&mut self, cfg: &Config) {
        self.smoothly(|f| f.world.settle(cfg));
    }

    /// Fin du tour (voir `World::end_turn`).
    pub fn end_turn(&mut self, cfg: &Config) {
        let archers = self.world.archers.clone();
        self.smoothly(|f| f.world.end_turn(cfg));
        sound::teleports(&archers, &self.world);
    }

    /// Reprend le monde du match (vent, ballons, positions du tour suivant)
    /// en gardant les traces du dernier tir.
    pub fn sync(&mut self, world: World) {
        self.prev = world.arrows.clone();
        if world.arrows.len() != self.world.arrows.len() {
            // D'autres flèches : on ne sait plus lesquelles vibraient.
            self.planted.clear();
        }
        self.take(world);
    }

    /// Repart d'un monde vierge de trace (nouvelle carte ou flèches retirées).
    pub fn reset(&mut self, world: World) {
        self.prev = world.arrows.clone();
        self.trails.clear();
        self.planted.clear();
        self.take(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ballistic_core::ArrowKind;

    #[test]
    fn animals_never_jump_on_screen() {
        let cfg = Config::default();
        let world = World::duel(4, &cfg);
        let mut flight = Flight::new(world);
        let mut last = flight.displayed_animals();
        let mut check = |flight: &Flight, what: &str| {
            let now = flight.displayed_animals();
            for (a, b) in last.iter().zip(&now) {
                let step = (a.at - b.at).length();
                assert!(step < 0.6, "{what} : saut de {step} m");
            }
            last = now;
        };
        for turn in 0..4 {
            for _ in 0..100 {
                flight.animate(0.016);
                check(&flight, "visée");
            }
            flight.reset(flight.world.clone());
            check(&flight, "départ");
            let shot = Shot {
                angle: 0.5 + turn as f32 * 0.2,
                power: 0.5,
            };
            flight.fire(0, shot, &cfg);
            check(&flight, "tir");
            while !flight.is_idle() {
                flight.animate(0.016);
                flight.update(0.016, &cfg);
                check(&flight, "vol");
            }
            flight.end_turn(&cfg);
            check(&flight, "fin");
            flight.sync(flight.world.clone());
            check(&flight, "tour suivant");
        }
    }

    #[test]
    fn explosion_damage_shows_before_the_turn_ends() {
        let cfg = Config::default();
        let mut world = World::duel(5, &cfg);
        world.arrow_kind = Some(ArrowKind::Explosive);
        let mut early = false;
        for i in 0..400 {
            let shot = Shot {
                angle: 0.1 + (i / 20) as f32 * 0.05,
                power: 0.3 + (i % 20) as f32 * 0.035,
            };
            let mut flight = Flight::new(world.clone());
            flight.fire(0, shot, &cfg);
            // Une autre flèche, tirée très haut, prolonge le tour.
            let high = Shot {
                angle: 1.5,
                power: 1.0,
            };
            flight.fire(0, high, &cfg);
            while !flight.is_idle() {
                let burned = flight
                    .update(cfg.dt, &cfg)
                    .iter()
                    .any(|e| matches!(e, Event::Burned { archer: 1, .. }));
                if burned && !flight.is_idle() {
                    assert_eq!(flight.world.archers[1].hp, cfg.archer_hp);
                    assert_eq!(flight.displayed_hp(1), cfg.archer_hp - 1);
                    early = true;
                    break;
                }
            }
            if early {
                break;
            }
        }
        assert!(early, "aucun tir n'a brûlé l'adversaire");
    }
}
