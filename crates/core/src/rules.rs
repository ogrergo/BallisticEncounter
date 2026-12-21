//! Mécaniques optionnelles, activées dans le salon avant un duel en ligne.
//!
//! Une mécanique ne fait que modifier la [`Config`] du match : le serveur et
//! les deux clients en tirent la même configuration, la simulation reste
//! déterministe. Pour en ajouter une : une variante dans [`Mechanic`], son
//! texte et son effet dans [`Rules::config`]. Dans le salon, les
//! modificateurs ([`Mechanic::MODIFIERS`]) font le mode de jeu
//! ([`GameMode`](crate::GameMode)) ; les options ([`Mechanic::OPTIONS`]) se
//! cochent en plus, quel que soit le mode.

use crate::{ArrowKind, Config, MapKind};

/// Une mécanique qu'on peut activer ou non.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanic {
    /// Un vent horizontal pousse les flèches ; il change à chaque tour.
    Wind,
    /// Un seul point de vie : la première touche gagne la manche.
    SuddenDeath,
    /// Des zones de roche renvoient les flèches au lieu de les planter.
    RockBounce,
    /// Rochers, murs et arbres entre les archers.
    Obstacles,
    /// Une seconde flèche part 0,3 s après la première, avec le même réglage.
    DoubleShot,
    /// Flèche explosive : un feu blesse tout près, puis un souffle repousse
    /// archers et flèches plus loin.
    ExplosiveArrow,
    /// Flèche de téléportation : le tireur apparaît où elle se plante.
    TeleportArrow,
    /// Flèche rebondissante : rebondit sur le sol et les obstacles.
    BouncyArrow,
    /// Ballons à percer : ils donnent une flèche spéciale.
    Balloons,
    /// Flèche shotgun : plusieurs flèches partent en cône.
    ShotgunArrow,
    /// Frottement de l'air : les flèches ralentissent pendant le vol.
    AirDrag,
    /// Flèche boomerang : elle fait demi-tour en vol et revient.
    BoomerangArrow,
    /// Crescendo : une flèche de plus par tir tous les 5 tirs de la manche
    /// (jusqu'à 8), tirées en gerbe.
    Crescendo,
    /// Flèche trou noir : elle attire et avale les flèches qui passent près.
    BlackHoleArrow,
}

impl Mechanic {
    /// Toutes les mécaniques, dans l'ordre d'affichage du salon.
    pub const ALL: [Mechanic; 14] = [
        Mechanic::Wind,
        Mechanic::AirDrag,
        Mechanic::RockBounce,
        Mechanic::Obstacles,
        Mechanic::SuddenDeath,
        Mechanic::Crescendo,
        Mechanic::DoubleShot,
        Mechanic::ExplosiveArrow,
        Mechanic::TeleportArrow,
        Mechanic::BouncyArrow,
        Mechanic::ShotgunArrow,
        Mechanic::BoomerangArrow,
        Mechanic::BlackHoleArrow,
        Mechanic::Balloons,
    ];

    /// Les options qu'on coche dans le salon en plus du mode de jeu : elles
    /// ne changent pas le mode. Choisir une carte coche ses options par
    /// défaut (voir [`MapKind::preset`]).
    pub const OPTIONS: [Mechanic; 4] = [
        Mechanic::Wind,
        Mechanic::Obstacles,
        Mechanic::RockBounce,
        Mechanic::AirDrag,
    ];

    /// Les modificateurs qu'on coche dans le salon (les modes de jeu en
    /// sont des lots), dans l'ordre d'affichage.
    pub const MODIFIERS: [Mechanic; 10] = [
        Mechanic::SuddenDeath,
        Mechanic::Crescendo,
        Mechanic::Balloons,
        Mechanic::DoubleShot,
        Mechanic::ExplosiveArrow,
        Mechanic::TeleportArrow,
        Mechanic::BouncyArrow,
        Mechanic::ShotgunArrow,
        Mechanic::BoomerangArrow,
        Mechanic::BlackHoleArrow,
    ];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            Mechanic::Wind => "wind",
            Mechanic::SuddenDeath => "sudden_death",
            Mechanic::RockBounce => "rock_bounce",
            Mechanic::Obstacles => "obstacles",
            Mechanic::DoubleShot => "double_shot",
            Mechanic::ExplosiveArrow => "explosive_arrow",
            Mechanic::TeleportArrow => "teleport_arrow",
            Mechanic::BouncyArrow => "bouncy_arrow",
            Mechanic::Balloons => "balloons",
            Mechanic::ShotgunArrow => "shotgun_arrow",
            Mechanic::BoomerangArrow => "boomerang_arrow",
            Mechanic::AirDrag => "air_drag",
            Mechanic::Crescendo => "crescendo",
            Mechanic::BlackHoleArrow => "black_hole_arrow",
        }
    }

    /// Depuis un identifiant. L'ancien « vent tournant » est devenu le vent ;
    /// les cases retirées (aperçus, jauge, gravité faible, flèche lourde…)
    /// donnent `None`.
    pub fn from_id(id: &str) -> Option<Self> {
        if id == "wind_per_turn" {
            return Some(Mechanic::Wind);
        }
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Nom affiché dans le salon (sans accents : la police par défaut n'en a pas).
    pub fn name(self) -> &'static str {
        match self {
            Mechanic::Wind => "Vent",
            Mechanic::SuddenDeath => "Mort subite",
            Mechanic::RockBounce => "Roche",
            Mechanic::Obstacles => "Obstacles",
            Mechanic::DoubleShot => "Deux fleches",
            Mechanic::ExplosiveArrow => "Fleche explosive",
            Mechanic::TeleportArrow => "Fleche teleportation",
            Mechanic::BouncyArrow => "Fleche rebondissante",
            Mechanic::Balloons => "Ballons bonus",
            Mechanic::ShotgunArrow => "Fleche shotgun",
            Mechanic::BoomerangArrow => "Fleche boomerang",
            Mechanic::AirDrag => "Frottement de l'air",
            Mechanic::Crescendo => "Crescendo",
            Mechanic::BlackHoleArrow => "Fleche trou noir",
        }
    }

    /// Une ligne d'explication, affichée sous le nom.
    pub fn description(self) -> &'static str {
        match self {
            Mechanic::Wind => "Change a chaque tour",
            Mechanic::RockBounce => "Les fleches rebondissent sur la roche",
            Mechanic::Obstacles => "Rochers, murs et arbres",
            Mechanic::SuddenDeath => "1 PV : premiere touche gagne",
            Mechanic::DoubleShot => "Une 2e fleche part 0,3 s apres",
            Mechanic::ExplosiveArrow => "Feu en zone, puis souffle",
            Mechanic::TeleportArrow => "Tu apparais ou elle se plante",
            Mechanic::BouncyArrow => "Rebondit sur sol et obstacles",
            Mechanic::Balloons => "Perce-les : fleche speciale",
            Mechanic::ShotgunArrow => "5 fleches tirees en cone",
            Mechanic::BoomerangArrow => "Va, freine et revient vers toi",
            Mechanic::AirDrag => "Les tirs longs ralentissent",
            Mechanic::Crescendo => "+1 fleche tous les 5 tirs (8 max)",
            Mechanic::BlackHoleArrow => "Attire et avale les fleches proches",
        }
    }

    /// Flèche spéciale apportée par la mécanique, s'il y en a une.
    pub fn arrow_kind(self) -> Option<ArrowKind> {
        match self {
            Mechanic::ExplosiveArrow => Some(ArrowKind::Explosive),
            Mechanic::TeleportArrow => Some(ArrowKind::Teleport),
            Mechanic::BouncyArrow => Some(ArrowKind::Bouncy),
            Mechanic::ShotgunArrow => Some(ArrowKind::Shotgun),
            Mechanic::BoomerangArrow => Some(ArrowKind::Boomerang),
            Mechanic::BlackHoleArrow => Some(ArrowKind::BlackHole),
            _ => None,
        }
    }

    /// Effet d'une mécanique de carte (vent, roche, obstacles) sur `cfg` ;
    /// les autres ne font rien ici.
    pub(crate) fn apply_to_map(self, cfg: &mut Config) {
        match self {
            Mechanic::Wind => cfg.wind_max = WIND_MAX,
            Mechanic::RockBounce => cfg.rock_zones = ROCK_ZONES,
            Mechanic::Obstacles => cfg.obstacles = OBSTACLES,
            _ => {}
        }
    }

    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

/// Les réglages du salon pour un match : mécaniques activées et carte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rules {
    bits: u32,
    /// Type de carte choisi dans le salon.
    pub map: MapKind,
    /// Graine de la carte choisie dans le salon (voir [`Config::map_seed`]).
    pub map_seed: Option<u64>,
}

impl Rules {
    /// Les mêmes réglages sur la carte `map`.
    pub fn with_map(mut self, map: MapKind) -> Self {
        self.map = map;
        self
    }

    /// Les mêmes réglages avec la graine de carte `seed`.
    pub fn with_map_seed(mut self, seed: Option<u64>) -> Self {
        self.map_seed = seed;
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
        let mut rules = Self::default();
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
        cfg.map_seed = self.map_seed;
        for m in self.enabled() {
            m.apply_to_map(&mut cfg);
        }
        if self.is_on(Mechanic::DoubleShot) {
            cfg.arrows_per_turn = 2;
        }
        if self.is_on(Mechanic::Balloons) {
            cfg.balloons = BALLOONS;
        }
        cfg.arsenal = self.enabled().filter_map(Mechanic::arrow_kind).collect();
        if self.is_on(Mechanic::AirDrag) {
            cfg.air_drag = AIR_DRAG;
            // L'arc tire un peu plus fort pour garder une portée proche.
            cfg.arrow_speed_max = AIR_DRAG_SPEED_MAX;
        }
        if self.is_on(Mechanic::SuddenDeath) {
            cfg.archer_hp = 1;
        }
        if self.is_on(Mechanic::Crescendo) {
            cfg.crescendo_every = CRESCENDO_EVERY;
        }
        cfg
    }
}

/// Vent le plus fort (m/s² d'accélération horizontale sur les flèches).
/// Assez fort pour dévier un tir de plusieurs mètres, mais une cible à 80 m
/// reste atteignable plein vent de face à la vitesse maximale (portée ~83 m).
const WIND_MAX: f32 = 4.2;
/// Frottement de l'air (1/m) : une flèche à 40 m/s perd environ un quart de
/// sa vitesse sur un tir de 100 m, et arrive plus plongeante qu'elle n'est partie.
const AIR_DRAG: f32 = 0.003;
/// Vitesse maximale de l'arc avec le frottement (m/s) : portée maximale
/// ~120 m (125 m sans frottement à 35 m/s), et une cible à 80 m reste
/// atteignable plein vent de face.
const AIR_DRAG_SPEED_MAX: f32 = 40.0;
/// Zones de roche par manche.
const ROCK_ZONES: u32 = 3;
/// Obstacles par manche.
const OBSTACLES: u32 = 2;
/// Crescendo : tirs de la manche avant chaque flèche de plus.
const CRESCENDO_EVERY: u32 = 5;
/// Ballons en l'air en même temps.
const BALLOONS: u32 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        let mut rules = Rules::default();
        rules.set(Mechanic::Wind, true);
        rules.set(Mechanic::SuddenDeath, true);
        assert_eq!(rules.ids(), vec!["wind", "sudden_death"]);
        assert_eq!(Rules::from_ids(&rules.ids()), rules);
        assert_eq!(Rules::from_ids(&["inconnue", "wind"]).ids(), vec!["wind"]);
        rules.set(Mechanic::Wind, false);
        assert_eq!(rules.ids(), vec!["sudden_death"]);
    }

    #[test]
    fn no_mechanic_is_the_default_config() {
        assert_eq!(Rules::default().config(), Config::default());
        // Ancienne case, désormais toujours active : ignorée.
        assert_eq!(Rules::from_ids(&["arrow_physics"]), Rules::default());
        // Cases retirées (gravité faible, aperçus, jauge, flèche lourde) : ignorées.
        for id in [
            "low_gravity",
            "aim_preview",
            "short_preview",
            "power_gauge",
            "heavy_arrow",
        ] {
            assert_eq!(Rules::from_ids(&[id]), Rules::default(), "{id}");
        }
        // L'ancien vent tournant est le vent.
        assert_eq!(Rules::from_ids(&["wind_per_turn"]).ids(), vec!["wind"]);
        let mut rules = Rules::default();
        rules.set(Mechanic::SuddenDeath, true);
        assert_eq!(rules.config().archer_hp, 1);
    }

    #[test]
    fn every_mechanic_changes_the_config() {
        for m in Mechanic::ALL {
            let mut rules = Rules::default();
            rules.set(m, true);
            assert_ne!(rules.config(), Config::default(), "{m:?}");
            assert_eq!(Mechanic::from_id(m.id()), Some(m));
        }
    }

    #[test]
    fn special_arrows_fill_the_arsenal() {
        let mut rules = Rules::default();
        rules.set(Mechanic::ExplosiveArrow, true);
        rules.set(Mechanic::BouncyArrow, true);
        assert_eq!(
            rules.config().arsenal,
            vec![ArrowKind::Explosive, ArrowKind::Bouncy]
        );
        assert!(rules.config_for(4).map_width > rules.config().map_width);
    }

    #[test]
    fn the_map_goes_into_the_config() {
        let rules = Rules::default().with_map(MapKind::Cube);
        assert_eq!(rules.config().map, MapKind::Cube);
        assert_eq!(Rules::default().config().map, MapKind::Hills);
        let seeded = Rules::default().with_map_seed(Some(42));
        assert_eq!(seeded.config().map_seed, Some(42));
    }
}
