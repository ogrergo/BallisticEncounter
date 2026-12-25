use core::ops::{Add, AddAssign, Mul, Neg, Sub};

/// Vecteur 2D minimal (évite une dépendance pour quelques opérations).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Vecteur unitaire d'angle `angle` (radians, sens trigonométrique depuis +X).
    pub fn from_angle(angle: f32) -> Self {
        Self::new(libm::cosf(angle), libm::sinf(angle))
    }

    pub fn length(self) -> f32 {
        libm::sqrtf(self.x * self.x + self.y * self.y)
    }

    /// Angle du vecteur (radians, sens trigonométrique depuis +X).
    pub fn angle(self) -> f32 {
        libm::atan2f(self.y, self.x)
    }

    pub fn cross(self, o: Vec2) -> f32 {
        self.x * o.y - self.y * o.x
    }

    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        self + (o - self) * t
    }

    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }

    /// Vecteur unitaire de même direction (nul si le vecteur est nul).
    pub fn normalized(self) -> Vec2 {
        let len = self.length();
        if len > 0.0 {
            self * (1.0 / len)
        } else {
            Vec2::ZERO
        }
    }

    /// Vecteur tourné d'un quart de tour dans le sens trigonométrique.
    pub fn perp(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }

    /// Symétrique de la vitesse `self` sur une surface de normale `n` (unitaire).
    pub fn reflect(self, n: Vec2) -> Vec2 {
        self - n * (2.0 * self.dot(n))
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f32) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

/// Boîte alignée sur les axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}

impl Aabb {
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    pub fn center(&self) -> Vec2 {
        self.min.lerp(self.max, 0.5)
    }

    /// Ramène `p` dans la boîte comme sur un tore : ce qui sort à droite
    /// revient à gauche, ce qui sort en haut revient en bas (et inversement).
    pub fn wrap(&self, p: Vec2) -> Vec2 {
        let wrap1 = |v: f32, lo: f32, hi: f32| {
            let size = hi - lo;
            if v < lo || v >= hi {
                lo + (v - lo).rem_euclid(size)
            } else {
                v
            }
        };
        Vec2::new(
            wrap1(p.x, self.min.x, self.max.x),
            wrap1(p.y, self.min.y, self.max.y),
        )
    }

    /// L'écart `d` entre deux points, par le chemin le plus court si les
    /// bords de la boîte se rejoignent (voir [`Aabb::wrap`]).
    pub fn shortest(&self, d: Vec2) -> Vec2 {
        let size = self.max - self.min;
        let one = |v: f32, size: f32| {
            if v > size / 2.0 {
                v - size
            } else if v < -size / 2.0 {
                v + size
            } else {
                v
            }
        };
        Vec2::new(one(d.x, size.x), one(d.y, size.y))
    }

    /// Distance du point `p` à la boîte (0 dedans).
    pub fn distance(&self, p: Vec2) -> f32 {
        let q = Vec2::new(
            p.x.clamp(self.min.x, self.max.x),
            p.y.clamp(self.min.y, self.max.y),
        );
        (p - q).length()
    }

    /// Normale sortante de la face la plus proche du point `p` (sur le bord).
    pub fn normal_at(&self, p: Vec2) -> Vec2 {
        let faces = [
            ((p.x - self.min.x).abs(), Vec2::new(-1.0, 0.0)),
            ((self.max.x - p.x).abs(), Vec2::new(1.0, 0.0)),
            ((p.y - self.min.y).abs(), Vec2::new(0.0, -1.0)),
            ((self.max.y - p.y).abs(), Vec2::new(0.0, 1.0)),
        ];
        faces
            .into_iter()
            .fold((f32::INFINITY, Vec2::ZERO), |best, f| {
                if f.0 < best.0 {
                    f
                } else {
                    best
                }
            })
            .1
    }
}

/// Boîte tournée : un archer debout sur une planète. Origine aux pieds, `up` (unitaire) vers la tête.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obb {
    pub origin: Vec2,
    pub up: Vec2,
    pub half_width: f32,
    pub height: f32,
}

impl Obb {
    /// Axe des épaules (vers la droite quand `up` pointe vers le haut).
    pub fn right(&self) -> Vec2 {
        Vec2::new(self.up.y, -self.up.x)
    }

    /// Point `p` dans le repère de la boîte (x le long de `right`, y le long de `up`).
    fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.origin;
        Vec2::new(d.dot(self.right()), d.dot(self.up))
    }

    fn local_box(&self) -> Aabb {
        Aabb {
            min: Vec2::new(-self.half_width, 0.0),
            max: Vec2::new(self.half_width, self.height),
        }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.local_box().contains(self.local(p))
    }

    pub fn center(&self) -> Vec2 {
        self.origin + self.up * (self.height * 0.5)
    }

    /// Distance du point `p` à la boîte (0 dedans).
    pub fn distance(&self, p: Vec2) -> f32 {
        self.local_box().distance(self.local(p))
    }

    /// Première entrée du segment [p0, p1] dans la boîte (voir [`segment_aabb`]).
    pub fn segment(&self, p0: Vec2, p1: Vec2) -> Option<f32> {
        segment_aabb(self.local(p0), self.local(p1), &self.local_box())
    }
}

/// Première entrée du segment [p0, p1] dans le disque de centre `c` et de rayon `r`.
///
/// Renvoie la position `t` le long du segment, 0 si p0 est déjà dedans.
pub fn segment_circle(p0: Vec2, p1: Vec2, c: Vec2, r: f32) -> Option<f32> {
    let d = p1 - p0;
    let f = p0 - c;
    let cc = f.dot(f) - r * r;
    if cc <= 0.0 {
        return Some(0.0);
    }
    let a = d.dot(d);
    if a == 0.0 {
        return None;
    }
    let b = 2.0 * f.dot(d);
    let disc = b * b - 4.0 * a * cc;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - libm::sqrtf(disc)) / (2.0 * a);
    (0.0..=1.0).contains(&t).then_some(t)
}

/// Intersection des segments [a0, a1] et [b0, b1].
///
/// Renvoie la position `t` le long du premier segment (0 = a0, 1 = a1).
pub fn segment_segment(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> Option<f32> {
    let r = a1 - a0;
    let s = b1 - b0;
    let denom = r.cross(s);
    if denom == 0.0 {
        // Segments parallèles : on ignore le cas colinéaire, sans effet en jeu.
        return None;
    }
    let qp = b0 - a0;
    let t = qp.cross(s) / denom;
    let u = qp.cross(r) / denom;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some(t)
    } else {
        None
    }
}

/// Distance du point `p` au segment [a, b].
pub fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    let t = if len2 > 0.0 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p - (a + ab * t)).length()
}

/// Point du segment [a, b] le plus proche de `p`.
pub fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    let t = if len2 > 0.0 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    a + ab * t
}

/// Points les plus proches entre les segments [a0, a1] et [b0, b1] : un sur
/// chacun. S'ils se croisent, les deux sont le point de croisement.
pub fn closest_points(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> (Vec2, Vec2) {
    if let Some(t) = segment_segment(a0, a1, b0, b1) {
        let p = a0.lerp(a1, t);
        return (p, p);
    }
    [
        (a0, closest_on_segment(a0, b0, b1)),
        (a1, closest_on_segment(a1, b0, b1)),
        (closest_on_segment(b0, a0, a1), b0),
        (closest_on_segment(b1, a0, a1), b1),
    ]
    .into_iter()
    .reduce(|best, c| {
        if (c.1 - c.0).length() < (best.1 - best.0).length() {
            c
        } else {
            best
        }
    })
    .unwrap_or((a0, b0))
}

/// Plus petite distance entre les segments [a0, a1] et [b0, b1] (0 s'ils se croisent).
pub fn segment_distance(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> f32 {
    if segment_segment(a0, a1, b0, b1).is_some() {
        return 0.0;
    }
    point_segment_distance(a0, b0, b1)
        .min(point_segment_distance(a1, b0, b1))
        .min(point_segment_distance(b0, a0, a1))
        .min(point_segment_distance(b1, a0, a1))
}

/// Premier point d'entrée du segment [p0, p1] dans la boîte (méthode des dalles).
///
/// Renvoie la position `t` le long du segment, 0 si p0 est déjà dedans.
pub fn segment_aabb(p0: Vec2, p1: Vec2, b: &Aabb) -> Option<f32> {
    let d = p1 - p0;
    let mut t_min = 0.0_f32;
    let mut t_max = 1.0_f32;
    for (p, dir, lo, hi) in [(p0.x, d.x, b.min.x, b.max.x), (p0.y, d.y, b.min.y, b.max.y)] {
        if dir == 0.0 {
            if p < lo || p > hi {
                return None;
            }
        } else {
            let mut t0 = (lo - p) / dir;
            let mut t1 = (hi - p) / dir;
            if t0 > t1 {
                core::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some(t_min)
}

/// Comme [`segment_aabb`], avec la normale de la face par laquelle le
/// segment entre dans la boîte. Sur un coin, c'est la face réellement
/// traversée, pas la plus proche du point (qui peut être l'autre).
pub fn segment_aabb_hit(p0: Vec2, p1: Vec2, b: &Aabb) -> Option<(f32, Vec2)> {
    // Tri rapide : la plupart des boîtes sont loin du trajet.
    let beside = |p: f32, q: f32, lo: f32, hi: f32| (p < lo && q < lo) || (p > hi && q > hi);
    if beside(p0.x, p1.x, b.min.x, b.max.x) || beside(p0.y, p1.y, b.min.y, b.max.y) {
        return None;
    }
    let d = p1 - p0;
    let mut t_min = 0.0_f32;
    let mut t_max = 1.0_f32;
    let mut normal = None;
    for (p, dir, lo, hi, axis) in [
        (p0.x, d.x, b.min.x, b.max.x, Vec2::new(1.0, 0.0)),
        (p0.y, d.y, b.min.y, b.max.y, Vec2::new(0.0, 1.0)),
    ] {
        if dir == 0.0 {
            if p < lo || p > hi {
                return None;
            }
        } else {
            let (t0, t1) = ((lo - p) / dir, (hi - p) / dir);
            // Le segment entre par la face basse s'il avance vers le haut.
            let (enter, exit, n) = if dir > 0.0 {
                (t0, t1, -axis)
            } else {
                (t1, t0, axis)
            };
            if enter > t_min {
                t_min = enter;
                normal = Some(n);
            }
            t_max = t_max.min(exit);
            if t_min > t_max {
                return None;
            }
        }
    }
    let n = normal.unwrap_or_else(|| b.normal_at(p0));
    Some((t_min, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distance_cases() {
        let v = Vec2::new;
        // Croisés.
        assert_eq!(
            segment_distance(v(0.0, 0.0), v(2.0, 2.0), v(0.0, 2.0), v(2.0, 0.0)),
            0.0
        );
        // Parallèles, écart de 0.5.
        let d = segment_distance(v(0.0, 0.0), v(1.0, 0.0), v(0.0, 0.5), v(1.0, 0.5));
        assert!((d - 0.5).abs() < 1e-6);
        // Bout à bout, écart de 1.
        let d = segment_distance(v(0.0, 0.0), v(1.0, 0.0), v(2.0, 0.0), v(3.0, 0.0));
        assert!((d - 1.0).abs() < 1e-6);
    }

    #[test]
    fn segment_crosses_circle() {
        let v = Vec2::new;
        let t = segment_circle(v(0.0, 0.0), v(4.0, 0.0), v(2.0, 0.0), 1.0).unwrap();
        assert!((t - 0.25).abs() < 1e-6);
        assert_eq!(
            segment_circle(v(0.0, 2.0), v(4.0, 2.0), v(2.0, 0.0), 1.0),
            None
        );
        assert_eq!(
            segment_circle(v(0.0, 0.0), v(0.5, 0.0), v(2.0, 0.0), 1.0),
            None
        );
    }

    #[test]
    fn box_normal_and_distance() {
        let b = Aabb {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(2.0, 4.0),
        };
        assert_eq!(b.normal_at(Vec2::new(0.0, 2.0)), Vec2::new(-1.0, 0.0));
        assert_eq!(b.normal_at(Vec2::new(1.0, 4.0)), Vec2::new(0.0, 1.0));
        assert_eq!(b.distance(Vec2::new(1.0, 1.0)), 0.0);
        assert!((b.distance(Vec2::new(5.0, 4.0)) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn crossing_segments_intersect() {
        let t = segment_segment(
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(2.0, 0.0),
        );
        assert_eq!(t, Some(0.5));
    }

    #[test]
    fn disjoint_segments_do_not_intersect() {
        let t = segment_segment(
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(2.0, -1.0),
            Vec2::new(2.0, 1.0),
        );
        assert_eq!(t, None);
    }

    #[test]
    fn segment_enters_box() {
        let b = Aabb {
            min: Vec2::new(1.0, -1.0),
            max: Vec2::new(2.0, 1.0),
        };
        let t = segment_aabb(Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0), &b).unwrap();
        assert!((t - 0.25).abs() < 1e-6);
        assert_eq!(
            segment_aabb(Vec2::new(0.0, 2.0), Vec2::new(4.0, 2.0), &b),
            None
        );
    }
}
