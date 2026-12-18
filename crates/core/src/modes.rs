//! Ce qu'on choisit dans le salon : une carte, un mode de jeu, et chacun son
//! personnage (voir [`Character`](crate::Character)).
//!
//! Une carte apporte ses propres réglages (vent, roche, obstacles… voir
//! [`MapKind::preset`]) ; un mode de jeu est un lot de règles, la façon de
//! jouer sur cette carte. Les deux donnent les [`Rules`] du match.

use crate::{MapKind, Mechanic, Rules};

/// Façon de jouer sur la carte : un lot de mécaniques.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    /// Un point de vie chacun, et une flèche spéciale tirée au sort à chaque
    /// manche, la même pour tous.
    #[default]
    Deathmatch,
    /// Trois points de vie ; des ballons à percer donnent des flèches spéciales.
    Balloons,
    /// Trois points de vie, flèches normales : le jeu d'origine.
    Classic,
}

impl GameMode {
    /// Tous les modes, dans l'ordre du salon.
    pub const ALL: [GameMode; 3] = [GameMode::Deathmatch, GameMode::Balloons, GameMode::Classic];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            GameMode::Deathmatch => "deathmatch",
            GameMode::Balloons => "balloons",
            GameMode::Classic => "classic",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Nom affiché dans le salon (sans accents).
    pub fn name(self) -> &'static str {
        match self {
            GameMode::Deathmatch => "Deathmatch",
            GameMode::Balloons => "Ballons",
            GameMode::Classic => "Classique",
        }
    }

    /// Une ligne d'explication, sous le nom.
    pub fn description(self) -> &'static str {
        match self {
            GameMode::Deathmatch => "1 PV chacun, une fleche speciale au hasard par manche",
            GameMode::Balloons => "3 PV, perce les ballons pour gagner des fleches",
            GameMode::Classic => "3 PV, fleches normales",
        }
    }

    /// Les mécaniques du mode.
    pub fn mechanics(self) -> &'static [Mechanic] {
        match self {
            GameMode::Deathmatch => &[
                Mechanic::SuddenDeath,
                Mechanic::ExplosiveArrow,
                Mechanic::TeleportArrow,
                Mechanic::BouncyArrow,
                Mechanic::ShotgunArrow,
                Mechanic::BoomerangArrow,
            ],
            // Sans flèche cochée, les ballons donnent toutes les flèches spéciales.
            GameMode::Balloons => &[Mechanic::Balloons],
            GameMode::Classic => &[],
        }
    }

    /// Place dans [`GameMode::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or(0)
    }
}

/// Les choix communs du salon : carte (et sa graine) et mode de jeu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    pub map: MapKind,
    /// Graine de la carte choisie (voir [`Rules::map_seed`]).
    pub map_seed: Option<u64>,
    pub mode: GameMode,
}

impl Settings {
    /// Depuis les identifiants reçus du serveur : un identifiant inconnu
    /// donne la carte ou le mode par défaut.
    pub fn from_ids(map: &str, mode: &str, map_seed: Option<u64>) -> Self {
        Self {
            map: MapKind::from_id(map).unwrap_or_default(),
            map_seed,
            mode: GameMode::from_id(mode).unwrap_or_default(),
        }
    }

    /// Les règles du match : celles de la carte, puis celles du mode. En
    /// carte aléatoire, les réglages de la carte tirée s'ajoutent à chaque
    /// manche (voir `World::duel`).
    pub fn rules(&self) -> Rules {
        let mut rules = Rules::default()
            .with_map(self.map)
            .with_map_seed(self.map_seed);
        for &m in self.map.preset().iter().chain(self.mode.mechanics()) {
            rules.set(m, true);
        }
        rules
    }

    /// Configuration d'un match à `players` archers.
    pub fn config_for(&self, players: usize) -> crate::Config {
        self.rules().config_for(players)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ArrowKind;

    #[test]
    fn ids_round_trip() {
        for m in GameMode::ALL {
            assert_eq!(GameMode::from_id(m.id()), Some(m));
            assert_eq!(GameMode::ALL[m.index()], m);
        }
        let s = Settings::from_ids("cube", "classic", Some(3));
        assert_eq!(
            (s.map, s.mode, s.map_seed),
            (MapKind::Cube, GameMode::Classic, Some(3))
        );
        let d = Settings::from_ids("?", "?", None);
        assert_eq!((d.map, d.mode), (MapKind::Hills, GameMode::Deathmatch));
    }

    #[test]
    fn deathmatch_is_one_life_and_a_random_special_arrow() {
        let cfg = Settings::default().config_for(2);
        assert_eq!(cfg.archer_hp, 1);
        assert_eq!(cfg.balloons, 0);
        assert_eq!(cfg.arsenal.len(), 5);
        assert!(!cfg.arsenal.contains(&ArrowKind::Normal));
    }

    #[test]
    fn the_map_brings_its_settings() {
        let hills = Settings {
            mode: GameMode::Classic,
            ..Settings::default()
        };
        let cfg = hills.config_for(2);
        assert!(cfg.wind_max > 0.0 && cfg.obstacles > 0 && cfg.rock_zones > 0);
        assert_eq!(cfg.archer_hp, crate::Config::default().archer_hp);
        let planets = Settings {
            map: MapKind::Planets,
            ..hills
        };
        let cfg = planets.config_for(2);
        assert_eq!((cfg.wind_max, cfg.obstacles), (0.0, 0));
        let balloons = Settings {
            mode: GameMode::Balloons,
            ..hills
        };
        assert!(balloons.config_for(2).balloons > 0);
    }

    #[test]
    fn a_random_map_brings_the_settings_of_the_map_drawn() {
        let settings = Settings {
            map: MapKind::Random,
            map_seed: None,
            mode: GameMode::Classic,
        };
        let cfg = settings.config_for(2);
        assert_eq!(cfg.wind_max, 0.0);
        let mut seen_hills = false;
        for seed in 0..60 {
            let world = crate::World::duel(seed, &cfg);
            let hills = world.map == MapKind::Hills;
            seen_hills |= hills;
            assert_eq!(
                world.wind_max > 0.0,
                world.map.preset().contains(&Mechanic::Wind)
            );
            assert_eq!(hills, !world.rock_zones.is_empty(), "{:?}", world.map);
        }
        assert!(seen_hills);
    }
}
