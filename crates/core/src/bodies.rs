//! Corps solides des cartes sans sol continu : planètes, monde carré, îles
//! flottantes. Sur ces cartes, les archers se tiennent sur un corps (debout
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
    /// On peut se tenir sur toutes les faces (monde carré). Sinon, seulement
    /// sur les faces tournées vers le haut (dessus d'une île).
    pub all_faces: bool,
}

/// D'où vient la gravité.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gravity {
    /// Vers le bas, la même partout (`cfg.gravity`) : la carte d'origine.
    Down,
    /// Attraction de chaque planète, en 1/r².
    Planets,
    /// Vers le point le plus proche du carré (donc vers sa face la plus
    /// proche, ou vers le coin), toujours de force `cfg.gravity`.
    Square { center: Vec2, half: f32 },
}

/// Profondeur du terrain sous les cartes de corps solides (m) : hors de vue.
pub const VOID_DEPTH: f32 = 10_000.0;

/// Gravité à la surface d'une planète, en part de `cfg.gravity`. Plus fort
/// que la Terre : une flèche lente retombe ou se met en orbite, une flèche
/// rapide s'échappe en se courbant vers les autres planètes.
const PLANET_SURFACE_G: f32 = 2.5;
/// Durée de vol au plus sur les planètes et le monde carré (s) : garde-fou
/// pour qu'une flèche en orbite stable, qui reste à l'écran, n'empêche pas le
/// tour de finir. Les clients accélèrent la lecture après 10 s de vol
/// (`timing::FAST_AFTER`), donc une minute de vol s'affiche en moins de 15 s.
pub const MAX_FLIGHT: f32 = 60.0;
/// Âge (s) à partir duquel une flèche sortie de la vue est perdue : avant,
/// elle a le temps de revenir (tir en cloche, orbite large).
pub const OLD_FLIGHT: f32 = 6.0;
/// Marge autour des corps et des archers pour la vue de la carte (m), un peu
/// plus large que ce que montre l'écran.
const VIEW_MARGIN: f32 = 16.0;
/// Demi-côté du monde carré à deux joueurs (m).
const SQUARE_HALF: f32 = 20.0;
/// Pas plus près d'un coin du carré (m), le long de la face.
const CORNER_MARGIN: f32 = 3.0;

impl Body {
    fn disc(center: Vec2, radius: f32, mu: f32) -> Self {
        Self {
            shape: Shape::Disc { center, radius },
            mu,
            all_faces: true,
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
        match &self.shape {
            Shape::Disc { .. } => Some(self.surface(p)),
            Shape::Poly(points) => Self::edges(points)
                .filter(|(_, _, n)| self.all_faces || n.y > 0.7)
                .map(|(a, b, n)| {
                    // Pas tout au bord de la face : on resterait à cheval sur le coin.
                    let len = (b - a).length();
                    let margin = if self.all_faces { CORNER_MARGIN } else { 0.6 };
                    let margin = margin.min(len / 2.0);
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
            Gravity::Square { center, half } => {
                let q = p - center;
                let nearest = Vec2::new(q.x.clamp(-half, half), q.y.clamp(-half, half));
                (nearest - q).normalized() * cfg.gravity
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
}

/// Carte de corps solides pour `cfg.map`, ou `None` pour les cartes à sol.
pub fn layout(seed: u64, cfg: &Config) -> Option<Layout> {
    let mut rng = Rng::new(seed ^ 0x00B0_D1E5);
    match cfg.map {
        MapKind::Planets => Some(planets(&mut rng, cfg)),
        MapKind::Square => Some(square(&mut rng, cfg)),
        MapKind::Islands => Some(islands(&mut rng, cfg)),
        MapKind::Hills | MapKind::Mountain | MapKind::Cube => None,
    }
}

fn grow(b: Aabb, margin: f32) -> Aabb {
    Aabb {
        min: b.min - Vec2::new(margin, margin),
        max: b.max + Vec2::new(margin, margin),
    }
}

/// Vue élargie : les corps et les archers, plus `VIEW_MARGIN`.
fn view(bodies: &[Body], spots: &[(Vec2, Vec2)]) -> Aabb {
    let b = spots.iter().fold(union(bodies), |b, &(p, up)| {
        let head = p + up * 4.0;
        Aabb {
            min: Vec2::new(b.min.x.min(head.x), b.min.y.min(head.y)),
            max: Vec2::new(b.max.x.max(head.x), b.max.y.max(head.y)),
        }
    });
    grow(b, VIEW_MARGIN)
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
    // Petites planètes entre deux archers voisins, au-dessus ou en dessous.
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    for pair in order.windows(2) {
        let (a, b) = (&bodies[pair[0]].shape, &bodies[pair[1]].shape);
        let (Shape::Disc { center: ca, .. }, Shape::Disc { center: cb, .. }) = (a, b) else {
            continue;
        };
        let (ca, cb) = (*ca, *cb);
        for _ in 0..12 {
            let radius = rng.range(3.0, 5.0);
            let side = if rng.next_u64().is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let center = Vec2::new(
                ca.x + (cb.x - ca.x) * rng.range(0.35, 0.65),
                (ca.y + cb.y) / 2.0 + side * rng.range(6.0, 16.0),
            );
            let clear = bodies.iter().all(|o| match o.shape {
                Shape::Disc {
                    center: c,
                    radius: r,
                } => (c - center).length() > r + radius + 7.0,
                Shape::Poly(_) => true,
            });
            if clear {
                bodies.push(Body::disc(center, radius, g * radius * radius));
                break;
            }
        }
    }
    let bounds = grow(union(&bodies), 50.0);
    Layout {
        view: Some(view(&bodies, &spots)),
        bodies,
        gravity: Gravity::Planets,
        spots,
        bounds,
        max_flight: Some(MAX_FLIGHT),
    }
}

/// Monde carré : un gros carré, archers sur ses faces, gravité vers la face
/// la plus proche. En duel, les deux archers sont sur la même face ou sur
/// des faces voisines (il faut alors tirer autour du coin).
fn square(rng: &mut Rng, cfg: &Config) -> Layout {
    let n = cfg.players.max(1);
    let half = SQUARE_HALF + 6.0 * n.saturating_sub(2) as f32;
    let center = Vec2::new(cfg.map_width / 2.0, cfg.ground_base + half);
    let corners = [
        Vec2::new(half, half),
        Vec2::new(-half, half),
        Vec2::new(-half, -half),
        Vec2::new(half, -half),
    ]
    .map(|c| center + c);
    let side = 2.0 * half;
    let perimeter = 4.0 * side;
    // Abscisse le long du tour du carré → pieds et tête.
    let spot = |s: f32| {
        let s = s.rem_euclid(perimeter);
        let face = ((s / side) as usize).min(3);
        let along = (s - face as f32 * side).clamp(CORNER_MARGIN, side - CORNER_MARGIN);
        let (a, b) = (corners[face], corners[(face + 1) % 4]);
        let dir = (b - a).normalized();
        (a + dir * along, -dir.perp())
    };
    let start = rng.range(0.0, perimeter);
    let spots: Vec<(Vec2, Vec2)> = if n <= 2 {
        // Même face ou faces voisines : d'une face à l'opposée, aucune
        // flèche ne fait le tour du carré.
        let face = (rng.next_u64() % 4) as f32 * side;
        let m = CORNER_MARGIN;
        let (a, b) = if rng.next_u64() % 3 < 2 {
            (
                face + rng.range(m, side - m),
                face + side + rng.range(m, side - m),
            )
        } else {
            (
                face + rng.range(m, side * 0.3),
                face + rng.range(side * 0.7, side - m),
            )
        };
        let pair = if rng.next_u64().is_multiple_of(2) {
            [a, b]
        } else {
            [b, a]
        };
        pair.into_iter().take(n).map(spot).collect()
    } else {
        (0..n)
            .map(|i| spot(start + perimeter * (i as f32 + rng.range(-0.15, 0.15)) / n as f32))
            .collect()
    };
    let bodies = vec![Body {
        shape: Shape::Poly(corners.to_vec()),
        mu: 0.0,
        all_faces: true,
    }];
    Layout {
        bounds: grow(union(&bodies), 70.0),
        view: Some(view(&bodies, &spots)),
        bodies,
        gravity: Gravity::Square { center, half },
        spots,
        max_flight: Some(MAX_FLIGHT),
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
        all_faces: false,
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
    }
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

    #[test]
    fn spots_stand_on_their_body() {
        for map in [MapKind::Planets, MapKind::Square, MapKind::Islands] {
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
    fn square_gravity_points_to_the_nearest_face() {
        let c = cfg(MapKind::Square);
        let g = Gravity::Square {
            center: Vec2::ZERO,
            half: 10.0,
        };
        let v = |x, y| g.at(Vec2::new(x, y), &[], &c);
        assert!((v(0.0, 15.0) - Vec2::new(0.0, -c.gravity)).length() < 1e-4);
        assert!((v(14.0, 3.0) - Vec2::new(-c.gravity, 0.0)).length() < 1e-4);
        assert!((v(-3.0, -12.0) - Vec2::new(0.0, c.gravity)).length() < 1e-4);
        // Au-delà d'un coin : vers le coin.
        let d = v(13.0, 13.0);
        assert!((d.x - d.y).abs() < 1e-4 && d.x < 0.0);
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
