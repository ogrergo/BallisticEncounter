//! Animation d'un tour : fait avancer un `World` à pas fixe et interpole
//! l'affichage des flèches entre deux pas.

use ballistic_core::{Arrow, ArrowState, Config, Event, Shot, Vec2 as V, World};

/// Le vol est joué un peu plus vite que le temps réel (même trajectoire).
pub const FLIGHT_TIME_SCALE: f32 = 1.3;

pub struct Flight {
    pub world: World,
    /// Flèches au pas précédent, pour interpoler l'affichage.
    prev: Vec<Arrow>,
    /// Trajet de chaque flèche tirée pendant ce tour.
    pub trails: Vec<(usize, Vec<V>)>,
    /// Temps de simulation en retard sur l'affichage (s).
    accumulator: f32,
}

impl Flight {
    pub fn new(world: World) -> Self {
        let prev = world.arrows.clone();
        Self {
            world,
            prev,
            trails: Vec::new(),
            accumulator: 0.0,
        }
    }

    /// Tire une flèche et commence sa trace.
    pub fn fire(&mut self, owner: usize, shot: Shot, cfg: &Config) {
        let i = self.world.fire(owner, shot, cfg);
        self.prev = self.world.arrows.clone();
        self.trails.push((i, vec![self.world.arrows[i].pos]));
        self.accumulator = 0.0;
    }

    pub fn is_idle(&self) -> bool {
        self.world.is_idle()
    }

    /// Avance la simulation du temps écoulé. Renvoie les événements survenus.
    pub fn update(&mut self, frame_dt: f32, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        // Pas fixe : la simulation ne dépend pas du nombre d'images par seconde.
        self.accumulator += (frame_dt * FLIGHT_TIME_SCALE).min(0.25);
        while self.accumulator >= cfg.dt && !self.world.is_idle() {
            self.accumulator -= cfg.dt;
            self.prev.clone_from(&self.world.arrows);
            events.extend(self.world.step(cfg));
            for (i, trail) in &mut self.trails {
                let a = &self.world.arrows[*i];
                if a.is_moving() || trail.last() != Some(&a.pos) {
                    trail.push(a.pos);
                }
            }
        }
        if self.world.is_idle() {
            self.prev.clone_from(&self.world.arrows);
            self.accumulator = 0.0;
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
                Some(prev) if cur.state == ArrowState::Flying => {
                    let dir = V::from_angle(prev.angle).lerp(V::from_angle(cur.angle), alpha);
                    Arrow {
                        pos: prev.pos.lerp(cur.pos, alpha),
                        angle: dir.angle(),
                        ..*cur
                    }
                }
                Some(prev) if cur.state == ArrowState::Falling => Arrow {
                    pos: prev.pos.lerp(cur.pos, alpha),
                    ..*cur
                },
                _ => *cur,
            })
            .collect()
    }

    /// Repart d'un monde vierge de trace (nouvelle carte ou flèches retirées).
    pub fn reset(&mut self, world: World) {
        *self = Self::new(world);
    }
}
