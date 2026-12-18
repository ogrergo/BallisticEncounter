//! Personnages : chacun choisit le sien dans le salon. Pour l'instant c'est
//! l'allure seulement (un couvre-chef sur le stickman) : aucun effet sur la
//! partie, la simulation n'en dépend pas.

/// Allure d'un archer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Character {
    /// Le stickman d'origine, tête nue.
    #[default]
    Archer,
    /// Chapeau pointu à plume.
    Ranger,
    /// Casque fermé.
    Knight,
    /// Casque à cornes.
    Viking,
    /// Grand chapeau pointu.
    Wizard,
}

impl Character {
    /// Tous les personnages, dans l'ordre du salon.
    pub const ALL: [Character; 5] = [
        Character::Archer,
        Character::Ranger,
        Character::Knight,
        Character::Viking,
        Character::Wizard,
    ];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            Character::Archer => "archer",
            Character::Ranger => "ranger",
            Character::Knight => "knight",
            Character::Viking => "viking",
            Character::Wizard => "wizard",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Nom affiché dans le salon (sans accents).
    pub fn name(self) -> &'static str {
        match self {
            Character::Archer => "Archer",
            Character::Ranger => "Rodeur",
            Character::Knight => "Chevalier",
            Character::Viking => "Viking",
            Character::Wizard => "Sorcier",
        }
    }

    /// Personnage proposé d'office à la place `slot` d'un salon : un
    /// différent pour chacun.
    pub fn for_slot(slot: usize) -> Self {
        Self::ALL[slot % Self::ALL.len()]
    }

    /// Place dans [`Character::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for c in Character::ALL {
            assert_eq!(Character::from_id(c.id()), Some(c));
            assert_eq!(Character::ALL[c.index()], c);
        }
        assert_eq!(Character::from_id("?"), None);
        assert_ne!(Character::for_slot(0), Character::for_slot(1));
    }
}
