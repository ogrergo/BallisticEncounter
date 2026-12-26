//! IA simple : trouve un bon tir, puis ajoute une erreur qui diminue à chaque
//! tour, comme un joueur qui corrige sa visée.

use crate::{ArrowState, Config, Rng, Shot, Stalactite, World};

/// Erreur de départ sur l'angle (radians, écart-type) : environ 6°.
const START_ANGLE_NOISE: f32 = 0.105;
/// Erreur de départ sur la puissance (écart-type).
const START_POWER_NOISE: f32 = 0.12;
/// À chaque tour, l'erreur est multipliée par ce facteur.
const NOISE_DECAY: f32 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct Ai {
    rng: Rng,
    /// Facteur d'erreur courant : 1 au début de la manche, puis diminue.
    pub noise: f32,
}

impl Ai {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            noise: 1.0,
        }
    }

    /// Nouvelle manche : nouvelle carte, l'IA repart avec sa plus grande erreur.
    pub fn new_round(&mut self) {
        self.noise = 1.0;
    }

    /// Choisit le tir de l'archer `me` contre l'archer `victim`.
    pub fn choose(&mut self, world: &World, me: usize, victim: usize, cfg: &Config) -> Shot {
        let ideal = best_shot(world, me, victim, cfg);
        let shot = Shot {
            angle: ideal.angle + self.rng.gaussian() * START_ANGLE_NOISE * self.noise,
            power: (ideal.power + self.rng.gaussian() * START_POWER_NOISE * self.noise)
                .clamp(0.0, 1.0),
        };
        self.noise *= NOISE_DECAY;
        shot
    }
}

/// Meilleur tir trouvé pour que `me` touche `victim`, en simulant avec le vrai
/// moteur : une grille grossière, puis un affinage autour du meilleur.
///
/// L'IA ignore les tirs adverses (ils sont secrets) mais tient compte du terrain
/// et des flèches plantées, puisqu'elle simule sur le vrai monde.
pub fn best_shot(world: &World, me: usize, victim: usize, cfg: &Config) -> Shot {
    if !world.bodies.is_empty() {
        return best_shot_around(world, me, victim, cfg);
    }
    // Angles mesurés vers l'adversaire, puis retournés si on tire vers la gauche.
    let toward_right = world.archers[victim].pos.x >= world.archers[me].pos.x;
    let to_world = |deg: f32| {
        if toward_right {
            deg.to_radians()
        } else {
            (180.0 - deg).to_radians()
        }
    };

    let mut best = (f32::INFINITY, 45.0_f32, 1.0_f32);
    let try_shot = |deg: f32, power: f32, best: &mut (f32, f32, f32)| {
        let score = miss_distance(
            world,
            me,
            victim,
            Shot {
                angle: to_world(deg),
                power,
            },
            cfg,
        );
        if score < best.0 {
            *best = (score, deg, power);
        }
    };

    // Grille grossière : 5° à 80° tous les 2,5°, puissance de 0,3 à 1 tous les 0,05.
    for a in 0..=30 {
        for p in 0..=14 {
            try_shot(5.0 + 2.5 * a as f32, 0.3 + 0.05 * p as f32, &mut best);
        }
    }
    // Affinage autour du meilleur.
    let (_, deg0, pow0) = best;
    for a in -10..=10 {
        for p in -5..=5 {
            let power = (pow0 + 0.01 * p as f32).clamp(0.0, 1.0);
            try_shot(deg0 + 0.25 * a as f32, power, &mut best);
        }
    }
    Shot {
        angle: to_world(best.1),
        power: best.2,
    }
}

/// Même recherche sur une carte de corps solides (planètes, îles) : la
/// cible peut être dans n'importe quelle direction, on essaie donc tout le
/// tour, sauf les tirs droit dans son propre sol.
fn best_shot_around(world: &World, me: usize, victim: usize, cfg: &Config) -> Shot {
    let up = world.archers[me].up;
    let mut best = (f32::INFINITY, 0.0_f32, 1.0_f32);
    let try_shot = |deg: f32, power: f32, best: &mut (f32, f32, f32)| {
        let angle = deg.to_radians();
        let score = miss_distance(world, me, victim, Shot { angle, power }, cfg);
        if score < best.0 {
            *best = (score, deg, power);
        }
    };
    for a in 0..90 {
        let deg = 4.0 * a as f32;
        if crate::Vec2::from_angle(deg.to_radians()).dot(up) < -0.2 {
            continue;
        }
        for p in 0..=10 {
            try_shot(deg, 0.1 * p as f32, &mut best);
        }
    }
    let (_, deg0, pow0) = best;
    for a in -8..=8 {
        for p in -5..=5 {
            let power = (pow0 + 0.01 * p as f32).clamp(0.0, 1.0);
            try_shot(deg0 + 0.25 * a as f32, power, &mut best);
        }
    }
    Shot {
        angle: best.1.to_radians(),
        power: best.2,
    }
}

/// Plus petite distance (m) entre la pointe de la flèche et le centre de la
/// victime pendant le vol ; 0 si elle la touche.
fn miss_distance(world: &World, me: usize, victim: usize, shot: Shot, cfg: &Config) -> f32 {
    let mut w = world.clone();
    w.freeze_toys();
    let i = w.fire(me, shot, cfg);
    let center = w.archers[victim].hitbox(cfg).center();
    let mut closest = f32::INFINITY;
    // Pas plus de 8 s de vol simulé : une flèche en orbite ne compte plus.
    let mut steps = 0;
    // Une stalactite décrochée peut encore toucher après la flèche.
    let flying = |w: &World| w.arrows[i].state == ArrowState::Flying;
    let falling = |w: &World| w.stalactites.iter().any(Stalactite::is_moving);
    while (flying(&w) || falling(&w)) && steps < (8.0 / cfg.dt) as u32 {
        steps += 1;
        w.step(cfg);
        if w.pending_damage[victim] > 0 {
            return 0.0;
        }
        if flying(&w) {
            closest = closest.min((w.arrows[i].pos - center).length());
        }
    }
    closest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfect_aim_hits_almost_always() {
        let cfg = Config::default();
        let seeds = 0..60u64;
        let hits = seeds
            .clone()
            .filter(|&seed| {
                let mut w = World::duel(seed, &cfg);
                let shot = best_shot(&w, 1, 0, &cfg);
                w.play_turn(&[None, Some(shot)], &cfg).hp[0] < cfg.archer_hp
            })
            .count();
        assert!(hits >= 57, "{hits} touches sur 60");
    }

    #[test]
    fn error_shrinks_turn_after_turn() {
        let cfg = Config::default();
        let w = World::duel(9, &cfg);
        let ideal = best_shot(&w, 0, 1, &cfg);
        // Écart moyen à l'angle idéal au tour 1 puis au tour 4, sur 40 IA différentes.
        let (mut first, mut fourth) = (0.0, 0.0);
        for seed in 0..40 {
            let mut ai = Ai::new(seed);
            first += (ai.choose(&w, 0, 1, &cfg).angle - ideal.angle).abs();
            ai.choose(&w, 0, 1, &cfg);
            ai.choose(&w, 0, 1, &cfg);
            fourth += (ai.choose(&w, 0, 1, &cfg).angle - ideal.angle).abs();
        }
        assert!(fourth < first * 0.5, "tour 1 : {first}, tour 4 : {fourth}");
    }

    #[test]
    fn new_round_restores_the_initial_error() {
        let cfg = Config::default();
        let w = World::duel(3, &cfg);
        let mut ai = Ai::new(1);
        ai.choose(&w, 0, 1, &cfg);
        assert!(ai.noise < 1.0);
        ai.new_round();
        assert_eq!(ai.noise, 1.0);
    }
}
