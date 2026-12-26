use crate::bodies::{self, Body, Gravity, VOID_DEPTH};
use crate::cave::{Mushroom, Stalactite};
use crate::fire::Fire;
use crate::geom::{
    closest_on_segment, closest_points, segment_aabb, segment_aabb_hit, segment_circle,
    segment_distance, segment_segment,
};
use crate::planets::{self, Climate};
use crate::pond::{SPLASH_KEEP, WATER_DRAG};
use crate::toys::{Toy, ToyClock, ToyKind};
use crate::{
    Aabb, Animal, AnimalState, Config, MapKind, Obb, Pond, Rng, Terrain, Tree, Vec2, CUBE_HEIGHT,
    CUBE_WALL,
};

/// Distance épaule-poignée quand le bras est tendu (m).
const BOW_REACH: f32 = 0.55;
/// Courbure de l'arc au repos et en plus à pleine puissance (m).
const BOW_BEND: f32 = 0.15;
const BOW_BEND_POWER: f32 = 0.2;
/// Écart entre la corde au repos et les pointes de l'arc (m).
const NOCK_GAP: f32 = 0.05;
/// Recul de la corde à pleine puissance (m).
const DRAW_LENGTH: f32 = 0.5;

/// Rayon du souffle d'une flèche explosive (m), mesuré jusqu'au corps.
pub const EXPLOSION_RADIUS: f32 = 5.0;
/// Rayon du feu d'une flèche explosive (m), mesuré jusqu'au corps : premier
/// cercle, plus petit que le souffle, qui fait perdre un PV.
pub const FIRE_RADIUS: f32 = 2.0;
/// Recul d'un archer collé à l'explosion (m) ; il diminue jusqu'à zéro au
/// bord du souffle.
const BLAST_PUSH: f32 = 8.0;
/// Vitesse donnée par le souffle à une flèche collée à l'explosion (m/s).
const BLAST_SPEED: f32 = 30.0;
/// Rotation d'une flèche plantée arrachée par le souffle (rad/s).
const BLAST_SPIN: f32 = 12.0;
/// Masse d'une flèche (unité arbitraire) ; la flèche trou noir pèse
/// [`BLACK_HOLE_MASS`] fois plus dans les chocs.
const ARROW_MASS: f32 = 1.0;
/// La flèche trou noir est très lourde : une flèche qui la percute est
/// renvoyée sans presque la dévier.
const BLACK_HOLE_MASS: f32 = 6.0;
/// Dans un choc contre un gros jouet, une flèche ne pèse pas plus que ça.
const TOY_ARROW_MASS: f32 = 2.0;
/// Attraction d'un trou noir (m³/s²) : à `r` mètres, une flèche est tirée
/// vers lui à environ `BLACK_HOLE_PULL / r²` m/s² (≈ 125 m/s² à 2 m, plus
/// de douze fois la gravité ; ≈ 20 m/s² encore à 5 m).
pub const BLACK_HOLE_PULL: f32 = 500.0;
/// Portée de l'attraction (m) : elle s'éteint en douceur jusqu'à ce rayon.
pub const BLACK_HOLE_REACH: f32 = 12.0;
/// Adoucissement près du centre (m), pour que l'attraction reste finie.
const BLACK_HOLE_SOFTENING: f32 = 0.8;
/// Une flèche qui passe à moins de ce rayon du trou noir est avalée (m).
pub const BLACK_HOLE_SWALLOW: f32 = 0.7;
/// Quand un trou noir se plante, les archers dans sa portée glissent vers
/// lui le long du sol : jusqu'à ce nombre de mètres tout près, moins en
/// s'éloignant (rien au bord de la portée). Aspiré jusqu'au bord du trou,
/// il perd 1 PV.
pub const BLACK_HOLE_ARCHER_PULL: f32 = 9.0;
/// Les ballons dérivent vers un trou noir actif : vitesse de dérive
/// (m/s) = attraction (m/s²) × ce facteur (s), plafonnée à
/// [`BLACK_HOLE_BALLOON_MAX_SPEED`].
const BLACK_HOLE_BALLOON_DRIFT: f32 = 0.25;
/// Un archer aspiré à moins de cette marge (m) du bord du trou (rayon
/// [`BLACK_HOLE_SWALLOW`]) perd 1 PV.
const BLACK_HOLE_EDGE: f32 = 0.3;
const BLACK_HOLE_BALLOON_MAX_SPEED: f32 = 12.0;
/// Une flèche perce un ballon dès que sa pointe passe à moins de cette marge
/// (m) de son bord : un ballon frôlé éclate aussi.
const BALLOON_MARGIN: f32 = 0.2;
/// Le puits d'un trou noir planté reste-t-il jusqu'à la fin de la manche ?
/// Non (choix de Louis) : il attire encore jusqu'à la fin du tour, puis
/// s'éteint : la flèche reste plantée comme une autre.
pub const BLACK_HOLE_LASTS_ROUND: bool = false;
/// Flèches tirées d'un coup par la flèche shotgun.
pub const SHOTGUN_PELLETS: usize = 5;

/// Flèches par tir au tour `turn` de la manche (0 pour le premier) avec le
/// crescendo : une de plus tous les `cfg.crescendo_every` tirs, jusqu'à
/// `cfg.crescendo_max`. Toujours 1 sans crescendo.
pub fn crescendo_spread(turn: u32, cfg: &Config) -> u32 {
    if cfg.crescendo_every == 0 {
        return 1;
    }
    (1 + turn / cfg.crescendo_every).min(cfg.crescendo_max.max(1))
}
/// Écart d'angle entre deux flèches voisines du shotgun (rad) : le cône
/// fait 4 × 0,05 = 0,2 rad (environ 11°) d'ouverture.
const SHOTGUN_SPREAD: f32 = 0.05;
/// Part de la vitesse gardée à chaque rebond sur la roche.
const RESTITUTION: f32 = 0.55;
/// Part de la vitesse gardée par une flèche rebondissante : presque toute,
/// pour qu'elle file d'un bout à l'autre de la carte.
const BOUNCY_RESTITUTION: f32 = 0.95;
/// Sous cette vitesse après un rebond, la flèche se plante (m/s).
const MIN_BOUNCE_SPEED: f32 = 5.0;
/// Rebonds au plus par flèche sur la roche.
const MAX_BOUNCES: u8 = 4;
/// Rebonds au plus pour une flèche rebondissante.
const BOUNCY_MAX_BOUNCES: u8 = 12;

/// Chocs physiques entre flèches (voir [`World::arrows_bounce_off`]).
/// Centre de gravité, en part de la longueur depuis la pointe : la pointe
/// en métal le tire vers l'avant.
const COM_FROM_TIP: f32 = 0.4;
/// Part de la vitesse d'approche rendue par le choc (0 = mou, 1 = parfait).
const ARROW_RESTITUTION: f32 = 0.35;
/// Frottement entre les fûts : c'est lui qui fait tournoyer les flèches
/// lors d'un choc en biais.
const ARROW_FRICTION: f32 = 0.4;
/// Rotation la plus rapide après un choc (rad/s, environ 4 tours/s).
const MAX_SPIN: f32 = 25.0;
/// Part de la rotation gardée à chaque pas (freinage par l'air).
const SPIN_DAMPING: f32 = 0.995;
/// Choc contre la pierre (voir [`World::knock`]) : un peu moins vif que
/// contre une flèche, car la pierre ne bouge pas et renvoie déjà tout.
const STONE_RESTITUTION: f32 = 0.3;
const STONE_FRICTION: f32 = 0.4;
/// Sous cette vitesse d'approche (m/s), la flèche se pose contre la pierre.
const STONE_REST_SPEED: f32 = 1.5;
/// Chocs au plus contre la pierre avant de s'y poser.
const STONE_MAX_KNOCKS: u8 = 6;
/// Hauteur d'un rang de pierres d'un muret (m), à peu près.
const WALL_ROW: f32 = 0.45;
/// Un muret cassé garde au moins ce nombre de rangs (le plus bas est en
/// partie dans le sol).
const WALL_MIN_ROWS: u32 = 2;
/// Vitesse (m/s) à partir de laquelle une flèche casse un muret.
pub const WALL_BREAK_SPEED: f32 = 22.0;
/// Une explosion plus près que ça d'un muret le casse (m).
const WALL_BLAST: f32 = 2.5;
/// Part de la vitesse gardée par la flèche qui traverse les pierres.
const WALL_KEEP: f32 = 0.3;
/// Part de la vitesse rendue par le chapeau d'un gros champignon.
const SPRING_RESTITUTION: f32 = 0.95;
/// Une flèche qui tombe se plante si sa pointe arrive dans l'axe (à moins
/// de 45° environ) et assez vite ; sinon elle se couche sur le sol.
const PLANT_ALIGNMENT: f32 = 0.7;
const PLANT_MIN_SPEED: f32 = 4.0;
/// Profondeur où une flèche s'enfonce dans un animal (m).
const ANIMAL_DEPTH: f32 = 0.35;
/// Jeu (m) laissé entre deux silhouettes quand un archer se téléporte contre
/// un autre : ils peuvent être au corps à corps, mais pas superposés.
const ARCHER_CONTACT_GAP: f32 = 0.05;

/// Écart minimal entre les pieds d'un archer qui se téléporte et ceux des
/// autres archers vivants : leurs boîtes de collision se touchent sans se
/// chevaucher.
pub fn min_archer_gap(cfg: &Config) -> f32 {
    2.0 * cfg.archer_half_width + ARCHER_CONTACT_GAP
}

/// Géométrie de l'arc tendu, partagée entre la physique et le dessin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BowPose {
    pub shoulder: Vec2,
    /// Direction du tir (unitaire).
    pub dir: Vec2,
    /// Poignée de l'arc, au bout du bras tendu.
    pub grip: Vec2,
    /// Courbure de l'arc (m), qui augmente avec la puissance.
    pub bend: f32,
    /// Encoche : arrière de la flèche, sur la corde.
    pub nock: Vec2,
    /// Pointe de la flèche encochée : c'est de là que la flèche part.
    pub tip: Vec2,
}

/// Ce que le joueur choisit : la seule entrée du jeu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Angle de tir (radians, sens trigonométrique depuis +X).
    pub angle: f32,
    /// Puissance entre 0 et 1.
    pub power: f32,
}

/// Pouvoir d'une flèche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowKind {
    Normal,
    /// Explose à l'impact : le souffle repousse archers et flèches proches.
    Explosive,
    /// Son tireur apparaît là où elle se plante, à la fin du tour.
    Teleport,
    /// Rebondit sur le sol, les obstacles et les flèches plantées.
    Bouncy,
    /// Part en gerbe : [`SHOTGUN_PELLETS`] flèches en cône.
    Shotgun,
    /// Très lourde : elle attire et dévie les flèches qui passent près
    /// d'elle, et avale celles qui passent trop près. Plantée, elle attire
    /// encore jusqu'à la fin du tour : voir [`BLACK_HOLE_PULL`].
    BlackHole,
}

impl ArrowKind {
    /// Les flèches spéciales.
    pub const SPECIALS: [ArrowKind; 5] = [
        ArrowKind::Explosive,
        ArrowKind::Teleport,
        ArrowKind::Bouncy,
        ArrowKind::Shotgun,
        ArrowKind::BlackHole,
    ];

    /// Nom affiché (sans accents : la police par défaut n'en a pas).
    pub fn name(self) -> &'static str {
        match self {
            ArrowKind::Normal => "Normale",
            ArrowKind::Explosive => "Explosive",
            ArrowKind::Teleport => "Téléportation",
            ArrowKind::Bouncy => "Rebondissante",
            ArrowKind::Shotgun => "Shotgun",
            ArrowKind::BlackHole => "Trou noir",
        }
    }

    /// Masse dans les chocs entre flèches et contre la pierre.
    pub fn mass(self) -> f32 {
        match self {
            ArrowKind::BlackHole => BLACK_HOLE_MASS,
            _ => ARROW_MASS,
        }
    }
}

/// Côté de la map où se tient un archer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Archer {
    /// Position des pieds, posés sur le sol.
    pub pos: Vec2,
    /// Direction de la tête (unitaire) : vers le haut sur les cartes à sol,
    /// le long de la normale du sol sur une planète.
    pub up: Vec2,
    /// Côté vers lequel il regarde au repos : `Left` = il est à gauche et vise à droite.
    pub side: Side,
    /// Points de vie restants.
    pub hp: u8,
    /// Flèche spéciale gagnée (ballon), tirée au tir suivant.
    pub special: Option<ArrowKind>,
}

impl Archer {
    /// Épaule de l'archer, d'où partent les bras qui tiennent l'arc.
    pub fn shoulder(&self, cfg: &Config) -> Vec2 {
        self.pos + self.up * cfg.shoulder_height
    }

    /// Boîte de collision, de la taille du stickman, tournée avec lui.
    pub fn hitbox(&self, cfg: &Config) -> Obb {
        Obb {
            origin: self.pos,
            up: self.up,
            half_width: cfg.archer_half_width,
            height: cfg.archer_height,
        }
    }

    /// Position de l'arc et de la flèche encochée pour un tir donné. Le client
    /// dessine l'arc avec, et la flèche part exactement d'où elle est dessinée.
    pub fn bow_pose(&self, angle: f32, power: f32, cfg: &Config) -> BowPose {
        let power = power.clamp(0.0, 1.0);
        let dir = Vec2::from_angle(angle);
        let shoulder = self.shoulder(cfg);
        let grip = shoulder + dir * BOW_REACH;
        let bend = BOW_BEND + BOW_BEND_POWER * power;
        let nock = grip - dir * (bend + NOCK_GAP + DRAW_LENGTH * power);
        BowPose {
            shoulder,
            dir,
            grip,
            bend,
            nock,
            tip: nock + dir * cfg.arrow_length,
        }
    }

    /// Boîte alignée sur les axes d'un archer debout (cartes à sol).
    pub fn aabb(&self, cfg: &Config) -> Aabb {
        Aabb {
            min: Vec2::new(self.pos.x - cfg.archer_half_width, self.pos.y),
            max: Vec2::new(
                self.pos.x + cfg.archer_half_width,
                self.pos.y + cfg.archer_height,
            ),
        }
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }
}

/// Cible du mode Entraînement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// Milieu de la base, posé sur le sol.
    pub pos: Vec2,
    pub half_width: f32,
    pub height: f32,
}

impl Target {
    pub fn aabb(&self) -> Aabb {
        Aabb {
            min: Vec2::new(self.pos.x - self.half_width, self.pos.y),
            max: Vec2::new(self.pos.x + self.half_width, self.pos.y + self.height),
        }
    }
}

/// Aspect d'un obstacle, pour le dessin. La collision est la même : une boîte.
/// Ce que fait une flèche qui le touche dépend de sa matière
/// ([`ObstacleLook::material`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObstacleLook {
    Rock,
    Wall,
    /// Un muret dont le haut est tombé.
    BrokenWall,
    Trunk,
    Foliage,
    /// Un feuillage qui a brûlé : il n'arrête plus rien.
    BurntFoliage,
    /// Les murs de la petite maison.
    House,
    /// Un rang de son toit de chaume, puis le même une fois brûlé : il
    /// n'arrête plus rien.
    Thatch,
    BurntThatch,
    /// Mur ou plafond du cube : les flèches y rebondissent comme sur la roche.
    CubeWall,
    /// Pied d'un gros champignon, et un rang de son chapeau.
    Stem,
    Cap,
}

impl ObstacleLook {
    /// Matière de l'obstacle.
    pub fn material(self) -> Material {
        match self {
            ObstacleLook::Rock | ObstacleLook::Wall | ObstacleLook::BrokenWall => Material::Stone,
            ObstacleLook::Trunk
            | ObstacleLook::Foliage
            | ObstacleLook::BurntFoliage
            | ObstacleLook::House
            | ObstacleLook::Thatch
            | ObstacleLook::BurntThatch
            | ObstacleLook::Stem => Material::Wood,
            ObstacleLook::CubeWall => Material::Elastic,
            ObstacleLook::Cap => Material::Spring,
        }
    }
}

/// Matière d'un obstacle : elle décide ce que fait une flèche qui le touche.
/// Pour une nouvelle matière, ajouter un cas ici et le traiter dans
/// `World::step` (étape 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    /// Pierre (rochers, murs) : trop dure pour que la flèche s'y plante. Elle
    /// tape dessus comme sur une autre flèche (choc de tige rigide, voir
    /// `World::knock`) et retombe en tournoyant.
    Stone,
    /// Bois (troncs, feuillage, maison) : la flèche s'y plante.
    Wood,
    /// Parois du cube : ricochet propre, comme la roche au sol.
    Elastic,
    /// Chapeau de champignon : il renvoie toutes les flèches, sauf
    /// l'explosive, qui y éclate.
    Spring,
}

/// Obstacle de la carte : les flèches s'y plantent (ou y rebondissent).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub aabb: Aabb,
    pub look: ObstacleLook,
}

impl Obstacle {
    /// Arrête-t-il encore les flèches ?
    pub fn is_solid(&self) -> bool {
        !matches!(
            self.look,
            ObstacleLook::BurntFoliage | ObstacleLook::BurntThatch
        )
    }

    pub fn is_wall(&self) -> bool {
        matches!(self.look, ObstacleLook::Wall | ObstacleLook::BrokenWall)
    }

    /// Nombre de rangs de pierres d'un muret.
    pub fn rows(&self) -> u32 {
        libm::roundf((self.aabb.max.y - self.aabb.min.y) / WALL_ROW).max(1.0) as u32
    }
}

/// Ballon en l'air : le percer donne une flèche spéciale à son tireur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Balloon {
    pub pos: Vec2,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowState {
    Flying,
    /// A percuté une autre flèche et tournoie. Elle garde tout son pouvoir :
    /// elle blesse, perce les ballons, rebondit et se déclenche (explosion,
    /// téléportation) comme une flèche en vol.
    Falling,
    /// Plantée dans le sol, une cible, un archer ou une autre flèche.
    /// Reste comme obstacle pendant la manche.
    Stuck,
    /// Sortie de la map.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    /// Position de la pointe.
    pub pos: Vec2,
    pub vel: Vec2,
    /// Orientation (radians) : suit la vitesse en vol, figée une fois plantée.
    pub angle: f32,
    pub state: ArrowState,
    /// Indice de l'archer qui l'a tirée.
    pub owner: usize,
    /// Faux tant que la flèche n'est pas sortie de la boîte de son tireur :
    /// elle ne peut pas le toucher au départ.
    pub armed: bool,
    /// Archer dans lequel la flèche est plantée. Une telle flèche reste
    /// affichée mais n'arrête plus rien : sinon, plantée en travers du corps,
    /// elle bloquerait les tirs de l'archer touché.
    pub in_archer: Option<usize>,
    /// Animal dans lequel la flèche est plantée : elle tombe avec lui et
    /// n'arrête plus rien non plus.
    pub in_animal: Option<usize>,
    pub kind: ArrowKind,
    /// Rebonds déjà faits.
    pub bounces: u8,
    /// Vitesse de rotation (rad/s, sens trigonométrique) d'une flèche qui
    /// tournoie après un choc. Nulle en vol : la flèche suit sa vitesse.
    pub spin: f32,
    /// Pas de simulation depuis le tir (voir `World::max_flight` et
    /// `World::view`).
    pub age: u32,
    /// Fait partie d'une gerbe (shotgun, crescendo) : les flèches d'une
    /// même gerbe partent du même point et ne se percutent pas entre elles.
    pub pellet: bool,
    /// Sous l'eau de la mare : elle coule, sans son pouvoir.
    pub wet: bool,
    /// Enflammée : elle met le feu là où elle tombe (voir `fire`).
    pub lit: bool,
    /// Trou noir qui attire encore les flèches qui bougent (voir
    /// [`BLACK_HOLE_PULL`]) ; faux pour les autres flèches.
    pub well: bool,
    /// Glisse sur la glace (voir `ice`), tant qu'elle est en vol.
    pub sliding: bool,
}

impl Arrow {
    /// Position de l'empennage (arrière de la flèche).
    pub fn tail(&self, cfg: &Config) -> Vec2 {
        self.pos - Vec2::from_angle(self.angle) * cfg.arrow_length
    }

    /// Centre de gravité de la flèche.
    pub fn center(&self, cfg: &Config) -> Vec2 {
        self.pos - Vec2::from_angle(self.angle) * (cfg.arrow_length * COM_FROM_TIP)
    }

    /// Vrai si la pointe avance dans l'axe de la flèche, assez vite pour
    /// se planter. `vel` est la vitesse du centre de gravité.
    fn tip_first(&self, vel: Vec2, cfg: &Config) -> bool {
        let dir = Vec2::from_angle(self.angle);
        let tip_vel = vel + dir.perp() * (self.spin * cfg.arrow_length * COM_FROM_TIP);
        tip_vel.normalized().dot(dir) > PLANT_ALIGNMENT && tip_vel.length() > PLANT_MIN_SPEED
    }

    /// Vrai si la flèche bouge encore (en vol ou en chute).
    pub fn is_moving(&self) -> bool {
        matches!(self.state, ArrowState::Flying | ArrowState::Falling)
    }

    /// Centre du puits d'un trou noir : son centre de gravité, qui reste
    /// hors du sol quand la flèche est plantée.
    pub fn well_center(&self, cfg: &Config) -> Vec2 {
        self.center(cfg)
    }
}

/// Attraction (m/s²) d'un puits en `well` sur un point en `p`.
pub fn black_hole_pull(well: Vec2, p: Vec2) -> Vec2 {
    let d = well - p;
    let r2 = d.dot(d);
    if r2 >= BLACK_HOLE_REACH * BLACK_HOLE_REACH {
        return Vec2::ZERO;
    }
    let soft = r2 + BLACK_HOLE_SOFTENING * BLACK_HOLE_SOFTENING;
    // Extinction douce jusqu'au bord de la portée.
    let fade = 1.0 - r2 / (BLACK_HOLE_REACH * BLACK_HOLE_REACH);
    d * (BLACK_HOLE_PULL * fade * fade / (soft * libm::sqrtf(soft)))
}

/// Ce qui s'est passé pendant un pas, pour les effets côté client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    HitGround {
        arrow: usize,
        at: Vec2,
    },
    HitTarget {
        arrow: usize,
        at: Vec2,
    },
    /// Une flèche touche un archer. Les dégâts sont appliqués à la fin du tour.
    HitArcher {
        arrow: usize,
        archer: usize,
        at: Vec2,
    },
    /// Une flèche touche un animal : elle y reste plantée et ils tombent
    /// ensemble.
    HitAnimal {
        arrow: usize,
        animal: usize,
        at: Vec2,
    },
    /// La flèche s'est plantée dans une flèche déjà plantée.
    HitArrow {
        arrow: usize,
        other: usize,
        at: Vec2,
    },
    /// La flèche s'est plantée dans un obstacle.
    HitObstacle {
        arrow: usize,
        at: Vec2,
    },
    /// Deux flèches en vol se sont percutées : elles tombent toutes les deux.
    ArrowsCollided {
        a: usize,
        b: usize,
        at: Vec2,
    },
    /// La flèche a tapé contre un obstacle trop dur (pierre) : elle repart
    /// en tournoyant, comme après un choc entre flèches.
    Knock {
        arrow: usize,
        at: Vec2,
    },
    /// La flèche se met à glisser sur la glace (carte Montagne).
    Slide {
        arrow: usize,
        at: Vec2,
    },
    /// La flèche a rebondi (roche, ou flèche rebondissante).
    Bounce {
        arrow: usize,
        at: Vec2,
    },
    /// Une flèche explosive a explosé.
    Explosion {
        arrow: usize,
        at: Vec2,
    },
    /// Un archer est brûlé par le feu d'une explosion (un PV en moins).
    Burned {
        archer: usize,
        at: Vec2,
    },
    /// Un archer est repoussé par le souffle d'une explosion, depuis `from`.
    Pushed {
        archer: usize,
        from: Vec2,
    },
    /// Un ballon est percé : le tireur gagne une flèche spéciale.
    BalloonPopped {
        arrow: usize,
        at: Vec2,
        kind: ArrowKind,
    },
    OutOfBounds {
        arrow: usize,
    },
    /// La flèche traverse une flamme et s'allume.
    Lit {
        arrow: usize,
        at: Vec2,
    },
    /// La flèche tombe dans la mare.
    Splash {
        arrow: usize,
        at: Vec2,
    },
    /// Le muret `wall` (indice dans `World::obstacles`) casse en `at` : ses
    /// pierres tombent, de la nouvelle hauteur jusqu'à l'ancienne, `top`.
    WallBroken {
        wall: usize,
        at: Vec2,
        top: f32,
    },
    /// Une stalactite tombe sur un archer, ou un gros jouet le percute : un
    /// PV en moins.
    Crushed {
        archer: usize,
        at: Vec2,
    },
    /// Le jouet `toy` (indice dans `World::toys`) cogne quelque chose à
    /// `speed` m/s.
    ToyBump {
        toy: usize,
        at: Vec2,
        speed: f32,
    },
    /// La stalactite `stalactite` (indice dans `World::stalactites`) se brise,
    /// la pointe en `at`.
    StalactiteBroken {
        stalactite: usize,
        at: Vec2,
    },
    /// Un archer aspiré jusqu'au bord d'un trou noir qui vient de se
    /// planter en `at` : un PV en moins.
    Sucked {
        archer: usize,
        at: Vec2,
    },
    /// Une flèche passée trop près d'un trou noir est avalée.
    Swallowed {
        arrow: usize,
        hole: usize,
        at: Vec2,
    },
}

/// Résultat d'un tour complet, calculé d'un coup par [`World::play_turn`].
#[derive(Debug, Clone, PartialEq)]
pub struct TurnResult {
    /// Événements avec le numéro du pas (depuis le tir) où ils ont eu lieu.
    pub events: Vec<(u32, Event)>,
    /// Points de vie de chaque archer après le tour.
    pub hp: Vec<u8>,
}

/// Flèche d'une rafale qui partira plus tard dans le tour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volley {
    /// Pas de simulation où elle part.
    pub tick: u64,
    pub owner: usize,
    pub shot: Shot,
}

/// État complet d'une manche : terrain, archers, flèches.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub seed: u64,
    /// Type de la carte jouée (jamais [`MapKind::Random`] en duel : le
    /// tirage au sort est déjà fait).
    pub map: MapKind,
    pub terrain: Terrain,
    pub archers: Vec<Archer>,
    /// Cible du mode Entraînement (absente en duel).
    pub target: Option<Target>,
    pub arrows: Vec<Arrow>,
    /// Touches sur la cible (mode Entraînement).
    pub hits: u32,
    /// Dégâts reçus pendant le tour en cours, appliqués par [`World::end_turn`].
    pub pending_damage: Vec<u8>,
    /// Téléportations du tour en cours (point d'arrivée), appliquées par [`World::end_turn`].
    pub pending_teleport: Vec<Option<Vec2>>,
    pub tick: u64,
    /// Vent : accélération horizontale des flèches en vol (m/s², positif vers la droite).
    pub wind: f32,
    /// Vent le plus fort de la manche (0 = pas de vent) : celui de la
    /// configuration, ou de la carte tirée en carte aléatoire.
    pub wind_max: f32,
    /// Zones de roche (abscisses de début et de fin) : les flèches y rebondissent.
    pub rock_zones: Vec<(f32, f32)>,
    pub obstacles: Vec<Obstacle>,
    /// Plaques de glace (abscisses de début et de fin, carte Montagne).
    pub ice: Vec<(f32, f32)>,
    /// Les arbres : chacun a son tronc et son feuillage dans `obstacles`.
    pub trees: Vec<Tree>,
    /// La mare (carte Collines).
    pub pond: Option<Pond>,
    /// Torches, herbe et arbres qui brûlent.
    pub fire: Fire,
    pub balloons: Vec<Balloon>,
    /// Les animaux de la carte (voir `animals`) ; jamais retirés de la liste.
    pub animals: Vec<Animal>,
    /// Entrées des terriers, au ras du sol.
    pub burrows: Vec<Vec2>,
    /// Pouvoir de toutes les flèches de la manche (mode « flèche absolue »).
    pub arrow_kind: Option<ArrowKind>,
    /// Flèches de rafale pas encore parties.
    pub volleys: Vec<Volley>,
    /// Flèches par tir (crescendo, voir [`crescendo_spread`]) : au-delà
    /// d'une, elles partent en gerbe.
    pub spread: u32,
    /// Corps solides des cartes sans sol continu (planètes, îles) ;
    /// vide sur les cartes à sol.
    pub bodies: Vec<Body>,
    /// Climat de chaque corps (carte Planètes, vide sur les autres).
    pub climates: Vec<Climate>,
    /// D'où vient la gravité.
    pub gravity: Gravity,
    /// Hors de cette zone, une flèche est perdue (cartes de corps solides ;
    /// sinon, les bouts du terrain et `cfg.kill_y`).
    pub bounds: Option<Aabb>,
    /// Vue élargie de la carte : une flèche qui vole depuis `old_flight` pas
    /// ou plus est perdue dès qu'elle en sort. Dedans, elle reste.
    pub view: Option<Aabb>,
    /// Âge (pas) à partir duquel une flèche hors de `view` est perdue.
    pub old_flight: u32,
    /// Durée de vol au plus (pas) : garde-fou pour qu'une orbite stable
    /// n'empêche pas le tour de finir.
    pub max_flight: Option<u32>,
    /// Boîte dont les bords se rejoignent (carte Boucle) : une flèche qui en
    /// sort par un côté revient par le côté opposé.
    pub wrap: Option<Aabb>,
    /// Plafond rocheux de la grotte (polyligne, comme le sol) : les flèches
    /// s'y plantent.
    pub ceiling: Option<Terrain>,
    /// Le même sans ses stalactites, et les stalactites (voir `cave`).
    pub vault: Option<Terrain>,
    pub stalactites: Vec<Stalactite>,
    /// Les gros champignons de la grotte.
    pub mushrooms: Vec<Mushroom>,
    /// Boules et cubes de la carte Cube, et où en est leur mouvement.
    pub toys: Vec<Toy>,
    pub toy_clock: ToyClock,
}

impl World {
    /// Mode Entraînement : un archer à gauche, une cible à droite.
    pub fn training(seed: u64, cfg: &Config) -> Self {
        let mut rng = Rng::new(seed);
        let mut terrain = Terrain::generate(&mut rng, cfg);
        let (left_x, right_x) = place_pair(&mut rng, cfg);
        let pond = (cfg.pond)
            .then(|| Pond::dig(&mut terrain, seed, &[left_x, right_x]))
            .flatten();
        let mut world = Self::training_on(seed, terrain, left_x, right_x, cfg);
        world.pond = pond;
        world.place_house(seed, cfg);
        world.place_animals(cfg);
        if cfg.has_torches() {
            world.place_torches(seed);
        }
        world
    }

    /// Mode Entraînement sur un terrain donné (utile pour les tests).
    pub fn training_on(
        seed: u64,
        terrain: Terrain,
        archer_x: f32,
        target_x: f32,
        cfg: &Config,
    ) -> Self {
        let archer = make_archer(&terrain, archer_x, Side::Left, cfg);
        let target = Target {
            pos: Vec2::new(target_x, terrain.height_at(target_x)),
            half_width: cfg.target_half_width,
            height: cfg.target_height,
        };
        Self::assemble(seed, terrain, vec![archer], Some(target))
    }

    /// Manche d'un match : `cfg.players` archers (un de chaque côté à 40-80 m
    /// l'un de l'autre pour un duel), plus ce que les mécaniques ajoutent.
    ///
    /// La carte (terrain, places, obstacles, roche) vient de `cfg.map_seed`
    /// quand le salon en a choisi une, sinon de `seed` ; le reste (vent,
    /// ballons, pouvoir des flèches) vient toujours de `seed`.
    ///
    /// Avec la carte [`MapKind::Random`], le type est tiré de la même graine
    /// que la carte (voir [`MapKind::pick`]).
    pub fn duel(seed: u64, cfg: &Config) -> Self {
        Self::duel_after(seed, cfg, None)
    }

    /// Comme [`World::duel`], en sachant le type de carte de la manche
    /// d'avant : en carte aléatoire, la nouvelle est d'un autre type, avec
    /// les options cochées dans le salon (vent, roche, obstacles…).
    pub fn duel_after(seed: u64, cfg: &Config, previous: Option<MapKind>) -> Self {
        let map_seed = cfg.map_seed.unwrap_or(seed);
        if cfg.map == MapKind::Random {
            let mut picked = Config {
                map: MapKind::Random.pick(map_seed, previous),
                ..cfg.clone()
            };
            for m in picked.map.features() {
                m.apply_to_map(&mut picked);
            }
            return Self::duel(seed, &picked);
        }
        if let Some(layout) = bodies::layout(map_seed, cfg) {
            let mut world = Self::on_bodies(seed, map_seed, layout, cfg);
            world.map = cfg.map;
            return world;
        }
        let mut rng = Rng::new(map_seed);
        let mut terrain = Terrain::generate(&mut rng, cfg);
        let xs = if cfg.players <= 2 {
            let (left_x, right_x) = place_pair(&mut rng, cfg);
            vec![left_x, right_x]
        } else {
            place_many(&mut rng, cfg.players, cfg)
        };
        let summits = if cfg.map == MapKind::Mountain {
            raise_mountains(&mut terrain, &xs, map_seed)
        } else {
            Vec::new()
        };
        let pond = (cfg.pond && cfg.map == MapKind::Hills)
            .then(|| Pond::dig(&mut terrain, map_seed, &xs))
            .flatten();
        let mut world = if cfg.players <= 2 {
            Self::duel_on(seed, terrain, xs[0], xs[1], cfg)
        } else {
            let archers = xs
                .iter()
                .map(|&x| {
                    let side = if x < cfg.map_width / 2.0 {
                        Side::Left
                    } else {
                        Side::Right
                    };
                    make_archer(&terrain, x, side, cfg)
                })
                .collect();
            Self::assemble(seed, terrain, archers, None)
        };
        if cfg.map == MapKind::Cube {
            world.obstacles.extend(cube_walls(cfg));
        }
        if cfg.map == MapKind::Cave {
            let mut rng = Rng::new(map_seed ^ 0x0CA7_E5CA);
            let (vault, spikes) = Terrain::cave_vault(&mut rng, cfg, &world.terrain, &xs);
            world.hang_stalactites(vault, &spikes);
        }
        world.map = cfg.map;
        world.pond = pond;
        world.place_ice(&summits, map_seed);
        world.decorate(map_seed, cfg);
        world
    }

    /// Manche sur une carte de corps solides : chaque archer à sa place, le
    /// terrain très loin dessous.
    fn on_bodies(seed: u64, map_seed: u64, layout: bodies::Layout, cfg: &Config) -> Self {
        let terrain = Terrain::flat(cfg, cfg.ground_base - VOID_DEPTH);
        let archers = layout
            .spots
            .iter()
            .map(|&(pos, up)| Archer {
                pos,
                up,
                side: Side::Left,
                hp: cfg.archer_hp,
                special: None,
            })
            .collect();
        let mut world = Self::assemble(seed, terrain, archers, None);
        world.bodies = layout.bodies;
        world.gravity = layout.gravity;
        world.bounds = Some(layout.bounds);
        world.view = layout.view;
        world.old_flight = libm::roundf(bodies::OLD_FLIGHT / cfg.dt) as u32;
        world.max_flight = layout.max_flight.map(|s| libm::roundf(s / cfg.dt) as u32);
        world.wrap = layout.wrap;
        world.face_each_other();
        world.decorate(map_seed, cfg);
        world
    }

    /// Accélération d'une flèche au point `p` (gravité, plus le vent en vol).
    pub fn accel(&self, p: Vec2, flying: bool, cfg: &Config) -> Vec2 {
        let g = self.gravity.at(p, &self.bodies, cfg);
        if flying {
            g + Vec2::new(self.wind, 0.0)
        } else {
            g
        }
    }

    /// Chacun regarde vers le gros des autres (au repos, l'arc tourné vers eux).
    fn face_each_other(&mut self) {
        let n = self.archers.len();
        if n < 2 {
            return;
        }
        let sum = self.archers.iter().fold(Vec2::ZERO, |s, a| s + a.pos);
        for a in &mut self.archers {
            let others = (sum - a.pos) * (1.0 / (n - 1) as f32);
            let right = Vec2::new(a.up.y, -a.up.x);
            a.side = if (others - a.pos).dot(right) >= 0.0 {
                Side::Left
            } else {
                Side::Right
            };
        }
    }

    /// Duel sur un terrain donné (utile pour les tests).
    pub fn duel_on(seed: u64, terrain: Terrain, left_x: f32, right_x: f32, cfg: &Config) -> Self {
        let archers = vec![
            make_archer(&terrain, left_x, Side::Left, cfg),
            make_archer(&terrain, right_x, Side::Right, cfg),
        ];
        Self::assemble(seed, terrain, archers, None)
    }

    fn assemble(seed: u64, terrain: Terrain, archers: Vec<Archer>, target: Option<Target>) -> Self {
        let n = archers.len();
        Self {
            seed,
            map: MapKind::default(),
            terrain,
            archers,
            target,
            arrows: Vec::new(),
            hits: 0,
            pending_damage: vec![0; n],
            pending_teleport: vec![None; n],
            tick: 0,
            wind: 0.0,
            wind_max: 0.0,
            rock_zones: Vec::new(),
            obstacles: Vec::new(),
            ice: Vec::new(),
            trees: Vec::new(),
            pond: None,
            fire: Fire::default(),
            balloons: Vec::new(),
            animals: Vec::new(),
            burrows: Vec::new(),
            arrow_kind: None,
            volleys: Vec::new(),
            spread: 1,
            bodies: Vec::new(),
            climates: Vec::new(),
            gravity: Gravity::Down,
            bounds: None,
            view: None,
            old_flight: 0,
            max_flight: None,
            wrap: None,
            ceiling: None,
            vault: None,
            stalactites: Vec::new(),
            mushrooms: Vec::new(),
            toys: Vec::new(),
            toy_clock: ToyClock::default(),
        }
    }

    /// Ajoute ce que les mécaniques demandent : vent, roche, obstacles,
    /// ballons, pouvoir des flèches. Chaque tirage a sa propre graine : le
    /// terrain et les positions restent ceux de la graine de la carte. La
    /// roche et les obstacles font partie de la carte (`map_seed`), le reste
    /// change à chaque manche (graine du monde).
    pub fn decorate(&mut self, map_seed: u64, cfg: &Config) {
        // Pas de vent ni de roche ou d'obstacles sans sol ni gravité vers le bas.
        let down = self.gravity == Gravity::Down;
        let ground = self.bodies.is_empty();
        if cfg.wind_max > 0.0 && down {
            self.wind_max = cfg.wind_max;
            self.wind = draw_wind(&mut Rng::new(self.seed ^ 0x57_1D_57_1D), cfg.wind_max);
        }
        let mut rng = Rng::new(map_seed ^ 0x0B57_AC1E);
        for _ in 0..if ground { cfg.rock_zones } else { 0 } {
            let width = rng.range(6.0, 12.0);
            let mut x = rng.range(0.0, cfg.map_width - width);
            for _ in 0..20 {
                let wet = |p: Pond| x < p.max_x + 1.0 && x + width > p.min_x - 1.0;
                if !self.pond.is_some_and(wet) {
                    break;
                }
                x = rng.range(0.0, cfg.map_width - width);
            }
            self.rock_zones.push((x, x + width));
        }
        if ground {
            // La maison prend la place d'un obstacle.
            let house = cfg.obstacles > 0 && self.place_house(map_seed, cfg);
            let count = cfg.obstacles - u32::from(house);
            if self.map == MapKind::Mountain {
                self.place_pines(map_seed, cfg);
            }
            self.place_obstacles(&mut rng, count);
            self.clear_ice();
        }
        if cfg.toys && self.map == MapKind::Cube {
            self.place_toys(map_seed);
        }
        if map_seed != self.seed {
            // Carte choisie : les ballons et le pouvoir des flèches changent
            // quand même d'une manche à l'autre.
            rng = Rng::new(self.seed ^ 0xDEC0_8A7E);
        }
        self.spawn_balloons(&mut rng, cfg);
        match cfg.map {
            MapKind::Hills => self.place_animals(cfg),
            MapKind::Mountain => self.place_marmots(cfg),
            MapKind::Cave => self.place_bats(cfg),
            MapKind::Cube => self.place_mice(),
            MapKind::Loop => self.place_fish(),
            MapKind::Islands => self.place_gulls(),
            MapKind::Planets => {
                self.climates = planets::climates(map_seed, self.bodies.len());
                self.place_sheep();
            }
            _ => {}
        }
        if cfg.has_torches() {
            self.place_torches(map_seed);
        }
        if cfg.balloons == 0 && !cfg.arsenal.is_empty() {
            let i = (rng.next_u64() % cfg.arsenal.len() as u64) as usize;
            self.arrow_kind = Some(cfg.arsenal[i]);
        }
    }

    /// Début du tour `turn` (après le premier) : nouveau vent s'il y en a, les
    /// ballons restants se déplacent un peu et les ballons percés repoussent
    /// (à la suite des restants, dans `balloons`).
    pub fn new_turn(&mut self, turn: u32, cfg: &Config) {
        self.spread = crescendo_spread(turn, cfg);
        let salt = u64::from(turn).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        if self.wind_max > 0.0 {
            self.wind = draw_wind(
                &mut Rng::new(self.seed ^ 0x57_1D_57_1D ^ salt),
                self.wind_max,
            );
        }
        let mut rng = Rng::new(self.seed ^ 0xBA11_0075 ^ salt);
        self.drift_balloons(&mut rng, cfg);
        self.spawn_balloons(&mut rng, cfg);
    }

    /// Abscisses entre l'archer le plus à gauche et le plus à droite, avec une marge.
    pub(crate) fn middle(&self, margin: f32) -> (f32, f32) {
        let lo = self
            .archers
            .iter()
            .map(|a| a.pos.x)
            .fold(f32::INFINITY, f32::min);
        let hi = self
            .archers
            .iter()
            .map(|a| a.pos.x)
            .fold(f32::NEG_INFINITY, f32::max);
        (lo + margin, (hi - margin).max(lo + margin))
    }

    fn place_obstacles(&mut self, rng: &mut Rng, count: u32) {
        /// Écart gardé avec un archer, un autre obstacle et la mare (m).
        const ARCHER_GAP: f32 = 6.0;
        const GAP: f32 = 1.5;
        const POND_GAP: f32 = 2.5;
        for _ in 0..count {
            let look = match rng.next_u64() % 3 {
                // Sous terre, rien que de gros champignons.
                _ if self.map == MapKind::Cave => ObstacleLook::Stem,
                0 => ObstacleLook::Rock,
                1 => ObstacleLook::Wall,
                _ => ObstacleLook::Trunk,
            };
            let tree = self.draw_tree(rng);
            let mushroom = Mushroom::draw(rng);
            let (half, height) = match look {
                ObstacleLook::Rock => (rng.range(1.0, 1.75), rng.range(1.0, 2.0)),
                ObstacleLook::Wall => (rng.range(0.75, 1.15), rng.range(2.2, 3.6)),
                ObstacleLook::Stem => (mushroom.radius, 0.0),
                _ => {
                    // Autour du pied : le feuillage peut pencher d'un côté.
                    let reach = |(c, r): &(Vec2, f32)| c.x.abs() + r;
                    (tree.crown().iter().map(reach).fold(0.0, f32::max), 0.0)
                }
            };
            // La place où il gêne le moins : `room` est négatif s'il y colle
            // un archer, un autre obstacle ou la mare. Le feuillage d'un arbre
            // peut passer au-dessus de l'eau.
            let foot = if look == ObstacleLook::Trunk {
                0.0
            } else {
                half
            };
            let from_archer = ARCHER_GAP.max(half + 4.0);
            let room = |x: f32| {
                let archers = (self.archers.iter()).map(|a| (a.pos.x - x).abs() - from_archer);
                let others = (self.obstacles.iter())
                    .filter(|o| o.look != ObstacleLook::CubeWall)
                    .map(|o| (o.aabb.min.x - x).max(x - o.aabb.max.x) - half - GAP);
                let pond =
                    (self.pond.iter()).map(|p| (p.min_x - x).max(x - p.max_x) - foot - POND_GAP);
                archers.chain(others).chain(pond).fold(0.0, f32::min)
            };
            let (lo, hi) = self.middle(from_archer);
            let mut x = rng.range(lo, hi);
            for _ in 0..30 {
                if room(x) >= 0.0 {
                    break;
                }
                let other = rng.range(lo, hi);
                if room(other) > room(x) {
                    x = other;
                }
            }
            if self.pond.is_some_and(|p| p.near(x, foot + 0.5)) {
                continue;
            }
            if look == ObstacleLook::Trunk {
                self.plant(tree, x);
                continue;
            }
            if look == ObstacleLook::Stem {
                self.plant_mushroom(mushroom, x);
                continue;
            }
            let base = self.lowest_ground(x - half, x + half) - 0.3;
            let aabb = Aabb {
                min: Vec2::new(x - half, base),
                max: Vec2::new(x + half, base + 0.3 + height),
            };
            self.obstacles.push(Obstacle { aabb, look });
        }
    }

    /// Point le plus bas du sol entre `x0` et `x1`.
    pub(crate) fn lowest_ground(&self, x0: f32, x1: f32) -> f32 {
        self.terrain
            .segments_between(x0, x1)
            .flat_map(|(a, b)| [a, b])
            .filter(|p| p.x >= x0 && p.x <= x1)
            .map(|p| p.y)
            .fold(
                self.terrain.height_at(x0).min(self.terrain.height_at(x1)),
                f32::min,
            )
    }

    /// Vrai si l'abscisse `x` est dans une zone de roche.
    pub fn on_rock(&self, x: f32) -> bool {
        self.rock_zones.iter().any(|&(a, b)| x >= a && x <= b)
    }

    /// Tire une flèche depuis l'arc de l'archer `owner`. Renvoie son indice.
    ///
    /// Elle a le pouvoir gagné par l'archer (ballon) s'il en a un, sinon celui
    /// de la manche.
    pub fn fire(&mut self, owner: usize, shot: Shot, cfg: &Config) -> usize {
        let kind = self.archers[owner]
            .special
            .take()
            .or(self.arrow_kind)
            .unwrap_or(ArrowKind::Normal);
        self.fire_kind(owner, shot, kind, cfg)
    }

    /// Tir complet d'un tour : la première flèche part tout de suite, les
    /// suivantes de la rafale (`cfg.arrows_per_turn`) partent plus tard.
    pub fn launch(&mut self, owner: usize, shot: Shot, cfg: &Config) -> usize {
        let i = self.fire(owner, shot, cfg);
        let delay = libm::roundf(cfg.volley_delay / cfg.dt).max(1.0) as u64;
        for k in 1..u64::from(cfg.arrows_per_turn) {
            self.volleys.push(Volley {
                tick: self.tick + delay * k,
                owner,
                shot,
            });
        }
        i
    }

    /// Tire une flèche du pouvoir `kind`, ou une gerbe en cône : la flèche
    /// shotgun part à [`SHOTGUN_PELLETS`], et le crescendo ajoute
    /// `spread - 1` flèches. On renvoie alors l'indice de celle du milieu.
    fn fire_kind(&mut self, owner: usize, shot: Shot, kind: ArrowKind, cfg: &Config) -> usize {
        let extra = self.spread.max(1) as usize - 1;
        let count = if kind == ArrowKind::Shotgun {
            SHOTGUN_PELLETS + extra
        } else {
            1 + extra
        };
        if count == 1 {
            return self.fire_one(owner, shot, kind, cfg);
        }
        let mid = (count - 1) as f32 / 2.0;
        let mut center = 0;
        for k in 0..count {
            let angle = shot.angle + (k as f32 - mid) * SHOTGUN_SPREAD;
            let i = self.fire_one(owner, Shot { angle, ..shot }, kind, cfg);
            self.arrows[i].pellet = true;
            if k == count / 2 {
                center = i;
            }
        }
        center
    }

    fn fire_one(&mut self, owner: usize, shot: Shot, kind: ArrowKind, cfg: &Config) -> usize {
        let dir = Vec2::from_angle(shot.angle);
        let mut pos = self.archers[owner]
            .bow_pose(shot.angle, shot.power, cfg)
            .tip;
        // Tir vers ses pieds : la pointe démarrerait sous le sol et ne le
        // croiserait jamais. On la pose juste au-dessus, elle s'y plante aussitôt.
        let ground = self.terrain.height_at(pos.x);
        if pos.y < ground + 0.01 {
            pos.y = ground + 0.01;
        }
        // Même chose sur une planète ou une île.
        for b in &self.bodies {
            if b.contains(pos) {
                let (q, n) = b.surface(pos);
                pos = q + n * 0.01;
            }
        }
        // Un jouet collé à l'archer : elle part devant, pas dedans.
        let shoulder = self.archers[owner].shoulder(cfg);
        for t in &self.toys {
            if let Some((at, _)) = t.hit(shoulder, pos) {
                pos = shoulder.lerp(pos, at) - dir * 0.02;
            }
        }
        self.arrows.push(Arrow {
            pos,
            vel: dir * cfg.arrow_speed(shot.power),
            angle: shot.angle,
            state: ArrowState::Flying,
            owner,
            armed: false,
            in_archer: None,
            in_animal: None,
            wet: false,
            sliding: false,
            lit: false,
            kind,
            bounces: 0,
            spin: 0.0,
            age: 0,
            pellet: false,
            well: kind == ArrowKind::BlackHole,
        });
        self.arrows.len() - 1
    }

    /// Vrai quand plus aucune flèche ne bouge ni n'attend de partir, et
    /// qu'aucun animal touché, aucune stalactite ni aucun gros jouet ne bouge, ni
    /// aucun feuillage ou toit ne brûle encore.
    pub fn is_idle(&self) -> bool {
        self.volleys.is_empty()
            && self.arrows.iter().all(|a| !a.is_moving())
            && self.animals.iter().all(|a| a.state != AnimalState::Falling)
            && !self.still_burning()
            && !self.stalactites.iter().any(Stalactite::is_moving)
            && !self.toys_moving()
    }

    /// Retire les flèches qui ne bougent plus.
    pub fn clear_arrows(&mut self) {
        self.arrows.retain(|a| a.is_moving());
    }

    /// Entre deux tours : les animaux finissent leur bond ou leur trajet,
    /// l'herbe s'éteint.
    pub fn settle(&mut self, cfg: &Config) {
        self.settle_animals(cfg);
        self.settle_fire();
    }

    /// Applique d'un coup les dégâts et les téléportations du tour.
    pub fn end_turn(&mut self, cfg: &Config) {
        if !BLACK_HOLE_LASTS_ROUND {
            // Les trous noirs plantés s'éteignent avec le tour.
            for a in &mut self.arrows {
                if !a.is_moving() {
                    a.well = false;
                }
            }
        }
        self.settle(cfg);
        self.rest_toys();
        for (archer, dmg) in self.archers.iter_mut().zip(&mut self.pending_damage) {
            archer.hp = archer.hp.saturating_sub(*dmg);
            *dmg = 0;
        }
        for k in 0..self.archers.len() {
            if let Some(at) = self.pending_teleport[k].take() {
                if self.archers[k].is_alive() {
                    if self.bodies.is_empty() {
                        self.move_archer(k, at.x, cfg);
                    } else {
                        self.move_archer_on_bodies(k, at, cfg);
                    }
                }
            }
        }
    }

    /// Abscisse libre la plus proche de `x` pour l'archer `k` : dans la map,
    /// hors des obstacles et sans chevaucher les autres archers vivants
    /// (`min_archer_gap`). Si on tombe sur un autre archer, on est repoussé de préférence
    /// du côté d'où on vient.
    fn free_spot(&self, k: usize, x: f32, cfg: &Config) -> f32 {
        let (lo, hi) = (cfg.edge_margin, cfg.map_width - cfg.edge_margin);
        let x = x.clamp(lo, hi);
        let half = cfg.archer_half_width;
        let gap = min_archer_gap(cfg);
        let free = |x: f32| {
            x >= lo
                    && x <= hi
                    // Les murs du cube sont hors de la map, et le plafond au-dessus.
                    && self
                        .obstacles
                        .iter()
                        .filter(|o| o.look != ObstacleLook::CubeWall && o.is_solid())
                        // On tient debout sous un arbre.
                        .filter(|o| o.aabb.min.y < self.terrain.height_at(x) + cfg.archer_height + 0.3)
                        .all(|o| x <= o.aabb.min.x - half - 0.1 || x >= o.aabb.max.x + half + 0.1)
                    && !self.pond.is_some_and(|p| p.near(x, half))
                    && !self.toy_at(x, half + 0.1, cfg.archer_height)
                    && self.archers.iter().enumerate().all(|(j, a)| {
                        j == k || !a.is_alive() || (x - a.pos.x).abs() >= gap
                    })
        };
        // À égalité, on préfère le côté de l'archer qui se téléporte.
        let first = if self.archers[k].pos.x < x { -1.0 } else { 1.0 };
        const STEP: f32 = 0.05;
        let steps = ((hi - lo) / STEP) as u32 + 2;
        for i in 0..=steps {
            let d = i as f32 * STEP;
            for s in [first, -first] {
                let c = x + s * d;
                if free(c) {
                    return c;
                }
            }
        }
        // Map pleine (ne devrait pas arriver) : on reste où on est.
        self.archers[k].pos.x
    }

    /// Pose l'archer `k` au sol à l'abscisse `x` (dans la map, hors des obstacles).
    pub(crate) fn move_archer(&mut self, k: usize, x: f32, cfg: &Config) {
        let x = self.free_spot(k, x, cfg);
        let to = Vec2::new(x, self.terrain.height_at(x));
        let delta = to - self.archers[k].pos;
        self.archers[k].pos = to;
        // Les flèches plantées dans l'archer le suivent.
        for arrow in &mut self.arrows {
            if arrow.in_archer == Some(k) {
                arrow.pos += delta;
            }
        }
        // Chacun regarde vers le gros des autres.
        let n = self.archers.len();
        if n > 1 {
            let sum: f32 = self.archers.iter().map(|a| a.pos.x).sum();
            for a in &mut self.archers {
                let others = (sum - a.pos.x) / (n - 1) as f32;
                a.side = if a.pos.x <= others {
                    Side::Left
                } else {
                    Side::Right
                };
            }
        }
    }

    /// Pose l'archer `k` debout sur le corps le plus proche de `at`, sans
    /// chevaucher les autres archers vivants (on glisse le long de la surface
    /// juste ce qu'il faut).
    fn move_archer_on_bodies(&mut self, k: usize, at: Vec2, cfg: &Config) {
        let gap = min_archer_gap(cfg);
        let stand = |p: Vec2| {
            self.bodies
                .iter()
                .filter_map(|b| b.stand(p))
                .min_by(|x, y| (p - x.0).length().total_cmp(&(p - y.0).length()))
        };
        let free = |pos: Vec2| {
            self.archers
                .iter()
                .enumerate()
                .all(|(j, a)| j == k || !a.is_alive() || (a.pos - pos).length() >= gap)
        };
        let Some((pos, up)) = stand(at) else {
            return;
        };
        let mut spot = None;
        'search: for i in 0..=600 {
            let d = i as f32 * 0.05;
            for s in [1.0, -1.0] {
                let Some((p, u)) = stand(pos + up.perp() * (s * d)) else {
                    continue;
                };
                if free(p) {
                    spot = Some((p, u));
                    break 'search;
                }
            }
        }
        let Some((to, up)) = spot else {
            return;
        };
        let old = self.archers[k];
        self.archers[k].pos = to;
        self.archers[k].up = up;
        // Les flèches plantées dans l'archer le suivent (tournées avec lui).
        let rot = |v: Vec2| {
            let (c, s) = (old.up.dot(up), old.up.cross(up));
            Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
        };
        let turn = libm::atan2f(old.up.cross(up), old.up.dot(up));
        for arrow in &mut self.arrows {
            if arrow.in_archer == Some(k) {
                arrow.pos = to + rot(arrow.pos - old.pos);
                arrow.angle += turn;
            }
        }
        self.face_each_other();
    }

    /// Joue un tour entier : chaque archer vivant tire (ou non), la simulation
    /// tourne jusqu'à ce que tout soit arrêté, puis les dégâts sont appliqués.
    pub fn play_turn(&mut self, shots: &[Option<Shot>], cfg: &Config) -> TurnResult {
        for (owner, shot) in shots.iter().enumerate() {
            if let Some(shot) = shot {
                if self.archers[owner].is_alive() {
                    self.launch(owner, *shot, cfg);
                }
            }
        }
        let mut events = Vec::new();
        let mut step = 0u32;
        // Garde-fou : une flèche finit toujours au sol, hors map ou au bout
        // de `max_flight` (60 s) bien avant.
        while !self.is_idle() && step < 60 * 90 {
            step += 1;
            events.extend(self.step(cfg).into_iter().map(|e| (step, e)));
        }
        self.end_turn(cfg);
        TurnResult {
            events,
            hp: self.archers.iter().map(|a| a.hp).collect(),
        }
    }

    /// Trajet prévu d'un tir de `owner`, de l'arc jusqu'au premier impact,
    /// sur une copie du monde (pour l'aperçu de trajectoire).
    pub fn predict(&self, owner: usize, shot: Shot, cfg: &Config) -> Vec<Vec2> {
        self.predict_steps(owner, shot, cfg, 60 * 20)
    }

    /// Comme [`World::predict`], limité à `steps` pas (aperçu court : bien
    /// moins cher à calculer à chaque image).
    pub fn predict_steps(&self, owner: usize, shot: Shot, cfg: &Config, steps: usize) -> Vec<Vec2> {
        let mut sim = self.clone();
        sim.arrows.retain(|a| a.state == ArrowState::Stuck);
        sim.volleys.clear();
        let i = sim.fire(owner, shot, cfg);
        let mut points = vec![sim.arrows[i].pos];
        for _ in 0..steps {
            sim.step(cfg);
            points.push(sim.arrows[i].pos);
            if !sim.arrows[i].is_moving() {
                break;
            }
        }
        points
    }

    /// Avance la simulation d'un pas `cfg.dt`.
    pub fn step(&mut self, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        self.tick += 1;

        // 0. Les flèches de rafale dont c'est l'heure partent.
        if !self.volleys.is_empty() {
            let tick = self.tick;
            let (due, later): (Vec<Volley>, Vec<Volley>) =
                self.volleys.iter().partition(|v| v.tick <= tick);
            self.volleys = later;
            for v in due {
                if self.archers[v.owner].is_alive() {
                    let kind = self.arrow_kind.unwrap_or(ArrowKind::Normal);
                    self.fire_kind(v.owner, v.shot, kind, cfg);
                }
            }
        }

        // 0 bis. Les animaux bougent.
        self.step_animals(cfg);

        // 1. Déplacements prévus pendant ce pas. Les trous noirs attirent
        // les autres flèches qui bougent (pas les autres trous noirs).
        let wells: Vec<(usize, Vec2)> = self
            .arrows
            .iter()
            .enumerate()
            .filter(|(_, a)| a.well && a.state != ArrowState::Gone)
            .map(|(j, a)| (j, a.well_center(cfg)))
            .collect();
        let mut moves: Vec<Option<(Vec2, Vec2)>> = self
            .arrows
            .iter()
            .map(|a| {
                a.is_moving().then(|| {
                    // Le vent pousse toutes les flèches qui bougent, même
                    // celles qui tournoient après un choc.
                    let mut acc = self.accel(a.pos, true, cfg);
                    if a.state == ArrowState::Flying {
                        acc += self.orbit_guide(a, cfg);
                    }
                    // Frottement de l'air, opposé à la vitesse et en v² : les
                    // tirs rapides et longs perdent le plus de vitesse.
                    let drag = a.vel * (-self.air(a.pos, cfg) * a.vel.length());
                    // Euler semi-implicite : vitesse d'abord, puis position.
                    // (Il garde les orbites stables autour des planètes.)
                    if a.kind != ArrowKind::BlackHole {
                        for &(_, c) in &wells {
                            acc += black_hole_pull(c, a.center(cfg));
                        }
                    }
                    if a.is_sliding() {
                        return self.slide_move(a, acc, cfg);
                    }
                    let mut vel = a.vel + (acc + drag) * cfg.dt;
                    if a.wet {
                        vel = vel * WATER_DRAG;
                    }
                    if a.spin == 0.0 {
                        (vel, a.pos + vel * cfg.dt)
                    } else {
                        // Une flèche qui tournoie : son centre de gravité suit
                        // la vitesse, et la pointe tourne autour.
                        let center = a.center(cfg) + vel * cfg.dt;
                        let dir = Vec2::from_angle(a.angle + a.spin * cfg.dt);
                        (vel, center + dir * (cfg.arrow_length * COM_FROM_TIP))
                    }
                })
            })
            .collect();

        // Les ballons dérivent vers les trous noirs actifs ; trop près, ils
        // sont avalés et comptent comme percés par le tireur du trou noir.
        if !wells.is_empty() && !self.balloons.is_empty() {
            let mut k = 0;
            while k < self.balloons.len() {
                let b = self.balloons[k];
                let mut pull = Vec2::ZERO;
                for &(_, c) in &wells {
                    pull += black_hole_pull(c, b.pos);
                }
                let mut drift = pull * BLACK_HOLE_BALLOON_DRIFT;
                let speed = drift.length();
                if speed > BLACK_HOLE_BALLOON_MAX_SPEED {
                    drift = drift * (BLACK_HOLE_BALLOON_MAX_SPEED / speed);
                }
                let pos = b.pos + drift * cfg.dt;
                let eaten = wells
                    .iter()
                    .find(|&&(_, c)| (pos - c).length() <= BLACK_HOLE_SWALLOW + b.radius);
                if let Some(&(hole, _)) = eaten {
                    self.balloons.remove(k);
                    self.award_balloon(hole, pos, k, cfg, &mut events);
                } else {
                    self.balloons[k].pos = pos;
                    k += 1;
                }
            }
        }
        // Les trous noirs qui bougent encore : s'ils se plantent pendant ce
        // pas, ils aspirent les archers proches (voir plus bas).
        let flying_holes: Vec<usize> = wells
            .iter()
            .map(|&(j, _)| j)
            .filter(|&j| self.arrows[j].is_moving())
            .collect();

        // 1 bis. Une flèche passée trop près d'un trou noir est avalée.
        if !wells.is_empty() {
            for (i, mv) in moves.iter_mut().enumerate() {
                let Some((_, new_pos)) = *mv else {
                    continue;
                };
                let old = self.arrows[i];
                if old.kind == ArrowKind::BlackHole {
                    continue;
                }
                let c1 = new_pos - Vec2::from_angle(old.angle) * (cfg.arrow_length * COM_FROM_TIP);
                let swallowed = wells.iter().find(|&&(_, w)| {
                    segment_distance(old.center(cfg), c1, w, w) <= BLACK_HOLE_SWALLOW
                });
                if let Some(&(hole, at)) = swallowed {
                    let arrow = &mut self.arrows[i];
                    arrow.pos = at;
                    arrow.vel = Vec2::ZERO;
                    arrow.spin = 0.0;
                    arrow.state = ArrowState::Gone;
                    *mv = None;
                    events.push(Event::Swallowed { arrow: i, hole, at });
                }
            }
        }

        // 2. Collisions entre flèches qui bougent : elles rebondissent l'une
        // sur l'autre en tournoyant, et restent dangereuses.
        // Seules les flèches qui bougent se percutent : on ne parcourt que
        // leurs paires (dans le même ordre qu'avant), et pas les centaines de
        // flèches plantées.
        let mut collided = vec![false; self.arrows.len()];
        let moving: Vec<usize> = (0..self.arrows.len())
            .filter(|&i| moves[i].is_some())
            .collect();
        for (n, &i) in moving.iter().enumerate() {
            for &j in &moving[n + 1..] {
                let (a, b) = (self.arrows[i], self.arrows[j]);
                // Encore au contact depuis le choc précédent : elles sont en
                // train de se séparer, pas de nouveau choc.
                if segment_distance(a.tail(cfg), a.pos, b.tail(cfg), b.pos)
                    <= 2.0 * cfg.arrow_radius
                {
                    continue;
                }
                if collided[i] || collided[j] {
                    continue;
                }
                // Les flèches d'une même gerbe partent du même point : elles
                // ne se percutent pas entre elles.
                if a.pellet && b.pellet && a.owner == b.owner {
                    continue;
                }
                let (Some(ma), Some(mb)) = (moves[i], moves[j]) else {
                    continue;
                };
                let (pa, pb) = (ma.1, mb.1);
                if let Some(t) = arrows_collide(&a, ma, &b, mb, cfg) {
                    collided[i] = true;
                    collided[j] = true;
                    for (k, p, v) in [
                        (i, a.pos.lerp(pa, t), a.vel.lerp(ma.0, t)),
                        (j, b.pos.lerp(pb, t), b.vel.lerp(mb.0, t)),
                    ] {
                        let arrow = &mut self.arrows[k];
                        arrow.pos = p;
                        arrow.vel = v;
                        arrow.angle = v.angle();
                        arrow.state = ArrowState::Falling;
                    }
                    let at = self.arrows_bounce_off(i, j, cfg);
                    events.push(Event::ArrowsCollided { a: i, b: j, at });
                }
            }
        }

        // 3. Chaque flèche avance jusqu'à son premier obstacle. Les poussées
        // des explosions sont appliquées après, pour toutes les flèches.
        let mut kicks: Vec<(usize, Vec2)> = Vec::new();
        for i in 0..self.arrows.len() {
            if collided[i] {
                continue;
            }
            let Some((vel, new_pos)) = moves[i] else {
                continue;
            };
            let old = self.arrows[i];
            let falling = old.state == ArrowState::Falling;
            let impact = self.first_impact(i, old.pos, new_pos, cfg);
            let end = impact.map_or(new_pos, |(t, _)| old.pos.lerp(new_pos, t));
            if !old.lit && !old.wet && self.crosses_flame(old.pos, end) {
                self.arrows[i].lit = true;
                events.push(Event::Lit { arrow: i, at: end });
            }
            if let Some((t, at)) = self.splash(&old, new_pos) {
                if impact.is_none_or(|(hit, _)| t < hit) {
                    self.pop_balloons(i, old.pos, at, cfg, &mut events);
                    let arrow = &mut self.arrows[i];
                    arrow.pos = at;
                    arrow.vel = vel * SPLASH_KEEP;
                    arrow.spin *= SPLASH_KEEP;
                    arrow.wet = true;
                    arrow.lit = false;
                    arrow.armed = true;
                    events.push(Event::Splash { arrow: i, at });
                    continue;
                }
            }

            if falling {
                // Une flèche qui tombe est une tige entière, pas seulement une
                // pointe : son empennage peut toucher le sol (elle s'y couche),
                // et son empennage ou son fût peuvent taper un obstacle (elle
                // repart alors comme sur la pierre).
                let angle1 = old.angle + old.spin * cfg.dt;
                let tail0 = old.tail(cfg);
                let tail1 = new_pos - Vec2::from_angle(angle1) * cfg.arrow_length;
                let mut body: Option<(f32, Vec2, Vec2, bool)> = None;
                let mut consider = |hit: (f32, Vec2, Vec2, bool)| {
                    if body.is_none_or(|b| hit.0 < b.0) {
                        body = Some(hit);
                    }
                };
                // Un empennage parti de sous le sol en ressort sans s'y coucher.
                if !self.underground(tail0) {
                    if let Some((t, n)) = self.ground_hit(tail0, tail1) {
                        // Contre le plafond de la grotte, elle rebondit
                        // comme sur la pierre au lieu de s'y coucher.
                        consider((t, tail0.lerp(tail1, t), n, n.y >= 0.0));
                    }
                }
                if let Some((t, n)) = self.tail_obstacle_hit(tail0, tail1) {
                    consider((t, tail0.lerp(tail1, t), n, false));
                }
                for toy in self.toys.iter().filter(|t| !t.contains(tail0)) {
                    if let Some((t, n)) = toy.hit(tail0, tail1) {
                        consider((t, tail0.lerp(tail1, t), n, false));
                    }
                }
                if let Some((t, at, n)) = self.shaft_corner_hit(&old, new_pos, angle1, cfg) {
                    consider((t, at, n, false));
                }
                if let Some((tt, at, n, on_ground)) = body {
                    if impact.is_none_or(|(t, _)| tt < t) {
                        let tip = old.pos.lerp(new_pos, tt);
                        let angle = old.angle + old.spin * cfg.dt * tt;
                        if on_ground {
                            self.lay_flat(i, at, n, cfg);
                            events.push(Event::HitGround { arrow: i, at });
                        } else if self.knock(i, vel, tip, angle, at, n, cfg) {
                            events.push(Event::Knock { arrow: i, at });
                        } else {
                            events.push(Event::HitObstacle { arrow: i, at });
                        }
                        continue;
                    }
                }
            }

            match impact {
                Some((t, hit)) => {
                    let at = old.pos.lerp(new_pos, t);
                    self.pop_balloons(i, old.pos, at, cfg, &mut events);
                    self.arrows[i].sliding = false;
                    if let Hit::Toy(k, n) = hit {
                        if self.hit_toy(i, k, vel, at, n, cfg, &mut events, &mut kicks) {
                            continue;
                        }
                    }
                    if self.bounce(i, vel, at, hit) {
                        events.push(Event::Bounce { arrow: i, at });
                        continue;
                    }
                    if matches!(hit, Hit::Ground(_)) && self.start_slide(i, vel, at) {
                        events.push(Event::Slide { arrow: i, at });
                        continue;
                    }
                    if let Hit::Obstacle(n, look) = hit {
                        if look.material() == Material::Stone {
                            if vel.length() >= WALL_BREAK_SPEED {
                                if let Some(top) = self.break_wall_at(at, &mut events) {
                                    if at.y > top && old.kind != ArrowKind::Explosive {
                                        // Elle traverse les pierres qui
                                        // tombent et retombe en tournoyant.
                                        let arrow = &mut self.arrows[i];
                                        arrow.pos = at;
                                        arrow.vel = vel * WALL_KEEP;
                                        arrow.spin = if vel.x > 0.0 { -9.0 } else { 9.0 };
                                        arrow.state = ArrowState::Falling;
                                        arrow.armed = true;
                                        continue;
                                    }
                                }
                            }
                            let angle = if falling {
                                old.angle + old.spin * cfg.dt * t
                            } else {
                                vel.angle()
                            };
                            if self.knock(i, vel, at, angle, at, n, cfg) {
                                events.push(Event::Knock { arrow: i, at });
                                if old.kind == ArrowKind::Explosive {
                                    // L'explosive éclate au contact de la pierre.
                                    self.arrows[i].state = ArrowState::Stuck;
                                    self.arrows[i].vel = Vec2::ZERO;
                                    self.arrows[i].spin = 0.0;
                                    self.explode(i, at, vel, None, cfg, &mut events, &mut kicks);
                                }
                            } else {
                                events.push(Event::HitObstacle { arrow: i, at });
                            }
                            continue;
                        }
                    }
                    if falling && matches!(hit, Hit::Ground(_)) && !old.tip_first(vel, cfg) {
                        // La pointe touche le sol sans arriver dans l'axe :
                        // la flèche se couche au lieu de se planter. Contre
                        // le plafond de la grotte, elle repart comme sur la
                        // pierre.
                        if let Hit::Ground(n) = hit {
                            if n.y < 0.0 {
                                let angle = old.angle + old.spin * cfg.dt * t;
                                if self.knock(i, vel, at, angle, at, n, cfg) {
                                    events.push(Event::Knock { arrow: i, at });
                                } else {
                                    events.push(Event::HitGround { arrow: i, at });
                                }
                                continue;
                            }
                            self.lay_flat(i, at, n, cfg);
                            events.push(Event::HitGround { arrow: i, at });
                            continue;
                        }
                    }
                    let arrow = &mut self.arrows[i];
                    arrow.pos = at;
                    arrow.vel = Vec2::ZERO;
                    if !falling {
                        arrow.angle = vel.angle();
                    } else {
                        arrow.angle =
                            Vec2::from_angle(arrow.angle + arrow.spin * cfg.dt * t).angle();
                    }
                    arrow.spin = 0.0;
                    arrow.state = ArrowState::Stuck;
                    let mut direct = None;
                    events.push(match hit {
                        Hit::Ground(_) => Event::HitGround { arrow: i, at },
                        Hit::Target => {
                            self.hits += 1;
                            Event::HitTarget { arrow: i, at }
                        }
                        Hit::Archer(archer) => {
                            arrow.in_archer = Some(archer);
                            // Un trou noir qui touche un archer se referme
                            // dans sa cible : sinon, planté dans son corps, il
                            // avalerait les flèches qui visent cet archer et
                            // le protégerait.
                            arrow.well = false;
                            direct = Some(archer);
                            let dmg = &mut self.pending_damage[archer];
                            *dmg = dmg.saturating_add(1);
                            Event::HitArcher {
                                arrow: i,
                                archer,
                                at,
                            }
                        }
                        Hit::Animal(animal) => {
                            arrow.in_animal = Some(animal);
                            // La pointe entre dans le corps.
                            arrow.pos += Vec2::from_angle(arrow.angle) * ANIMAL_DEPTH;
                            arrow.well = false;
                            self.kill_animal(animal, vel);
                            Event::HitAnimal {
                                arrow: i,
                                animal,
                                at,
                            }
                        }
                        Hit::Arrow(other, _) => Event::HitArrow {
                            arrow: i,
                            other,
                            at,
                        },
                        Hit::Obstacle(..) | Hit::Toy(..) => Event::HitObstacle { arrow: i, at },
                    });
                    // Après un choc, la flèche garde son pouvoir.
                    match old.kind {
                        ArrowKind::Explosive if !old.wet => {
                            self.explode(i, at, vel, direct, cfg, &mut events, &mut kicks)
                        }
                        ArrowKind::Teleport
                            if !matches!(hit, Hit::Archer(_) | Hit::Target | Hit::Animal(_)) =>
                        {
                            self.pending_teleport[old.owner] = Some(at);
                        }
                        _ => {}
                    }
                }
                None => {
                    self.pop_balloons(i, old.pos, new_pos, cfg, &mut events);
                    if old.is_sliding() && self.end_slide(i, vel, new_pos, cfg, &mut events) {
                        continue;
                    }
                    let left_ice = old.is_sliding() && !self.arrows[i].sliding;
                    let owner_box = self.archers[old.owner].hitbox(cfg);
                    let max_flight = self.max_flight;
                    let bounds = self.bounds;
                    let (view, old_flight) = (self.view, self.old_flight);
                    let wrap = self.wrap;
                    let arrow = &mut self.arrows[i];
                    // Carte Boucle : sortie d'un côté, retour par l'autre.
                    let new_pos = wrap.map_or(new_pos, |w| w.wrap(new_pos));
                    if !left_ice {
                        arrow.pos = new_pos;
                        arrow.vel = vel;
                    }
                    if left_ice {
                        // Déjà repartie en l'air, voir `end_slide`.
                    } else if !falling {
                        arrow.angle = vel.angle();
                    } else if arrow.spin != 0.0 {
                        arrow.angle += arrow.spin * cfg.dt;
                        arrow.spin *= SPIN_DAMPING;
                    }
                    if !owner_box.contains(new_pos) {
                        arrow.armed = true;
                    }
                    if self.pond.is_none_or(|p| new_pos.y > p.level + 0.2) {
                        arrow.wet = false;
                    }
                    arrow.age += 1;
                    let outside = match bounds {
                        Some(b) => !b.contains(new_pos),
                        None => {
                            new_pos.x < self.terrain.min_x()
                                || new_pos.x > self.terrain.max_x()
                                || new_pos.y < cfg.kill_y
                        }
                    };
                    // Une vieille flèche sortie de la vue ne reviendra pas
                    // à temps ; une flèche encore visible reste.
                    let stray =
                        arrow.age >= old_flight && view.is_some_and(|v| !v.contains(new_pos));
                    let lost = stray || max_flight.is_some_and(|m| arrow.age >= m);
                    if outside || lost {
                        arrow.state = ArrowState::Gone;
                        events.push(Event::OutOfBounds { arrow: i });
                    }
                }
            }
        }
        self.apply_kicks(&kicks);
        for j in flying_holes {
            if self.arrows[j].state == ArrowState::Stuck && self.arrows[j].well {
                self.pull_archers(j, cfg, &mut events);
            }
        }
        self.step_stalactites(cfg, &mut events);
        self.step_toys(cfg, &mut events);
        self.scare_animals(&events);
        self.step_fire(&events);
        events
    }

    /// Un trou noir vient de se planter : chaque archer vivant dans sa
    /// portée glisse vers lui le long du sol (voir [`BLACK_HOLE_ARCHER_PULL`]),
    /// sans le dépasser.
    fn pull_archers(&mut self, hole: usize, cfg: &Config, events: &mut Vec<Event>) {
        let c = self.arrows[hole].well_center(cfg);
        for k in 0..self.archers.len() {
            let archer = self.archers[k];
            if !archer.is_alive() || self.arrows[hole].in_archer == Some(k) {
                continue;
            }
            let d = archer.hitbox(cfg).distance(c);
            if d >= BLACK_HOLE_REACH {
                continue;
            }
            // Forte jusqu'à mi-portée, puis s'éteint au bord : un archer à
            // moins de ~6,5 m est aspiré jusqu'au bord du trou.
            let fade = 1.0 - (d / BLACK_HOLE_REACH) * (d / BLACK_HOLE_REACH);
            let right = Vec2::new(archer.up.y, -archer.up.x);
            let dx = (c - archer.pos).dot(right);
            // On s'arrête au bord du trou, sans le traverser.
            let room = dx.abs() - cfg.archer_half_width - BLACK_HOLE_SWALLOW;
            let pull = (BLACK_HOLE_ARCHER_PULL * fade).min(room);
            if pull >= 0.1 {
                let from = archer.pos;
                let step = dx.signum() * pull;
                if self.bodies.is_empty() {
                    self.move_archer(k, archer.pos.x + step, cfg);
                } else {
                    self.move_archer_on_bodies(k, archer.pos + right * step, cfg);
                }
                if (self.archers[k].pos - from).length() > 0.05 {
                    events.push(Event::Pushed { archer: k, from });
                }
            }
            // Aspiré jusqu'au bord du trou (ou déjà contre lui) : 1 PV.
            let archer = self.archers[k];
            let gap = (c - archer.pos).dot(right).abs() - cfg.archer_half_width;
            if gap <= BLACK_HOLE_SWALLOW + BLACK_HOLE_EDGE {
                let dmg = &mut self.pending_damage[k];
                *dmg = dmg.saturating_add(1);
                events.push(Event::Sucked { archer: k, at: c });
            }
        }
    }

    /// Poussées du souffle sur les flèches : celles qui bougent changent de
    /// vitesse (une flèche en vol garde son pouvoir et peut encore blesser) ;
    /// celles plantées dans le décor sont arrachées et retombent en tournoyant.
    fn apply_kicks(&mut self, kicks: &[(usize, Vec2)]) {
        for &(j, dv) in kicks {
            // Plantée dans le plafond de la grotte : elle en sort par le bas.
            let p = self.arrows[j].pos;
            let up = if self
                .ceiling
                .as_ref()
                .is_some_and(|c| p.y > c.height_at(p.x) - 0.2)
            {
                -1.0
            } else {
                1.0
            };
            let arrow = &mut self.arrows[j];
            match arrow.state {
                ArrowState::Flying | ArrowState::Falling => arrow.vel += dv,
                ArrowState::Stuck if arrow.in_archer.is_none() && arrow.in_animal.is_none() => {
                    // Toujours un peu vers le haut, pour sortir du sol (vers
                    // le bas pour sortir du plafond).
                    let speed = dv.length();
                    let dv = Vec2::new(dv.x, up * (up * dv.y).max(0.5 * speed));
                    if arrow.kind == ArrowKind::Explosive {
                        // Elle a déjà explosé : sinon, deux explosives plantées
                        // côte à côte s'arrachent et éclatent sans fin.
                        arrow.kind = ArrowKind::Normal;
                    }
                    arrow.pos += Vec2::new(0.0, 0.05 * up);
                    arrow.vel = dv;
                    arrow.spin = if dv.x >= 0.0 { -BLAST_SPIN } else { BLAST_SPIN };
                    arrow.state = ArrowState::Falling;
                    arrow.armed = true;
                }
                _ => {}
            }
        }
    }

    /// Choc physique entre les flèches `i` et `j`, posées à l'instant du
    /// contact : chacune est une tige rigide, avec sa masse et son inertie.
    /// L'impulsion au point de contact échange la quantité de mouvement le
    /// long de la normale, et le frottement en biais les fait tournoyer.
    /// Renvoie le point de contact.
    fn arrows_bounce_off(&mut self, i: usize, j: usize, cfg: &Config) -> Vec2 {
        let (a, b) = (self.arrows[i], self.arrows[j]);
        let (da, db) = (Vec2::from_angle(a.angle), Vec2::from_angle(b.angle));
        let (ca, cb) = closest_points(a.tail(cfg), a.pos, b.tail(cfg), b.pos);
        let contact = ca.lerp(cb, 0.5);

        // Normale de A vers B. Si les fûts se croisent, on prend la normale
        // du fût touché par la pointe la plus proche de l'autre flèche.
        let mut n = (cb - ca).normalized();
        if n == Vec2::ZERO && da.cross(db).abs() < 0.2 {
            // Presque parallèles (face à face) : le choc suit leur rapprochement.
            n = (a.vel - b.vel).normalized();
        }
        if n == Vec2::ZERO {
            let a_tip_on_b = (closest_on_segment(a.pos, b.tail(cfg), b.pos) - a.pos).length();
            let b_tip_on_a = (closest_on_segment(b.pos, a.tail(cfg), a.pos) - b.pos).length();
            n = if a_tip_on_b <= b_tip_on_a {
                db.perp()
            } else {
                da.perp()
            };
        }
        // A s'approche de B le long de n.
        if (a.vel - b.vel).dot(n) < 0.0 {
            n = -n;
        }

        let (ma, mb) = (a.kind.mass(), b.kind.mass());
        let l2 = cfg.arrow_length * cfg.arrow_length / 12.0;
        let (ia, ib) = (ma * l2, mb * l2);
        let (ra, rb) = (contact - a.center(cfg), contact - b.center(cfg));
        let vel_at = |arrow: &Arrow, r: Vec2| arrow.vel + r.perp() * arrow.spin;
        let rel = vel_at(&a, ra) - vel_at(&b, rb);
        let k = |dir: Vec2| {
            1.0 / ma
                + 1.0 / mb
                + ra.cross(dir) * ra.cross(dir) / ia
                + rb.cross(dir) * rb.cross(dir) / ib
        };

        // Une flèche qui tournoie peut avoir son point de contact qui
        // s'éloigne déjà de l'autre : pas de poussée qui les attirerait.
        let jn = ((1.0 + ARROW_RESTITUTION) * rel.dot(n) / k(n)).max(0.0);
        let t = n.perp();
        let jt = (rel.dot(t) / k(t)).clamp(-ARROW_FRICTION * jn, ARROW_FRICTION * jn);
        // Impulsion reçue par A ; B reçoit l'opposée.
        let p = -(n * jn + t * jt);
        for (k, sign, m, inertia, r) in [(i, 1.0, ma, ia, ra), (j, -1.0, mb, ib, rb)] {
            let arrow = &mut self.arrows[k];
            arrow.vel += p * (sign / m);
            arrow.spin = (arrow.spin + sign * r.cross(p) / inertia).clamp(-MAX_SPIN, MAX_SPIN);
        }
        contact
    }

    /// La flèche `i` tape contre une pierre de normale `normal`, au point
    /// `contact` (sa pointe ou son empennage) ; à cet instant sa pointe est en
    /// `tip` et son orientation vaut `angle`. La pierre ne bouge pas, la flèche
    /// est une tige rigide (même modèle que [`World::arrows_bounce_off`], avec
    /// une masse infinie en face). L'impulsion au point de contact la renvoie,
    /// le frottement la fait tournoyer, puis elle retombe (état `Falling`).
    /// Renvoie faux si elle arrive trop lentement ou a déjà trop tapé : elle
    /// se pose alors contre la pierre.
    #[allow(clippy::too_many_arguments)]
    fn knock(
        &mut self,
        i: usize,
        vel: Vec2,
        tip: Vec2,
        angle: f32,
        contact: Vec2,
        normal: Vec2,
        cfg: &Config,
    ) -> bool {
        let mut a = self.arrows[i];
        a.pos = tip;
        a.angle = angle;
        a.vel = vel;
        let r = contact - a.center(cfg);
        let rel = a.vel + r.perp() * a.spin;
        // La normale fait face à la flèche.
        let n = if rel.dot(normal) > 0.0 {
            -normal
        } else {
            normal
        };
        let approach = -rel.dot(n);
        if a.bounces >= STONE_MAX_KNOCKS || approach < STONE_REST_SPEED {
            self.rest_against(i, angle, tip, contact, n, cfg);
            return false;
        }
        let m = self.arrows[i].kind.mass();
        let inertia = m * cfg.arrow_length * cfg.arrow_length / 12.0;
        let k = |dir: Vec2| 1.0 / m + r.cross(dir) * r.cross(dir) / inertia;
        let jn = (1.0 + STONE_RESTITUTION) * approach / k(n);
        let t = n.perp();
        let jt = (-rel.dot(t) / k(t)).clamp(-STONE_FRICTION * jn, STONE_FRICTION * jn);
        let p = n * jn + t * jt;
        a.vel += p * (1.0 / m);
        a.spin = (a.spin + r.cross(p) / inertia).clamp(-MAX_SPIN, MAX_SPIN);
        // Toute la flèche s'écarte un peu de la pierre.
        a.pos = tip + n * 0.05;
        a.state = ArrowState::Falling;
        a.bounces += 1;
        // Après le choc, elle peut toucher son propre tireur.
        a.armed = true;
        self.arrows[i] = a;
        true
    }

    /// La flèche entre-t-elle dans l'eau de la mare pendant ce pas ? Instant
    /// (entre 0 et 1) et endroit.
    fn splash(&self, arrow: &Arrow, to: Vec2) -> Option<(f32, Vec2)> {
        let pond = self.pond?;
        let from = arrow.pos;
        if arrow.wet || from.y < pond.level || to.y >= pond.level {
            return None;
        }
        let t = (from.y - pond.level) / (from.y - to.y);
        let at = from.lerp(to, t);
        pond.near(at.x, 0.0).then_some((t, at))
    }

    /// Casse le muret touché en `at` : le rang touché tombe, avec tout ce qui
    /// est au-dessus. Renvoie la nouvelle hauteur du muret, ou `None` s'il n'y
    /// avait pas de muret à casser.
    fn break_wall_at(&mut self, at: Vec2, events: &mut Vec<Event>) -> Option<f32> {
        let wall = self
            .obstacles
            .iter()
            .position(|o| o.is_wall() && o.aabb.distance(at) < 0.01)?;
        self.break_wall(wall, at, events)
    }

    fn break_wall(&mut self, wall: usize, at: Vec2, events: &mut Vec<Event>) -> Option<f32> {
        let o = self.obstacles[wall];
        let (rows, base, old) = (o.rows(), o.aabb.min.y, o.aabb.max.y);
        let row = (old - base) / rows as f32;
        let hit = libm::floorf((at.y - base) / row).max(0.0) as u32;
        // Touché sur le dessus : le rang du haut.
        let keep = hit.min(rows - 1).max(WALL_MIN_ROWS);
        if keep >= rows {
            return None;
        }
        let top = base + keep as f32 * row;
        self.obstacles[wall].aabb.max.y = top;
        self.obstacles[wall].look = ObstacleLook::BrokenWall;
        events.push(Event::WallBroken { wall, at, top: old });
        // Ce qui était posé dessus ou appuyé contre tombe aussi.
        let was = Aabb {
            min: Vec2::new(o.aabb.min.x, top),
            max: o.aabb.max,
        };
        for a in &mut self.arrows {
            let free = a.in_archer.is_none() && a.in_animal.is_none();
            if a.state == ArrowState::Stuck && free && was.distance(a.pos) < 0.7 {
                if a.kind == ArrowKind::Explosive {
                    // Elle a déjà explosé.
                    a.kind = ArrowKind::Normal;
                }
                let away = if a.pos.x < was.center().x { -1.0 } else { 1.0 };
                a.vel = Vec2::new(away, 1.0);
                a.spin = -4.0 * away;
                a.state = ArrowState::Falling;
                a.armed = true;
            }
        }
        for a in &mut self.animals {
            if a.state == AnimalState::Down && was.distance(a.pos) < 0.4 {
                a.state = AnimalState::Falling;
            }
        }
        Some(top)
    }

    /// Le souffle d'une explosion casse les murets proches.
    fn blow_walls(&mut self, at: Vec2, events: &mut Vec<Event>) {
        for k in 0..self.obstacles.len() {
            let o = self.obstacles[k];
            if o.is_wall() && o.aabb.distance(at) < WALL_BLAST {
                let low = Vec2::new(at.x, at.y - WALL_BLAST / 2.0);
                self.break_wall(k, low, events);
            }
        }
    }

    /// Pose la flèche `i`, à bout de course, contre une pierre de normale `n`
    /// touchée en `contact` (sa pointe étant en `tip`) : couchée dessus si
    /// c'est le dessus, sinon appuyée contre la paroi.
    fn rest_against(
        &mut self,
        i: usize,
        angle: f32,
        tip: Vec2,
        contact: Vec2,
        n: Vec2,
        cfg: &Config,
    ) {
        let arrow = &mut self.arrows[i];
        if n.y > 0.5 {
            let dir = Vec2::from_angle(angle);
            let along = if dir.dot(n.perp()) >= 0.0 {
                n.perp()
            } else {
                -n.perp()
            };
            arrow.pos = contact + n * 0.03 + along * (cfg.arrow_length * 0.5);
            arrow.angle = along.angle();
        } else {
            arrow.pos = tip + n * 0.03;
            arrow.angle = angle;
        }
        arrow.vel = Vec2::ZERO;
        arrow.spin = 0.0;
        arrow.state = ArrowState::Stuck;
    }

    /// Premier obstacle touché par l'empennage d'une flèche qui tombe, sur le
    /// trajet [p0, p1] : instant (entre 0 et 1), normale et aspect. Un
    /// empennage qui part de l'intérieur d'un obstacle n'y tape pas : il en
    /// sort.
    fn tail_obstacle_hit(&self, p0: Vec2, p1: Vec2) -> Option<(f32, Vec2)> {
        self.obstacles
            .iter()
            .filter(|o| o.is_solid() && !o.aabb.contains(p0))
            .filter_map(|o| segment_aabb_hit(p0, p1, &o.aabb))
            .reduce(|x, y| if y.0 < x.0 { y } else { x })
    }

    /// Premier coin d'obstacle qui traverse le fût d'une flèche qui tombe,
    /// entre sa pose actuelle et sa pose suivante (pointe en `tip1`,
    /// orientation `angle1`) : instant (entre 0 et 1), point de contact et
    /// normale (perpendiculaire au fût, du coin vers la flèche). Sans ce
    /// test, une flèche couchée qui tombe sur l'arête d'un rocher la
    /// traverserait, car ni sa pointe ni son empennage ne la touchent.
    fn shaft_corner_hit(
        &self,
        old: &Arrow,
        tip1: Vec2,
        angle1: f32,
        cfg: &Config,
    ) -> Option<(f32, Vec2, Vec2)> {
        let len = cfg.arrow_length;
        let (d0, d1) = (Vec2::from_angle(old.angle), Vec2::from_angle(angle1));
        let (tail0, tail1) = (old.pos - d0 * len, tip1 - d1 * len);
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for o in self.obstacles.iter().filter(|o| o.is_solid()) {
            let b = o.aabb;
            for c in [
                b.min,
                b.max,
                Vec2::new(b.min.x, b.max.y),
                Vec2::new(b.max.x, b.min.y),
            ] {
                let (s0, s1) = (d0.cross(c - tail0), d1.cross(c - tail1));
                if s0 == 0.0 || s0 * s1 > 0.0 {
                    continue;
                }
                let t = s0 / (s0 - s1);
                // Pose de la flèche à cet instant : le coin doit être sur le
                // fût, pas au-delà des bouts (testés à part).
                let d = Vec2::from_angle(old.angle + old.spin * cfg.dt * t);
                let tail = old.pos.lerp(tip1, t) - d * len;
                let along = (c - tail).dot(d);
                if along <= 0.0 || along >= len || d.cross(c - tail).abs() > 0.05 {
                    continue;
                }
                if best.is_none_or(|(bt, ..)| t < bt) {
                    let n = if s0 > 0.0 { -d.perp() } else { d.perp() };
                    best = Some((t, c, n));
                }
            }
        }
        best
    }

    /// Premier point (entre 0 et 1) où le segment [p0, p1] croise le sol ou
    /// un corps solide, avec la normale du sol à cet endroit.
    fn ground_hit(&self, p0: Vec2, p1: Vec2) -> Option<(f32, Vec2)> {
        self.terrain
            .segments_between(p0.x.min(p1.x), p0.x.max(p1.x))
            .filter_map(|(a, b)| segment_segment(p0, p1, a, b).map(|t| (t, ground_normal(a, b))))
            .chain(self.bodies.iter().filter_map(|b| b.hit(p0, p1)))
            .chain(self.ceiling_hits(p0, p1))
            .reduce(|x, y| if y.0 < x.0 { y } else { x })
    }

    /// Points (entre 0 et 1) où le segment [p0, p1] croise le plafond de la
    /// grotte, avec sa normale tournée vers le bas.
    fn ceiling_hits(&self, p0: Vec2, p1: Vec2) -> impl Iterator<Item = (f32, Vec2)> + '_ {
        self.ceiling.iter().flat_map(move |c| {
            c.segments_between(p0.x.min(p1.x), p0.x.max(p1.x))
                .filter_map(move |(a, b)| {
                    segment_segment(p0, p1, a, b).map(|t| (t, -ground_normal(a, b)))
                })
        })
    }

    /// Vrai si `p` est dans la roche du plafond de la grotte.
    fn in_ceiling(&self, p: Vec2) -> bool {
        self.ceiling
            .as_ref()
            .is_some_and(|c| p.y > c.height_at(p.x))
    }

    /// Vrai si `p` est sous le sol ou dans un corps solide.
    fn underground(&self, p: Vec2) -> bool {
        if self.bodies.is_empty() {
            p.y < self.terrain.height_at(p.x) || self.in_ceiling(p)
        } else {
            self.bodies.iter().any(|b| b.contains(p))
        }
    }

    /// Couche la flèche `i` sur le sol, à plat, là où se trouve son milieu.
    /// Sur un corps solide, elle se couche le long de la surface touchée en
    /// `at` (de normale `n`).
    pub(crate) fn lay_flat(&mut self, i: usize, at: Vec2, n: Vec2, cfg: &Config) {
        let arrow = self.arrows[i];
        let dir = Vec2::from_angle(arrow.angle);
        if !self.bodies.is_empty() {
            let along = if dir.dot(n.perp()) >= 0.0 {
                n.perp()
            } else {
                -n.perp()
            };
            let arrow = &mut self.arrows[i];
            arrow.pos = at + n * 0.03 + along * (cfg.arrow_length * 0.5);
            arrow.angle = along.angle();
            arrow.vel = Vec2::ZERO;
            arrow.spin = 0.0;
            arrow.state = ArrowState::Stuck;
            return;
        }
        let mut mid = arrow.pos.x - dir.x * cfg.arrow_length * 0.5;
        // Au pied d'un obstacle : elle se couche à côté, pas dedans.
        let reach = cfg.arrow_length * 0.5;
        let y = self.terrain.height_at(mid) + 0.03;
        for o in self.obstacles.iter().filter(|o| o.is_solid()) {
            let b = o.aabb;
            if y > b.min.y && y < b.max.y && mid + reach > b.min.x && mid - reach < b.max.x {
                mid = if mid * 2.0 < b.min.x + b.max.x {
                    b.min.x - reach
                } else {
                    b.max.x + reach
                };
            }
        }
        // Pointe du côté où elle était, sur un sol qui peut être en pente.
        let half = if dir.x >= 0.0 { 0.5 } else { -0.5 } * cfg.arrow_length;
        let on_ground = |x: f32| Vec2::new(x, self.terrain.height_at(x) + 0.03);
        let (tail, tip) = (on_ground(mid - half), on_ground(mid + half));
        let arrow = &mut self.arrows[i];
        arrow.pos = tip;
        arrow.angle = (tip - tail).angle();
        arrow.vel = Vec2::ZERO;
        arrow.spin = 0.0;
        arrow.state = ArrowState::Stuck;
    }

    /// Fait rebondir la flèche `i` si elle touche de la roche, ou si c'est une
    /// flèche rebondissante qui touche autre chose qu'un archer. Renvoie vrai
    /// si elle a rebondi.
    fn bounce(&mut self, i: usize, vel: Vec2, at: Vec2, hit: Hit) -> bool {
        let arrow = self.arrows[i];
        let bouncy = arrow.kind == ArrowKind::Bouncy;
        let normal = match hit {
            // La roche est au sol : pas sur le plafond de la grotte.
            Hit::Ground(n) if bouncy || (n.y > 0.0 && self.on_rock(at.x)) => n,
            Hit::Obstacle(n, look) if look.material() == Material::Elastic => n,
            Hit::Obstacle(n, look) if look.material() == Material::Spring => {
                if arrow.kind == ArrowKind::Explosive {
                    return false;
                }
                self.cap_normal(at, n)
            }
            Hit::Arrow(_, n) | Hit::Obstacle(n, _) if bouncy => n,
            _ => return false,
        };
        let springy = matches!(hit, Hit::Obstacle(_, look) if look.material() == Material::Spring);
        let (restitution, max_bounces) = if bouncy {
            (BOUNCY_RESTITUTION, BOUNCY_MAX_BOUNCES)
        } else if springy {
            (SPRING_RESTITUTION, MAX_BOUNCES)
        } else {
            (RESTITUTION, MAX_BOUNCES)
        };
        if arrow.wet || arrow.bounces >= max_bounces {
            return false;
        }
        // La normale doit faire face à la flèche.
        let n = if vel.dot(normal) > 0.0 {
            -normal
        } else {
            normal
        };
        let out = vel.reflect(n) * restitution;
        if out.length() < MIN_BOUNCE_SPEED {
            return false;
        }
        let arrow = &mut self.arrows[i];
        arrow.pos = at + n * 0.05;
        arrow.vel = out;
        arrow.angle = out.angle();
        arrow.bounces += 1;
        // Après un rebond, elle peut toucher son propre tireur.
        arrow.armed = true;
        true
    }

    /// La flèche `i` touche le jouet `k` et le pousse. Elle rebondit sur une
    /// boule, ou partout si elle est rebondissante. Renvoie faux si elle se
    /// plante (dans un cube) : c'est à l'appelant de le faire.
    #[allow(clippy::too_many_arguments)]
    fn hit_toy(
        &mut self,
        i: usize,
        k: usize,
        vel: Vec2,
        at: Vec2,
        n: Vec2,
        cfg: &Config,
        events: &mut Vec<Event>,
        kicks: &mut Vec<(usize, Vec2)>,
    ) -> bool {
        let old = self.arrows[i];
        let toy = self.toys[k];
        let bouncy = old.kind == ArrowKind::Bouncy;
        // Un trou noir pousse un peu plus fort, pas six fois plus.
        let mass = old.kind.mass().min(TOY_ARROW_MASS);
        if toy.kind == ToyKind::Block && !bouncy {
            self.push_toy(k, at, vel * mass);
            return false;
        }
        let at = toy.outside(at, n);
        let (restitution, max_bounces) = if bouncy {
            (BOUNCY_RESTITUTION, BOUNCY_MAX_BOUNCES)
        } else {
            (RESTITUTION, MAX_BOUNCES)
        };
        let drive = toy.velocity_at(at);
        let out = (vel - drive).reflect(n) * restitution + drive;
        if old.kind == ArrowKind::Explosive {
            // Elle éclate au contact, et retombe comme une flèche normale.
            let arrow = &mut self.arrows[i];
            arrow.pos = at;
            arrow.vel = out * WALL_KEEP;
            arrow.spin = if out.x > 0.0 { -BLAST_SPIN } else { BLAST_SPIN };
            arrow.state = ArrowState::Falling;
            arrow.kind = ArrowKind::Normal;
            arrow.armed = true;
            events.push(Event::Knock { arrow: i, at });
            self.explode(i, at, vel, None, cfg, events, kicks);
        } else if old.bounces < max_bounces && out.length() >= MIN_BOUNCE_SPEED {
            let arrow = &mut self.arrows[i];
            arrow.pos = at;
            arrow.vel = out;
            arrow.angle = out.angle();
            arrow.bounces += 1;
            arrow.armed = true;
            events.push(Event::Bounce { arrow: i, at });
        } else if self.knock(i, vel, at, old.angle, at, n, cfg) {
            events.push(Event::Knock { arrow: i, at });
        } else {
            // À bout de course : rien ne tient sur une boule, elle glisse
            // jusqu'au sol.
            self.lay_flat(i, at, n, cfg);
            events.push(Event::HitGround { arrow: i, at });
        }
        let after = self.arrows[i].vel;
        self.push_toy(k, at, (vel - after) * mass);
        true
    }

    /// Explosion d'une flèche, en deux temps. D'abord le feu : tout archer à
    /// moins de `FIRE_RADIUS` perd un PV (le tireur aussi). Puis le souffle,
    /// plus large : il repousse les archers proches (le tireur aussi : il peut
    /// s'en servir pour se déplacer) et les flèches autour, de moins en moins
    /// fort jusqu'au bord. Un archer touché directement perd son PV comme
    /// avec une flèche normale (le feu ne s'y ajoute pas), et il est repoussé
    /// dans le sens du tir.
    #[allow(clippy::too_many_arguments)]
    fn explode(
        &mut self,
        arrow: usize,
        at: Vec2,
        vel: Vec2,
        direct: Option<usize>,
        cfg: &Config,
        events: &mut Vec<Event>,
        kicks: &mut Vec<(usize, Vec2)>,
    ) {
        events.push(Event::Explosion { arrow, at });
        // Premier temps : le feu, avant que le souffle ne déplace qui que ce soit.
        for k in 0..self.archers.len() {
            let archer = self.archers[k];
            if !archer.is_alive() || Some(k) == direct {
                continue;
            }
            if archer.hitbox(cfg).distance(at) <= FIRE_RADIUS {
                let dmg = &mut self.pending_damage[k];
                *dmg = dmg.saturating_add(1);
                events.push(Event::Burned { archer: k, at });
            }
        }
        self.blow_animals(at);
        self.blow_walls(at, events);
        self.blow_toys(at);
        // Second temps : le souffle.
        for k in 0..self.archers.len() {
            let archer = self.archers[k];
            if !archer.is_alive() {
                continue;
            }
            let d = archer.hitbox(cfg).distance(at);
            if d > EXPLOSION_RADIUS {
                continue;
            }
            // Poussé le long du sol : à l'horizontale sur les cartes à sol,
            // le long de la surface sur une planète.
            let right = Vec2::new(archer.up.y, -archer.up.x);
            let dx = (archer.pos - at).dot(right);
            let dir = if Some(k) == direct || dx.abs() < 0.05 {
                vel.dot(right).signum()
            } else {
                dx.signum()
            };
            let push = BLAST_PUSH * (1.0 - d / EXPLOSION_RADIUS);
            if push < 0.1 {
                continue;
            }
            let from = archer.pos;
            if self.bodies.is_empty() {
                self.move_archer(k, archer.pos.x + dir * push, cfg);
            } else {
                self.move_archer_on_bodies(k, archer.pos + right * (dir * push), cfg);
            }
            events.push(Event::Pushed { archer: k, from });
        }
        for (j, other) in self.arrows.iter().enumerate() {
            if j == arrow || other.state == ArrowState::Gone {
                continue;
            }
            let r = other.center(cfg) - at;
            let d = r.length();
            if d < EXPLOSION_RADIUS {
                let dir = if d > 1e-3 {
                    r * (1.0 / d)
                } else {
                    Vec2::new(0.0, 1.0)
                };
                kicks.push((j, dir * (BLAST_SPEED * (1.0 - d / EXPLOSION_RADIUS))));
            }
        }
    }

    /// Ballons percés par la flèche `i` sur le trajet [p0, p1] : chacun donne
    /// une flèche spéciale à son tireur.
    fn pop_balloons(
        &mut self,
        i: usize,
        p0: Vec2,
        p1: Vec2,
        cfg: &Config,
        events: &mut Vec<Event>,
    ) {
        let mut j = 0;
        while j < self.balloons.len() {
            let b = self.balloons[j];
            if segment_circle(p0, p1, b.pos, b.radius + BALLOON_MARGIN).is_none() {
                j += 1;
                continue;
            }
            self.balloons.remove(j);
            self.award_balloon(i, b.pos, j, cfg, events);
        }
    }

    /// Ballon percé en `at` par la flèche `i` (ou avalé par le trou noir
    /// `i`) : son tireur gagne une flèche spéciale, tirée au sort. `salt`
    /// distingue les ballons crevés pendant le même pas.
    fn award_balloon(
        &mut self,
        i: usize,
        at: Vec2,
        salt: usize,
        cfg: &Config,
        events: &mut Vec<Event>,
    ) {
        let pool: &[ArrowKind] = if cfg.arsenal.is_empty() {
            &ArrowKind::SPECIALS
        } else {
            &cfg.arsenal
        };
        let mut rng =
            Rng::new(self.seed ^ self.tick.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ salt as u64);
        let kind = pool[(rng.next_u64() % pool.len() as u64) as usize];
        let owner = self.arrows[i].owner;
        self.archers[owner].special = Some(kind);
        events.push(Event::BalloonPopped { arrow: i, at, kind });
    }

    /// Premier obstacle touché par le segment parcouru pendant le pas.
    ///
    /// Tester le segment entier (et pas seulement la nouvelle position) empêche
    /// une flèche rapide de traverser un obstacle fin. Une flèche qui tournoie
    /// après un choc touche les mêmes choses qu'une flèche en vol.
    fn first_impact(&self, me: usize, p0: Vec2, p1: Vec2, cfg: &Config) -> Option<(f32, Hit)> {
        let mut best: Option<(f32, Hit)> = None;
        let mut consider = |t: f32, hit: Hit| {
            if best.is_none_or(|(bt, _)| t < bt) {
                best = Some((t, hit));
            }
        };

        for (a, b) in self.terrain.segments_between(p0.x, p1.x) {
            if let Some(t) = segment_segment(p0, p1, a, b) {
                consider(t, Hit::Ground(ground_normal(a, b)));
            }
        }
        for (t, n) in self.ceiling_hits(p0, p1) {
            consider(t, Hit::Ground(n));
        }
        for body in &self.bodies {
            if let Some((t, n)) = body.hit(p0, p1) {
                consider(t, Hit::Ground(n));
            }
        }
        // Boîte du trajet, élargie de la longueur d'une flèche : une flèche
        // plantée dont la pointe est hors de cette boîte ne peut pas être
        // touchée. Ce tri rapide évite le calcul complet (et ses sinus) pour
        // les centaines de flèches plantées loin du trajet.
        let reach = cfg.arrow_length + 0.01;
        let (lo, hi) = (
            Vec2::new(p0.x.min(p1.x) - reach, p0.y.min(p1.y) - reach),
            Vec2::new(p0.x.max(p1.x) + reach, p0.y.max(p1.y) + reach),
        );
        for (j, other) in self.arrows.iter().enumerate() {
            if j == me
                || other.state != ArrowState::Stuck
                || other.in_archer.is_some()
                || other.in_animal.is_some()
            {
                continue;
            }
            let tip = other.pos;
            if tip.x < lo.x || tip.x > hi.x || tip.y < lo.y || tip.y > hi.y {
                continue;
            }
            let tail = other.tail(cfg);
            if let Some(t) = segment_segment(p0, p1, tail, other.pos) {
                consider(t, Hit::Arrow(j, (other.pos - tail).perp().normalized()));
            }
        }
        for o in self.obstacles.iter().filter(|o| o.is_solid()) {
            if let Some((t, n)) = segment_aabb_hit(p0, p1, &o.aabb) {
                consider(t, Hit::Obstacle(n, o.look));
            }
        }
        for (k, toy) in self.toys.iter().enumerate() {
            if let Some((t, n)) = toy.hit(p0, p1) {
                consider(t, Hit::Toy(k, n));
            }
        }
        if let Some((t, k)) = self.animal_hit(p0, p1) {
            consider(t, Hit::Animal(k));
        }
        let arrow = &self.arrows[me];
        if let Some(target) = &self.target {
            if let Some(t) = segment_aabb(p0, p1, &target.aabb()) {
                consider(t, Hit::Target);
            }
        }
        for (k, archer) in self.archers.iter().enumerate() {
            if !archer.is_alive() || (k == arrow.owner && !arrow.armed) {
                continue;
            }
            if let Some(t) = archer.hitbox(cfg).segment(p0, p1) {
                consider(t, Hit::Archer(k));
            }
        }
        best
    }
}

/// Deux positions à 40-80 m l'une de l'autre, dans la map.
pub(crate) fn place_pair(rng: &mut Rng, cfg: &Config) -> (f32, f32) {
    let max_left = (cfg.map_width - cfg.edge_margin - cfg.target_distance_max).max(cfg.edge_margin);
    let left = rng.range(cfg.edge_margin, max_left);
    let distance = rng.range(cfg.target_distance_min, cfg.target_distance_max);
    let right = (left + distance).min(cfg.map_width - cfg.edge_margin);
    (left, right)
}

/// `n` positions réparties sur la map, chacune tirée dans sa part. L'ordre
/// des joueurs sur la map est tiré au sort : la position `i` revient au
/// joueur `i`, qui ne finit donc pas toujours au même endroit (au milieu, par
/// exemple) d'une manche à l'autre.
pub(crate) fn place_many(rng: &mut Rng, n: usize, cfg: &Config) -> Vec<f32> {
    let slot = (cfg.map_width - 2.0 * cfg.edge_margin) / n as f32;
    let mut xs: Vec<f32> = (0..n)
        .map(|i| cfg.edge_margin + slot * (i as f32 + 0.5) + rng.range(-0.25, 0.25) * slot)
        .collect();
    for i in (1..n).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        xs.swap(i, j);
    }
    xs
}

/// Carte « Montagne » : une montagne entre chaque paire d'archers voisins,
/// d'autant plus haute qu'ils sont loin l'un de l'autre. Renvoie l'abscisse et
/// la largeur de chacune.
fn raise_mountains(terrain: &mut Terrain, xs: &[f32], seed: u64) -> Vec<(f32, f32)> {
    let mut rng = Rng::new(seed ^ 0x4D0_17A1);
    let mut sorted = xs.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mut peaks = Vec::new();
    for pair in sorted.windows(2) {
        let gap = pair[1] - pair[0];
        let x = (pair[0] + pair[1]) / 2.0 + rng.range(-0.1, 0.1) * gap;
        let height = (gap * rng.range(0.25, 0.4)).min(MOUNTAIN_MAX_HEIGHT);
        let spread = (gap * 0.13).clamp(4.0, 8.0);
        terrain.add_peak(x, height, spread);
        peaks.push((x, spread));
    }
    peaks
}

/// Montagne la plus haute (m au-dessus des collines).
const MOUNTAIN_MAX_HEIGHT: f32 = 25.0;

/// Carte « Cube » : deux murs aux bords de la map et un plafond.
fn cube_walls(cfg: &Config) -> [Obstacle; 3] {
    let (w, t) = (cfg.map_width, CUBE_WALL);
    let floor = cfg.ground_base - 1.0;
    let ceiling = cfg.ground_base + CUBE_HEIGHT;
    let wall = |x0: f32| Obstacle {
        aabb: Aabb {
            min: Vec2::new(x0, floor),
            max: Vec2::new(x0 + t, ceiling),
        },
        look: ObstacleLook::CubeWall,
    };
    [
        wall(-t),
        wall(w),
        Obstacle {
            aabb: Aabb {
                min: Vec2::new(-t, ceiling),
                max: Vec2::new(w + t, ceiling + t),
            },
            look: ObstacleLook::CubeWall,
        },
    ]
}

fn make_archer(terrain: &Terrain, x: f32, side: Side, cfg: &Config) -> Archer {
    Archer {
        pos: Vec2::new(x, terrain.height_at(x)),
        up: Vec2::new(0.0, 1.0),
        side,
        hp: cfg.archer_hp,
        special: None,
    }
}

/// Normale du segment de sol [a, b], tournée vers le haut.
fn ground_normal(a: Vec2, b: Vec2) -> Vec2 {
    let n = (b - a).perp().normalized();
    if n.y < 0.0 {
        -n
    } else {
        n
    }
}

/// Instant (entre 0 et 1) où deux flèches en vol se percutent pendant ce pas.
///
/// On se place dans le repère de chaque flèche : la pointe de l'autre s'y
/// déplace en ligne droite, et on teste ce trajet contre son corps. Ça attrape
/// les flèches face à face qui se traverseraient entre deux pas. On teste aussi
/// les corps aux nouvelles positions.
fn arrows_collide(
    a: &Arrow,
    (va, pa): (Vec2, Vec2),
    b: &Arrow,
    (vb, pb): (Vec2, Vec2),
    cfg: &Config,
) -> Option<f32> {
    let (da, db) = (pa - a.pos, pb - b.pos);
    let tip_vs_body = |tip: Vec2, rel: Vec2, body: &Arrow| {
        segment_segment(tip, tip + rel, body.tail(cfg), body.pos)
    };
    let swept = [
        tip_vs_body(a.pos, da - db, b),
        tip_vs_body(b.pos, db - da, a),
    ]
    .into_iter()
    .flatten()
    .reduce(f32::min);
    // Épaisseur : on échantillonne le pas et on compare la distance entre les
    // corps à deux rayons. 8 sous-pas suffisent : le déplacement relatif par
    // sous-pas (≤ 0.15 m) reste sous la portée du choc.
    let reach = 2.0 * cfg.arrow_radius;
    let body = |arrow: &Arrow, end: Vec2, vel: Vec2, t: f32| {
        let pos = arrow.pos.lerp(end, t);
        let dir = Vec2::from_angle(arrow.vel.lerp(vel, t).angle());
        (pos - dir * cfg.arrow_length, pos)
    };
    let thick = (1..=SUBSTEPS)
        .map(|k| k as f32 / SUBSTEPS as f32)
        .find(|&t| {
            let (ta, ha) = body(a, pa, va, t);
            let (tb, hb) = body(b, pb, vb, t);
            segment_distance(ta, ha, tb, hb) <= reach
        });
    match (swept, thick) {
        (Some(s), Some(t)) => Some(s.min(t)),
        (s, t) => s.or(t),
    }
}

/// Nombre d'échantillons par pas pour le choc entre flèches épaisses.
const SUBSTEPS: u32 = 8;

#[derive(Debug, Clone, Copy)]
enum Hit {
    /// Le sol, avec sa normale.
    Ground(Vec2),
    Target,
    Archer(usize),
    Animal(usize),
    /// Une flèche plantée, avec la normale de son fût.
    Arrow(usize, Vec2),
    /// Un obstacle, avec la normale de la face touchée et son aspect.
    Obstacle(Vec2, ObstacleLook),
    /// Une boule ou un cube de la carte Cube, avec la normale.
    Toy(usize, Vec2),
}

/// Part minimale de `wind_max` dans un vent tiré : jamais de quasi-calme quand
/// le vent est coché, sinon il ne change presque rien au tir.
const WIND_MIN_RATIO: f32 = 0.35;

/// Tire un vent entre `WIND_MIN_RATIO * wind_max` et `wind_max`, dans un sens
/// au hasard.
fn draw_wind(rng: &mut Rng, wind_max: f32) -> f32 {
    let strength = rng.range(WIND_MIN_RATIO * wind_max, wind_max);
    if rng.next_u64().is_multiple_of(2) {
        strength
    } else {
        -strength
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::FRAC_PI_4;

    /// Simule jusqu'à ce que toutes les flèches soient arrêtées.
    fn run(world: &mut World, cfg: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..60 * 30 {
            events.extend(world.step(cfg));
            if world.is_idle() {
                return events;
            }
        }
        panic!("la flèche vole encore après 30 s");
    }

    /// À 3 ou 4 joueurs, chaque joueur passe par chaque place (gauche,
    /// milieu, droite) selon la manche, et les places restent bien réparties.
    #[test]
    fn places_drawn_at_random_beyond_two_players() {
        for players in [3, 4] {
            let cfg = Config::default().with_players(players);
            let mut seen = vec![vec![false; players]; players];
            for seed in 0..200u64 {
                let world = World::duel(seed, &cfg);
                let mut order: Vec<usize> = (0..players).collect();
                order.sort_by(|&a, &b| {
                    world.archers[a]
                        .pos
                        .x
                        .partial_cmp(&world.archers[b].pos.x)
                        .unwrap()
                });
                for (place, &p) in order.iter().enumerate() {
                    seen[p][place] = true;
                }
                let xs: Vec<f32> = order.iter().map(|&p| world.archers[p].pos.x).collect();
                assert!(xs.windows(2).all(|w| w[1] - w[0] > 5.0), "{xs:?}");
            }
            assert!(
                seen.iter().flatten().all(|&s| s),
                "{players} joueurs : {seen:?}"
            );
        }
    }

    fn flat_world(cfg: &Config, target_x: f32) -> World {
        World::training_on(0, Terrain::flat(cfg, 0.0), 5.0, target_x, cfg)
    }

    #[test]
    fn range_matches_ballistic_formula() {
        let cfg = Config {
            map_width: 200.0,
            // La formule est celle du vide.
            air_drag: 0.0,
            ..Config::default()
        };
        // Cible hors de portée, au bord de la map.
        let mut w = flat_world(&cfg, 199.0);
        w.fire(
            0,
            Shot {
                angle: FRAC_PI_4,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        let Some(Event::HitGround { at, .. }) = events.last().copied() else {
            panic!("la flèche devrait finir au sol : {events:?}");
        };

        // Portée théorique avec une hauteur de départ h.
        let v = cfg.arrow_speed(1.0);
        let (s, c) = (libm::sinf(FRAC_PI_4), libm::cosf(FRAC_PI_4));
        let g = cfg.gravity;
        // La flèche part de la pointe de l'arc tendu, pas des pieds.
        let start = w.archers[0].bow_pose(FRAC_PI_4, 1.0, &cfg).tip;
        let h = start.y - w.terrain.height_at(start.x);
        let expected = v * c / g * (v * s + libm::sqrtf(v * s * v * s + 2.0 * g * h));
        let simulated = at.x - start.x;
        let error = (simulated - expected).abs() / expected;
        assert!(error < 0.02, "portée {simulated} m, attendue {expected} m");
    }

    #[test]
    fn arrow_leaves_from_the_drawn_bow() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 60.0);
        let shot = Shot {
            angle: 0.4,
            power: 0.7,
        };
        let i = w.fire(0, shot, &cfg);
        let pose = w.archers[0].bow_pose(shot.angle, shot.power, &cfg);
        assert_eq!(w.arrows[i].pos, pose.tip);
        // La pointe est devant l'archer, au-dessus de son épaule.
        assert!(pose.tip.x > w.archers[0].pos.x + cfg.archer_half_width);
        assert!(pose.tip.y > w.archers[0].shoulder(&cfg).y);
    }

    #[test]
    fn a_shot_at_ones_feet_sticks_in_the_ground() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 60.0);
        w.fire(
            0,
            Shot {
                angle: -1.3,
                power: 0.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(
            matches!(events.last(), Some(Event::HitGround { .. })),
            "{events:?}"
        );
    }

    #[test]
    fn arrow_sticks_in_ground_and_stays() {
        let cfg = Config::default();
        let mut w = World::training(3, &cfg);
        // Tir vers la gauche, loin de la cible.
        w.fire(
            0,
            Shot {
                angle: 2.0,
                power: 0.1,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        let Some(Event::HitGround { at, .. }) = events.last().copied() else {
            panic!("la flèche devrait finir au sol : {events:?}");
        };
        assert!((at.y - w.terrain.height_at(at.x)).abs() < 1e-3);
        assert_eq!(w.arrows[0].state, ArrowState::Stuck);

        // Elle reste plantée pendant les pas suivants.
        w.step(&cfg);
        assert_eq!(w.arrows[0].pos, at);
    }

    #[test]
    fn fast_arrow_does_not_tunnel_through_thin_target() {
        let cfg = Config {
            target_half_width: 0.02,
            ..Config::default()
        };
        let mut w = flat_world(&cfg, 15.0);
        // Tir tendu à vitesse max : environ 0,58 m par pas, la cible fait 4 cm.
        w.fire(
            0,
            Shot {
                angle: 0.0,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(
            matches!(events.last(), Some(Event::HitTarget { .. })),
            "{events:?}"
        );
        assert_eq!(w.hits, 1);
    }

    #[test]
    fn some_shot_hits_the_target() {
        let cfg = Config::default();
        let base = World::training(11, &cfg);
        let hit = (0..90).any(|deg| {
            let mut w = base.clone();
            w.fire(
                0,
                Shot {
                    angle: (deg as f32).to_radians(),
                    power: 1.0,
                },
                &cfg,
            );
            run(&mut w, &cfg);
            w.hits == 1
        });
        assert!(hit, "aucun angle ne touche la cible");
    }

    #[test]
    fn arrow_can_stick_into_a_stuck_arrow() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 90.0);
        // Une flèche plantée à la verticale devant l'archer, de 0,5 à 1,4 m.
        w.arrows.push(Arrow {
            pos: Vec2::new(10.0, 0.5),
            vel: Vec2::ZERO,
            angle: -core::f32::consts::FRAC_PI_2,
            state: ArrowState::Stuck,
            owner: 0,
            armed: true,
            in_archer: None,
            in_animal: None,
            wet: false,
            sliding: false,
            lit: false,
            kind: ArrowKind::Normal,
            bounces: 0,
            spin: 0.0,
            age: 0,
            pellet: false,
            well: false,
        });
        // Tir tendu : la flèche passe vers 1 m de haut à x = 10 m.
        w.fire(
            0,
            Shot {
                angle: 0.0,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(
            matches!(events.last(), Some(Event::HitArrow { other: 0, .. })),
            "{events:?}"
        );
    }

    #[test]
    fn arrow_leaving_the_map_is_gone() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 90.0);
        w.archers[0].pos = Vec2::new(1.0, 0.0);
        // Terrain prolongé de 50 m seulement : un tir à 45° vers la gauche
        // (portée d'environ 125 m) en sort.
        let cfg = Config {
            terrain_extension: 50.0,
            ..cfg
        };
        w.terrain = Terrain::flat(&cfg, 0.0);
        w.fire(
            0,
            Shot {
                angle: 3.0 * core::f32::consts::FRAC_PI_4,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        assert!(matches!(
            events.last(),
            Some(Event::OutOfBounds { arrow: 0 })
        ));
        assert_eq!(w.arrows[0].state, ArrowState::Gone);
    }

    #[test]
    fn long_shot_lands_beyond_the_map_edge() {
        let cfg = Config::default();
        let mut w = flat_world(&cfg, 50.0);
        w.archers[0].pos = Vec2::new(cfg.map_width - 10.0, 0.0);
        w.fire(
            0,
            Shot {
                angle: FRAC_PI_4,
                power: 1.0,
            },
            &cfg,
        );
        let events = run(&mut w, &cfg);
        let Some(Event::HitGround { at, .. }) = events.last().copied() else {
            panic!("la flèche devrait se planter dans le prolongement : {events:?}");
        };
        assert!(at.x > cfg.map_width);
    }

    #[test]
    fn same_seed_and_shots_give_identical_worlds() {
        let cfg = Config::default();
        let shots = [
            Shot {
                angle: 0.7,
                power: 0.9,
            },
            Shot {
                angle: 0.4,
                power: 0.6,
            },
            Shot {
                angle: 1.1,
                power: 1.0,
            },
        ];
        let play = || {
            let mut w = World::training(1234, &cfg);
            for s in shots {
                w.fire(0, s, &cfg);
                run(&mut w, &cfg);
            }
            w
        };
        let (a, b) = (play(), play());
        assert_eq!(a, b);
        // Comparaison bit à bit des positions, au-delà de l'égalité flottante.
        for (x, y) in a.arrows.iter().zip(&b.arrows) {
            assert_eq!(x.pos.x.to_bits(), y.pos.x.to_bits());
            assert_eq!(x.pos.y.to_bits(), y.pos.y.to_bits());
        }
    }

    #[test]
    fn wind_pushes_arrows_downwind() {
        let cfg = Config {
            map_width: 200.0,
            ..Config::default()
        };
        let shot = Shot {
            angle: FRAC_PI_4,
            power: 0.8,
        };
        let landing = |wind: f32| {
            let mut w = flat_world(&cfg, 199.0);
            w.wind = wind;
            w.fire(0, shot, &cfg);
            run(&mut w, &cfg);
            w.arrows[0].pos.x
        };
        let calm = landing(0.0);
        assert!(landing(2.0) > calm + 1.0);
        assert!(landing(-2.0) < calm - 1.0);
    }

    #[test]
    fn duel_wind_is_random_but_keeps_the_map() {
        let calm = Config::default();
        let windy = Config {
            wind_max: 2.5,
            ..Config::default()
        };
        let winds: Vec<f32> = (0..20).map(|s| World::duel(s, &windy).wind).collect();
        assert!(winds.iter().all(|w| w.abs() <= 2.5));
        // Jamais de quasi-calme : au moins 35 % du vent maximal.
        assert!(winds.iter().all(|w| w.abs() >= 0.35 * 2.5 - 1e-4));
        assert!(winds.iter().any(|&w| w > 0.5) && winds.iter().any(|&w| w < -0.5));
        let (a, b) = (World::duel(7, &calm), World::duel(7, &windy));
        assert_eq!(a.terrain, b.terrain);
        assert_eq!(a.archers, b.archers);
        assert_eq!(a.wind, 0.0);
    }

    #[test]
    fn prediction_matches_the_real_shot() {
        // Sans oiseaux : l'aperçu s'arrête à l'oiseau touché, la vraie flèche
        // tombe ensuite avec lui.
        let cfg = Config {
            wind_max: 2.5,
            birds: 0,
            ..Config::default()
        };
        let mut w = World::duel(5, &cfg);
        let shot = Shot {
            angle: 0.6,
            power: 0.7,
        };
        let path = w.predict(0, shot, &cfg);
        w.fire(0, shot, &cfg);
        run(&mut w, &cfg);
        assert_eq!(path.last().copied(), Some(w.arrows[0].pos));
    }

    #[test]
    fn placement_is_valid_for_many_seeds() {
        let cfg = Config::default();
        for seed in 0..1000 {
            let w = World::training(seed, &cfg);
            let (a, t) = (w.archers[0].pos, w.target.unwrap().pos);
            assert!(a.x >= cfg.edge_margin && t.x <= cfg.map_width - cfg.edge_margin);
            let d = t.x - a.x;
            assert!(
                d >= cfg.target_distance_min - 1e-3 && d <= cfg.target_distance_max + 1e-3,
                "graine {seed} : distance {d}"
            );
            assert!((a.y - w.terrain.height_at(a.x)).abs() < 1e-4);
            assert!((t.y - w.terrain.height_at(t.x)).abs() < 1e-4);
        }
    }

    /// Duel à plat, l'archer 0 téléporté à `x` en fin de tour.
    fn teleported(x: f32, cfg: &Config) -> World {
        let mut w = World::duel_on(0, Terrain::flat(cfg, 0.0), 20.0, 80.0, cfg);
        w.pending_teleport[0] = Some(Vec2::new(x, 0.0));
        w.end_turn(cfg);
        w
    }

    #[test]
    fn teleport_onto_archer_stands_next_to_it() {
        let cfg = Config::default();
        let gap = min_archer_gap(&cfg);
        for x in [80.0, 79.9, 80.2, 79.5, 80.55] {
            let w = teleported(x, &cfg);
            let (a, b) = (w.archers[0].pos.x, w.archers[1].pos.x);
            // Les silhouettes ne se chevauchent pas...
            let (ha, hb) = (w.archers[0].aabb(&cfg), w.archers[1].aabb(&cfg));
            assert!(
                ha.max.x <= hb.min.x + 1e-4 || hb.max.x <= ha.min.x + 1e-4,
                "x={x} : {a} contre {b}"
            );
            // ... mais restent au corps à corps : déplacé le moins possible.
            assert!((a - x).abs() <= gap + 0.06, "x={x} : posé à {a}, trop loin");
            assert!(w.archers[0].side != w.archers[1].side);
        }
        // Pile dessus : posé contre lui, du côté d'où il vient.
        let w = teleported(80.0, &cfg);
        assert!((w.archers[0].pos.x - (80.0 - gap)).abs() < 0.06);
    }

    #[test]
    fn teleport_far_from_archers_is_exact() {
        let cfg = Config::default();
        let w = teleported(50.0, &cfg);
        assert!((w.archers[0].pos.x - 50.0).abs() < 1e-4);
    }

    #[test]
    fn teleport_against_map_edge_goes_the_other_way() {
        let cfg = Config::default();
        let mut w = World::duel_on(0, Terrain::flat(&cfg, 0.0), 40.0, cfg.edge_margin, &cfg);
        w.pending_teleport[0] = Some(Vec2::new(cfg.edge_margin, 0.0));
        w.end_turn(&cfg);
        let x = w.archers[0].pos.x;
        let want = cfg.edge_margin + min_archer_gap(&cfg);
        assert!(x >= want - 1e-3 && x < want + 0.06, "posé à {x}");
    }
}
