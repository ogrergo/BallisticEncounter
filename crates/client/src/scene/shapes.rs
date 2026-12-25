//! Les objets de la scène en « Carnet rond », en pixels de scène (y vers le
//! bas). Chaque objet se décrit dans son propre repère, en mètres et y vers
//! le haut, comme dans le jeu.

use super::paint::{fade, Paint};
use crate::style::{self, mix, rgb, shade, Pen, LEAVES, OUTLINE, STONE, WOOD};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

pub const CREAM: Color = rgb(0xfffdf6);
pub const WALL: Color = rgb(0xf6ecd8);
pub const PLANK: Color = rgb(0xd9b88f);
pub const YELLOW: Color = rgb(0xfbe3a0);
pub const GREEN: Color = rgb(0x8fc09b);
pub const GRASS: Color = rgb(0x8aa566);
pub const FORE: Color = rgb(0x83a063);
pub const FLAME: Color = rgb(0xec8f63);
pub const EMBER: Color = rgb(0xfbd98f);
pub const PINK: Color = rgb(0xf0b7a8);
pub const HONEY: Color = rgb(0xe8b25f);
const ROOF: Color = rgb(0xdba56e);
const DOOR: Color = rgb(0x7fa3a8);
const BIRD: Color = rgb(0xe39a7f);

/// Repère d'un objet : son pied à l'écran et son échelle (px par mètre).
#[derive(Clone, Copy)]
pub struct Local {
    pub foot: Vec2,
    pub s: f32,
}

impl Local {
    pub fn new(x: f32, y: f32, s: f32) -> Self {
        Self {
            foot: vec2(x, y),
            s,
        }
    }

    pub fn at(self, x: f32, y: f32) -> Vec2 {
        self.foot + vec2(x, -y) * self.s
    }

    pub fn all<const N: usize>(self, points: [(f32, f32); N]) -> Vec<Vec2> {
        points.iter().map(|&(x, y)| self.at(x, y)).collect()
    }

    pub fn pen(self) -> Pen {
        Pen::screen((0.055 * self.s).clamp(1.5, 3.4))
    }

    /// Des boules (x, y, rayon) fondues en une forme.
    pub fn blob<const N: usize>(self, pen: Pen, balls: [(f32, f32, f32); N], c: Color, z: f32) {
        let balls = balls.map(|(x, y, r)| (self.at(x, y), r * self.s));
        pen.blob(&balls, c, 0.16 * z * self.s);
    }

    pub fn shape<const N: usize>(self, pen: Pen, points: [(f32, f32); N], c: Color, z: f32) {
        pen.shape(&self.all(points), c, 0.16 * z * self.s);
    }

    pub fn limb<const N: usize>(self, pen: Pen, points: [(f32, f32); N], w: f32, c: Color) {
        pen.limb(&self.all(points), w * self.s, c);
    }

    pub fn stroke<const N: usize>(self, points: [(f32, f32); N], w: f32, c: Color) {
        Pen::screen(0.0).stroke(&self.all(points), (w * self.s).max(1.6), c);
    }

    pub fn dot(self, x: f32, y: f32, r: f32, c: Color) {
        Pen::screen(0.0).dot(self.at(x, y), (r * self.s).max(1.2), c);
    }
}

/// Ellipse de demi-axes `r`, tournée de `turn`.
pub fn ellipse(c: Vec2, r: Vec2, turn: f32) -> Vec<Vec2> {
    let axis = Vec2::from_angle(turn);
    (0..28)
        .map(|i| c + axis.rotate(Vec2::from_angle(i as f32 / 28.0 * TAU) * r))
        .collect()
}

/// Courbe douce qui passe par les points ; `closed` pour une forme fermée.
pub fn curve(p: &[Vec2], closed: bool) -> Vec<Vec2> {
    const Q: usize = 7;
    let n = p.len();
    let get = |i: i32| {
        if closed {
            p[i.rem_euclid(n as i32) as usize]
        } else {
            p[i.clamp(0, n as i32 - 1) as usize]
        }
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * Q + 1);
    for i in 0..spans as i32 {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 0..Q {
            let u = k as f32 / Q as f32;
            out.push(
                (b * 2.0
                    + (c - a) * u
                    + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u
                    + (b * 3.0 - a - c * 3.0 + d) * u * u * u)
                    * 0.5,
            );
        }
    }
    if !closed {
        out.push(p[n - 1]);
    }
    out
}

/// Plusieurs formes fondues en une seule : un contour autour de l'ensemble.
/// L'ombre est sur la première.
fn fuse(pen: Pen, shapes: &[Vec<Vec2>], color: Color, depth: f32) {
    for s in shapes {
        pen.shape(s, color, 0.0);
    }
    for (i, s) in shapes.iter().enumerate() {
        if i == 0 {
            pen.thin(0.0).shape(s, color, depth);
        } else {
            pen.fill(s, color);
        }
    }
}

pub fn cloud(x: f32, y: f32, s: f32) {
    let l = Local::new(x, y, s);
    let pen = Pen::screen(1.3).ink(super::FAR_INK);
    let balls = [
        (-1.9, 0.0, 0.85),
        (-0.75, 0.6, 1.2),
        (0.75, 0.5, 1.05),
        (1.9, -0.02, 0.8),
        (0.0, -0.15, 0.95),
    ];
    l.blob(pen, balls, WHITE, 1.6);
}

pub fn tree(x: f32, y: f32, s: f32, leaf: Color, wind: f32, t: f32) {
    let l = Local::new(x, y, s);
    let pen = l.pen();
    // Le vent plie de plus en plus vers le haut.
    let p = |a: f32, h: f32| (a + (wind - 0.3) * 0.68 * (h / 9.0).powf(1.6), h);
    let branch = |from: (f32, f32), to: (f32, f32), w: f32| l.limb(pen, [from, to], w, WOOD);
    branch(p(0.0, 2.2), p(-2.2, 5.0), 0.28);
    branch(p(0.05, 2.1), p(2.4, 4.7), 0.27);
    branch(p(0.0, 2.6), p(-0.7, 6.5), 0.3);
    branch(p(0.05, 2.6), p(1.1, 6.3), 0.3);
    let ((ax, ay), (bx, by)) = (p(-0.24, 2.8), p(0.32, 2.8));
    l.shape(
        pen,
        [(-0.36, -0.4), (0.36, -0.4), (bx, by), (ax, ay)],
        WOOD,
        0.6,
    );
    l.stroke([p(0.0, 2.2), p(-0.7, 4.0)], 0.28, WOOD);
    l.stroke([p(0.05, 2.2), p(0.6, 3.8)], 0.28, WOOD);
    let balls = [
        (-2.5, 5.3, 1.25),
        (-1.1, 6.8, 1.5),
        (1.0, 7.0, 1.55),
        (2.6, 5.2, 1.2),
        (0.0, 5.9, 1.25),
    ];
    let mut i = 0.0;
    let balls = balls.map(|(a, h, r)| {
        i += 2.0;
        let (x, y) = p(a, h);
        (x + 0.04 * (t * 2.0 + i).sin(), y, r)
    });
    l.blob(pen, balls, leaf, (62.0 / s).min(2.6));
}

pub fn mill(x: f32, y: f32, s: f32, t: f32) {
    let l = Local::new(x, y, s);
    let pen = Pen::screen(1.3).ink(super::FAR_INK);
    let wall = rgb(0xe9ebdf);
    l.shape(
        pen,
        [(-1.0, -0.6), (-0.62, 3.6), (0.62, 3.6), (1.0, -0.6)],
        wall,
        0.4,
    );
    pen.shape(
        &ellipse(l.at(0.0, 3.6), vec2(0.75, 0.62) * s, 0.0),
        wall,
        0.06 * s,
    );
    for i in 0..4 {
        let d = Vec2::from_angle(i as f32 * TAU / 4.0 + 0.4 + t * 0.35);
        let p = |u: f32, v: f32| (d.x * u - d.y * v, 3.7 + d.y * u + d.x * v);
        l.shape(
            pen,
            [p(0.3, 0.0), p(2.9, 0.0), p(2.9, 0.55), p(0.7, 0.45)],
            wall,
            0.0,
        );
    }
}

pub fn house(paint: &Paint, x: f32, y: f32, s: f32, t: f32) {
    let l = Local::new(x, y, s);
    let pen = l.pen();
    const A: f32 = 1.6;
    const Y: f32 = -0.5;
    const R: f32 = Y + 2.2;
    l.shape(
        pen,
        [(0.55, R), (1.0, R), (1.0, R + 1.75), (0.55, R + 1.75)],
        STONE,
        0.6,
    );
    for i in 0..3 {
        let u = (t * 0.25 + i as f32 / 3.0).fract();
        let at = l.at(0.8 + u * 1.4, R + 1.9 + u * 2.0);
        pen.dot(at, (0.18 + u * 0.3) * s, fade(WHITE, 0.5 * (1.0 - u)));
    }
    l.shape(
        pen,
        [(-A, Y), (A, Y), (A, R), (0.0, R + 1.5), (-A, R)],
        WALL,
        1.0,
    );
    l.limb(
        pen,
        [(-A - 0.22, R - 0.32), (0.0, R + 1.5), (A + 0.22, R - 0.32)],
        0.36,
        ROOF,
    );
    let mut door = vec![l.at(1.0, Y), l.at(0.2, Y)];
    door.extend((0..=10).map(|i| {
        let a = PI * (1.0 - i as f32 / 10.0);
        l.at(0.6 + 0.4 * a.cos(), Y + 1.4 + 0.4 * a.sin())
    }));
    pen.shape(&door, DOOR, 0.06 * s);
    let night = paint.night();
    // La fenêtre s'éclaire le soir.
    paint.light(night);
    let (lo, hi) = (Y + 1.15, Y + 1.8);
    l.shape(
        pen,
        [(-1.05, lo), (-0.35, lo), (-0.35, hi), (-1.05, hi)],
        YELLOW,
        0.0,
    );
    paint.glow(l.at(-0.7, Y + 1.5), Vec2::splat(s * 2.2), 0.45 * night);
    paint.light(0.0);
}

/// Une flamme de hauteur `h` (m), posée en (`x`, `y`) dans `l`.
pub fn flame(paint: &Paint, l: Local, x: f32, y: f32, h: f32, t: f32) {
    if h < 0.05 {
        return;
    }
    paint.raw();
    for (k, seed, color) in [(1.0, x, FLAME), (0.55, x + 1.0, EMBER)] {
        let w = h * 0.3 * k;
        let q = h * k * (1.0 + 0.08 * (t * 9.0 + seed).sin());
        let lean = h * 0.07 * k + (t * 7.0 + seed).sin() * 0.05 * h;
        let points = l.all([
            (x - w * 0.75, y + 0.05 * h),
            (x - w, y + q * 0.28),
            (x - w * 0.55, y + q * 0.62),
            (x + lean, y + q),
            (x + w * 0.6, y + q * 0.55),
            (x + w, y + q * 0.26),
            (x + w * 0.7, y + 0.05 * h),
            (x, y - 0.05 * h),
        ]);
        let shape = curve(&points, true);
        if k == 1.0 {
            l.pen().shape(&shape, color, 0.0);
        } else {
            l.pen().fill(&shape, color);
        }
    }
    paint.light(0.0);
}

/// Torche ; `on` = allumée, de 0 à 1.
pub fn torch(paint: &Paint, x: f32, y: f32, s: f32, on: f32, t: f32) {
    let l = Local::new(x, y, s);
    paint.light(on * 0.6);
    l.shape(
        l.pen(),
        [(-0.09, -0.3), (0.09, -0.3), (0.08, 2.2), (-0.08, 2.2)],
        WOOD,
        0.3,
    );
    l.shape(
        l.pen(),
        [(-0.13, 2.0), (0.13, 2.0), (0.27, 2.42), (-0.27, 2.42)],
        STONE,
        0.4,
    );
    flame(paint, l, 0.0, 2.4, 1.15 * on, t);
    let beat = 1.0 + 0.08 * (t * 11.0 + x * 0.1).sin();
    let strength = 0.5 * on * paint.night() * beat;
    paint.glow(l.at(0.0, 2.8), Vec2::splat(s * 6.0), strength);
}

pub fn grass(x: f32, y: f32, s: f32, color: Color, blades: i32, wind: f32) {
    let l = Local::new(x, y, s);
    for i in 0..blades {
        let k = i as f32;
        let h = 0.5 + 0.28 * (k * 0.37 + 0.4).fract();
        let q = wind * 0.4 + (k - (blades - 1) as f32 / 2.0) * 0.28;
        let x = k * 0.14;
        l.stroke(
            [(x, -0.05), (x + q * h * 0.35, h * 0.55), (x + q * h, h)],
            0.085,
            color,
        );
    }
}

pub fn flower(x: f32, y: f32, s: f32, color: Color, wind: f32) {
    let l = Local::new(x, y, s);
    let w = 0.05 + (wind - 0.4) * 0.2;
    l.stroke([(0.0, 0.0), (w, 0.45)], 0.06, GRASS);
    let mut a = 0.0_f32;
    let petals = [(); 5].map(|()| {
        a += TAU / 5.0;
        (w + 0.13 * a.cos(), 0.55 + 0.13 * a.sin(), 0.11)
    });
    l.blob(l.pen(), petals, color, 0.0);
    l.dot(w, 0.55, 0.07, EMBER);
}

pub fn rock(x: f32, y: f32, s: f32) {
    let l = Local::new(x, y, s);
    let r = ellipse(l.at(0.0, 0.3), vec2(0.75, 0.62) * s, 0.0);
    let small = ellipse(l.at(-0.6, 0.1), vec2(0.5, 0.42) * s, 0.0);
    fuse(l.pen(), &[r, small], STONE, 0.14 * s);
}

pub fn stone_wall(x: f32, y: f32, s: f32) {
    let l = Local::new(x, y, s);
    for (j, row) in [[-1.38, -0.46, 0.46, 1.38], [-1.3, -0.4, 0.48, 1.3]]
        .iter()
        .enumerate()
    {
        for (i, &u) in row.iter().enumerate() {
            let c = l.at(u, 0.35 + j as f32 * 0.56);
            let half = vec2([0.46, 0.44, 0.42][(i + j) % 3], 0.28) * s;
            l.pen().shape(
                &style::round_rect(c - half, c + half, 0.2 * s),
                STONE,
                0.08 * s,
            );
        }
    }
}

/// Lapin tourné vers `dir` ; `hop` = phase du bond (0 : assis).
pub fn rabbit(x: f32, y: f32, s: f32, dir: f32, fur: Color, hop: f32, t: f32) {
    let j = hop.sin().abs();
    let running = hop != 0.0;
    let l = Local::new(x, y - j * s * 0.5, s);
    let up = if running { j } else { 0.0 };
    let st = 0.12 * up;
    let e = 0.14 + 0.06 * (t * 1.7 + x * 0.01).sin() + 0.5 * up;
    let nose = if !running && (t * 0.6 + s).sin() > 0.4 {
        0.03 * (t * 9.0).sin()
    } else {
        0.0
    };
    let oval = |x: f32, y: f32, a: f32, b: f32, turn: f32| {
        ellipse(l.at(x * dir, y), vec2(a, b) * s, turn * dir)
    };
    let ear = |q: f32| {
        oval(
            0.32 + q + (e + q).sin() * 0.42 - 0.25 * up,
            0.55 + (e + q).cos() * 0.42,
            0.085,
            0.3,
            e + q - 1.1 * up,
        )
    };
    l.blob(l.pen(), [((-0.52 - st) * dir, 0.33, 0.13)], CREAM, 0.0);
    fuse(
        l.pen(),
        &[
            oval(-0.18 - st, 0.33, 0.33, 0.33 - st, 0.0),
            ear(-0.14),
            ear(0.08),
            oval(0.1, 0.3, 0.25, 0.25, 0.0),
            oval(0.36 + st, 0.58 + nose, 0.21, 0.21, 0.0),
            oval(-0.2 - st * 3.0, 0.07, 0.13, 0.09, 0.0),
            oval(0.22 + st * 3.0, 0.07, 0.1, 0.09, 0.0),
        ],
        fur,
        0.07 * s,
    );
    l.dot((0.44 + st) * dir, 0.63 + nose, 0.034, OUTLINE);
}

pub fn bird(x: f32, y: f32, s: f32, dir: f32, flying: bool, t: f32) {
    let l = Local::new(x, y, s);
    let pen = l.pen();
    let flap = (t * 13.0).sin();
    l.limb(pen, [(-0.2 * dir, 0.0), (-0.5 * dir, 0.06)], 0.1, BIRD);
    let beak = [(0.3 * dir, 0.24), (0.52 * dir, 0.15), (0.3 * dir, 0.08)];
    l.shape(pen, beak, EMBER, 0.0);
    l.blob(pen, [(0.0, 0.0, 0.22), (0.2 * dir, 0.17, 0.155)], BIRD, 0.4);
    l.dot(0.25 * dir, 0.21, 0.03, OUTLINE);
    if flying {
        let wing = [
            (0.02 * dir, 0.08),
            (-0.14 * dir, 0.12 + flap * 0.3),
            (-0.34 * dir, 0.1 + flap * 0.55),
        ];
        l.limb(pen, wing, 0.1, shade(BIRD));
    } else {
        l.stroke(
            [(0.04 * dir, 0.02), (-0.1 * dir, -0.06), (-0.24 * dir, 0.02)],
            0.05,
            OUTLINE,
        );
    }
}

/// Flèche dont la pointe est en `tip`, tournée de `angle` (vers le haut).
/// `stuck` : la pointe est plantée, on ne la voit pas.
pub fn arrow(tip: Vec2, angle: f32, s: f32, len: f32, stuck: bool) {
    let d = vec2(angle.cos(), -angle.sin()) * s;
    let n = d.perp();
    let p = |u: f32, v: f32| tip + d * u + n * v;
    let pen = Pen::screen(0.0);
    let w = (0.06 * s).max(1.8);
    pen.stroke(&[p(-len, 0.0), p(0.0, 0.0)], w, OUTLINE);
    if !stuck {
        draw_triangle(p(0.2, 0.0), p(-0.14, 0.14), p(-0.14, -0.14), OUTLINE);
    }
    for u in [-len, -len + 0.2] {
        let feather = [p(u - 0.16, 0.15), p(u, 0.0), p(u - 0.16, -0.15)];
        pen.stroke(&feather, w * 0.85, OUTLINE);
    }
}

/// L'arc tenu en `grip`, de direction `d` (en px) ; `pull` = corde tirée.
pub fn bow(pen: Pen, at: impl Fn(f32, f32) -> Vec2, string: Vec2, s: f32) {
    let wood: Vec<Vec2> = (0..=16)
        .map(|i| (i as f32 - 8.0) / 8.0)
        .map(|v| at(1.04 - 0.42 * v * v, v * 0.98))
        .collect();
    pen.limb(&wood, 0.09 * s, WOOD);
    for v in [0.98, -0.98] {
        let end = at(0.62, v);
        draw_line(end.x, end.y, string.x, string.y, 1.8, OUTLINE);
    }
}

/// Planche de bois à la verticale de laquelle on écrit ; `tip` = côté de la
/// pointe (-1, 0 ou 1). `turn` incline le tout autour de `pivot`.
pub fn plank(r: Rect, tip: f32, color: Color, turn: f32, pivot: Vec2) {
    let axis = Vec2::from_angle(turn);
    let place = |x: f32, y: f32| pivot + axis.rotate(vec2(x, y) - pivot);
    let points: Vec<Vec2> = if tip == 0.0 {
        style::round_rect(r.point(), r.point() + r.size(), 12.0)
    } else {
        // Vers la droite, puis retournée si la pointe est à gauche.
        let t = r.h * 0.42;
        let raw = [
            vec2(r.w - t, 0.0),
            vec2(r.w, r.h / 2.0),
            vec2(r.w - t, r.h),
            vec2(0.0, r.h - 3.0),
            vec2(0.0, 3.0),
        ];
        soften(&raw, 9.0)
            .into_iter()
            .map(|p| {
                let x = if tip > 0.0 { p.x } else { r.w - p.x };
                r.point() + vec2(x, p.y)
            })
            .collect()
    };
    let points: Vec<Vec2> = points.iter().map(|p| place(p.x, p.y)).collect();
    Pen::screen(2.4).shape(&points, color, 5.5);
    if tip != 0.0 && r.h > 40.0 {
        let vein = shade(mix(color, WOOD, 0.12));
        for (a, b, h) in [(0.16, 0.34, 0.22), (0.66, 0.8, 0.8)] {
            let y = r.y + r.h * h;
            let (p, q) = (place(r.x + r.w * a, y), place(r.x + r.w * b, y));
            draw_line(p.x, p.y, q.x, q.y, 2.0, vein);
        }
    }
}

/// Arrondit les coins d'un polygone.
fn soften(p: &[Vec2], r: f32) -> Vec<Vec2> {
    let n = p.len();
    (0..n)
        .flat_map(|i| {
            let (a, c, b) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let from = c + (a - c).normalize_or_zero() * r;
            let to = c + (b - c).normalize_or_zero() * r;
            (0..=4).map(move |k| {
                let t = k as f32 / 4.0;
                from.lerp(c, t).lerp(c.lerp(to, t), t)
            })
        })
        .collect()
}

pub fn log(x: f32, y: f32, w: f32) {
    let pen = Pen::screen(2.4);
    let lo = vec2(x - w / 2.0, y);
    pen.shape(&style::round_rect(lo, lo + vec2(w, 30.0), 15.0), WOOD, 5.5);
    let end = vec2(x + w / 2.0 - 14.0, y + 15.0);
    Pen::screen(1.6).blob(&[(end, 12.0)], PLANK, 0.0);
    pen.dot(end, 7.0, shade(PLANK));
    pen.dot(end, 4.6, PLANK);
}

/// Le bout d'un gros arbre au premier plan, qui passe devant tout.
pub fn near_tree(x: f32, bottom: f32) {
    let l = Local::new(x, 760.0, 120.0);
    let bark = rgb(0x7f624b);
    let low = (760.0 - bottom).min(0.0) / 120.0 - 0.4;
    l.shape(
        l.pen(),
        [(-0.62, low), (0.62, low), (0.55, 7.0), (-0.35, 7.0)],
        bark,
        1.0,
    );
    let balls = [
        (-2.2, 6.3, 1.3),
        (-0.8, 6.1, 1.4),
        (1.0, 6.1, 1.5),
        (2.5, 6.4, 1.2),
        (0.0, 7.4, 2.6),
    ];
    l.blob(l.pen(), balls, FORE, 1.6);
}

pub fn bush(x: f32, bottom: f32, s: f32) {
    let l = Local::new(x, bottom.max(742.0), s);
    l.blob(
        l.pen(),
        [(-1.2, 0.2, 0.8), (-0.2, 0.7, 1.0), (1.0, 0.3, 0.85)],
        FORE,
        1.4,
    );
}

/// L'adversaire contre l'IA : un épouvantail coiffé, dans sa couleur.
pub fn scarecrow(x: f32, y: f32, s: f32, color: Color, hat: ballistic_core::Character, t: f32) {
    let l = Local::new(x, y, s);
    let pen = l.pen();
    let w = 0.03 * (t * 1.6).sin();
    let cloth = mix(color, WHITE, 0.24);
    l.limb(pen, [(0.0, -0.1), (0.0, 1.5)], 0.12, WOOD);
    l.limb(pen, [(-0.75, 1.15 + w), (0.75, 1.15 - w)], 0.12, WOOD);
    let coat = l.all([
        (-0.36, 0.55),
        (-0.3, 1.15),
        (0.0, 1.45),
        (0.3, 1.15),
        (0.36, 0.55),
        (0.0, 0.45),
    ]);
    pen.shape(&curve(&coat, true), cloth, 0.1 * s);
    let (up, front) = (vec2(0.0, -1.0), vec2(-1.0, 0.0));
    style::head(
        pen,
        l.at(w, 1.78),
        up,
        front,
        0.36 * s,
        style::STRAW,
        cloth,
        hat,
    );
    l.stroke([(-0.08 + w, 1.6), (-0.28 + w, 1.6)], 0.04, OUTLINE);
}

/// Silhouette en pointillé d'une place libre.
pub fn empty_seat(x: f32, y: f32, s: f32, t: f32) {
    let l = Local::new(x, y, s);
    let dots = |points: Vec<Vec2>| {
        // Un point tous les 9 px le long du tracé.
        let mut left = 0.0;
        for w in points.windows(2) {
            let len = w[0].distance(w[1]);
            while left < len {
                Pen::screen(0.0).dot(w[0].lerp(w[1], left / len), 1.9, CREAM);
                left += 9.0;
            }
            left -= len;
        }
    };
    let breath = 0.02 * (t * 1.5).sin();
    let mut head = ellipse(l.at(0.0, 1.45 + breath), Vec2::splat(0.38 * s), 0.0);
    head.push(head[0]);
    dots(head);
    let body = l.all([
        (-0.36, 0.12),
        (-0.27, 0.7),
        (0.0, 1.05),
        (0.27, 0.7),
        (0.36, 0.12),
        (0.0, 0.03),
    ]);
    let mut body = curve(&body, true);
    body.push(body[0]);
    dots(body);
    dots(l.all([(-0.3, 0.12), (-0.62, -0.05), (-0.6, -0.44)]));
}

/// Feuillages, du plus sombre au plus clair.
pub fn leaf(i: usize) -> Color {
    LEAVES[i % 2]
}
