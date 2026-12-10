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

#[cfg(test)]
mod tests {
    use super::*;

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
