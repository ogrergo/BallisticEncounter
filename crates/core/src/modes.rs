//! Ce qu'on choisit dans le salon : une carte, un mode de jeu, et chacun son
//! personnage (voir [`Character`](crate::Character)).
//!
//! Un mode de jeu est un lot de règles, la façon de jouer sur la carte. Les
//! options (le vent, voir [`Mechanic::OPTIONS`]) se cochent en plus, quel
//! que soit le mode ; choisir une carte coche les siennes (voir
//! [`MapKind::preset`]). Les obstacles et la roche viennent toujours avec
//! la carte ([`MapKind::features`]). Le tout donne les [`Rules`] du match.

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

/// Les seules mécaniques de `list` dans `rules` (sans carte).
fn only(rules: &Rules, list: &[Mechanic]) -> Rules {
    let mut kept = Rules::default();
    for &m in list {
        kept.set(m, rules.is_on(m));
    }
    kept
}

/// Les seuls modificateurs de `rules` (sans options ni carte).
fn only_modifiers(rules: &Rules) -> Rules {
    only(rules, &Mechanic::MODIFIERS)
}

/// Peut-on cocher `m` dans le salon (modificateur ou option) ?
fn checkable(m: Mechanic) -> bool {
    Mechanic::MODIFIERS.contains(&m) || Mechanic::OPTIONS.contains(&m)
}

/// Les seules cases du salon de `rules` : modificateurs et options.
fn only_checkable(rules: &Rules) -> Rules {
    let mut kept = only_modifiers(rules);
    for m in Mechanic::OPTIONS {
        kept.set(m, rules.is_on(m));
    }
    kept
}

/// Les choix communs du salon : carte (et sa graine), modificateurs et
/// options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub map: MapKind,
    /// Graine de la carte choisie (voir [`Rules::map_seed`]).
    pub map_seed: Option<u64>,
    /// Cases cochées : modificateurs ([`Mechanic::MODIFIERS`], ils font
    /// le mode) et options ([`Mechanic::OPTIONS`]).
    pub mods: Rules,
}

impl Default for Settings {
    fn default() -> Self {
        let mut settings = Self {
            map: MapKind::default(),
            map_seed: None,
            mods: GameMode::default().preset().unwrap_or_default(),
        };
        settings.set_map(MapKind::default());
        settings
    }
}

impl Settings {
    /// Depuis les identifiants reçus du serveur : une carte inconnue donne
    /// la carte par défaut ; les cases inconnues sont ignorées.
    pub fn from_ids<S: AsRef<str>>(map: &str, mods: &[S], map_seed: Option<u64>) -> Self {
        Self {
            map: MapKind::from_id(map).unwrap_or_default(),
            map_seed,
            mods: only_checkable(&Rules::from_ids(mods)),
        }
    }

    /// Le mode de jeu, d'après les modificateurs cochés.
    pub fn mode(&self) -> GameMode {
        GameMode::of(&self.mods)
    }

    /// Passe au mode `mode` (sans effet pour [`GameMode::Custom`]). Les
    /// options restent comme elles sont.
    pub fn set_mode(&mut self, mode: GameMode) {
        if let Some(mods) = mode.preset() {
            let mut next = mods;
            for m in Mechanic::OPTIONS {
                next.set(m, self.mods.is_on(m));
            }
            self.mods = next;
        }
    }

    /// Passe à la carte `map` et coche ses options par défaut (voir
    /// [`MapKind::preset`]), décoche les autres. Les modificateurs ne
    /// bougent pas.
    pub fn set_map(&mut self, map: MapKind) {
        self.map = map;
        for m in Mechanic::OPTIONS {
            self.mods.set(m, map.preset().contains(&m));
        }
    }

    /// Coche ou décoche un modificateur ou une option ; renvoie `false` (et
    /// ne fait rien) si ce n'est ni l'un ni l'autre.
    pub fn set_modifier(&mut self, m: Mechanic, on: bool) -> bool {
        if !checkable(m) {
            return false;
        }
        self.mods.set(m, on);
        true
    }

    /// Les règles du match : la carte (avec ses obstacles et sa roche), les
    /// modificateurs et les options.
    pub fn rules(&self) -> Rules {
        let mut rules = only_checkable(&self.mods)
            .with_map(self.map)
            .with_map_seed(self.map_seed);
        for m in self.map.features() {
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
        // Le vent est une option : il ne change pas le mode.
        assert!(s.mods.is_on(Mechanic::Wind));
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
    }

    #[test]
    fn options_do_not_change_the_mode() {
        let mut s = Settings::default();
        assert!(s.mods.is_on(Mechanic::Wind), "Collines : vent par défaut");
        assert_eq!(s.mode(), GameMode::Deathmatch);
        assert!(s.set_modifier(Mechanic::Wind, false));
        assert_eq!(s.mode(), GameMode::Deathmatch);
        // Obstacles et roche font partie de la carte : pas de case.
        assert!(!s.set_modifier(Mechanic::RockBounce, false));
        assert!(!s.set_modifier(Mechanic::Obstacles, false));
        // Changer de mode garde les options.
        s.set_mode(GameMode::Balloons);
        assert!(!s.mods.is_on(Mechanic::Wind));
        let cfg = s.config_for(2);
        assert_eq!(cfg.wind_max, 0.0);
        assert!(cfg.obstacles > 0 && cfg.rock_zones > 0);
        // Choisir une carte coche ses options.
        s.set_map(MapKind::Mountain);
        assert!(s.mods.is_on(Mechanic::Wind));
        assert_eq!(s.config_for(2).obstacles, 0);
        assert_eq!(s.mode(), GameMode::Balloons);
        // Du vent sur une carte qui n'en a pas d'office ; la grotte garde
        // ses obstacles.
        s.set_map(MapKind::Cave);
        s.set_modifier(Mechanic::Wind, true);
        let cfg = s.config_for(2);
        assert!(cfg.wind_max > 0.0 && cfg.obstacles > 0 && cfg.rock_zones == 0);
    }

    #[test]
    fn deathmatch_is_one_life_and_a_random_special_arrow() {
        let cfg = Settings::default().config_for(2);
        assert_eq!(cfg.archer_hp, 1);
        assert_eq!(cfg.crescendo_every, 5);
        assert_eq!(cfg.crescendo_max, 8);
        assert_eq!(cfg.balloons, 0);
        assert_eq!(cfg.arsenal.len(), 5);
        assert!(!cfg.arsenal.contains(&ArrowKind::Normal));
    }

    #[test]
    fn the_map_brings_its_settings() {
        let mut hills = Settings {
            mods: Rules::default(),
            ..Settings::default()
        };
        hills.set_map(MapKind::Hills);
        let cfg = hills.config_for(2);
        assert!(cfg.wind_max > 0.0 && cfg.obstacles > 0 && cfg.rock_zones > 0);
        assert_eq!(cfg.archer_hp, crate::Config::default().archer_hp);
        let mut planets = hills;
        planets.set_map(MapKind::Planets);
        let cfg = planets.config_for(2);
        assert_eq!((cfg.wind_max, cfg.obstacles), (0.0, 0));
        let mut balloons = hills;
        balloons.set_mode(GameMode::Balloons);
        assert!(balloons.config_for(2).balloons > 0);
    }

    #[test]
    fn a_random_map_keeps_the_options_and_the_drawn_map_features() {
        let mut settings = Settings {
            mods: Rules::default(),
            ..Settings::default()
        };
        settings.set_map(MapKind::Random);
        settings.set_modifier(Mechanic::Wind, true);
        let cfg = settings.config_for(2);
        let mut seen_hills = false;
        for seed in 0..60 {
            let world = crate::World::duel(seed, &cfg);
            seen_hills |= world.map == MapKind::Hills;
            // Du vent partout où la gravité tire vers le bas ; la roche
            // seulement sur la carte qui en a (Collines).
            assert_eq!(
                world.wind_max > 0.0,
                world.gravity == crate::Gravity::Down,
                "{:?}",
                world.map
            );
            assert_eq!(
                !world.rock_zones.is_empty(),
                world.map == MapKind::Hills,
                "{:?}",
                world.map
            );
        }
        assert!(seen_hills);
    }
}
