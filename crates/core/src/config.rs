use crate::{ArrowKind, MapKind};

/// Réglages du jeu. Unités : mètres, secondes, axe Y vers le haut.
///
/// Toutes les constantes d'équilibrage sont ici, pour pouvoir régler le jeu
/// sans toucher au reste du code.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Accélération de la gravité (m/s²).
    pub gravity: f32,
    /// Pas de simulation (s).
    pub dt: f32,

    /// Type de carte (collines, montagne, cube…).
    pub map: MapKind,
    /// Largeur de la map (m).
    pub map_width: f32,
    /// Hauteur moyenne du sol (m).
    pub ground_base: f32,
    /// Amplitude maximale des collines (m).
    pub hill_amplitude: f32,
    /// Écart horizontal entre deux points du terrain (m).
    pub terrain_step: f32,
    /// Le terrain se prolonge de cette distance de chaque côté de la map (m),
    /// pour que le décor paraisse continu et que les flèches longues s'y plantent.
    pub terrain_extension: f32,
    /// Sous cette hauteur, une flèche est considérée comme sortie (m).
    pub kill_y: f32,

    /// Vitesse d'une flèche à puissance 0 (m/s).
    pub arrow_speed_min: f32,
    /// Vitesse d'une flèche à puissance 1 (m/s).
    pub arrow_speed_max: f32,
    /// Longueur d'une flèche (m), utilisée pour les flèches plantées.
    pub arrow_length: f32,
    /// Demi-épaisseur d'une flèche pour les chocs entre flèches (m) : deux
    /// flèches se percutent quand elles passent à moins de 2 × ce rayon.
    pub arrow_radius: f32,

    /// Hauteur d'un archer (m).
    pub archer_height: f32,
    /// Demi-largeur de la boîte de collision d'un archer (m).
    pub archer_half_width: f32,
    /// Points de vie d'un archer au début d'une manche.
    pub archer_hp: u8,
    /// Durée de la préparation d'un tour (s).
    pub prep_time: f32,
    /// Manches à gagner pour remporter le match.
    pub rounds_to_win: u32,
    /// Hauteur de l'épaule au-dessus des pieds (m) : les bras et l'arc
    /// partent de là, et la flèche part de l'arc tendu (voir `Archer::bow_pose`).
    pub shoulder_height: f32,
    /// Marge minimale entre l'archer et le bord gauche de la map (m).
    pub edge_margin: f32,

    /// Distance horizontale minimale entre l'archer et la cible (m).
    pub target_distance_min: f32,
    /// Distance horizontale maximale entre l'archer et la cible (m).
    pub target_distance_max: f32,
    /// Demi-largeur de la cible (m).
    pub target_half_width: f32,
    /// Hauteur de la cible (m).
    pub target_height: f32,

    /// Frottement de l'air : décélération de `air_drag × v²` opposée à la
    /// vitesse d'une flèche (1/m). Toujours actif, sur toutes les cartes.
    pub air_drag: f32,

    /// Vent le plus fort, tiré au sort à chaque tour d'un match (m/s²
    /// d'accélération horizontale). 0 = pas de vent.
    pub wind_max: f32,
    /// Aperçu court : durée de vol montrée pendant la visée (s), 0 = pas
    /// d'aperçu. La jauge de force s'affiche toujours avec.
    pub short_preview: f32,

    /// Graine de la carte choisie dans le salon : le terrain, les places des
    /// archers et les obstacles de la première manche en viennent (les
    /// manches suivantes ont chacune une nouvelle carte, voir
    /// `Match::next_round`). `None` : carte tirée de la graine de la manche.
    pub map_seed: Option<u64>,

    /// Nombre d'archers dans un match (2 à 4).
    pub players: usize,
    /// Flèches tirées par archer et par tour, avec le même réglage.
    pub arrows_per_turn: u32,
    /// Écart entre deux flèches d'une même rafale (s).
    pub volley_delay: f32,
    /// Crescendo : tous les `crescendo_every` tirs de la manche, chaque tir
    /// part avec une flèche de plus, en gerbe (voir `World::spread`), jusqu'à
    /// `crescendo_max`. 0 = pas de crescendo.
    pub crescendo_every: u32,
    /// Flèches par tir au plus avec le crescendo.
    pub crescendo_max: u32,

    /// Zones de roche par manche : les flèches y rebondissent au lieu de se planter.
    pub rock_zones: u32,
    /// Obstacles (rochers, murs, arbres) posés entre les archers à chaque manche.
    pub obstacles: u32,
    /// Ballons en l'air : les percer donne une flèche spéciale pour le tir suivant.
    pub balloons: u32,
    /// Une petite mare sur la carte Collines (deux manches sur trois environ).
    pub pond: bool,
    /// Des torches sur la carte Collines, certaines manches.
    pub torches: bool,
    /// Une petite maison sur la carte Collines, certaines manches (à la place
    /// d'un des `obstacles`).
    pub house: bool,
    /// Boules et cubes qui bougent, sur la carte Cube (voir `toys`).
    pub toys: bool,
    /// Animaux de la carte Collines : une flèche qui en touche un s'arrête là.
    pub rabbits: u32,
    pub birds: u32,
    /// Terriers où les lapins effrayés se cachent.
    pub burrows: u32,
    /// Flèches spéciales du match. Sans ballons, toutes les flèches d'une manche
    /// ont le même pouvoir, tiré dans cette liste (mode « flèche absolue ») ;
    /// avec des ballons, ce sont les flèches qu'ils donnent (toutes si vide).
    pub arsenal: Vec<ArrowKind>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            gravity: 9.81,
            dt: 1.0 / 60.0,

            map: MapKind::Hills,
            map_width: 100.0,
            ground_base: 10.0,
            hill_amplitude: 2.5,
            terrain_step: 1.0,
            terrain_extension: 150.0,
            kill_y: -20.0,

            arrow_speed_min: 10.0,
            // Portée maximale ~120 m avec le frottement de l'air ; une cible à
            // 80 m reste atteignable plein vent de face.
            arrow_speed_max: 40.0,
            arrow_length: 1.1,
            arrow_radius: 0.08,

            archer_height: 1.8,
            archer_half_width: 0.3,
            archer_hp: 3,
            prep_time: 15.0,
            rounds_to_win: 3,
            shoulder_height: 1.35,
            edge_margin: 5.0,

            target_distance_min: 40.0,
            target_distance_max: 80.0,
            target_half_width: 0.4,
            target_height: 1.8,

            // Une flèche à 40 m/s perd environ un quart de sa vitesse sur un
            // tir de 100 m, et arrive plus plongeante qu'elle n'est partie.
            air_drag: 0.003,

            wind_max: 0.0,
            short_preview: 0.6,

            map_seed: None,

            players: 2,
            arrows_per_turn: 1,
            volley_delay: 0.3,
            crescendo_every: 0,
            crescendo_max: 8,

            rock_zones: 0,
            obstacles: 0,
            balloons: 0,
            pond: true,
            torches: true,
            house: true,
            toys: true,
            rabbits: 3,
            // Avec deux oiseaux, environ un tir proche du bon sur six touche un
            // animal.
            birds: 2,
            burrows: 2,
            arsenal: Vec::new(),
        }
    }
}

impl Config {
    /// Vitesse initiale d'une flèche pour une puissance entre 0 et 1.
    pub fn arrow_speed(&self, power: f32) -> f32 {
        let p = power.clamp(0.0, 1.0);
        self.arrow_speed_min + (self.arrow_speed_max - self.arrow_speed_min) * p
    }

    /// Même configuration pour `players` archers : la carte s'élargit au-delà
    /// de deux pour garder de la place entre eux.
    pub fn with_players(mut self, players: usize) -> Self {
        let players = players.clamp(1, MAX_PLAYERS);
        self.players = players;
        if players > 2 {
            self.map_width += EXTRA_WIDTH_PER_PLAYER * (players - 2) as f32;
        }
        self
    }
}

/// Archers au plus dans un match.
pub const MAX_PLAYERS: usize = 4;
/// Largeur ajoutée à la carte par archer au-delà de deux (m).
const EXTRA_WIDTH_PER_PLAYER: f32 = 45.0;
