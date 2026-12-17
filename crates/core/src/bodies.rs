//! Corps solides des cartes sans sol continu : planètes, grosse planète,
//! îles flottantes. Sur ces cartes, les archers se tiennent sur un corps (debout
//! le long de la normale de sa surface), et la gravité peut changer d'un
//! point à l'autre (voir [`Gravity`]).
//!
//! Le terrain habituel existe toujours, très loin en dessous (voir
//! [`VOID_DEPTH`]) : les flèches qui tombent sortent de la carte bien avant.

use crate::geom::{closest_on_segment, segment_circle, segment_segment};
use crate::world::{place_many, place_pair};
use crate::{Aabb, Config, MapKind, Rng, Vec2};
use core::f32::consts::PI;

/// Forme d'un corps solide.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Disc {
        center: Vec2,
        radius: f32,
    },
    /// Polygone convexe, sommets dans le sens trigonométrique.
    Poly(Vec<Vec2>),
}

/// Corps solide : les flèches s'y plantent comme dans le sol.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub shape: Shape,
    /// Attraction de la planète (G·M, m³/s²), 0 pour un corps qui n'attire pas.
    pub mu: f32,
    /// Faux pour une montagne de la grosse planète : un archer ne s'y pose
    /// pas (téléportation, souffle), il reste sur la planète.
    pub standable: bool,
}

/// D'où vient la gravité.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gravity {
    /// Vers le bas, la même partout (`cfg.gravity`) : la carte d'origine.
    Down,
    /// Attraction de chaque planète, en 1/r².
    Planets,
}

/// Profondeur du terrain sous les cartes de corps solides (m) : hors de vue.
pub const VOID_DEPTH: f32 = 10_000.0;

/// Gravité à la surface d'une planète, en part de `cfg.gravity`. Plus fort
/// que la Terre : une flèche lente retombe ou se met en orbite, une flèche
/// rapide s'échappe en se courbant vers les autres planètes.
const PLANET_SURFACE_G: f32 = 2.5;
/// Durée de vol au plus sur les planètes (s) : garde-fou
/// pour qu'une flèche en orbite stable, qui reste à l'écran, n'empêche pas le
/// tour de finir. Les clients accélèrent la lecture après 10 s de vol
/// (`timing::FAST_AFTER`), donc une minute de vol s'affiche en moins de 15 s.
pub const MAX_FLIGHT: f32 = 60.0;
/// Âge (s) à partir duquel une flèche sortie de la vue est perdue : avant,
/// elle a le temps de revenir (tir en cloche, orbite large).
pub const OLD_FLIGHT: f32 = 6.0;
/// Marge du cadrage des clients autour des corps et des archers (m), comme
/// dans `View::around_bodies` côté client.
const SCREEN_MARGIN: f32 = 12.0;
/// Rapports largeur / hauteur d'écran couverts par la vue : de l'écran carré
/// (tablette) à l'écran très large (téléphone couché, 21:9).
const SCREEN_ASPECT: (f32, f32) = (1.0, 2.6);
/// Marge en plus de tout ce que peut montrer l'écran (m) : une flèche n'est
/// jamais perdue alors qu'on la voit encore.
const VIEW_MARGIN: f32 = 25.0;
/// Rayon de la grosse planète à deux joueurs (m), tiré entre ces bornes.
/// Avec `PLANET_SURFACE_G`, la vitesse d'orbite au ras du sol (~20 m/s) et
/// celle de libération (~29 m/s) restent sous la vitesse maximale de l'arc :
/// une flèche peut faire le tour.
const BIG_RADIUS: (f32, f32) = (16.0, 20.0);

impl Body {
    fn disc(center: Vec2, radius: f32, mu: f32) -> Self {
        Self {
            shape: Shape::Disc { center, radius },
            mu,
            standable: true,
        }
    }

    /// Arêtes du polygone, chacune avec sa normale sortante.
    fn edges(points: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2, Vec2)> + '_ {
        (0..points.len()).map(move |i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            // Sens trigonométrique : l'extérieur est à droite de l'arête.
            (a, b, -(b - a).perp().normalized())
        })
    }

    /// Premier point (entre 0 et 1) où le segment [p0, p1] entre dans le
    /// corps, avec la normale sortante de la surface à cet endroit.
    pub fn hit(&self, p0: Vec2, p1: Vec2) -> Option<(f32, Vec2)> {
        match &self.shape {
            Shape::Disc { center, radius } => {
                let t = segment_circle(p0, p1, *center, *radius)?;
                Some((t, (p0.lerp(p1, t) - *center).normalized()))
            }
            Shape::Poly(points) => {
                if self.contains(p0) {
                    return Some((0.0, self.surface(p0).1));
                }
                Self::edges(points)
                    .filter_map(|(a, b, n)| segment_segment(p0, p1, a, b).map(|t| (t, n)))
                    .reduce(|x, y| if y.0 < x.0 { y } else { x })
            }
        }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        match &self.shape {
            Shape::Disc { center, radius } => (p - *center).length() < *radius,
            Shape::Poly(points) => Self::edges(points).all(|(a, b, _)| (b - a).cross(p - a) > 0.0),
        }
    }

    /// Point de la surface le plus proche de `p`, et la normale sortante.
    pub fn surface(&self, p: Vec2) -> (Vec2, Vec2) {
        match &self.shape {
            Shape::Disc { center, radius } => {
                let n = (p - *center).normalized();
                let n = if n == Vec2::ZERO {
                    Vec2::new(0.0, 1.0)
                } else {
                    n
                };
                (*center + n * *radius, n)
            }
            Shape::Poly(points) => {
                let mut best = (Vec2::ZERO, Vec2::new(0.0, 1.0), f32::INFINITY);
                for (a, b, n) in Self::edges(points) {
                    let q = closest_on_segment(p, a, b);
                    let d = (p - q).length();
                    if d < best.2 {
                        best = (q, n, d);
                    }
                }
                (best.0, best.1)
            }
        }
    }

    /// Place debout la plus proche de `p` : pieds sur la surface, et la
    /// direction de la tête. `None` si le corps n'a pas de face où se tenir.
    pub fn stand(&self, p: Vec2) -> Option<(Vec2, Vec2)> {
        if !self.standable {
            return None;
        }
        match &self.shape {
            Shape::Disc { .. } => Some(self.surface(p)),
            // On ne tient que sur les faces tournées vers le haut (dessus d'une île).
            Shape::Poly(points) => Self::edges(points)
                .filter(|(_, _, n)| n.y > 0.7)
                .map(|(a, b, n)| {
                    // Pas tout au bord de la face : on resterait à cheval sur le coin.
                    let len = (b - a).length();
                    let margin = 0.6_f32.min(len / 2.0);
                    let dir = (b - a).normalized();
                    let s = (p - a).dot(dir).clamp(margin, len - margin);
                    (a + dir * s, n)
                })
                .min_by(|x, y| (p - x.0).length().total_cmp(&(p - y.0).length())),
        }
    }

    /// Boîte qui contient le corps.
    pub fn bounds(&self) -> Aabb {
        match &self.shape {
            Shape::Disc { center, radius } => Aabb {
                min: *center - Vec2::new(*radius, *radius),
                max: *center + Vec2::new(*radius, *radius),
            },
            Shape::Poly(points) => points.iter().fold(
                Aabb {
                    min: Vec2::new(f32::INFINITY, f32::INFINITY),
                    max: Vec2::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
                },
                |b, p| Aabb {
                    min: Vec2::new(b.min.x.min(p.x), b.min.y.min(p.y)),
                    max: Vec2::new(b.max.x.max(p.x), b.max.y.max(p.y)),
                },
            ),
        }
    }
}

impl Gravity {
    /// Accélération due à la gravité au point `p`.
    pub fn at(&self, p: Vec2, bodies: &[Body], cfg: &Config) -> Vec2 {
        match *self {
            Gravity::Down => Vec2::new(0.0, -cfg.gravity),
            Gravity::Planets => {
                let mut acc = Vec2::ZERO;
                for b in bodies {
                    if let Shape::Disc { center, radius } = b.shape {
                        let d = center - p;
                        // Pas plus fort qu'à la surface, même au ras du sol.
                        let r2 = d.dot(d).max(radius * radius);
                        acc += d * (b.mu / (r2 * libm::sqrtf(r2)));
                    }
                }
                acc
            }
        }
    }
}

/// Carte d'une manche sur des corps solides : les corps, la gravité, la
/// place de chaque archer (pieds, direction de la tête), la zone hors de
/// laquelle une flèche est perdue et la vue (zone à l'écran, élargie).
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub bodies: Vec<Body>,
    pub gravity: Gravity,
    pub spots: Vec<(Vec2, Vec2)>,
    pub bounds: Aabb,
    /// Vue de la carte, élargie : une vieille flèche (`OLD_FLIGHT`) qui en
    /// sort est perdue. `None` : seule `bounds` compte.
    pub view: Option<Aabb>,
    pub max_flight: Option<f32>,
    /// Boîte dont les bords se rejoignent (carte Boucle) : une flèche qui en
    /// sort d'un côté revient par le côté opposé.
    pub wrap: Option<Aabb>,
}

/// Carte de corps solides pour `cfg.map`, ou `None` pour les cartes à sol.
pub fn layout(seed: u64, cfg: &Config) -> Option<Layout> {
    let mut rng = Rng::new(seed ^ 0x00B0_D1E5);
    match cfg.map {
        MapKind::Planets => Some(planets(&mut rng, cfg)),
        MapKind::BigPlanet => Some(big_planet(&mut rng, cfg)),
        MapKind::Islands => Some(islands(&mut rng, cfg)),
        MapKind::Loop => Some(loop_islands(&mut rng, cfg)),
        // `Random` est déjà remplacé par un vrai type dans `World::duel`.
        MapKind::Hills | MapKind::Mountain | MapKind::Cube | MapKind::Cave | MapKind::Random => {
            None
        }
    }
}

fn grow(b: Aabb, margin: f32) -> Aabb {
    Aabb {
        min: b.min - Vec2::new(margin, margin),
        max: b.max + Vec2::new(margin, margin),
    }
}

/// Vue élargie : un rectangle qui contient tout ce que l'écran peut montrer
/// en vue d'ensemble, quel que soit son format, plus `VIEW_MARGIN`.
/// L'écran cadre les corps et les archers ; plus large que haut, il montre
/// bien plus de place sur les côtés (ou au-dessus et dessous si la carte est
/// très large) que la boîte des corps.
fn view(bodies: &[Body], spots: &[(Vec2, Vec2)]) -> Aabb {
    let b = spots.iter().fold(union(bodies), |b, &(p, up)| {
        let head = p + up * 4.0;
        Aabb {
            min: Vec2::new(b.min.x.min(head.x), b.min.y.min(head.y)),
            max: Vec2::new(b.max.x.max(head.x), b.max.y.max(head.y)),
        }
    });
    let b = grow(b, SCREEN_MARGIN);
    let size = b.max - b.min;
    // Écran le plus large : toute la hauteur, donc largeur = hauteur × format ;
    // écran le plus étroit : toute la largeur, donc hauteur = largeur / format.
    let half = Vec2::new(
        size.x.max(size.y * SCREEN_ASPECT.1),
        size.y.max(size.x / SCREEN_ASPECT.0),
    ) * 0.5
        + Vec2::new(VIEW_MARGIN, VIEW_MARGIN);
    let center = (b.min + b.max) * 0.5;
    Aabb {
        min: center - half,
        max: center + half,
    }
}

/// Plus petite boîte qui contient `a` et `b`.
fn hull(a: Aabb, b: Aabb) -> Aabb {
    Aabb {
        min: Vec2::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
        max: Vec2::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
    }
}

fn union(bodies: &[Body]) -> Aabb {
    bodies
        .iter()
        .map(Body::bounds)
        .reduce(|a, b| Aabb {
            min: Vec2::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
            max: Vec2::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
        })
        .expect("au moins un corps")
}

/// Abscisses des archers : comme sur les cartes à sol (40 à 80 m pour un duel).
fn archer_xs(rng: &mut Rng, cfg: &Config) -> Vec<f32> {
    if cfg.players <= 2 {
        let (a, b) = place_pair(rng, cfg);
        vec![a, b]
    } else {
        place_many(rng, cfg.players, cfg)
    }
}

/// Planètes : une planète par archer, et de petites planètes entre eux qui
/// dévient les flèches. L'archer se tient sur le dessus de sa planète, plus
/// ou moins penché.
fn planets(rng: &mut Rng, cfg: &Config) -> Layout {
    let g = cfg.gravity * PLANET_SURFACE_G;
    let xs = archer_xs(rng, cfg);
    let mut bodies = Vec::new();
    let mut spots = Vec::new();
    for &x in &xs {
        let radius = rng.range(7.0, 11.0);
        let center = Vec2::new(x, cfg.ground_base + rng.range(-6.0, 6.0));
        bodies.push(Body::disc(center, radius, g * radius * radius));
        let angle = PI / 2.0 + rng.range(-0.9, 0.9);
        let up = Vec2::from_angle(angle);
        spots.push((center + up * radius, up));
    }
    // Petites planètes dans le champ, au-dessus ou en dessous de la ligne
    // des archers : 3 à 5 planètes en tout en duel, un peu plus à 3-4.
    let lo = xs.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mid = bodies
        .iter()
        .map(|b| match b.shape {
            Shape::Disc { center, .. } => center.y,
            Shape::Poly(_) => cfg.ground_base,
        })
        .sum::<f32>()
        / bodies.len() as f32;
    let small = xs.len().max(3) - 2 + (rng.next_u64() % 3) as usize;
    let mut placed = 0;
    for _ in 0..200 {
        if placed == small {
            break;
        }
        let radius = rng.range(2.5, 5.0);
        let side = if rng.next_u64().is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let center = Vec2::new(
            rng.range(lo + 8.0, hi - 8.0),
            mid + side * rng.range(7.0, 20.0),
        );
        let clear = bodies.iter().all(|o| match o.shape {
            Shape::Disc {
                center: c,
                radius: r,
            } => (c - center).length() > r + radius + 6.0,
            Shape::Poly(_) => true,
        });
        // Ni sur la tête d'un archer.
        let free = spots
            .iter()
            .all(|&(p, up)| (p + up * 2.0 - center).length() > radius + 5.0);
        if clear && free {
            bodies.push(Body::disc(center, radius, g * radius * radius));
            placed += 1;
        }
    }
    let view = view(&bodies, &spots);
    // La zone de perte contient toujours la vue.
    let bounds = hull(grow(union(&bodies), 50.0), grow(view, 10.0));
    Layout {
        view: Some(view),
        bodies,
        gravity: Gravity::Planets,
        spots,
        bounds,
        max_flight: Some(MAX_FLIGHT),
        wrap: None,
    }
}

/// Grosse planète : une seule, les archers répartis tout autour (en duel,
/// aux antipodes, à un peu près). Pour se toucher, la flèche doit faire le
/// tour en se servant de la gravité.
fn big_planet(rng: &mut Rng, cfg: &Config) -> Layout {
    let n = cfg.players.max(1);
    let g = cfg.gravity * PLANET_SURFACE_G;
    let radius = rng.range(BIG_RADIUS.0, BIG_RADIUS.1) + 3.0 * n.saturating_sub(2) as f32;
    let center = Vec2::new(cfg.map_width / 2.0, cfg.ground_base);
    let start = rng.range(0.0, 2.0 * PI);
    let spots: Vec<(Vec2, Vec2)> = (0..n)
        .map(|i| {
            let angle = start + 2.0 * PI * (i as f32 + rng.range(-0.04, 0.04)) / n as f32;
            let up = Vec2::from_angle(angle);
            (center + up * radius, up)
        })
        .collect();
    let mut bodies = vec![Body::disc(center, radius, g * radius * radius)];
    // Une montagne entre chaque archer et le suivant (en duel, une sur
    // chaque chemin autour de la planète) : le tir rasant qui se met en
    // orbite s'y plante, il faut passer par-dessus.
    let mut angles: Vec<f32> = spots.iter().map(|&(_, up)| up.angle()).collect();
    angles.sort_by(f32::total_cmp);
    for i in 0..angles.len() {
        let a0 = angles[i];
        let a1 = if i + 1 < angles.len() {
            angles[i + 1]
        } else {
            angles[0] + 2.0 * PI
        };
        let gap = a1 - a0;
        // Une ou deux montagnes, plus ou moins près de chaque archer : la
        // bonne hausse change d'une carte à l'autre.
        let count = 1 + (rng.next_u64() % 2) as usize;
        let mut placed: Vec<(f32, f32)> = Vec::new();
        for _ in 0..count * 10 {
            if placed.len() == count {
                break;
            }
            let at = a0 + gap * rng.range(0.25, 0.75);
            // Demi-largeur de la base (angle), sans approcher les archers.
            let half = (rng.range(4.5, 7.0) / radius).min(gap * 0.15);
            // Deux montagnes côte à côte, pas l'une dans l'autre.
            if placed.iter().any(|&(a, h)| (a - at).abs() < h + half) {
                continue;
            }
            placed.push((at, half));
            let height = rng.range(MOUNTAIN_HEIGHT.0, MOUNTAIN_HEIGHT.1);
            bodies.push(mountain(
                center,
                radius,
                at,
                half,
                height,
                rng.range(-0.35, 0.35),
            ));
        }
    }
    let view = view(&bodies, &spots);
    Layout {
        bounds: hull(grow(union(&bodies), 70.0), grow(view, 10.0)),
        view: Some(view),
        bodies,
        gravity: Gravity::Planets,
        spots,
        max_flight: Some(MAX_FLIGHT),
        wrap: None,
    }
}

/// Hauteur des montagnes de la grosse planète (m), tirée entre ces bornes.
const MOUNTAIN_HEIGHT: (f32, f32) = (5.0, 9.0);

/// Montagne posée sur la planète (centre, rayon) à l'angle `at` : un
/// triangle dont la base, de demi-largeur `half` (angle), s'enfonce dans la
/// planète, et dont le sommet est à `height` m au-dessus du sol, décalé de
/// `tilt` (part de la demi-largeur) pour qu'elle ne soit pas symétrique.
fn mountain(center: Vec2, radius: f32, at: f32, half: f32, height: f32, tilt: f32) -> Body {
    let base = radius - 1.5;
    let points = vec![
        center + Vec2::from_angle(at - half) * base,
        center + Vec2::from_angle(at + tilt * half) * (radius + height),
        center + Vec2::from_angle(at + half) * base,
    ];
    // Sens trigonométrique, comme le veut `Shape::Poly`.
    let (a, b, c) = (points[0], points[1], points[2]);
    let points = if (b - a).cross(c - a) > 0.0 {
        points
    } else {
        vec![a, c, b]
    };
    Body {
        shape: Shape::Poly(points),
        mu: 0.0,
        standable: false,
    }
}

/// Île flottante : dessus plat de `width` m à la hauteur `top`, dessous en
/// pointe de `depth` m (polygone convexe).
fn island(x: f32, top: f32, width: f32, depth: f32) -> Body {
    let (x0, x1) = (x - width / 2.0, x + width / 2.0);
    let points = vec![
        Vec2::new(x1, top),
        Vec2::new(x0, top),
        Vec2::new(x0 + width * 0.12, top - depth * 0.45),
        Vec2::new(x, top - depth),
        Vec2::new(x1 - width * 0.12, top - depth * 0.45),
    ];
    Body {
        shape: Shape::Poly(points),
        mu: 0.0,
        standable: true,
    }
}

/// Îles flottantes : chaque archer sur son îlot, à des hauteurs différentes,
/// et d'autres îlots entre eux. Rien dessous : une flèche ratée tombe dans le
/// vide.
fn islands(rng: &mut Rng, cfg: &Config) -> Layout {
    let xs = archer_xs(rng, cfg);
    let mut bodies = Vec::new();
    let mut spots = Vec::new();
    for &x in &xs {
        let width = rng.range(5.0, 8.0);
        let top = cfg.ground_base + rng.range(0.0, 16.0);
        // L'archer n'est pas forcément au milieu de son île.
        let cx = x + rng.range(-1.0, 1.0) * (width / 2.0 - 1.2);
        bodies.push(island(cx, top, width, rng.range(3.0, 5.0)));
        spots.push((Vec2::new(x, top), Vec2::new(0.0, 1.0)));
    }
    let mut sorted = xs.clone();
    sorted.sort_by(f32::total_cmp);
    for pair in sorted.windows(2) {
        let gap = pair[1] - pair[0];
        let x = (pair[0] + pair[1]) / 2.0 + rng.range(-0.15, 0.15) * gap;
        let top = cfg.ground_base + rng.range(-2.0, 20.0);
        bodies.push(island(x, top, rng.range(3.0, 6.0), rng.range(2.0, 4.0)));
    }
    let all = union(&bodies);
    let bounds = Aabb {
        min: Vec2::new(all.min.x - 60.0, all.min.y - 25.0),
        // Pas de plafond : un tir en cloche retombe toujours.
        max: Vec2::new(all.max.x + 60.0, f32::INFINITY),
    };
    Layout {
        bodies,
        gravity: Gravity::Down,
        spots,
        bounds,
        view: None,
        max_flight: None,
        wrap: None,
    }
}

/// Marge de la boîte de la carte Boucle à gauche et à droite des îlots (m) :
/// faire le tour par le bord est souvent plus court que le tir direct.
pub const LOOP_SIDE_MARGIN: f32 = 10.0;
/// Durée de vol au plus sur la carte Boucle (s) : une flèche ratée retombe
/// sans fin par le haut, de plus en plus vite.
pub const LOOP_MAX_FLIGHT: f32 = 10.0;

/// Boucle : les îlots de la carte Îles flottantes, dans une boîte dont les
/// bords se rejoignent. Ce qui tombe sous les îlots retombe d'en haut, ce
/// qui sort sur le côté revient par l'autre : on peut toucher « par
/// l'autre côté ».
fn loop_islands(rng: &mut Rng, cfg: &Config) -> Layout {
    let mut layout = islands(rng, cfg);
    let all = union(&layout.bodies);
    let heads = layout
        .spots
        .iter()
        .map(|&(p, _)| p.y + cfg.archer_height)
        .fold(all.max.y, f32::max);
    let wrap = Aabb {
        min: Vec2::new(all.min.x - LOOP_SIDE_MARGIN, all.min.y - 6.0),
        max: Vec2::new(all.max.x + LOOP_SIDE_MARGIN, heads + 10.0),
    };
    layout.bounds = wrap;
    layout.wrap = Some(wrap);
    layout.max_flight = Some(LOOP_MAX_FLIGHT);
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(map: MapKind) -> Config {
        Config {
            map,
            ..Config::default()
        }
    }

    /// La vue contient tout ce que montre l'écran en vue d'ensemble (cadrage
    /// de `View::around_bodies` côté client), du 4:3 au 21:9, plus une marge :
    /// une flèche ne disparaît pas alors qu'on la voit encore.
    #[test]
    fn view_covers_every_screen() {
        for map in [MapKind::Planets, MapKind::BigPlanet] {
            for players in 2..=4 {
                for seed in 0..50 {
                    let c = cfg(map).with_players(players);
                    let l = layout(seed, &c).unwrap();
                    let view = l.view.unwrap();
                    let mut b = union(&l.bodies);
                    for &(p, up) in &l.spots {
                        b = hull(
                            b,
                            Aabb {
                                min: p + up * (c.archer_height + 2.0),
                                max: p + up * (c.archer_height + 2.0),
                            },
                        );
                    }
                    let b = grow(b, 12.0);
                    let size = b.max - b.min;
                    let center = (b.min + b.max) * 0.5;
                    for aspect in [4.0 / 3.0, 16.0 / 10.0, 16.0 / 9.0, 19.5 / 9.0, 21.0 / 9.0] {
                        let w = size.x.max(size.y * aspect);
                        let half = Vec2::new(w, w / aspect) * 0.5 + Vec2::new(10.0, 10.0);
                        let screen = Aabb {
                            min: center - half,
                            max: center + half,
                        };
                        assert!(
                            view.contains(screen.min) && view.contains(screen.max),
                            "{map:?} {players} {seed} {aspect}"
                        );
                        assert!(l.bounds.contains(view.min) && l.bounds.contains(view.max));
                    }
                }
            }
        }
    }

    #[test]
    fn spots_stand_on_their_body() {
        for map in [MapKind::Planets, MapKind::BigPlanet, MapKind::Islands] {
            for players in 2..=4 {
                for seed in 0..50 {
                    let c = cfg(map).with_players(players);
                    let l = layout(seed, &c).unwrap();
                    assert_eq!(l.spots.len(), players);
                    for &(pos, up) in &l.spots {
                        assert!((up.length() - 1.0).abs() < 1e-4);
                        // Les pieds sont sur un corps, la tête dans le vide.
                        let on = l
                            .bodies
                            .iter()
                            .any(|b| (b.surface(pos).0 - pos).length() < 1e-3);
                        assert!(on, "{map:?} graine {seed}");
                        let head = pos + up * c.archer_height;
                        assert!(l.bodies.iter().all(|b| !b.contains(head)));
                        assert!(l.bounds.contains(head));
                    }
                }
            }
        }
    }

    #[test]
    fn planets_pull_toward_their_center() {
        let c = cfg(MapKind::Planets);
        let l = layout(1, &c).unwrap();
        let Shape::Disc { center, radius } = l.bodies[0].shape else {
            panic!()
        };
        let p = center + Vec2::new(0.0, radius + 0.01);
        let g = l.gravity.at(p, &l.bodies, &c);
        // Surtout vers le bas (vers le centre), de la force prévue à peu près.
        assert!(g.y < 0.0 && g.y.abs() > g.x.abs());
        assert!((g.length() - c.gravity * PLANET_SURFACE_G).abs() < 6.0);
    }

    #[test]
    fn planets_has_three_to_five_planets_in_a_duel() {
        let c = cfg(MapKind::Planets);
        let mut counts = [0; 8];
        for seed in 0..100 {
            let n = layout(seed, &c).unwrap().bodies.len();
            counts[n.min(7)] += 1;
        }
        assert_eq!(counts[3] + counts[4] + counts[5], 100, "{counts:?}");
        assert!(
            counts[3] > 15 && counts[4] > 15 && counts[5] > 15,
            "{counts:?}"
        );
    }

    #[test]
    fn big_planet_puts_duelists_at_the_antipodes() {
        let c = cfg(MapKind::BigPlanet);
        for seed in 0..50 {
            let l = layout(seed, &c).unwrap();
            // La planète et une ou deux montagnes de chaque côté.
            assert!((3..=5).contains(&l.bodies.len()), "graine {seed}");
            assert!(l.bodies[1..].iter().all(|b| !b.standable && b.mu == 0.0));
            let (a, b) = (l.spots[0].1, l.spots[1].1);
            // Presque opposés : à moins de 15° des antipodes.
            assert!(a.dot(b) < -(15f32.to_radians().cos()), "graine {seed}");
        }
    }

    #[test]
    fn polygon_hit_and_contains() {
        let b = island(0.0, 0.0, 6.0, 3.0);
        assert!(b.contains(Vec2::new(0.0, -1.0)));
        assert!(!b.contains(Vec2::new(0.0, 0.5)));
        let (t, n) = b.hit(Vec2::new(0.0, 2.0), Vec2::new(0.0, -2.0)).unwrap();
        assert!((t - 0.5).abs() < 1e-4);
        assert!((n - Vec2::new(0.0, 1.0)).length() < 1e-4);
        // On ne tient que sur le dessus d'une île.
        let (pos, up) = b.stand(Vec2::new(0.0, -5.0)).unwrap();
        assert_eq!(up, Vec2::new(0.0, 1.0));
        assert!(pos.y.abs() < 1e-4);
    }
}
