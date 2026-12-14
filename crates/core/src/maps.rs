//! Types de carte, choisis dans le salon.
//!
//! Le type de carte est dans la [`Config`](crate::Config) du match : le
//! serveur et les clients génèrent la même carte depuis la graine de la
//! manche. Pour en ajouter un : une variante dans [`MapKind`] (et dans
//! [`MapKind::ALL`]), son texte, son [`Level`] (un nouveau commence en
//! [`Level::Dev`]) et sa génération dans `World::duel` / `Terrain::generate` (ou `bodies::layout`
//! pour une carte sans sol continu).

use crate::Level;

/// Forme de la carte d'une manche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MapKind {
    /// Collines tirées au sort à chaque manche (la carte d'origine).
    #[default]
    Hills,
    /// Une haute montagne entre chaque paire d'archers voisins : il faut
    /// tirer en cloche.
    Mountain,
    /// Un gros cube fermé : sol plat, deux murs et un plafond sur lesquels
    /// les flèches rebondissent.
    Cube,
    /// Des planètes : chaque archer sur la sienne, la gravité tire vers
    /// chacune, et une flèche peut se mettre en orbite.
    Planets,
    /// Une seule grosse planète, archers aux antipodes : on se touche en
    /// faisant tourner la flèche autour.
    BigPlanet,
    /// Des îlots en l'air, sans sol dessous.
    Islands,
}

impl MapKind {
    /// Tous les types, dans l'ordre du salon (les flèches gauche / droite).
    pub const ALL: [MapKind; 6] = [
        MapKind::Hills,
        MapKind::Mountain,
        MapKind::Cube,
        MapKind::Planets,
        MapKind::BigPlanet,
        MapKind::Islands,
    ];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            MapKind::Hills => "hills",
            MapKind::Mountain => "mountain",
            MapKind::Cube => "cube",
            MapKind::Planets => "planets",
            MapKind::BigPlanet => "big_planet",
            MapKind::Islands => "islands",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Nom affiché dans le salon.
    pub fn name(self) -> &'static str {
        match self {
            MapKind::Hills => "Collines",
            MapKind::Mountain => "Montagne",
            MapKind::Cube => "Cube",
            MapKind::Planets => "Planetes",
            MapKind::BigPlanet => "Grosse planete",
            MapKind::Islands => "Iles flottantes",
        }
    }

    /// Une ligne d'explication, sous le nom.
    pub fn description(self) -> &'static str {
        match self {
            MapKind::Hills => "Des collines douces, comme a l'origine",
            MapKind::Mountain => "Une montagne entre les archers : tire en cloche",
            MapKind::Cube => "Murs et plafond : les fleches y rebondissent",
            MapKind::Planets => "Chaque planete attire les fleches, parfois en orbite",
            MapKind::BigPlanet => "Face a face aux antipodes : fais le tour",
            MapKind::Islands => "Des ilots en l'air : rien dessous, gare au vide",
        }
    }

    /// Pour tout le monde, ou en essai (mode développeur).
    ///
    /// Pour valider une carte, la passer en [`Level::Public`] ici.
    pub fn level(self) -> Level {
        match self {
            MapKind::Hills => Level::Public,
            MapKind::Mountain
            | MapKind::Cube
            | MapKind::Planets
            | MapKind::BigPlanet
            | MapKind::Islands => Level::Dev,
        }
    }

    /// Carte proposée dans le salon : toutes en mode développeur, sinon les
    /// validées, plus `current` (choisie par un joueur en mode développeur).
    pub fn shown(self, dev: bool, current: MapKind) -> bool {
        dev || self.level() == Level::Public || self == current
    }

    /// Carte suivante (`step` = 1) ou précédente (`step` = -1) parmi celles
    /// que le salon montre, en boucle.
    pub fn cycle(self, step: i32, dev: bool) -> MapKind {
        let shown: Vec<MapKind> = Self::ALL
            .into_iter()
            .filter(|m| m.shown(dev, self))
            .collect();
        let i = shown.iter().position(|&m| m == self).unwrap_or(0) as i32;
        let n = shown.len() as i32;
        shown[(i + step).rem_euclid(n) as usize]
    }

    /// Place dans [`MapKind::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or(0)
    }
}

/// Hauteur intérieure du cube, au-dessus du sol (m). Les ballons (jusqu'à
/// 18 m) passent dessous ; un tir à 45° vers un archer à 80 m touche presque
/// le plafond.
pub const CUBE_HEIGHT: f32 = 22.0;
/// Épaisseur des murs et du plafond du cube (m).
pub const CUBE_WALL: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for m in MapKind::ALL {
            assert_eq!(MapKind::from_id(m.id()), Some(m));
            assert_eq!(MapKind::ALL[m.index()], m);
        }
        assert_eq!(MapKind::from_id("inconnue"), None);
    }

    #[test]
    fn cycle_wraps_over_the_shown_maps() {
        assert_eq!(MapKind::Hills.cycle(1, true), MapKind::Mountain);
        assert_eq!(MapKind::Hills.cycle(-1, true), MapKind::Islands);
        assert_eq!(MapKind::Islands.cycle(1, true), MapKind::Hills);
        // Sans le mode développeur, seules les cartes validées défilent.
        assert_eq!(MapKind::Hills.cycle(1, false), MapKind::Hills);
        // Une carte en essai choisie par un autre reste dans la boucle.
        assert_eq!(MapKind::Cube.cycle(1, false), MapKind::Hills);
    }
}
