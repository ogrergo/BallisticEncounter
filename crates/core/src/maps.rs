//! Types de carte, choisis dans le salon.
//!
//! Le type de carte est dans la [`Config`](crate::Config) du match : le
//! serveur et les clients génèrent la même carte depuis la graine de la
//! manche. Pour en ajouter un : une variante dans [`MapKind`] (et dans
//! [`MapKind::ALL`]), son texte et sa génération dans `World::duel` / `Terrain::generate` (ou `bodies::layout`
//! pour une carte sans sol continu).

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
    /// Des îlots en l'air, sans sol dessous.
    Islands,
    /// Des îlots dans une boîte dont les bords se rejoignent : ce qui sort
    /// à gauche revient par la droite, ce qui sort en haut revient par le
    /// bas (et inversement).
    Loop,
    /// Des collines sous un plafond rocheux irrégulier, avec des
    /// stalactites qui tombent quand on les touche (voir `cave`).
    Cave,
    /// Un autre type tiré au sort à chaque manche (voir [`MapKind::pick`]).
    Random,
}

impl MapKind {
    /// Tous les types, dans l'ordre du salon (les flèches gauche / droite).
    pub const ALL: [MapKind; 8] = [
        MapKind::Hills,
        MapKind::Mountain,
        MapKind::Cube,
        MapKind::Planets,
        MapKind::Islands,
        MapKind::Loop,
        MapKind::Cave,
        MapKind::Random,
    ];

    /// Les types qu'on peut tirer au sort : tous sauf [`MapKind::Random`].
    pub const PLAYABLE: [MapKind; 7] = [
        MapKind::Hills,
        MapKind::Mountain,
        MapKind::Cube,
        MapKind::Planets,
        MapKind::Islands,
        MapKind::Loop,
        MapKind::Cave,
    ];

    /// Identifiant stable, utilisé sur le réseau.
    pub fn id(self) -> &'static str {
        match self {
            MapKind::Hills => "hills",
            MapKind::Mountain => "mountain",
            MapKind::Cube => "cube",
            MapKind::Planets => "planets",
            MapKind::Islands => "islands",
            MapKind::Loop => "loop",
            MapKind::Cave => "cave",
            MapKind::Random => "random",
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
            MapKind::Planets => "Planètes",
            MapKind::Islands => "Îles flottantes",
            MapKind::Loop => "Boucle",
            MapKind::Cave => "Grotte",
            MapKind::Random => "Aléatoire",
        }
    }

    /// Une ligne d'explication, sous le nom.
    pub fn description(self) -> &'static str {
        match self {
            MapKind::Hills => "Des collines douces, comme à l'origine",
            MapKind::Mountain => "Une montagne entre les archers : tire en cloche",
            MapKind::Cube => "Murs qui rebondissent, cubes et boules à pousser sur l'autre",
            MapKind::Planets => "Chaque planète attire les flèches : mets-les en orbite",
            MapKind::Islands => "Des îlots en l'air : rien dessous, gare au vide",
            MapKind::Loop => "Pas de bord : sors à gauche, reviens par la droite",
            MapKind::Cave => {
                "Des stalactites à faire tomber, des champignons qui renvoient les flèches"
            }
            MapKind::Random => "Une autre carte au hasard à chaque manche",
        }
    }

    /// Réglages de la carte. Ceux qui sont des options (le vent, voir
    /// [`Mechanic::OPTIONS`](crate::Mechanic::OPTIONS)) sont cochés d'office
    /// quand on choisit la carte dans le salon, et on peut les décocher ;
    /// les autres (obstacles, roche) sont toujours là, voir
    /// [`MapKind::features`]. En carte aléatoire, les options cochées valent
    /// pour toutes les manches, les obstacles et la roche suivent la carte
    /// tirée.
    pub fn preset(self) -> &'static [crate::Mechanic] {
        use crate::Mechanic::*;
        match self {
            MapKind::Hills => &[Wind, Obstacles, RockBounce],
            MapKind::Mountain => &[Wind],
            MapKind::Cave => &[Obstacles],
            // Les parois rebondissent déjà ; sur les cartes sans sol ni
            // gravité vers le bas, ni vent, ni roche, ni obstacles.
            MapKind::Cube
            | MapKind::Planets
            | MapKind::Islands
            | MapKind::Loop
            | MapKind::Random => &[],
        }
    }

    /// Ce que la carte a toujours, sans case à cocher : obstacles, roche.
    pub fn features(self) -> impl Iterator<Item = crate::Mechanic> {
        self.preset()
            .iter()
            .copied()
            .filter(|m| !crate::Mechanic::OPTIONS.contains(m))
    }

    /// Le type joué pour une manche de graine `seed` : lui-même, ou pour
    /// [`MapKind::Random`] un type tiré au sort, autre que `previous` (le
    /// type de la manche d'avant). Même graine, même type : le serveur et
    /// les clients tombent d'accord sans rien échanger de plus.
    pub fn pick(self, seed: u64, previous: Option<MapKind>) -> MapKind {
        if self != MapKind::Random {
            return self;
        }
        let choices: Vec<MapKind> = Self::PLAYABLE
            .into_iter()
            .filter(|&m| Some(m) != previous)
            .collect();
        let mut rng = crate::Rng::new(seed ^ 0x6D61_705F_6B69_6E64);
        choices[(rng.next_u64() % choices.len() as u64) as usize]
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
    fn random_picks_every_playable_kind_and_never_repeats() {
        let mut seen = Vec::new();
        for seed in 0..200 {
            let m = MapKind::Random.pick(seed, Some(MapKind::Cube));
            assert_ne!(m, MapKind::Random);
            assert_ne!(m, MapKind::Cube);
            assert_eq!(m, MapKind::Random.pick(seed, Some(MapKind::Cube)));
            if !seen.contains(&m) {
                seen.push(m);
            }
        }
        assert_eq!(seen.len(), MapKind::PLAYABLE.len() - 1);
        assert_eq!(
            MapKind::Planets.pick(3, Some(MapKind::Planets)),
            MapKind::Planets
        );
    }
}
