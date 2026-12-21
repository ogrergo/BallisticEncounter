//! Ce qu'on choisit dans le salon : une carte, un mode de jeu, et chacun son
//! personnage (voir [`Character`](crate::Character)).
//!
//! Une carte apporte ses propres réglages (vent, roche, obstacles… voir
//! [`MapKind::preset`]) ; un mode de jeu est un lot de règles, la façon de
//! jouer sur cette carte. Les deux donnent les [`Rules`] du match.

use crate::{MapKind, Mechanic, Rules};

/// Façon de jouer sur la carte : un lot de modificateurs (voir
/// [`Mechanic::MODIFIERS`]). Les modificateurs restent visibles et
/// modifiables dans le salon : dès qu'ils ne correspondent plus à un mode,
/// c'est le mode [`GameMode::Custom`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    /// Un point de vie chacun, une flèche spéciale tirée au sort à chaque
    /// manche, la même pour tous, et le crescendo : une flèche de plus par
    /// tir tous les 5 tirs.
    #[default]
    Deathmatch,
    /// Trois points de vie ; des ballons à percer donnent des flèches spéciales.
    Balloons,
    /// Les modificateurs choisis à la main.
    Custom,
}

impl GameMode {
    /// Tous les modes, dans l'ordre du salon.
    pub const ALL: [GameMode; 3] = [GameMode::Deathmatch, GameMode::Balloons, GameMode::Custom];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            GameMode::Deathmatch => "deathmatch",
            GameMode::Balloons => "balloons",
            GameMode::Custom => "custom",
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
            GameMode::Custom => "Perso",
        }
    }

    /// Les modificateurs du mode ; `None` pour [`GameMode::Custom`], qui
    /// garde ceux déjà cochés.
    pub fn preset(self) -> Option<Rules> {
        let list: &[Mechanic] = match self {
            GameMode::Deathmatch => &[
                Mechanic::SuddenDeath,
                Mechanic::Crescendo,
                Mechanic::ExplosiveArrow,
                Mechanic::TeleportArrow,
                Mechanic::BouncyArrow,
                Mechanic::ShotgunArrow,
                Mechanic::BoomerangArrow,
                Mechanic::BlackHoleArrow,
            ],
            // Sans flèche cochée, les ballons donnent toutes les flèches spéciales.
            GameMode::Balloons => &[Mechanic::Balloons],
            GameMode::Custom => return None,
        };
        let mut rules = Rules::default();
        for &m in list {
            rules.set(m, true);
        }
        Some(rules)
    }

    /// Le mode qui correspond à ces modificateurs.
    pub fn of(mods: &Rules) -> Self {
        let mods = only_modifiers(mods);
        Self::ALL
            .into_iter()
            .find(|m| m.preset() == Some(mods))
            .unwrap_or(GameMode::Custom)
    }

    /// Place dans [`GameMode::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or(0)
    }
}

/// Les seuls modificateurs de `rules` (sans carte ni mécanique de carte).
fn only_modifiers(rules: &Rules) -> Rules {
    let mut mods = Rules::default();
    for m in Mechanic::MODIFIERS {
        mods.set(m, rules.is_on(m));
    }
    mods
}

/// Les choix communs du salon : carte (et sa graine) et modificateurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub map: MapKind,
    /// Graine de la carte choisie (voir [`Rules::map_seed`]).
    pub map_seed: Option<u64>,
    /// Modificateurs cochés (seulement ceux de [`Mechanic::MODIFIERS`] ;
    /// la carte apporte les siens).
    pub mods: Rules,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            map: MapKind::default(),
            map_seed: None,
            mods: GameMode::default().preset().unwrap_or_default(),
        }
    }
}

impl Settings {
    /// Depuis les identifiants reçus du serveur : une carte inconnue donne
    /// la carte par défaut ; les modificateurs inconnus sont ignorés.
    pub fn from_ids<S: AsRef<str>>(map: &str, mods: &[S], map_seed: Option<u64>) -> Self {
        Self {
            map: MapKind::from_id(map).unwrap_or_default(),
            map_seed,
            mods: only_modifiers(&Rules::from_ids(mods)),
        }
    }

    /// Le mode de jeu, d'après les modificateurs cochés.
    pub fn mode(&self) -> GameMode {
        GameMode::of(&self.mods)
    }

    /// Passe au mode `mode` (sans effet pour [`GameMode::Custom`]).
    pub fn set_mode(&mut self, mode: GameMode) {
        if let Some(mods) = mode.preset() {
            self.mods = mods;
        }
    }

    /// Coche ou décoche un modificateur ; renvoie `false` (et ne fait rien)
    /// si ce n'en est pas un.
    pub fn set_modifier(&mut self, m: Mechanic, on: bool) -> bool {
        if !Mechanic::MODIFIERS.contains(&m) {
            return false;
        }
        self.mods.set(m, on);
        true
    }

    /// Les règles du match : celles de la carte, puis les modificateurs. En
    /// carte aléatoire, les réglages de la carte tirée s'ajoutent à chaque
    /// manche (voir `World::duel`).
    pub fn rules(&self) -> Rules {
        let mut rules = only_modifiers(&self.mods)
            .with_map(self.map)
            .with_map_seed(self.map_seed);
        for &m in self.map.preset() {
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
        let s = Settings::from_ids("cube", &["balloons", "wind", "?"], Some(3));
        assert_eq!(
            (s.map, s.mode(), s.map_seed),
            (MapKind::Cube, GameMode::Balloons, Some(3))
        );
        // Le vent vient de la carte, pas des modificateurs.
        assert!(!s.mods.is_on(Mechanic::Wind));
        let d = Settings::from_ids::<&str>("?", &[], None);
        assert_eq!((d.map, d.mode()), (MapKind::Hills, GameMode::Custom));
        assert_eq!(Settings::default().mode(), GameMode::Deathmatch);
    }

    #[test]
    fn modes_are_presets_of_the_modifiers() {
        let mut s = Settings::default();
        s.set_mode(GameMode::Balloons);
        assert_eq!(s.mode(), GameMode::Balloons);
        // Cocher une case de plus : mode perso, et « Perso » garde les cases.
        assert!(s.set_modifier(Mechanic::SuddenDeath, true));
        assert_eq!(s.mode(), GameMode::Custom);
        s.set_mode(GameMode::Custom);
        assert!(s.mods.is_on(Mechanic::SuddenDeath) && s.mods.is_on(Mechanic::Balloons));
        // La décocher : on retombe sur Ballons.
        s.set_modifier(Mechanic::SuddenDeath, false);
        assert_eq!(s.mode(), GameMode::Balloons);
        // Les réglages de carte ne sont pas des modificateurs.
        assert!(!s.set_modifier(Mechanic::Wind, true));
        assert_eq!(s.mode(), GameMode::Balloons);
    }

    #[test]
    fn deathmatch_is_one_life_and_a_random_special_arrow() {
        let cfg = Settings::default().config_for(2);
        assert_eq!(cfg.archer_hp, 1);
        assert_eq!(cfg.crescendo_every, 5);
        assert_eq!(cfg.crescendo_max, 8);
        assert_eq!(cfg.balloons, 0);
        assert_eq!(cfg.arsenal.len(), 6);
        assert!(!cfg.arsenal.contains(&ArrowKind::Normal));
    }

    #[test]
    fn the_map_brings_its_settings() {
        let hills = Settings {
            mods: Rules::default(),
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
        let mut balloons = hills;
        balloons.set_mode(GameMode::Balloons);
        assert!(balloons.config_for(2).balloons > 0);
    }

    #[test]
    fn a_random_map_brings_the_settings_of_the_map_drawn() {
        let settings = Settings {
            map: MapKind::Random,
            map_seed: None,
            mods: Rules::default(),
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
