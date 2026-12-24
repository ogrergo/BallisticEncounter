//! Animation d'un tour : fait avancer un `World` à pas fixe et interpole
//! l'affichage des flèches entre deux pas.

use ballistic_core::{Arrow, ArrowState, Config, Event, Shot, Vec2 as V, World};
use ballistic_proto::timing;

/// Au-delà de ce déplacement (m) en un pas, c'est un saut d'un bord à l'autre.
const WRAP_JUMP: f32 = 8.0;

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
        Self {
            world,
            prev,
            trails: Vec::new(),
            shown: 0.0,
            ticks: 0,
            accumulator: 0.0,
            planted: Vec::new(),
        }
    }

    /// À appeler à chaque image, même quand plus rien ne vole : fait vibrer
    /// les flèches qui viennent de se planter.
    pub fn animate(&mut self, frame_dt: f32) {
        for age in &mut self.planted {
            *age += frame_dt;
        }
    }

    /// Tire (avec la rafale éventuelle) et commence la trace de la flèche.
    pub fn fire(&mut self, owner: usize, shot: Shot, cfg: &Config) {
        let known = self.world.arrows.len();
        self.world.launch(owner, shot, cfg);
        self.prev = self.world.arrows.clone();
        // Une flèche shotgun en lance plusieurs : une trace pour chacune.
        for i in known..self.world.arrows.len() {
            self.trails.push((i, vec![self.world.arrows[i].pos]));
        }
        self.restart_clock();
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
            let known = self.world.arrows.len();
            events.extend(self.world.step(cfg));
            self.planted.resize(self.world.arrows.len(), f32::INFINITY);
            for (i, was) in self.prev.iter().enumerate() {
                let now = self.world.arrows[i].state;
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
                if a.is_moving() || trail.last() != Some(&a.pos) {
                    trail.push(a.pos);
                }
            }
        }
        if self.world.is_idle() {
            self.prev.clone_from(&self.world.arrows);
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
                _ => {
                    let age = self.planted.get(i).copied().unwrap_or(f32::INFINITY);
                    Arrow {
                        angle: cur.angle + quiver(age),
                        ..*cur
                    }
                }
            })
            .collect()
    }

    /// Reprend le monde du match (vent, ballons, positions du tour suivant)
    /// en gardant les traces du dernier tir.
    pub fn sync(&mut self, world: World) {
        self.prev = world.arrows.clone();
        if world.arrows.len() != self.world.arrows.len() {
            // D'autres flèches : on ne sait plus lesquelles vibraient.
            self.planted.clear();
        }
        self.world = world;
        self.restart_clock();
    }

    /// Repart d'un monde vierge de trace (nouvelle carte ou flèches retirées).
    pub fn reset(&mut self, world: World) {
        *self = Self::new(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ballistic_core::ArrowKind;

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
