//! Mécaniques optionnelles, activées dans le salon avant un duel en ligne.
//!
//! Une mécanique ne fait que modifier la [`Config`] du match : le serveur et
//! les deux clients en tirent la même configuration, la simulation reste
//! déterministe. Pour en ajouter une : une variante dans [`Mechanic`], son
//! texte, et son effet dans [`Rules::config`].

use crate::Config;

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
}

impl Mechanic {
    /// Toutes les mécaniques, dans l'ordre d'affichage du salon.
    pub const ALL: [Mechanic; 4] = [
        Mechanic::Wind,
        Mechanic::LowGravity,
        Mechanic::SuddenDeath,
        Mechanic::AimPreview,
    ];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            Mechanic::Wind => "wind",
            Mechanic::LowGravity => "low_gravity",
            Mechanic::SuddenDeath => "sudden_death",
            Mechanic::AimPreview => "aim_preview",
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
        }
    }

    /// Une ligne d'explication, affichée sous le nom.
    pub fn description(self) -> &'static str {
        match self {
            Mechanic::Wind => "Un vent different a chaque manche pousse les fleches",
            Mechanic::LowGravity => "Gravite divisee par deux : tirs plus longs",
            Mechanic::SuddenDeath => "1 PV : la premiere touche gagne la manche",
            Mechanic::AimPreview => "La trajectoire s'affiche pendant la visee",
        }
    }

    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

/// L'ensemble des mécaniques activées pour un match.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rules {
    bits: u32,
}

impl Rules {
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

    /// Configuration du match avec ces mécaniques.
    pub fn config(&self) -> Config {
        let mut cfg = Config::default();
        if self.is_on(Mechanic::Wind) {
            cfg.wind_max = WIND_MAX;
        }
        if self.is_on(Mechanic::LowGravity) {
            cfg.gravity *= 0.5;
        }
        if self.is_on(Mechanic::SuddenDeath) {
            cfg.archer_hp = 1;
        }
        if self.is_on(Mechanic::AimPreview) {
            cfg.aim_preview = true;
        }
        cfg
    }
}

/// Vent le plus fort (m/s² d'accélération horizontale sur les flèches).
const WIND_MAX: f32 = 2.5;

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
        let mut rules = Rules::default();
        rules.set(Mechanic::SuddenDeath, true);
        assert_eq!(rules.config().archer_hp, 1);
    }
}
