//! Le décor de la carte Îles flottantes, en « Carnet rond » : un archipel
//! au-dessus d'une mer de nuages. Montgolfières et cerisiers pâles au loin,
//! pétales dans le vent, cerf-volant qui montre sa force, et une baleine qui
//! remonte là où une flèche est tombée.
//!
//! Tout est cosmétique : le contour des îles est celui de la simulation, et
//! les mouettes sont des animaux (voir `animals`).

use crate::dream::{islet, Soil};
use crate::effects::Effects;
use crate::hills::hash;
use crate::mountain::strip;
use crate::planets::Sinking;
use crate::render::breeze;
use crate::sky::{layer, middle, HORIZON};
use crate::style::{mix, rgb, round_rect, Pen};
use crate::view::View;
use ballistic_core::{MapKind, Shape, World};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Contour de ce qui est solide, puis de ce qui ne l'est pas.
pub const LINE: Color = rgb(0x41545c);
const SOFT: Color = rgb(0x8fb0b8);
/// Trace des flèches.
pub const TRAIL: Color = rgb(0x6f8f99);
/// Le ciel, du haut vers le bas.
const SKY: [Color; 3] = [rgb(0x7cc3d3), rgb(0xb9e0dc), rgb(0xfdf1d2)];
/// Couleur moyenne du fond, pour l'aperçu.
pub const BACKDROP: Color = SKY[1];
const SUN: Color = rgb(0xfff6d8);
const CLOUD: Color = WHITE;
const CLOUD_DARK: Color = rgb(0xd9e9ee);
/// Les trois rangs de la mer de nuages, du fond vers l'avant.
const SEA: [Color; 3] = [rgb(0xdcedef), rgb(0xf0f7f6), WHITE];
const SEA_DARK: [Color; 3] = [rgb(0xc5e0e4), rgb(0xd3e6ea), rgb(0xd9e9ee)];
pub const SOIL: Soil = Soil {
    earth: rgb(0xcda886),
    spot: rgb(0xb28a69),
    turf: rgb(0xa9cf86),
    dark: rgb(0x88b26a),
    flower: rgb(0xf7d584),
};
/// Îlots, cerisiers et troncs du lointain, fondus dans le ciel.
const FAR_ISLE: Color = rgb(0xb0d6d5);
const FAR_BARK: Color = rgb(0x9cbfbd);
const FAR_BLOSSOM: [Color; 2] = [rgb(0xe6cfd2), rgb(0xdfc9d1)];
const PETAL: [Color; 2] = [rgb(0xf6bccb), rgb(0xfbd0d8)];
/// Toile des montgolfières et du cerf-volant.
const CLOTH: [Color; 3] = [rgb(0xec9a80), rgb(0xf3cd7c), rgb(0x8fb0d8)];
const CREAM: Color = rgb(0xfdf6e6);
const WICKER: Color = rgb(0x9a7a5f);
const WHALE: Color = rgb(0x8fb6cf);
const WHALE_DARK: Color = rgb(0x769fbb);

/// Montgolfières : place, hauteur, taille.
const BALLOONS: [(f32, f32, f32); 4] = [
    (-31.0, 17.0, 1.0),
    (-9.0, 21.0, 1.3),
    (15.0, 14.0, 0.85),
    (38.0, 20.0, 1.35),
];
/// Îlots du lointain : place, hauteur, largeur.
const FAR_ISLES: [(f32, f32, f32); 5] = [
    (-40.0, 7.0, 9.0),
    (-20.0, 11.0, 7.0),
    (3.0, 6.0, 10.0),
    (24.0, 12.0, 7.5),
    (44.0, 6.0, 9.5),
];
const PETALS: i32 = 30;

/// Durée d'un « pouf » (s), et de la sortie d'une baleine.
const PUFF_TIME: f32 = 1.0;
const WHALE_TIME: f32 = 6.5;
/// Sans flèche tombée, elle remonte quand même de temps en temps (s).
const WHALE_EVERY: f32 = 32.0;

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Islands
}

/// Hauteur du haut de la mer de nuages, devant : juste sous l'île la plus
/// basse.
fn sea_level(world: &World) -> f32 {
    let low = world.bodies.iter().map(|b| b.bounds().min.y);
    low.fold(f32::INFINITY, f32::min) - 1.0
}

#[derive(Clone, Copy)]
struct Whale {
    x: f32,
    /// Côté où elle regarde.
    side: f32,
    age: f32,
}

/// Ce qui vit dans la mer de nuages.
#[derive(Clone, Default)]
pub struct Depths {
    /// Hauteur des flèches à l'image d'avant.
    before: Vec<f32>,
    /// Flèches tombées : où, et depuis combien de temps (s).
    puffs: Vec<(Vec2, f32)>,
    whale: Option<Whale>,
    /// Temps depuis sa dernière sortie (s).
    quiet: f32,
}

impl Depths {
    pub fn update(&mut self, dt: f32, world: &World) {
        if !is_here(world) {
            return;
        }
        let sea = sea_level(world);
        for puff in &mut self.puffs {
            puff.1 += dt;
        }
        self.puffs.retain(|p| p.1 < PUFF_TIME);
        self.quiet += dt;
        if let Some(whale) = &mut self.whale {
            whale.age += dt;
            if whale.age > WHALE_TIME {
                self.whale = None;
                self.quiet = 0.0;
            }
        }
        let mid = middle(world);
        let mut fallen = None;
        for (was, a) in self.before.iter().zip(&world.arrows) {
            if a.is_moving() && *was > sea && a.pos.y <= sea {
                self.puffs.push((vec2(a.pos.x, sea), 0.0));
                fallen = Some(a.pos.x);
            }
        }
        self.before.clear();
        self.before.extend(world.arrows.iter().map(|a| a.pos.y));
        let x = fallen.or((self.quiet > WHALE_EVERY).then_some(mid + 6.0));
        if let (Some(x), None) = (x, self.whale) {
            // Elle regarde vers le milieu, et reste dans la vue.
            let ends = world.archers.iter().map(|a| a.pos.x);
            let (lo, hi) = ends.fold((mid, mid), |(lo, hi), x| (lo.min(x), hi.max(x)));
            let x = x.clamp(lo + 2.0, (hi - 2.0).max(lo + 2.0));
            self.whale = Some(Whale {
                x,
                side: if x > mid { -1.0 } else { 1.0 },
                // Le temps que la flèche s'enfonce.
                age: -0.2,
            });
        }
    }
}

/// Le fond, derrière tout le reste. À dessiner avant le monde ; laisse la
/// caméra par défaut.
pub fn background(world: &World, effects: &Effects, view: View) {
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
            mix(SKY[0], SKY[1], y0 * 2.0)
        } else {
            mix(SKY[1], SKY[2], y0 * 2.0 - 1.0)
        };
        draw_rectangle(0.0, y0 * sh, sw, (y1 - y0) * sh + 1.0, color);
    }
    let salt = world.seed as i32 % 1000;
    let mid = vec2(middle(world), HORIZON);
    let far = layer(world, view, 0.05);
    set_camera(&far.camera());
    let side = if hash(salt, 143) < 0.5 { -1.0 } else { 1.0 };
    Pen::world(far.px()).dot(mid + vec2(side * 24.0, 25.0), 3.6, SUN);

    let far = layer(world, view, 0.12);
    set_camera(&far.camera());
    let pen = Pen::world(far.px());
    for (i, &(x, y, wide)) in FAR_ISLES.iter().enumerate() {
        let float = 0.2 * (t * 0.5 + x).sin();
        far_isle(pen, mid + vec2(x, y + float), wide, i);
    }
    effects
        .sky
        .clouds(world, view, CLOUD, CLOUD_DARK, mix(SOFT, CLOUD, 0.25));
    let near = layer(world, view, 0.25);
    set_camera(&near.camera());
    let pen = Pen::world(near.px()).ink(mix(SOFT, SKY[1], 0.3));
    for (i, &(x, y, size)) in BALLOONS.iter().enumerate() {
        let drift = vec2((t * 0.13 + x).sin() * 1.2, (t * 0.4 + x).sin() * 0.35);
        let lean = 0.03 * (t * 0.5 + x).sin();
        balloon(pen, mid + vec2(x, y) + drift, size, lean, CLOTH[i % 3]);
    }
    set_default_camera();
}

/// Un îlot pâle avec son cerisier.
fn far_isle(pen: Pen, at: Vec2, wide: f32, i: usize) {
    let half = wide / 2.0;
    let keel: Vec<Vec2> = (0..=16)
        .map(|n| n as f32 / 16.0 * PI)
        .map(|a| at + vec2(half * a.cos(), -0.45 * wide * a.sin().powi(2)))
        .collect();
    pen.fill(&keel, FAR_ISLE);
    let foot = at + vec2(half * [0.2, -0.25, 0.1][i % 3], 0.0);
    let k = wide * 0.13;
    pen.stroke(&[foot, foot + vec2(0.1, 2.0) * k], 0.5 * k, FAR_BARK);
    let crown = [
        (-1.1, 2.2, 0.95),
        (-0.4, 3.0, 1.15),
        (0.7, 2.8, 1.05),
        (1.2, 2.1, 0.85),
        (0.1, 2.1, 1.1),
    ];
    for (x, y, r) in crown {
        pen.dot(foot + vec2(x, y) * k, r * k, FAR_BLOSSOM[i % 2]);
    }
}

fn balloon(pen: Pen, at: Vec2, size: f32, lean: f32, cloth: Color) {
    let turn = Vec2::from_angle(lean);
    let p = |x: f32, y: f32| at + turn.rotate(vec2(x, y)) * size;
    // L'enveloppe : un rond qui se resserre vers le bas.
    let envelope = |wide: f32| -> Vec<Vec2> {
        (0..32)
            .map(|i| i as f32 / 32.0 * TAU)
            .map(|a| {
                let y = a.sin();
                let pinch = if y < 0.0 { 1.0 + 0.55 * y } else { 1.0 };
                p(wide * a.cos() * pinch, 0.6 + 2.1 * y)
            })
            .collect()
    };
    for side in [-1.0, 1.0] {
        let (a, b) = (p(side * 0.75, -1.2), p(side * 0.35, -2.5));
        draw_line(a.x, a.y, b.x, b.y, pen.line, pen.ink);
    }
    let pen = pen.thin(0.8);
    pen.shape(&envelope(2.0), mix(cloth, SKY[1], 0.42), 0.25 * size);
    pen.fill(&envelope(0.65), mix(CREAM, SKY[1], 0.3));
    let basket = round_rect(vec2(-0.45, -3.2), vec2(0.45, -2.45), 0.15);
    let basket: Vec<Vec2> = basket.iter().map(|b| p(b.x, b.y)).collect();
    pen.shape(&basket, mix(WICKER, SKY[1], 0.42), 0.08 * size);
}

/// La mer du fond, le cerf-volant, la baleine, puis les îles. À dessiner avec
/// la caméra du monde.
pub fn world(world: &World, depths: &Depths, sinking: &Sinking, view: View) {
    let px = view.px();
    let pen = Pen::world(px).ink(LINE);
    let t = get_time() as f32;
    let level = sea_level(world);
    sea(world, view, 0, level + 3.4, t);
    sea(world, view, 1, level + 1.7, t);
    if let Some(whale) = depths.whale {
        breach(pen.ink(mix(LINE, WHALE, 0.35)), whale, level, t);
    }
    petals(world, view, t);
    let salt = world.seed as i32 % 1000;
    kite(world, sinking, pen, t);
    for (i, body) in world.bodies.iter().enumerate() {
        if let Shape::Poly(points) = &body.shape {
            let off = sinking.body(i);
            let points: Vec<Vec2> = points.iter().map(|p| vec2(p.x, p.y) + off).collect();
            islet(pen, &points, salt + i as i32 * 17, t, &SOIL);
        }
    }
}

/// Le rang de nuages de devant, qui cache ce qui tombe, et les « poufs ».
/// À dessiner après les flèches et les animaux.
pub fn front(world: &World, depths: &Depths, view: View) {
    if !is_here(world) {
        return;
    }
    let pen = Pen::world(view.px()).ink(SOFT).thin(0.8);
    for &(at, age) in &depths.puffs {
        let k = age / PUFF_TIME;
        let balls: Vec<(Vec2, f32)> = (0..11)
            .map(|i| {
                let a = PI * (i as f32 + 0.5) / 11.0;
                let far = 2.8 * (1.0 - (1.0 - k) * (1.0 - k)) * (0.6 + 0.6 * hash(i, 144));
                let ball = at + vec2(a.cos() * far * 1.2, a.sin() * far - 0.4);
                (ball, 1.1 * (1.0 - k) * (0.7 + 0.5 * hash(i, 145)))
            })
            .collect();
        pen.blob_with(&balls, CLOUD, CLOUD_DARK, 0.1);
    }
    sea(world, view, 2, sea_level(world), get_time() as f32);
}

/// Un rang de la mer de nuages, dont le haut est en `top`. Les rangs du fond
/// glissent moins vite que le monde.
fn sea(world: &World, view: View, row: usize, top: f32, t: f32) {
    let pen = Pen::world(view.px()).ink(SOFT).thin(0.8);
    let (r, speed) = [(3.0, 0.12), (2.7, 0.25), (2.9, 0.45)][row];
    let slide = (view.center.x - middle(world)) * [0.45, 0.2, 0.0][row];
    let step = r * 1.55;
    let shift = t * speed + slide + row as f32 * 2.3;
    let (x0, x1) = view.span();
    let from = ((x0 - shift) / step).floor() as i32 - 1;
    let to = ((x1 - shift) / step).ceil() as i32 + 1;
    let ball = |i: i32| {
        let n = i.rem_euclid(97);
        let bob = 0.2 * (t * 0.6 + n as f32 * 1.7).sin();
        let r = r * (0.9 + 0.35 * hash(n, 146));
        let down = 1.1 * hash(n, 147) + bob;
        (vec2(i as f32 * step + shift, top - r - down), r)
    };
    let balls: Vec<(Vec2, f32)> = (from..=to).map(ball).collect();
    if row > 0 {
        for &(c, r) in &balls {
            pen.dot(c, r + pen.line, pen.ink);
        }
    }
    let low = view.center.y - view.width;
    let fill = top - r - 0.6;
    for &(c, r) in &balls {
        pen.dot(c, r, SEA_DARK[row]);
    }
    for &(c, r) in &balls {
        pen.dot(c + vec2(0.0, 0.05 * r), r * 0.93, SEA[row]);
    }
    if low < fill {
        strip(x0, x1, x1 - x0, |_| (fill, low), SEA[row]);
    }
}

/// Des pétales qui passent, portés par le vent.
fn petals(world: &World, view: View, t: f32) {
    let wind = breeze(world);
    let pen = Pen::world(view.px());
    let (x0, wide) = (view.span().0 - 3.0, view.width + 6.0);
    let tall = view.width * screen_height() / screen_width().max(1.0) + 6.0;
    let y0 = view.center.y - tall / 2.0;
    for i in 0..PETALS {
        let own = hash(i, 148) * 30.0;
        // Des places fixes dans le monde, répétées pour remplir la vue.
        let x = hash(i, 149) * 200.0 + t * (wind * 3.2 + 0.2) + 0.8 * (t * 0.9 + own).sin();
        let y = hash(i, 150) * 200.0 - t * (0.5 + 0.4 * hash(i, 151));
        let at = vec2(
            x0 + (x - x0).rem_euclid(wide),
            y0 + (y - y0).rem_euclid(tall),
        );
        let turn = Vec2::from_angle(t * 1.4 + own) * 0.17;
        let flat = turn.perp() * (0.35 + 0.3 * (t * 2.3 + own).sin());
        pen.fill(
            &[at + turn, at + flat, at - turn, at - flat],
            PETAL[i as usize % 2],
        );
    }
}

/// Le cerf-volant : plus il y a de vent, plus il monte et s'écarte.
fn kite(world: &World, sinking: &Sinking, pen: Pen, t: f32) {
    // Sur l'île sans archer la plus proche du milieu, s'il y en a une.
    let mid = middle(world);
    let archers = |i: usize| {
        let b = world.bodies[i].bounds();
        let on = |x: f32| x > b.min.x - 0.5 && x < b.max.x + 0.5;
        world.archers.iter().any(|a| on(a.pos.x))
    };
    let center = |i: usize| {
        let b = world.bodies[i].bounds();
        (b.min.x + b.max.x) / 2.0
    };
    let home = (0..world.bodies.len())
        .filter(|&i| !archers(i))
        .min_by(|&i, &j| (center(i) - mid).abs().total_cmp(&(center(j) - mid).abs()));
    let Some(home) = home else {
        return;
    };
    let wind = breeze(world);
    let foot = vec2(center(home), world.bodies[home].bounds().max.y) + sinking.body(home);
    let soft = pen.ink(SOFT);
    soft.limb(&[foot, foot + vec2(0.0, 0.7)], 0.13, WICKER);
    let sway = vec2(0.6 * (t * 0.9).sin(), 0.5 * (t * 1.3).sin());
    let at = foot + vec2(wind * 6.5, 4.4 + wind.abs() * 2.5) + sway;
    let post = foot + vec2(0.0, 0.7);
    let bend = vec2(
        post.x + (at.x - post.x) * 0.7,
        post.y + (at.y - post.y) * 0.3,
    );
    let string: Vec<Vec2> = (0..=14)
        .map(|i| i as f32 / 14.0)
        .map(|k| post.lerp(bend, k).lerp(bend.lerp(at, k), k))
        .collect();
    pen.stroke(&string, pen.px.max(0.03), SOFT);
    let side = if wind < 0.0 { -1.0 } else { 1.0 };
    let tail: Vec<Vec2> = (0..9)
        .map(|i| i as f32)
        .map(|i| {
            let wave = 0.06 * i * (t * 6.0 - i * 0.9).sin();
            let down = 1.0 + 0.22 * i * (1.0 - 0.6 * wind.abs());
            at + vec2(0.36 * wind * i, wave - down)
        })
        .collect();
    soft.stroke(&tail, 0.12_f32.max(pen.px), CLOTH[1]);
    let turn = Vec2::from_angle(-side * 0.3 + 0.12 * (t * 1.7).sin());
    let p = |x: f32, y: f32| at + turn.rotate(vec2(x, y));
    let cloth = [p(0.0, 1.3), p(0.85, 0.25), p(0.0, -1.2), p(-0.85, 0.25)];
    soft.shape(&cloth, mix(CLOTH[0], CREAM, 0.15), 0.1);
    for (a, b) in [(0, 2), (1, 3)] {
        let (a, b) = (cloth[a], cloth[b]);
        draw_line(a.x, a.y, b.x, b.y, pen.line * 0.8, SOFT);
    }
}

/// La baleine : elle monte, souffle, puis replonge.
fn breach(pen: Pen, whale: Whale, level: f32, t: f32) {
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let age = whale.age;
    let dive = ease((age - 4.2) / 2.2);
    let up = ease(age / 1.3) * (1.0 - dive);
    if up < 0.01 {
        return;
    }
    let side = whale.side;
    let at = vec2(whale.x + side * age * 0.5, level - 7.0 + up * 8.6);
    let turn = Vec2::from_angle(0.25 - 0.27 * up - 0.3 * dive);
    const SIZE: f32 = 1.15;
    let p = |x: f32, y: f32| {
        let q = turn.rotate(vec2(x, y)) * SIZE;
        at + vec2(q.x * side, q.y)
    };
    let all = |points: &[(f32, f32)]| -> Vec<Vec2> {
        let points: Vec<Vec2> = points.iter().map(|&(x, y)| p(x, y)).collect();
        points
    };
    let wag = 0.5 + 0.35 * (t * 1.4).sin();
    // Le souffle : une gerbe de gouttes, au-dessus de la tête.
    let blow = age - 1.0;
    if (0.0..2.8).contains(&blow) {
        let strong = ease(blow * 3.0) * ease((2.8 - blow) * 2.0);
        let drops: Vec<(Vec2, f32)> = (0..16)
            .map(|i| {
                let k = (blow * 0.8 + i as f32 / 16.0).fract();
                let fan = (hash(i, 152) - 0.5) * 6.0;
                let y = 2.8 + 11.0 * k - 8.0 * k * k;
                (p(1.4 + fan * k, y), 0.4 * strong * (1.0 - 0.7 * k))
            })
            .filter(|d| d.1 > 0.02)
            .collect();
        pen.ink(SOFT).thin(0.8).blob_with(&drops, WHITE, WHITE, 0.0);
    }
    let tail = all(&[
        (-4.4, 1.1),
        (-5.6, 1.4 + 0.5 * wag),
        (-6.3, 2.3 + wag),
        (-7.4, 2.95 + wag),
        (-8.0, 2.6 + wag),
        (-7.3, 2.05 + 0.9 * wag),
        (-6.6, 1.7 + 0.8 * wag),
        (-6.8, 1.0 + wag),
        (-6.3, 0.7 + 0.4 * wag),
        (-4.4, -0.7),
    ]);
    pen.shape(&tail, WHALE, 0.0);
    // Le dos rond, le ventre plus plat.
    let body: Vec<Vec2> = (0..40)
        .map(|i| i as f32 / 40.0 * TAU)
        .map(|a| {
            let (c, s) = (a.cos(), a.sin());
            let blunt = c.signum() * c.abs().powf(0.8);
            p(
                -0.3 + 4.9 * blunt,
                0.6 + if s > 0.0 { 2.5 } else { 2.4 } * s,
            )
        })
        .collect();
    pen.shape(&body, WHALE, 0.0);
    let belly = all(&[
        (4.5, 0.4),
        (3.0, 0.2),
        (1.4, -0.4),
        (0.2, -1.2),
        (-0.5, -1.75),
        (1.6, -1.65),
        (3.2, -1.05),
        (4.2, -0.3),
    ]);
    pen.fill(&belly, rgb(0xeef4f3));
    pen.stroke(&belly[..4], pen.line * 1.4, pen.ink);
    pen.dot(p(2.3, 1.15), 0.16 * SIZE, pen.ink);
    let fin = all(&[
        (0.3, -0.3),
        (-0.6, -1.5 + 0.3 * wag),
        (-1.9, -2.2 + 0.5 * wag),
        (-1.7, -1.1),
        (-0.9, -0.2),
    ]);
    pen.shape(&fin, WHALE_DARK, 0.0);
}
