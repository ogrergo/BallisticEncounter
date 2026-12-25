//! Le décor de la carte Boucle, en « Carnet rond » : un rêve qui recommence.
//! Des îlots mauves dans un ciel lilas et pêche, une cascade sans fin, et le
//! monde répété en pâle tout autour. Deux bords de la même couleur se
//! rejoignent ; un anneau s'ouvre là où une flèche sort et là où elle revient.
//!
//! Tout est cosmétique : le contour des îlots est celui de la simulation, et
//! les poissons volants sont des animaux (voir `animals`).

use crate::animals::{self, Shown};
use crate::hills::hash;
use crate::render::{self, Look};
use crate::scene::paint::{fade, glowing, gradient};
use crate::style::{mix, rgb, Pen};
use crate::view::View;
use ballistic_core::{Archer, Arrow, Config, MapKind, Vec2 as V, World};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Contour de ce qui est solide.
pub const LINE: Color = rgb(0x4d4068);
/// Trace des flèches.
pub const TRAIL: Color = rgb(0x8a7aa8);
/// Le ciel, du bord vers le milieu : le haut et le bas se raccordent.
const LILAC: Color = rgb(0xc6b6e0);
const PEACH: Color = rgb(0xf7d3c4);
pub const BACKDROP: Color = rgb(0xdcc3d6);
/// Voile posé sur le monde répété.
const VEIL: Color = rgb(0xefe4f3);
pub const EARTH: Color = rgb(0xa48bb4);
const EARTH_SPOT: Color = rgb(0x8a7199);
pub const TURF: Color = rgb(0x8fcdb6);
const TURF_DARK: Color = rgb(0x6cb09c);
const CLOUD: Color = rgb(0xfff7f3);
const CLOUD_DARK: Color = rgb(0xecd8e4);
const CLOUD_LINE: Color = rgb(0xa797c6);
const CREAM: Color = rgb(0xfffaf0);
pub const WATER: Color = rgb(0xc9ecee);
const WATER_DARK: Color = rgb(0xa2d6db);
/// Bords de gauche et de droite, puis du haut et du bas.
pub const SIDES: Color = rgb(0xf08a7e);
pub const TOP: Color = rgb(0x4fb6b0);

/// Demi-largeur de la cascade (m).
const FALL: f32 = 0.6;
/// Durée d'un anneau de passage (s).
const RING_TIME: f32 = 0.9;
/// Nuages : place dans la boîte (0 à 1) et taille (m).
const CLOUDS: [(f32, f32, f32); 6] = [
    (0.08, 0.82, 4.2),
    (0.33, 0.13, 4.6),
    (0.44, 0.9, 3.6),
    (0.62, 0.74, 5.0),
    (0.79, 0.2, 4.0),
    (0.94, 0.5, 3.4),
];

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Loop && world.wrap.is_some()
}

fn v(p: V) -> Vec2 {
    vec2(p.x, p.y)
}

/// La boîte dont les bords se rejoignent : coins en bas à gauche et en haut à
/// droite.
fn frame(world: &World) -> Option<(Vec2, Vec2)> {
    let b = world.wrap.filter(|_| is_here(world))?;
    Some((v(b.min), v(b.max)))
}

/// Les anneaux qui s'ouvrent au passage d'un bord.
#[derive(Clone, Default)]
pub struct Passages {
    /// Place des flèches à l'image d'avant.
    before: Vec<V>,
    /// Où, sur quel bord (`true` : un côté), et depuis combien de temps (s).
    rings: Vec<(Vec2, bool, f32)>,
}

impl Passages {
    pub fn update(&mut self, dt: f32, world: &World) {
        let Some((lo, hi)) = frame(world) else {
            return;
        };
        for ring in &mut self.rings {
            ring.2 += dt;
        }
        self.rings.retain(|r| r.2 < RING_TIME);
        let half = (hi - lo) / 2.0;
        for (was, arrow) in self.before.iter().zip(&world.arrows) {
            let (a, b) = (v(*was), v(arrow.pos));
            let jump = (b - a).abs();
            let side = jump.x > half.x;
            if !arrow.is_moving() || !(side || jump.y > half.y) {
                continue;
            }
            // Sur le bord, là où elle l'a passé.
            let edge = |p: Vec2| {
                let near = |p: f32, lo: f32, hi: f32| if p - lo < hi - p { lo } else { hi };
                if side {
                    vec2(near(p.x, lo.x, hi.x), p.y)
                } else {
                    vec2(p.x, near(p.y, lo.y, hi.y))
                }
            };
            self.rings.push((edge(a), side, 0.0));
            self.rings.push((edge(b), side, 0.0));
        }
        self.before.clear();
        self.before.extend(world.arrows.iter().map(|a| a.pos));
    }

    fn draw(&self, px: f32) {
        for &(at, side, age) in &self.rings {
            let k = age / RING_TIME;
            let color = if side { SIDES } else { TOP };
            let wide = (0.3 * (1.0 - k)).max(px);
            let r = 0.4 + 2.2 * (1.0 - (1.0 - k) * (1.0 - k));
            glowing(|| {
                let color = fade(color, 1.0 - k * k);
                draw_poly_lines(at.x, at.y, 48, r, 0.0, wide, color);
            });
        }
    }
}

/// Tous les décalages où le monde se répète dans la vue, le vrai compris.
fn tiles((lo, hi): (Vec2, Vec2), view: View) -> Vec<Vec2> {
    let size = hi - lo;
    let half = vec2(
        view.width,
        view.width * screen_height() / screen_width().max(1.0),
    ) / 2.0;
    let (from, to) = (view.center - half, view.center + half);
    let range = |from: f32, to: f32, lo: f32, size: f32| {
        // Deux copies de chaque côté suffisent : au-delà, tout est voilé.
        let a = ((from - lo) / size).floor().max(-2.0) as i32;
        let b = ((to - lo) / size).floor().min(2.0) as i32;
        a..=b
    };
    let rows = range(from.y, to.y, lo.y, size.y);
    range(from.x, to.x, lo.x, size.x)
        .flat_map(|i| rows.clone().map(move |j| vec2(i as f32, j as f32) * size))
        .collect()
}

/// La vue décalée de `-d` : ce qu'on y dessine apparaît en `+d`.
fn shifted(view: View, d: Vec2) -> View {
    View {
        center: view.center - d,
        ..view
    }
}

/// Le ciel, les nuages, la cascade et les îlots, répétés dans toute la vue.
/// À dessiner avec la caméra du monde.
pub fn world(world: &World, view: View) {
    let Some((lo, hi)) = frame(world) else {
        return;
    };
    let size = hi - lo;
    let px = view.px();
    let pen = Pen::world(px).ink(LINE);
    let t = get_time() as f32;
    let tiles = tiles((lo, hi), view);
    for &d in &tiles {
        let r = Rect::new(lo.x + d.x, lo.y + d.y, size.x, size.y);
        gradient(r, &[(0.0, LILAC), (0.5, PEACH), (1.0, LILAC)]);
    }
    // Un nuage déborde sur la copie d'à côté : on les dessine donc un rang
    // après l'autre.
    let salt = world.seed as i32 % 1000;
    for &d in &tiles {
        for (i, &(x, y, wide)) in CLOUDS.iter().enumerate() {
            let x = (x + 0.12 * hash(salt + i as i32, 134)) * size.x + t * 0.4;
            let at = lo + d + vec2(x.rem_euclid(size.x), y * size.y);
            cloud(pen, at, wide);
        }
    }
    let falls = waterfall(world);
    for &d in &tiles {
        if let Some(x) = falls {
            water(pen, vec2(x, lo.y) + d, hi.y + d.y, t);
        }
    }
    for &d in &tiles {
        set_camera(&shifted(view, d).camera());
        for (i, body) in world.bodies.iter().enumerate() {
            if let ballistic_core::Shape::Poly(points) = &body.shape {
                let points: Vec<Vec2> = points.iter().map(|&p| v(p)).collect();
                islet(pen, &points, salt + i as i32 * 17, t, &SOIL);
                if let Some(x) = falls {
                    basin(pen, &points, x, t);
                }
            }
        }
    }
    set_camera(&view.camera());
}

fn cloud(pen: Pen, at: Vec2, wide: f32) {
    let pen = pen.ink(CLOUD_LINE).thin(0.8);
    let balls = [
        (-0.36, 0.0, 0.15),
        (-0.17, 0.09, 0.21),
        (0.09, 0.13, 0.25),
        (0.33, 0.02, 0.17),
        (0.0, -0.02, 0.18),
    ]
    .map(|(x, y, r)| (at + vec2(x, y) * wide, r * wide));
    pen.blob_with(&balls, CLOUD, CLOUD_DARK, 0.05 * wide);
}

/// Où tombe la cascade : sur l'îlot sans archer le plus au milieu.
fn waterfall(world: &World) -> Option<f32> {
    let b = world.wrap?;
    let middle = (b.min.x + b.max.x) / 2.0;
    let free = |x: f32| (world.archers.iter()).all(|a| (a.pos.x - x).abs() > 4.0);
    (world.bodies.iter())
        .map(|o| (o.bounds().min.x + o.bounds().max.x) / 2.0)
        .filter(|&x| free(x))
        .min_by(|p, q| (p - middle).abs().total_cmp(&(q - middle).abs()))
}

/// La colonne d'eau, sur toute la hauteur de la boîte : les îlots passent
/// devant.
fn water(pen: Pen, foot: Vec2, top: f32, t: f32) {
    let tall = top - foot.y;
    const N: usize = 40;
    let y = |i: usize| foot.y + tall * i as f32 / N as f32;
    // Un nombre entier de vagues : le haut et le bas se raccordent.
    let edge = |side: f32, i: usize| {
        let a = i as f32 / N as f32 * TAU * 6.0;
        vec2(
            foot.x + side * FALL + 0.05 * (a + t * 6.0 + side).sin(),
            y(i),
        )
    };
    draw_rectangle(foot.x - FALL, foot.y, 2.0 * FALL, tall, WATER);
    draw_rectangle(foot.x + FALL * 0.55, foot.y, FALL * 0.45, tall, WATER_DARK);
    for side in [-1.0, 1.0] {
        for i in 0..N {
            let (a, b) = (edge(side, i), edge(side, i + 1));
            draw_line(a.x, a.y, b.x, b.y, pen.line * 1.3, LINE);
        }
    }
    // Des filets d'écume qui tombent.
    let wide = 0.1_f32.max(pen.px);
    for i in 0..24 {
        let x = foot.x + (hash(i, 135) - 0.5) * 1.5 * FALL;
        let down = (hash(i, 136) * tall + t * 7.0).rem_euclid(tall);
        let head = top - down;
        draw_line(x, head, x, (head - 0.8).max(foot.y), wide, WHITE);
    }
}

/// Le bassin où l'eau entre dans un îlot.
fn basin(pen: Pen, points: &[Vec2], x: f32, t: f32) {
    let Some((left, right, top)) = lawn(points) else {
        return;
    };
    let half = 1.3_f32.min(x - left - 0.2).min(right - x - 0.2);
    if half < FALL {
        return;
    }
    let oval: Vec<Vec2> = (0..24)
        .map(|i| i as f32 / 24.0 * TAU)
        .map(|a| vec2(x + half * a.cos(), top - 0.02 + 0.2 * a.sin()))
        .collect();
    pen.shape(&oval, WATER, 0.06);
    for i in 0..5 {
        let hop = 0.1 * (t * 5.0 + i as f32 * 2.0).sin().abs();
        let at = vec2(x - 0.56 + 0.28 * i as f32, top + 0.08 + hop);
        pen.dot(at, 0.17, WHITE);
    }
}

/// Le dessus plat d'un îlot : gauche, droite, hauteur.
fn lawn(points: &[Vec2]) -> Option<(f32, f32, f32)> {
    let top = points.iter().map(|p| p.y).reduce(f32::max)?;
    let flat = || {
        (points.iter())
            .filter(move |p| p.y > top - 0.01)
            .map(|p| p.x)
    };
    Some((flat().reduce(f32::min)?, flat().reduce(f32::max)?, top))
}

/// Couleurs d'un îlot.
pub struct Soil {
    pub earth: Color,
    pub spot: Color,
    pub turf: Color,
    pub dark: Color,
    pub flower: Color,
}

const SOIL: Soil = Soil {
    earth: EARTH,
    spot: EARTH_SPOT,
    turf: TURF,
    dark: TURF_DARK,
    flower: rgb(0xf6d18e),
};

/// Un îlot : la terre, exactement là où se plantent les flèches, l'herbe qui
/// déborde un peu, et des lianes.
pub fn islet(pen: Pen, points: &[Vec2], salt: i32, t: f32, soil: &Soil) {
    let Some((left, right, top)) = lawn(points) else {
        return;
    };
    let r = |k: u32| hash(salt, k);
    let low = points
        .iter()
        .copied()
        .reduce(|a, b| if b.y < a.y { b } else { a });
    let tip = low.unwrap_or_default();
    let (wide, deep) = (right - left, top - tip.y);
    // Les lianes, derrière la terre.
    for (u, long) in [(0.17, 0.45), (0.8, 0.3)] {
        let foot = vec2(left + wide * u, top - deep * 0.45);
        let long = deep * long + 0.6 * r(137);
        let at = |k: f32| {
            let sway = 0.12 * k * (t * 1.1 + foot.x + k * 2.0).sin();
            foot + vec2(sway, -long * k)
        };
        let vine: Vec<Vec2> = (0..=5).map(|i| at(i as f32 / 5.0)).collect();
        pen.stroke(&vine, 0.07_f32.max(pen.px), soil.dark);
        for i in 1..=4 {
            let side = if i % 2 == 0 { 0.1 } else { -0.1 };
            pen.dot(at(i as f32 / 4.0) + vec2(side, 0.0), 0.11, soil.dark);
        }
    }
    pen.shape(&rounded(points), soil.earth, 0.25);
    for (u, k, size) in [(0.36, 0.42, 0.2), (0.62, 0.34, 0.26), (0.5, 0.68, 0.17)] {
        let at = vec2(left + wide * (u + 0.06 * (r(138) - 0.5)), top - deep * k);
        pen.dot(at, size * (0.8 + 0.4 * r(139)), soil.spot);
    }
    // L'herbe : plate dessus, en festons dessous.
    let waves = (wide / 0.95).round().max(3.0);
    let mut turf = vec![vec2(right + 0.05, top), vec2(left - 0.05, top)];
    let count = waves as usize * 6;
    for i in 0..=count {
        let u = i as f32 / count as f32;
        let drip = (u * waves * PI).sin().abs();
        // Plus courte aux deux bouts, où l'îlot s'arrondit.
        let edge = (u.min(1.0 - u) * wide / 0.7).min(1.0);
        let y = top - 0.28 - (0.12 + 0.3 * drip) * edge;
        turf.push(vec2(left - 0.05 + (wide + 0.1) * u, y));
    }
    pen.shape(&turf, soil.turf, 0.0);
    let dark = pen.ink(soil.dark);
    let blades = (wide / 0.42) as i32;
    for i in 0..blades {
        let x = left + 0.25 + (wide - 0.5) * (i as f32 + r(140)) / blades as f32;
        let tall = 0.22 + 0.3 * hash(salt + i, 141);
        let sway = 0.08 * (t * 1.6 + x).sin();
        let foot = vec2(x, top);
        let color = if i % 3 == 0 { soil.turf } else { soil.dark };
        let blade = [foot, foot + vec2(sway + 0.05, tall)];
        dark.stroke(&blade, 0.07_f32.max(pen.px), color);
        if hash(salt + i, 142) < 0.14 {
            let color = if i % 2 == 0 { CREAM } else { soil.flower };
            pen.dot(blade[1], 0.11, color);
        }
    }
}

/// Les coins du dessous d'un îlot, un peu arrondis.
fn rounded(points: &[Vec2]) -> Vec<Vec2> {
    let top = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let n = points.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        if b.y > top - 0.01 {
            out.push(b);
            continue;
        }
        let (p, q) = (b.lerp(a, 0.22), b.lerp(c, 0.22));
        for k in 0..=5 {
            let k = k as f32 / 5.0;
            out.push(p.lerp(b, k).lerp(b.lerp(q, k), k));
        }
    }
    out
}

/// Ce que montre le monde répété, en plus du décor.
pub struct Cast<'a> {
    pub animals: &'a [Shown],
    pub arrows: &'a [Arrow],
    pub archers: Vec<(Archer, Look)>,
}

/// Le monde répété autour de la boîte, pâli, puis ses bords et les anneaux de
/// passage. À dessiner après les flèches et les animaux.
pub fn around(world: &World, passages: &Passages, cast: &Cast, cfg: &Config, view: View) {
    let Some((lo, hi)) = frame(world) else {
        return;
    };
    let px = view.px();
    let far = Vec2::splat(view.width * 2.0 + 50.0);
    for d in tiles((lo, hi), view) {
        // Un poisson à cheval sur un bord se voit des deux côtés : la copie
        // d'à côté dépasse donc dans la vraie boîte.
        if d == Vec2::ZERO {
            continue;
        }
        set_camera(&shifted(view, d).camera());
        animals::draw(world, cast.animals, px);
        render::arrows_in_animals(world, cast.arrows, cfg, px);
        for (archer, look) in &cast.archers {
            render::archer(archer, cfg, None, *look, px);
        }
    }
    set_camera(&view.camera());
    glowing(|| {
        let veil = fade(VEIL, 0.6);
        let (from, to) = (lo - far, hi + far);
        draw_rectangle(from.x, hi.y, to.x - from.x, far.y, veil);
        draw_rectangle(from.x, from.y, to.x - from.x, far.y, veil);
        draw_rectangle(from.x, lo.y, far.x, hi.y - lo.y, veil);
        draw_rectangle(hi.x, lo.y, far.x, hi.y - lo.y, veil);
    });
    let pen = Pen::world(px).ink(LINE);
    let corners = [lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y)];
    let wide = 0.34_f32.max(px * 4.0);
    for i in 0..4 {
        let side = i % 2 == 1;
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        pen.limb(&[a, b], wide, if side { SIDES } else { TOP });
        // Des chevrons, tous dans le même sens sur deux bords opposés.
        let count = (a.distance(b) / 3.2).floor();
        let out = if side { Vec2::X } else { -Vec2::Y };
        let along = out.perp();
        for n in 0..count as usize {
            let c = a.lerp(b, (n as f32 + 0.5) / count);
            let tips = [-1.0, 0.0, 1.0]
                .map(|k: f32| c + along * k * wide * 0.7 + out * (0.28 - 0.56 * k.abs()) * wide);
            pen.stroke(&tips, (0.09_f32).max(px * 1.2), CREAM);
        }
    }
    for c in corners {
        pen.blob(&[(c, wide * 1.2)], CREAM, 0.06);
    }
    passages.draw(px);
}

/// Couleur d'une bulle d'écume, pour la bouffée d'un poisson touché.
pub fn foam() -> Color {
    mix(WATER, WHITE, 0.5)
}
