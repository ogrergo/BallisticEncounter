//! Règles d'un match : tours, manches, chrono et score.
//!
//! `World` ne fait que la physique d'une manche ; `Match` décide quand tirer,
//! qui gagne la manche et qui gagne le match. Le client local et, plus tard, le
//! serveur pilotent tous les deux un `Match`.

use crate::{Config, Rng, Shot, TurnResult, World};

/// Où en est le match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Les joueurs règlent leur tir. Le chrono tourne.
    Preparing,
    /// La manche est finie. `winner` vaut `None` si elle est nulle.
    RoundOver { winner: Option<usize> },
    /// Le match est fini.
    MatchOver { winner: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    /// Graine du match : avec la liste des tirs, elle suffit à rejouer tout le match.
    pub seed: u64,
    /// Numéro de la manche en cours (0 pour la première).
    pub round: u32,
    /// Manches gagnées par chaque joueur.
    pub scores: Vec<u32>,
    /// Numéro du tour dans la manche (0 pour le premier).
    pub turn: u32,
    pub phase: Phase,
    pub world: World,
    /// Tirs déposés pour le tour en cours.
    pub shots: Vec<Option<Shot>>,
    /// Pas écoulés depuis le début de la préparation.
    pub prep_ticks: u32,
}

impl Match {
    /// Nouveau match à `cfg.players` joueurs.
    pub fn new(seed: u64, cfg: &Config) -> Self {
        let world = World::duel(round_seed(seed, 0), cfg);
        let n = world.archers.len();
        Self {
            seed,
            round: 0,
            scores: vec![0; n],
            turn: 0,
            phase: Phase::Preparing,
            world,
            shots: vec![None; n],
            prep_ticks: 0,
        }
    }

    pub fn players(&self) -> usize {
        self.world.archers.len()
    }

    /// Dépose (ou remplace) le tir d'un joueur pour le tour en cours.
    pub fn submit(&mut self, player: usize, shot: Shot) {
        if self.phase == Phase::Preparing && self.world.archers[player].is_alive() {
            self.shots[player] = Some(shot);
        }
    }

    /// Fait avancer le chrono de préparation d'un pas.
    pub fn tick(&mut self) {
        if self.phase == Phase::Preparing {
            self.prep_ticks = self.prep_ticks.saturating_add(1);
        }
    }

    /// Durée de la préparation, en pas.
    pub fn prep_ticks_max(cfg: &Config) -> u32 {
        libm::roundf(cfg.prep_time / cfg.dt) as u32
    }

    /// Temps de préparation restant (s).
    pub fn prep_remaining(&self, cfg: &Config) -> f32 {
        let left = Self::prep_ticks_max(cfg).saturating_sub(self.prep_ticks);
        left as f32 * cfg.dt
    }

    /// Vrai quand le tour peut partir : tous les vivants ont tiré, ou le chrono est fini.
    pub fn is_ready(&self, cfg: &Config) -> bool {
        if self.phase != Phase::Preparing {
            return false;
        }
        let all_in = self
            .world
            .archers
            .iter()
            .zip(&self.shots)
            .all(|(a, s)| !a.is_alive() || s.is_some());
        all_in || self.prep_ticks >= Self::prep_ticks_max(cfg)
    }

    /// Joue le tour avec les tirs déposés (un joueur sans tir ne tire pas),
    /// puis décide de la suite. Renvoie le résultat du tour pour l'animation.
    ///
    /// Le client peut rejouer l'animation sur une copie du `World` d'avant le
    /// tour, avec `fire` puis `step` : la simulation est déterministe.
    pub fn resolve_turn(&mut self, cfg: &Config) -> Option<TurnResult> {
        if self.phase != Phase::Preparing {
            return None;
        }
        let n = self.players();
        let shots = std::mem::replace(&mut self.shots, vec![None; n]);
        let result = self.world.play_turn(&shots, cfg);
        self.prep_ticks = 0;
        self.turn += 1;

        let alive: Vec<usize> = (0..self.players())
            .filter(|&i| self.world.archers[i].is_alive())
            .collect();
        if alive.len() <= 1 {
            let winner = alive.first().copied();
            if let Some(w) = winner {
                self.scores[w] += 1;
            }
            self.phase = match winner {
                Some(w) if self.scores[w] >= cfg.rounds_to_win => Phase::MatchOver { winner: w },
                _ => Phase::RoundOver { winner },
            };
        } else {
            self.world.new_turn(self.turn, cfg);
        }
        Some(result)
    }

    /// Passe à la manche suivante : nouvelle carte, PV pleins, flèches retirées.
    pub fn next_round(&mut self, cfg: &Config) {
        if let Phase::RoundOver { .. } = self.phase {
            self.round += 1;
            self.turn = 0;
            // La carte choisie dans le salon ne sert qu'à la première manche :
            // ensuite, une nouvelle carte à chaque manche.
            // En carte aléatoire, un autre type que celui de la manche d'avant.
            let seed = round_seed(self.seed, self.round);
            let fresh = Config {
                map_seed: None,
                map: cfg.map.pick(seed, Some(self.world.map)),
                ..cfg.clone()
            };
            self.world = World::duel(seed, &fresh);
            self.shots = vec![None; self.players()];
            self.prep_ticks = 0;
            self.phase = Phase::Preparing;
        }
    }
}

/// Graine de la manche `round`, dérivée de celle du match.
fn round_seed(seed: u64, round: u32) -> u64 {
    let mut rng = Rng::new(seed ^ (u64::from(round)).wrapping_mul(0xA24B_AED4_963E_E407));
    rng.next_u64()
}
