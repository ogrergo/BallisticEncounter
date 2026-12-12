//! Mécaniques optionnelles, activées dans le salon avant un duel en ligne.
//!
//! Une mécanique ne fait que modifier la [`Config`] du match : le serveur et
//! les deux clients en tirent la même configuration, la simulation reste
//! déterministe. Pour en ajouter une : une variante dans [`Mechanic`], son
//! texte, son [`Level`] (une nouvelle commence en [`Level::Dev`]) et son effet
//! dans [`Rules::config`].

use crate::{ArrowKind, Config, MapKind};

/// Qui voit une mécanique dans le salon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Validée : proposée à tout le monde.
    Public,
    /// En essai : proposée seulement en mode développeur.
    Dev,
}

/// Une mécanique qu'on peut activer ou non.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanic {
    /// Un vent horizontal, tiré au sort à chaque manche, pousse les flèches.
    Wind,
    /// Gravité réduite : tirs plus tendus et plus longs.
    LowGravity,
    /// Un seul point de vie : la première touche gagne la manche.
    SuddenDeath,
    /// La trajectoire prévue s'affiche pendant la visée.
    AimPreview,
    /// Seul le début de la trajectoire s'affiche pendant la visée.
    ShortPreview,
    /// Le vent change à chaque tour (active le vent).
    WindPerTurn,
    /// Des zones de roche renvoient les flèches au lieu de les planter.
    RockBounce,
    /// Rochers, murs et arbres entre les archers.
    Obstacles,
    /// Une seconde flèche part 0,3 s après la première, avec le même réglage.
    DoubleShot,
    /// Flèche lourde : plus lente, 2 dégâts.
    HeavyArrow,
    /// Flèche explosive : dégâts autour du point d'impact.
    ExplosiveArrow,
    /// Flèche de téléportation : le tireur apparaît où elle se plante.
    TeleportArrow,
    /// Flèche rebondissante : rebondit sur le sol et les obstacles.
    BouncyArrow,
    /// Ballons à percer : ils donnent une flèche spéciale.
    Balloons,
    /// Les flèches qui se percutent rebondissent et tournoient (sinon elles
    /// tombent à la verticale). Cochée par défaut.
    ArrowPhysics,
}

impl Mechanic {
    /// Toutes les mécaniques, dans l'ordre d'affichage du salon.
    pub const ALL: [Mechanic; 15] = [
        Mechanic::Wind,
        Mechanic::WindPerTurn,
        Mechanic::LowGravity,
        Mechanic::RockBounce,
        Mechanic::Obstacles,
        Mechanic::SuddenDeath,
        Mechanic::DoubleShot,
        Mechanic::AimPreview,
        Mechanic::ShortPreview,
        Mechanic::HeavyArrow,
        Mechanic::ExplosiveArrow,
        Mechanic::TeleportArrow,
        Mechanic::BouncyArrow,
        Mechanic::Balloons,
        Mechanic::ArrowPhysics,
    ];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            Mechanic::Wind => "wind",
            Mechanic::LowGravity => "low_gravity",
            Mechanic::SuddenDeath => "sudden_death",
            Mechanic::AimPreview => "aim_preview",
            Mechanic::ShortPreview => "short_preview",
            Mechanic::WindPerTurn => "wind_per_turn",
            Mechanic::RockBounce => "rock_bounce",
            Mechanic::Obstacles => "obstacles",
            Mechanic::DoubleShot => "double_shot",
            Mechanic::HeavyArrow => "heavy_arrow",
            Mechanic::ExplosiveArrow => "explosive_arrow",
            Mechanic::TeleportArrow => "teleport_arrow",
            Mechanic::BouncyArrow => "bouncy_arrow",
            Mechanic::Balloons => "balloons",
            Mechanic::ArrowPhysics => "arrow_physics",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Nom affiché dans le salon (sans accents : la police par défaut n'en a pas).
    pub fn name(self) -> &'static str {
        match self {
            Mechanic::Wind => "Vent",
            Mechanic::LowGravity => "Gravite faible",
            Mechanic::SuddenDeath => "Mort subite",
            Mechanic::AimPreview => "Apercu de trajectoire",
            Mechanic::ShortPreview => "Apercu court",
            Mechanic::WindPerTurn => "Vent tournant",
            Mechanic::RockBounce => "Roche",
            Mechanic::Obstacles => "Obstacles",
            Mechanic::DoubleShot => "Deux fleches",
            Mechanic::HeavyArrow => "Fleche lourde",
            Mechanic::ExplosiveArrow => "Fleche explosive",
            Mechanic::TeleportArrow => "Fleche teleportation",
            Mechanic::BouncyArrow => "Fleche rebondissante",
            Mechanic::Balloons => "Ballons bonus",
            Mechanic::ArrowPhysics => "Chocs physiques",
        }
    }

    /// Une ligne d'explication, affichée sous le nom.
    pub fn description(self) -> &'static str {
        match self {
            Mechanic::Wind => "Un vent different a chaque manche",
            Mechanic::WindPerTurn => "Le vent change a chaque tour",
            Mechanic::LowGravity => "Gravite divisee par deux",
            Mechanic::RockBounce => "Les fleches rebondissent sur la roche",
            Mechanic::Obstacles => "Rochers, murs et arbres",
            Mechanic::SuddenDeath => "1 PV : premiere touche gagnante",
            Mechanic::DoubleShot => "Une 2e fleche part 0,3 s apres",
            Mechanic::AimPreview => "Trajectoire affichee en visant",
            Mechanic::ShortPreview => "Debut de la trajectoire seulement",
            Mechanic::HeavyArrow => "Plus lente, enleve 2 PV",
            Mechanic::ExplosiveArrow => "Degats autour de l'impact",
            Mechanic::TeleportArrow => "Tu apparais ou elle se plante",
            Mechanic::BouncyArrow => "Rebondit sur sol et obstacles",
            Mechanic::Balloons => "Perce-les : fleche speciale",
            Mechanic::ArrowPhysics => "Les fleches qui se touchent tournoient",
        }
    }

    /// Niveau de la mécanique : pour tout le monde ou en essai (mode développeur).
    ///
    /// Pour valider une mécanique, la passer en [`Level::Public`] ici.
    pub fn level(self) -> Level {
        match self {
            Mechanic::Wind
            | Mechanic::ArrowPhysics
            | Mechanic::LowGravity
            | Mechanic::SuddenDeath
            | Mechanic::AimPreview => Level::Public,
            Mechanic::WindPerTurn
            | Mechanic::ShortPreview
            | Mechanic::RockBounce
            | Mechanic::Obstacles
            | Mechanic::DoubleShot
            | Mechanic::HeavyArrow
            | Mechanic::ExplosiveArrow
            | Mechanic::TeleportArrow
            | Mechanic::BouncyArrow
            | Mechanic::Balloons => Level::Dev,
        }
    }

    /// Mécanique à montrer dans le salon : toutes en mode développeur, sinon
    /// les validées, plus celles déjà cochées (par un joueur en mode
    /// développeur) pour que chacun voie les règles du match.
    pub fn shown(self, dev: bool, rules: &Rules) -> bool {
        dev || self.level() == Level::Public || rules.is_on(self)
    }

    /// Flèche spéciale apportée par la mécanique, s'il y en a une.
    pub fn arrow_kind(self) -> Option<ArrowKind> {
        match self {
            Mechanic::HeavyArrow => Some(ArrowKind::Heavy),
            Mechanic::ExplosiveArrow => Some(ArrowKind::Explosive),
            Mechanic::TeleportArrow => Some(ArrowKind::Teleport),
            Mechanic::BouncyArrow => Some(ArrowKind::Bouncy),
            _ => None,
        }
    }

    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

/// Les réglages du salon pour un match : mécaniques activées et carte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    bits: u32,
    /// Type de carte choisi dans le salon.
    pub map: MapKind,
}

/// Réglage d'un nouveau salon : seuls les chocs physiques sont cochés.
impl Default for Rules {
    fn default() -> Self {
        let mut rules = Self::none();
        rules.set(Mechanic::ArrowPhysics, true);
        rules
    }
}

impl Rules {
    /// Aucune mécanique cochée, carte par défaut.
    pub fn none() -> Self {
        Self {
            bits: 0,
            map: MapKind::default(),
        }
    }

    /// Les mêmes réglages sur la carte `map`.
    pub fn with_map(mut self, map: MapKind) -> Self {
        self.map = map;
        self
    }

    pub fn is_on(&self, m: Mechanic) -> bool {
        self.bits & m.bit() != 0
    }

    pub fn set(&mut self, m: Mechanic, on: bool) {
        if on {
            self.bits |= m.bit();
        } else {
            self.bits &= !m.bit();
        }
    }

    /// Mécaniques activées, dans l'ordre de [`Mechanic::ALL`].
    pub fn enabled(&self) -> impl Iterator<Item = Mechanic> + '_ {
        Mechanic::ALL.into_iter().filter(|&m| self.is_on(m))
    }

    /// Identifiants des mécaniques activées, pour le réseau.
    pub fn ids(&self) -> Vec<String> {
        self.enabled().map(|m| m.id().to_string()).collect()
    }

    /// Depuis une liste d'identifiants ; les inconnus sont ignorés.
    pub fn from_ids<S: AsRef<str>>(ids: &[S]) -> Self {
        let mut rules = Self::none();
        for m in ids.iter().filter_map(|id| Mechanic::from_id(id.as_ref())) {
            rules.set(m, true);
        }
        rules
    }

    /// Configuration d'un duel avec ces mécaniques.
    pub fn config(&self) -> Config {
        self.config_for(2)
    }

    /// Configuration d'un match à `players` archers avec ces mécaniques.
    ///
    /// Flèches spéciales : sans ballons, toutes les flèches d'une manche ont
    /// un pouvoir tiré parmi celles cochées (« flèche absolue ») ; avec les
    /// ballons, ce sont les flèches qu'ils donnent (toutes si aucune cochée).
    pub fn config_for(&self, players: usize) -> Config {
        let mut cfg = Config::default().with_players(players);
        cfg.map = self.map;
        if self.is_on(Mechanic::Wind) || self.is_on(Mechanic::WindPerTurn) {
            cfg.wind_max = WIND_MAX;
        }
        if self.is_on(Mechanic::ShortPreview) {
            cfg.short_preview = SHORT_PREVIEW;
        }
        if self.is_on(Mechanic::WindPerTurn) {
            cfg.wind_per_turn = true;
        }
        if self.is_on(Mechanic::RockBounce) {
            cfg.rock_zones = ROCK_ZONES;
        }
        if self.is_on(Mechanic::Obstacles) {
            cfg.obstacles = OBSTACLES;
        }
        if self.is_on(Mechanic::DoubleShot) {
            cfg.arrows_per_turn = 2;
        }
        if self.is_on(Mechanic::Balloons) {
            cfg.balloons = BALLOONS;
        }
        cfg.arsenal = self.enabled().filter_map(Mechanic::arrow_kind).collect();
        if self.is_on(Mechanic::LowGravity) {
            cfg.gravity *= 0.5;
        }
        if self.is_on(Mechanic::SuddenDeath) {
            cfg.archer_hp = 1;
        }
        if self.is_on(Mechanic::AimPreview) {
            cfg.aim_preview = true;
        }
        cfg.arrow_physics = self.is_on(Mechanic::ArrowPhysics);
        cfg
    }
}

/// Vent le plus fort (m/s² d'accélération horizontale sur les flèches).
/// Assez fort pour dévier un tir de plusieurs mètres, mais une cible à 80 m
/// reste atteignable plein vent de face à la vitesse maximale (portée ~83 m).
const WIND_MAX: f32 = 4.2;
/// Durée de vol montrée par l'aperçu court (s).
const SHORT_PREVIEW: f32 = 0.6;
/// Zones de roche par manche.
const ROCK_ZONES: u32 = 3;
/// Obstacles par manche.
const OBSTACLES: u32 = 2;
/// Ballons en l'air en même temps.
const BALLOONS: u32 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        let mut rules = Rules::none();
        rules.set(Mechanic::Wind, true);
        rules.set(Mechanic::SuddenDeath, true);
        assert_eq!(rules.ids(), vec!["wind", "sudden_death"]);
        assert_eq!(Rules::from_ids(&rules.ids()), rules);
        assert_eq!(Rules::from_ids(&["inconnue", "wind"]).ids(), vec!["wind"]);
        rules.set(Mechanic::Wind, false);
        assert_eq!(rules.ids(), vec!["sudden_death"]);
    }

    #[test]
    fn a_new_room_is_the_default_config() {
        assert_eq!(Rules::default().config(), Config::default());
        assert_eq!(Rules::default().ids(), vec!["arrow_physics"]);
        assert!(!Rules::none().config().arrow_physics);
        let mut rules = Rules::default();
        rules.set(Mechanic::SuddenDeath, true);
        assert_eq!(rules.config().archer_hp, 1);
    }

    #[test]
    fn every_mechanic_changes_the_config() {
        for m in Mechanic::ALL {
            let mut rules = Rules::none();
            rules.set(m, true);
            assert_ne!(rules.config(), Rules::none().config(), "{m:?}");
            assert_eq!(Mechanic::from_id(m.id()), Some(m));
        }
    }

    #[test]
    fn dev_mechanics_are_hidden_unless_checked() {
        let none = Rules::default();
        assert!(Mechanic::ALL.iter().all(|m| m.shown(true, &none)));
        assert!(Mechanic::Wind.shown(false, &none));
        assert!(!Mechanic::Balloons.shown(false, &none));
        let mut rules = Rules::default();
        rules.set(Mechanic::Balloons, true);
        assert!(Mechanic::Balloons.shown(false, &rules));
    }

    #[test]
    fn special_arrows_fill_the_arsenal() {
        let mut rules = Rules::default();
        rules.set(Mechanic::HeavyArrow, true);
        rules.set(Mechanic::BouncyArrow, true);
        assert_eq!(
            rules.config().arsenal,
            vec![ArrowKind::Heavy, ArrowKind::Bouncy]
        );
        assert!(rules.config_for(4).map_width > rules.config().map_width);
    }

    #[test]
    fn the_map_goes_into_the_config() {
        let rules = Rules::default().with_map(MapKind::Cube);
        assert_eq!(rules.config().map, MapKind::Cube);
        assert_eq!(Rules::default().config().map, MapKind::Hills);
    }
}
