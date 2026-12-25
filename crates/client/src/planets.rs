//! Le décor de la carte Planètes, en « Carnet rond » : des mondes de poche
//! dans la nuit, chacun avec son climat. Étoiles, voie lactée, constellations
//! et comète en parallaxe ; atmosphères, dessinées là où l'air freine
//! vraiment ; traînées d'étoiles ; planètes qui s'enfoncent sous un choc.
//!
//! Tout est cosmétique : les climats et les atmosphères viennent de la
//! simulation, rien ici n'y touche.

use crate::hills::hash;
use crate::isles;
use crate::mountain::strip;
use crate::scene::paint::{fade, glowing};
use crate::sky::{layer, middle, HORIZON};
use crate::style::{mix, rgb, Pen};
use crate::view::View;
use ballistic_core::{Climate, Event, MapKind, Shape, Vec2 as V, World, ATMOSPHERE};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Contour de ce qui est solide.
pub const LINE: Color = rgb(0x222744);
/// La nuit, du haut vers le bas.
const NIGHT: [Color; 3] = [rgb(0x30396a), rgb(0x48508c), rgb(0x7470ae)];
/// Couleur moyenne du fond, pour l'aperçu.
pub const BACKDROP: Color = NIGHT[1];
const MILKY: Color = rgb(0x5c62a0);
const STAR: Color = rgb(0xfdf0c0);
const FAINT: Color = rgb(0xd9d8f2);
const DOTTED: Color = rgb(0x8d93c9);
/// Fût des flèches et leur traînée, clairs sur la nuit.
pub const ARROW: Color = rgb(0xf6e8cd);
const TRAIL: Color = rgb(0xb9b7cf);
const FRESH: Color = rgb(0xfff3c4);

const GRASS: [Color; 2] = [rgb(0x7fa65e), rgb(0x94b56c)];
const FLOWERS: [Color; 3] = [rgb(0xfffaf0), rgb(0xf3b6c4), rgb(0xf7d584)];
/// Une planète plus petite que ça peut avoir un anneau (m).
const RINGED: f32 = 6.0;

/// La comète passe une fois par tour d'horloge de cette durée, en ce temps (s).
const COMET_EVERY: f32 = 17.0;
const COMET_TIME: f32 = 5.0;

/// L'arc et le lapin, en étoiles reliées : points, puis traits.
type Constellation = (&'static [(f32, f32)], &'static [(usize, usize)]);
const BOW: Constellation = (
    &[
        (0.0, -3.8),
        (2.3, -2.4),
        (3.5, 0.0),
        (2.3, 2.4),
        (0.0, 3.8),
        (-1.3, 0.0),
        (6.1, 0.0),
    ],
    &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0), (5, 6)],
);
const RABBIT: Constellation = (
    &[
        (-3.2, -2.3),
        (-1.4, -0.8),
        (0.8, -1.3),
        (1.9, 0.2),
        (1.1, 2.4),
        (2.4, 2.6),
        (3.1, -0.1),
        (2.1, -2.6),
    ],
    &[
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (3, 5),
        (5, 6),
        (6, 7),
        (7, 0),
    ],
);

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Planets
}

fn v(p: V) -> Vec2 {
    vec2(p.x, p.y)
}

/// Centre et rayon de chaque planète.
fn discs(world: &World) -> impl Iterator<Item = (Vec2, f32)> + '_ {
    world.bodies.iter().filter_map(|b| match b.shape {
        Shape::Disc { center, radius } => Some((v(center), radius)),
        Shape::Poly(_) => None,
    })
}

/// Les planètes et les îles flottantes touchées s'enfoncent un peu, puis
/// reviennent.
#[derive(Clone, Default)]
pub struct Sinking {
    /// Écart et vitesse de chaque planète ou île.
    all: Vec<(Vec2, Vec2)>,
}

impl Sinking {
    pub fn add(&mut self, event: &Event, world: &World) {
        if !is_here(world) && !isles::is_here(world) {
            return;
        }
        let (at, push) = match *event {
            Event::HitGround { at, .. } => (v(at), 1.3),
            Event::Explosion { at, .. } => (v(at), 3.0),
            _ => return,
        };
        self.all.resize(world.bodies.len(), Default::default());
        let p = V::new(at.x, at.y);
        let near = |&i: &usize| (world.bodies[i].surface(p).0 - p).length() < 2.0;
        let Some(i) = (0..world.bodies.len()).find(near) else {
            return;
        };
        self.all[i].1 += match world.bodies[i].shape {
            // Une petite planète recule davantage.
            Shape::Disc { center, radius } => {
                (v(center) - at).normalize_or_zero() * push * (8.0 / radius).clamp(0.7, 1.8)
            }
            Shape::Poly(_) => vec2(0.0, -push * 1.4),
        };
    }

    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.03);
        for (off, vel) in &mut self.all {
            *vel -= (*off * 60.0 + *vel * 6.0) * dt;
            *off += *vel * dt;
        }
    }

    /// De combien est déplacée la planète ou l'île `i`.
    pub fn body(&self, i: usize) -> Vec2 {
        self.all.get(i).map_or(Vec2::ZERO, |b| b.0)
    }

    /// De combien est déplacé ce qui est posé en `p`.
    pub fn at(&self, world: &World, p: V) -> V {
        if self.all.is_empty() {
            return V::ZERO;
        }
        let on = |&i: &usize| {
            let body = &world.bodies[i];
            body.contains(p) || (body.surface(p).0 - p).length() < 1.5
        };
        let off = (0..world.bodies.len()).find(on);
        let off = off.map_or(Vec2::ZERO, |i| self.body(i));
        V::new(off.x, off.y)
    }
}

/// Une étoile à quatre branches.
fn spark(at: Vec2, r: f32, color: Color) {
    let q = r * 0.24;
    for i in 0..4 {
        let d = Vec2::from_angle(i as f32 * PI / 2.0);
        let (a, b) = (at + d.perp() * q, at - d.perp() * q);
        draw_triangle(a, b, at + d * r, color);
    }
    draw_rectangle(at.x - q, at.y - q, 2.0 * q, 2.0 * q, color);
}

/// Le fond, derrière tout le reste. À dessiner avant le monde ; laisse la
/// caméra par défaut.
pub fn background(world: &World, view: View) {
    if !is_here(world) {
        return;
    }
    let t = get_time() as f32;
    let (sw, sh) = (screen_width(), screen_height());
    set_default_camera();
    const BANDS: usize = 72;
    for i in 0..BANDS {
        let (y0, y1) = (i as f32 / BANDS as f32, (i + 1) as f32 / BANDS as f32);
        let color = if y0 < 0.5 {
            mix(NIGHT[0], NIGHT[1], y0 * 2.0)
        } else {
            mix(NIGHT[1], NIGHT[2], y0 * 2.0 - 1.0)
        };
        draw_rectangle(0.0, y0 * sh, sw, (y1 - y0) * sh + 1.0, color);
    }
    let mid = vec2(middle(world), HORIZON);
    milky_way(mid, layer(world, view, 0.04));
    for (row, k) in [0.05, 0.14, 0.26].into_iter().enumerate() {
        stars(world, layer(world, view, k), row, t);
    }
    let far = layer(world, view, 0.1);
    set_camera(&far.camera());
    let side = if hash(world.seed as i32, 120) < 0.5 {
        -1.0
    } else {
        1.0
    };
    constellation(mid + vec2(side * 9.0, 11.0), &BOW, far.px(), t);
    constellation(mid + vec2(side * -21.0, -13.0), &RABBIT, far.px(), t);
    comet(mid, layer(world, view, 0.2), t);
    set_default_camera();
}

fn milky_way(mid: Vec2, view: View) {
    set_camera(&view.camera());
    let (x0, x1) = view.span();
    let rise = |x: f32| mid.y - 2.0 + (x - mid.x) * 0.24;
    let edges = |x: f32| {
        let u = x - mid.x;
        let (up, down) = (9.0 + 1.6 * (u * 0.09).sin(), 8.0 + 2.0 * (u * 0.07).cos());
        (rise(x) + up, rise(x) - down)
    };
    strip(x0, x1, 1.0, edges, MILKY);
}

/// Un rang d'étoiles : de plus en plus grosses et proches.
fn stars(world: &World, view: View, row: usize, t: f32) {
    set_camera(&view.camera());
    let pen = Pen::world(view.px());
    let salt = world.seed as i32 % 1000 + 1000 * row as i32;
    let mid = middle(world);
    for i in 0..[110, 70, 34][row] {
        let r = |k: u32| hash(salt + i, k);
        let at = vec2(
            mid + 190.0 * (r(121) - 0.5),
            HORIZON + 110.0 * (r(122) - 0.5),
        );
        let twinkle = 0.75 + 0.35 * (t * 1.6 + r(123) * TAU).sin();
        let size = [0.1, 0.16, 0.26][row] * (0.8 + 0.5 * r(124)) * twinkle;
        if row == 2 {
            spark(at, size * 2.3, STAR);
        } else {
            pen.dot(at, size.max(view.px() * 0.6), FAINT);
        }
    }
}

fn constellation(at: Vec2, &(points, lines): &Constellation, px: f32, t: f32) {
    let p = |i: usize| at + vec2(points[i].0, points[i].1) * 1.7;
    for &(i, j) in lines {
        let (a, b) = (p(i), p(j));
        let count = (a.distance(b) / 1.0).round().max(1.0);
        for n in 0..count as usize {
            let (u, w) = ((n as f32 + 0.25) / count, (n as f32 + 0.75) / count);
            let (c, d) = (a.lerp(b, u), a.lerp(b, w));
            draw_line(c.x, c.y, d.x, d.y, px * 1.2, DOTTED);
        }
    }
    for i in 0..points.len() {
        let r = 0.75 + 0.1 * (t * 1.3 + i as f32 * 1.9).sin();
        spark(p(i), r, STAR);
    }
}

fn comet(mid: Vec2, view: View, t: f32) {
    let k = (t % COMET_EVERY) / COMET_TIME;
    if k > 1.0 {
        return;
    }
    set_camera(&view.camera());
    let half = view.width / 2.0;
    let x = view.center.x + (half + 6.0) - k * (2.0 * half + 30.0);
    let at = vec2(x, mid.y + 24.0 - 14.0 * k);
    let back = vec2(1.0, 0.24).normalize();
    glowing(|| {
        for (long, wide, alpha) in [(20.0, 0.8, 0.3), (11.0, 0.55, 0.55)] {
            let side = back.perp() * wide;
            let color = fade(rgb(0xdcecf6), alpha);
            draw_triangle(at + side, at - side, at + back * long, color);
        }
    });
    Pen::world(view.px()).dot(at, 0.85, rgb(0xfffdf0));
}

fn climate(world: &World, i: usize) -> Climate {
    world.climates.get(i).copied().unwrap_or(Climate::Moon)
}

/// Les planètes, leur atmosphère et ce qui y pousse.
pub fn planets(world: &World, sinking: &Sinking, px: f32) {
    let pen = Pen::world(px).ink(LINE);
    let t = get_time() as f32;
    let all: Vec<(Vec2, f32, Climate)> = discs(world)
        .enumerate()
        .map(|(i, (c, r))| (c + sinking.body(i), r, climate(world, i)))
        .collect();
    glowing(|| {
        for &(c, r, climate) in &all {
            let air = match climate {
                Climate::Meadow => rgb(0xcfe8b8),
                Climate::Desert => rgb(0xffd7a0),
                Climate::Ice => rgb(0xcdeefa),
                Climate::Moon => rgb(0xe8e2f4),
            };
            // De plus en plus dense vers le sol.
            for (part, alpha) in [(1.0, 0.13), (0.66, 0.09), (0.33, 0.09)] {
                draw_poly(c.x, c.y, 96, r + ATMOSPHERE * part, 0.0, fade(air, alpha));
            }
        }
    });
    for (i, &(c, r, climate)) in all.iter().enumerate() {
        let salt = world.seed as i32 % 1000 + i as i32 * 50;
        match climate {
            Climate::Meadow => {
                grass(c, r, salt, pen, t);
                globe(pen, c, r, rgb(0xb2cc86), rgb(0x90ae69));
                meadow(pen, c, r);
            }
            Climate::Desert => {
                globe(pen, c, r, rgb(0xf2c88f), rgb(0xdba569));
                dunes(pen, c, r);
            }
            Climate::Ice => {
                let ringed = r < RINGED;
                if ringed {
                    ring(pen, c, r, false);
                }
                globe(pen, c, r, rgb(0xd3eef7), rgb(0xa5d3e6));
                snow_cap(pen, c, r);
                if ringed {
                    ring(pen, c, r, true);
                }
            }
            Climate::Moon => {
                globe(pen, c, r, rgb(0xdcd6e6), rgb(0xb9b1cb));
                craters(pen, c, r);
            }
        }
    }
}

fn globe(pen: Pen, c: Vec2, r: f32, color: Color, dark: Color) {
    pen.thin(1.5).blob_with(&[(c, r)], color, dark, r * 0.17);
}

/// Une tache ovale, tournée de `turn`.
fn patch(pen: Pen, c: Vec2, half: Vec2, turn: f32, color: Color) {
    let dir = Vec2::from_angle(turn);
    let points: Vec<Vec2> = (0..28)
        .map(|i| Vec2::from_angle(i as f32 / 28.0 * TAU) * half)
        .map(|p| c + dir.rotate(p))
        .collect();
    pen.fill(&points, color);
}

fn meadow(pen: Pen, c: Vec2, r: f32) {
    let water = rgb(0xa9d3d6);
    let shrub = rgb(0x9dbb74);
    for (x, y, w, h, turn, color) in [
        (-0.17, 0.09, 0.35, 0.18, 0.4, water),
        (0.34, -0.36, 0.22, 0.14, -0.5, water),
        (-0.45, -0.46, 0.2, 0.11, -0.6, shrub),
        (0.3, 0.43, 0.18, 0.1, 0.5, shrub),
    ] {
        patch(pen, c + vec2(x, y) * r, vec2(w, h) * r, turn, color);
    }
}

/// Touffes d'herbe et fleurs, tout autour. À dessiner avant la planète, qui
/// cache leur pied.
fn grass(c: Vec2, r: f32, salt: i32, pen: Pen, t: f32) {
    let count = (r * TAU / 1.1) as i32;
    for i in 0..count {
        let h = |k: u32| hash(salt + i, k);
        let up = Vec2::from_angle((i as f32 + 0.8 * h(125)) / count as f32 * TAU);
        let right = -up.perp();
        let tall = 0.3 + 0.3 * h(126);
        let sway = 0.08 * (t * 1.4 + i as f32 * 0.9).sin();
        let foot = c + up * (r - 0.1);
        let color = GRASS[i as usize % 2];
        let width = 0.07_f32.max(pen.px);
        for lean in [-0.5, 0.0, 0.5] {
            let long = tall * (1.0 - 0.3 * f32::abs(lean));
            let top = foot + up * (long + 0.1) + right * ((lean * 0.7 + sway) * long);
            let base = foot + right * (lean * 0.12);
            draw_line(base.x, base.y, top.x, top.y, width, color);
        }
        if h(127) < 0.28 {
            let top = foot + up * (tall + 0.15) + right * (sway * tall);
            draw_line(foot.x, foot.y, top.x, top.y, width, color);
            let petals = FLOWERS[(h(128) * 3.0) as usize % 3];
            pen.thin(0.6).blob(&[(top, 0.12)], petals, 0.0);
        }
    }
}

fn dunes(pen: Pen, c: Vec2, r: f32) {
    for (n, y) in [-0.6, -0.22, 0.16, 0.52].into_iter().enumerate() {
        let half = (0.9 - f32::powi(y, 2)).max(0.0).sqrt() * 0.9;
        let points: Vec<Vec2> = (0..=36)
            .map(|i| i as f32 / 18.0 - 1.0)
            .map(|u| {
                let wave = 0.06 * (u * half * 7.0 + n as f32 * 1.7).sin();
                c + vec2(u * half, y + wave) * r
            })
            .collect();
        pen.stroke(&points, 0.05 * r, rgb(0xe2ae72));
    }
}

fn snow_cap(pen: Pen, c: Vec2, r: f32) {
    let low = |x: f32| {
        let u = (x / r * 4.0 + 4.0).rem_euclid(2.0);
        r * (0.36 + 0.17 * (1.0 - u).abs())
    };
    // Là où les dents rejoignent le bord de la planète.
    let half = r * 0.87;
    let top = |x: f32| (r * r - x * x).max(0.0).sqrt();
    let edges = |x: f32| (c.y + top(x - c.x), c.y + low(x - c.x).min(top(x - c.x)));
    strip(c.x - half, c.x + half, half / 48.0, edges, WHITE);
    let crack = rgb(0x8fc4db);
    for line in [
        &[(-0.47, -0.13), (-0.17, -0.3), (-0.07, -0.6)][..],
        &[(0.3, 0.03), (0.5, -0.23)],
    ] {
        let points: Vec<Vec2> = line.iter().map(|&(x, y)| c + vec2(x, y) * r).collect();
        pen.stroke(&points, 0.035 * r, crack);
    }
}

/// L'anneau, pâle et sans contour : les flèches passent à travers.
fn ring(pen: Pen, c: Vec2, r: f32, front: bool) {
    let dir = Vec2::from_angle(-0.32);
    let start = if front { PI } else { 0.0 };
    let points: Vec<Vec2> = (0..=40)
        .map(|i| start + i as f32 / 40.0 * PI)
        .map(|a| c + dir.rotate(vec2(a.cos() * r * 1.6, a.sin() * r * 0.36)))
        .collect();
    // Peinte d'un seul tenant : une transparence se doublerait aux joints.
    let pale = mix(NIGHT[1], rgb(0xf3c3cf), if front { 0.72 } else { 0.5 });
    pen.stroke(&points, 0.17 * r, pale);
    pen.stroke(&points, 0.05 * r, mix(pale, WHITE, 0.3));
}

fn craters(pen: Pen, c: Vec2, r: f32) {
    for (x, y, q) in [
        (-0.3, 0.26, 0.22),
        (0.33, -0.11, 0.155),
        (-0.15, -0.48, 0.135),
        (0.41, 0.52, 0.11),
        (-0.62, -0.2, 0.08),
    ] {
        let at = c + vec2(x, y) * r;
        pen.dot(at, q * r, rgb(0xb9b1cb));
        pen.dot(at + vec2(0.026, -0.03) * r, q * r * 0.78, rgb(0xc8c1d8));
    }
}

/// La traînée d'une flèche : des étoiles semées le long de son trajet, plus
/// vives derrière elle, puis de simples points.
pub fn trail(points: &[V], moving: bool, px: f32) {
    let t = get_time() as f32;
    let pen = Pen::world(px);
    let gap = px * 11.0;
    let total: f32 = points.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    let fresh = px * 260.0;
    let (mut along, mut next, mut n) = (0.0, 0.0, 0);
    for pair in points.windows(2) {
        let (a, b) = (v(pair[0]), v(pair[1]));
        let len = a.distance(b);
        while next < along + len {
            let at = a.lerp(b, (next - along) / len);
            let left = total - next;
            if moving && left < fresh {
                let k = 1.0 - left / fresh;
                let twinkle = 0.7 + 0.4 * (t * 9.0 + n as f32 * 2.1).sin();
                let off = vec2(hash(n, 129) - 0.5, hash(n, 130) - 0.5) * px * 9.0;
                spark(at + off, px * (2.0 + 5.0 * k) * twinkle, FRESH);
            } else {
                pen.dot(at, px * 1.1, TRAIL);
            }
            next += gap;
            n += 1;
        }
        along += len;
    }
}
