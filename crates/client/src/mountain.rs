//! Le décor de la carte Montagne, en « Carnet rond » : un col enneigé au
//! petit matin. Ciel, chaînes lointaines, téléphérique et refuge en
//! parallaxe, neige épaisse sur les sommets, brouillard que les flèches
//! ouvrent, flocons, petites avalanches.
//!
//! Tout est cosmétique : rien ici ne touche à la partie.

use crate::effects::Effects;
use crate::hills::hash;
use crate::render::breeze;
use crate::sky::{layer, middle, HORIZON};
use crate::style::{mix, rgb, Pen};
use crate::view::View;
use ballistic_core::{ArrowKind, ArrowState, Event, MapKind, World};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Contour du sol et de la neige.
pub const LINE: Color = rgb(0x47526d);
pub const ROCK: Color = rgb(0xa7b2c8);
const ROCK_SHADE: Color = rgb(0x8f9bb5);
const SNOW: Color = rgb(0xffffff);
const SNOW_SHADE: Color = rgb(0xd6e2f0);
const ICE: Color = rgb(0xa9def0);
const ICE_SHADE: Color = rgb(0x82c6dc);
/// Ciel, du haut vers l'horizon.
const SKY: [Color; 3] = [rgb(0xa9c3dc), rgb(0xd9dfec), rgb(0xfbe3da)];
const SUN: Color = rgb(0xfff3e2);
/// Contour adouci de ce qui est loin.
const FAR_INK: Color = rgb(0x93a3bd);
/// Un sommet dépasse d'au moins ça la hauteur moyenne du sol, et c'est le
/// plus haut point à cette distance (m).
const PEAK: f32 = 6.0;
const PEAK_REACH: f32 = 9.0;

const GRAVITY: f32 = 9.81;
/// Durée du voyage du téléphérique (s).
const CABLE_TIME: f32 = 70.0;
/// Neige projetée et boules de l'avalanche au plus.
const MAX_FLAKES: usize = 160;

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Mountain
}

/// Les sommets, de gauche à droite. Ils ne dépendent que du terrain : un
/// archer qui s'y téléporte ne les déplace pas.
fn peaks(world: &World) -> Vec<Vec2> {
    let points = &world.terrain.points;
    let highest = |i: usize| {
        let p = points[i];
        p.y > HORIZON + PEAK
            && points
                .iter()
                .enumerate()
                .all(|(j, q)| (q.x - p.x).abs() > PEAK_REACH || q.y < p.y || (q.y == p.y && j >= i))
    };
    (0..points.len())
        .filter(|&i| highest(i))
        .map(|i| vec2(points[i].x, points[i].y))
        .collect()
}

/// Bande verticale par verticale, entre deux courbes.
pub fn strip(x0: f32, x1: f32, step: f32, edges: impl Fn(f32) -> (f32, f32), color: Color) {
    let count = ((x1 - x0) / step).ceil().max(1.0) as usize;
    let at = |i: usize| x0 + (x1 - x0) * i as f32 / count as f32;
    let mut last = (at(0), edges(at(0)));
    for i in 1..=count {
        let next = (at(i), edges(at(i)));
        let ((xa, (ta, ba)), (xb, (tb, bb))) = (last, next);
        draw_triangle(vec2(xa, ta), vec2(xb, tb), vec2(xb, bb), color);
        draw_triangle(vec2(xa, ta), vec2(xb, bb), vec2(xa, ba), color);
        last = next;
    }
}

/// Le fond, derrière tout le reste. À dessiner avant le monde ; laisse la
/// caméra par défaut.
pub fn background(world: &World, effects: &Effects, view: View) {
    if !is_here(world) {
        return;
    }
    let t = get_time() as f32;
    let wind = breeze(world);
    let mid = middle(world);
    let (sw, sh) = (screen_width(), screen_height());
    set_default_camera();
    const BANDS: usize = 72;
    for i in 0..BANDS {
        let (y0, y1) = (i as f32 / BANDS as f32, (i + 1) as f32 / BANDS as f32);
        let color = if y0 < 0.5 {
            mix(SKY[0], SKY[1], y0 / 0.5)
        } else {
            mix(SKY[1], SKY[2], ((y0 - 0.5) / 0.4).min(1.0))
        };
        // Un pixel de plus, pour qu'aucun trait ne passe entre deux bandes.
        draw_rectangle(0.0, y0 * sh, sw, (y1 - y0) * sh + 1.0, color);
    }

    let v = layer(world, view, 0.15);
    set_camera(&v.camera());
    Pen::world(v.px()).dot(vec2(mid + 27.0, HORIZON + 27.0), 4.0, SUN);

    let cloud = rgb(0xfdfdff);
    (effects.sky).clouds(world, view, cloud, rgb(0xdde6f1), FAR_INK);

    range(
        world,
        layer(world, view, 0.3),
        Range {
            salt: 1,
            height: (15.0, 13.0),
            freq: 0.045,
            snow: 17.0,
            colors: [rgb(0xc3cfe2), rgb(0xeaf0f8)],
        },
    );
    cable_car(world, layer(world, view, 0.4), wind, t);
    let near = Range {
        salt: 2,
        height: (6.0, 10.0),
        freq: 0.066,
        snow: 9.5,
        colors: [rgb(0xaebdd6), rgb(0xdde7f3)],
    };
    let v = layer(world, view, 0.55);
    range(world, v, near);
    refuge(world, v, t);

    set_default_camera();
    snowfall(wind, t);
}

/// Une chaîne de montagnes à plat, blanche au-dessus de `snow`.
struct Range {
    salt: i32,
    /// Bas des cols et hauteur des sommets au-dessus (m).
    height: (f32, f32),
    freq: f32,
    snow: f32,
    colors: [Color; 2],
}

fn range(world: &World, v: View, r: Range) {
    set_camera(&v.camera());
    let phase = hash(world.seed as i32, 60 + r.salt as u32) * TAU;
    let mid = middle(world);
    let ridge = |x: f32| {
        let u = (x - mid) * r.freq;
        let big = (u + phase).sin().abs().powf(1.25);
        let small = (u * 2.3 + phase * 3.0).sin().abs();
        HORIZON + r.height.0 + r.height.1 * (big * 0.8 + small * 0.25) - 4.0
    };
    let (x0, x1) = v.span();
    let step = 0.6_f32.max(v.px() * 4.0);
    let (x0, x1) = ((x0 / step).floor() * step, (x1 / step).ceil() * step);
    let bottom = v.center.y - v.width;
    strip(x0, x1, step, |x| (ridge(x), bottom), r.colors[0]);
    // Le bas de la neige descend en dents, plus bas dans les creux.
    let line = |x: f32| {
        let teeth = 2.4 * (x * 0.62).sin().abs() + 1.2 * (x * 0.37 + phase).sin();
        HORIZON + r.snow + teeth
    };
    let cap = |x: f32| (ridge(x), line(x).min(ridge(x)));
    strip(x0, x1, step, cap, r.colors[1]);
}

/// Un câble tendu d'un bout à l'autre du ciel, et sa cabine que le vent
/// balance.
fn cable_car(world: &World, v: View, wind: f32, t: f32) {
    set_camera(&v.camera());
    let pen = Pen::world(v.px()).ink(FAR_INK);
    let mid = middle(world);
    const HALF: f32 = 58.0;
    let cable = |x: f32| {
        let u = (x - mid) / HALF;
        vec2(x, HORIZON + 30.0 + 3.0 * u + 6.0 * u * u)
    };
    let wire: Vec<Vec2> = (-40..=40)
        .map(|i| cable(mid + i as f32 * HALF / 20.0))
        .collect();
    pen.stroke(&wire, pen.line, FAR_INK);
    let k = (t / CABLE_TIME + hash(world.seed as i32, 63)).fract();
    // Aller, puis retour.
    let k = 1.0 - (2.0 * k - 1.0).abs();
    let hook = cable(mid + (2.0 * k - 1.0) * HALF);
    let swing = Vec2::from_angle(wind * (0.1 + 0.09 * (t * 1.5).sin()));
    let at = |x: f32, y: f32| hook + swing.rotate(vec2(x, y) * 1.7);
    pen.stroke(&[hook, at(0.0, -1.0)], pen.line * 1.6, FAR_INK);
    let part = |lo: Vec2, hi: Vec2, r: f32| -> Vec<Vec2> {
        let points = crate::style::round_rect(lo, hi, r);
        points.iter().map(|p| at(p.x, p.y)).collect()
    };
    let cabin = part(vec2(-1.0, -2.5), vec2(1.0, -0.95), 0.4);
    pen.shape(&cabin, rgb(0xdd9a8c), 0.25);
    for x in [-0.75, 0.13] {
        let glass = part(vec2(x, -1.8), vec2(x + 0.62, -1.25), 0.12);
        pen.fill(&glass, rgb(0xf6f1e6));
    }
}

/// Un refuge au loin, sa fenêtre allumée et sa cheminée qui fume.
fn refuge(world: &World, v: View, t: f32) {
    let pen = Pen::world(v.px()).ink(FAR_INK);
    let side = if hash(world.seed as i32, 64) < 0.5 {
        -1.0
    } else {
        1.0
    };
    let foot = vec2(
        middle(world) + side * (24.0 + 10.0 * hash(world.seed as i32, 65)),
        HORIZON + 3.2,
    );
    let at = |x: f32, y: f32| foot + vec2(x, y) * 1.05;
    // Une butte de neige le porte, devant la chaîne lointaine.
    let mound = |x: f32| {
        let u = ((x - foot.x) / 13.0).clamp(-1.0, 1.0);
        let top = foot.y + 0.3 - 5.0 * (1.0 - (u * PI / 2.0).cos());
        (top, foot.y - 9.0)
    };
    strip(foot.x - 13.0, foot.x + 13.0, 0.5, mound, rgb(0xe3ebf5));
    let wind = breeze(world);
    for n in 0..4 {
        let k = (t * 0.16 + n as f32 / 4.0).fract();
        let sway = 0.25 * (t * 1.1 + n as f32 * 2.0).sin();
        let p = at(0.65, 3.4) + vec2((wind * 2.2 + sway) * k, 3.4 * k);
        let r = 0.5 * (k * 5.0).min(1.0) * (1.0 - k).sqrt();
        pen.dot(p, r, rgb(0xf2f3f7));
    }
    let shape = |points: &[(f32, f32)], color, depth| {
        let points: Vec<Vec2> = points.iter().map(|p| at(p.0, p.1)).collect();
        pen.shape(&points, color, depth);
    };
    shape(
        &[(0.45, 2.0), (0.85, 2.0), (0.85, 3.3), (0.45, 3.3)],
        rgb(0xc5cbd6),
        0.1,
    );
    shape(
        &[(-1.5, 0.0), (1.5, 0.0), (1.5, 1.8), (0.0, 3.1), (-1.5, 1.8)],
        rgb(0xc7a78f),
        0.25,
    );
    shape(
        &[(0.3, 0.0), (1.0, 0.0), (1.0, 1.3), (0.3, 1.3)],
        rgb(0x9aa8c4),
        0.0,
    );
    let window = [(-0.95, 0.65), (-0.25, 0.65), (-0.25, 1.3), (-0.95, 1.3)];
    shape(&window, rgb(0xffdf94), 0.0);
    // Un pan de toit de chaque côté, bien épais.
    let roof = [at(-1.95, 1.65), at(0.0, 3.25), at(1.95, 1.65)];
    pen.limb(&roof, 0.6, SNOW);
}

/// Les flocons, derrière le premier plan (écran).
fn snowfall(wind: f32, t: f32) {
    let (sw, sh) = (screen_width(), screen_height());
    let unit = (sh / 720.0).max(0.6);
    let pen = Pen::screen(1.0);
    for i in 0..80 {
        let speed = 34.0 * (0.7 + 0.8 * hash(i, 66)) * unit;
        let span = sh + 12.0;
        let y = (hash(i, 67) * span + t * speed) % span - 6.0;
        let sway = 9.0 * unit * (t * 1.1 + i as f32).sin();
        let x = (hash(i, 68) * sw + t * wind * 45.0 * unit + sway).rem_euclid(sw);
        pen.dot(vec2(x, y), (1.2 + 1.7 * hash(i, 69)) * unit, SNOW);
    }
}

/// Le grand pan d'ombre sous chaque sommet, puis la neige, épaisse en haut
/// et plus fine en bas. À dessiner juste après le remplissage du sol, avant
/// son contour.
pub fn slopes(world: &World, view: View) {
    let ground = |x: f32| world.terrain.height_at(x);
    let (x0, x1) = view.span();
    let step = 0.35_f32.max(view.px() * 3.0);
    let summits = peaks(world);
    let bottom = view.center.y - view.width;
    for (n, &peak) in summits.iter().enumerate() {
        // Une arête qui serpente du sommet vers le bas. Tout ce qui est à sa
        // droite est à l'ombre, jusqu'au creux avant le sommet suivant.
        let wave = |k: f32| 0.14 * k.min(9.0) * (k * 0.62 + 0.6).sin();
        let ridge = |y: f32| {
            let k = peak.y - y;
            peak.x + (k * 0.12).min(3.0) + wave(k)
        };
        let split = peak.x + 4.5;
        let end = match summits.get(n + 1) {
            None => x1.max(split),
            Some(next) => (0..=60)
                .map(|i| split + (next.x - split) * i as f32 / 60.0)
                .min_by(|a, b| ground(*a).total_cmp(&ground(*b)))
                .unwrap_or(next.x),
        };
        strip(split, end, step, |x| (ground(x), bottom), ROCK_SHADE);
        let slope_x = |y: f32| {
            let mut x = peak.x;
            while x < split && ground(x) > y {
                x += 0.1;
            }
            x
        };
        // Près du sommet, des tranches d'un tiers de mètre, de haut en bas.
        let row = |i: usize| peak.y - i as f32 / 3.0;
        let rows = ((peak.y - bottom) * 3.0).max(0.0) as usize;
        for i in 0..rows {
            let (a, b) = (row(i), row(i + 1));
            let quad = |la: f32, ra: f32, lb: f32, rb: f32| {
                draw_triangle(vec2(la, a), vec2(ra, a), vec2(rb, b), ROCK_SHADE);
                draw_triangle(vec2(la, a), vec2(rb, b), vec2(lb, b), ROCK_SHADE);
            };
            let (la, lb) = (ridge(a), ridge(b));
            quad(la, slope_x(a).max(la), lb, slope_x(b).max(lb));
            // Le bord de l'ombre serpente aussi au creux suivant.
            let deep = ground(end) - 1.0;
            if n + 1 < summits.len() && a < deep {
                let edge = |y: f32| end + wave(deep - y).max(0.0);
                quad(end, edge(a), end, edge(b));
            }
        }
    }
    let top = summits.iter().map(|p| p.y).fold(HORIZON + PEAK, f32::max);
    let depth = |x: f32| {
        let k = ((ground(x) - HORIZON - 2.0) / (top - HORIZON - 2.0)).clamp(0.0, 1.0);
        let wave = 0.34 * (x * 1.35).sin() + 0.24 * (x * 2.9 + 1.0).sin();
        1.05 + 2.3 * k * k * (3.0 - 2.0 * k) + wave * (0.8 + 0.8 * k)
    };
    let line = Pen::world(view.px()).line * 1.2;
    let low = |x: f32| ground(x) - depth(x);
    strip(x0, x1, step, |x| (ground(x), low(x) - line), LINE);
    strip(x0, x1, step, |x| (ground(x), low(x)), SNOW_SHADE);
    strip(x0, x1, step, |x| (ground(x), low(x) + 0.42), SNOW);
    ice(world, view);
}

/// Les plaques de glace, à dessiner juste après la neige.
fn ice(world: &World, view: View) {
    let pen = Pen::world(view.px());
    let ground = |x: f32| world.terrain.height_at(x);
    for &(a, b) in &world.ice {
        let step = 0.2_f32.max(view.px() * 2.0);
        // Elle s'amincit à ses deux bouts.
        let depth = |x: f32| {
            let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
            1.25 * (k * (1.0 - k) * 4.0).max(0.0).sqrt() + 0.12
        };
        let line = pen.line * 1.6;
        let low = |x: f32| ground(x) - depth(x);
        strip(
            a - line,
            b + line,
            step,
            |x| (ground(x), low(x) - line),
            LINE,
        );
        strip(a, b, step, |x| (ground(x), low(x)), ICE_SHADE);
        strip(a, b, step, |x| (ground(x), low(x) + depth(x) * 0.35), ICE);
        // Trois reflets, le long de la pente.
        for (k, len) in [(0.22, 0.08), (0.45, 0.16), (0.74, 0.06)] {
            let xs = [k, k + len].map(|k| a + (b - a) * k);
            let shine = xs.map(|x| vec2(x, ground(x) - 0.42));
            pen.stroke(&shine, (0.12_f32).max(view.px() * 1.2), WHITE);
        }
    }
}

/// Neige soulevée, boule d'avalanche ou bouffée de brouillard.
struct Flake {
    at: Vec2,
    vel: Vec2,
    r: f32,
    age: f32,
    life: f32,
    /// Roule sur la pente au lieu de voler.
    rolls: bool,
}

/// Une boule du brouillard, écartée de sa place par les flèches.
#[derive(Default, Clone, Copy)]
struct Push {
    off: Vec2,
    vel: Vec2,
}

/// Bancs de brouillard autour d'un sommet : place et demi-largeur (m).
const BANKS: [(f32, f32, f32); 3] = [(-4.5, -2.6, 5.6), (5.2, -4.4, 6.4), (-0.8, -6.4, 5.4)];
/// Boules d'un banc : place et rayon, en parts de sa demi-largeur.
const PUFFS: [(f32, f32, f32); 5] = [
    (-0.72, 0.0, 0.30),
    (-0.30, 0.12, 0.43),
    (0.27, 0.10, 0.38),
    (0.70, -0.01, 0.29),
    (0.0, -0.05, 0.36),
];

/// Ce qui bouge avec les flèches : neige et brouillard.
#[derive(Default)]
pub struct Snow {
    flakes: Vec<Flake>,
    /// Une par boule : `PUFFS` pour chaque banc de chaque sommet.
    fog: Vec<Push>,
}

impl Snow {
    fn throw(&mut self, at: Vec2, count: i32, speed: f32) {
        for i in 0..count {
            let salt = i + (at.x * 53.0) as i32;
            let side = (hash(salt, 81) - 0.5) * 2.0;
            self.flakes.push(Flake {
                at: at + vec2(side * 0.2, 0.1),
                vel: vec2(side, 0.7 + 1.1 * hash(salt, 82)) * speed,
                r: 0.1 + 0.13 * hash(salt, 83),
                age: 0.0,
                life: 0.7 + 0.8 * hash(salt, 84),
                rolls: false,
            });
        }
    }

    /// Lance ce que montre un événement de la simulation.
    pub fn add(&mut self, event: &Event, world: &World) {
        if !is_here(world) {
            return;
        }
        match *event {
            Event::HitGround { arrow, at } => {
                // L'explosive a sa propre gerbe.
                if world.arrows[arrow].kind != ArrowKind::Explosive {
                    self.throw(vec2(at.x, at.y), 9, 1.9);
                }
            }
            Event::Slide { at, .. } => self.throw(vec2(at.x, at.y), 6, 1.4),
            Event::Bounce { at, .. } if at.y < world.terrain.height_at(at.x) + 0.3 => {
                self.throw(vec2(at.x, at.y), 6, 1.6);
            }
            Event::Explosion { at, .. } => {
                let near = at.y < world.terrain.height_at(at.x) + 2.5;
                if near {
                    self.throw(vec2(at.x, at.y), 22, 4.2);
                    self.avalanche(at.x);
                }
            }
            _ => {}
        }
        let extra = self.flakes.len().saturating_sub(MAX_FLAKES);
        self.flakes.drain(..extra);
    }

    /// Des boules de neige se détachent autour de `x` et roulent.
    fn avalanche(&mut self, x: f32) {
        for i in 0..40 {
            let salt = i + (x * 31.0) as i32;
            self.flakes.push(Flake {
                at: vec2(x + (hash(salt, 85) - 0.5) * 4.0, 0.0),
                vel: Vec2::ZERO,
                r: 0.22 + 0.34 * hash(salt, 86),
                // Elles partent l'une après l'autre.
                age: -0.03 * i as f32,
                life: 2.8 + 2.2 * hash(salt, 87),
                rolls: true,
            });
        }
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        if !is_here(world) {
            return;
        }
        let dt = dt.min(0.05);
        let ground = |x: f32| world.terrain.height_at(x);
        for f in &mut self.flakes {
            f.age += dt;
            if f.age < 0.0 {
                continue;
            }
            if f.rolls {
                let slope = ((ground(f.at.x + 0.3) - ground(f.at.x - 0.3)) / 0.6).atan();
                // Elles s'arrêtent sur le plat.
                let drag = if slope.abs() < 0.25 { 2.4 } else { 0.45 };
                f.vel.x += (-slope.sin() * 15.0 - f.vel.x * drag) * dt;
                f.at.x += f.vel.x * slope.cos() * dt;
                f.r += f.vel.x.abs() * dt * 0.012;
                f.at.y = ground(f.at.x);
            } else {
                f.vel.y -= GRAVITY * dt;
                f.at += f.vel * dt;
                if f.vel.y < 0.0 && f.at.y < ground(f.at.x) {
                    f.age = f.life;
                }
            }
        }
        // Une flèche qui glisse lève un peu de neige derrière elle.
        for a in world.arrows.iter().filter(|a| a.is_sliding()) {
            if self.flakes.len() < MAX_FLAKES {
                self.throw(vec2(a.pos.x, a.pos.y), 1, 1.3);
            }
        }
        self.flakes.retain(|f| f.age < f.life);

        let places: Vec<Vec2> = puffs(world).map(|p| p.0).collect();
        self.fog.resize(places.len(), Push::default());
        for (p, home) in self.fog.iter_mut().zip(places) {
            for a in &world.arrows {
                if !matches!(a.state, ArrowState::Flying | ArrowState::Falling) {
                    continue;
                }
                let d = home + p.off - vec2(a.pos.x, a.pos.y);
                let reach = 3.4;
                if d.length() < reach {
                    let speed = vec2(a.vel.x, a.vel.y) * 0.25;
                    p.vel += (d.normalize_or_zero() * 26.0 + speed) * dt;
                }
            }
            p.vel = (p.vel - (p.off * 1.1 + p.vel * 1.3) * dt).clamp_length_max(5.0);
            p.off += p.vel * dt;
        }
    }

    /// L'avalanche, la neige qui vole et le brouillard. À dessiner après le
    /// sol, avant les archers et les flèches, qui restent bien visibles.
    pub fn draw(&self, world: &World, view: View) {
        if !is_here(world) {
            return;
        }
        let pen = Pen::world(view.px()).ink(LINE);
        let fade = |f: &Flake| ((f.life - f.age) * 1.8).clamp(0.0, 1.0);
        let balls: Vec<(Vec2, f32)> = (self.flakes.iter())
            .filter(|f| f.rolls && f.age >= 0.0)
            .map(|f| {
                let bump = 0.4 * (f.vel.x.abs() * 0.12).min(1.0) * (f.age * 7.0).sin().abs();
                (f.at + vec2(0.0, f.r * 0.5 + bump), f.r * fade(f))
            })
            .collect();
        pen.blob(&balls, SNOW, 0.0);
        for f in self.flakes.iter().filter(|f| !f.rolls) {
            pen.dot(f.at, (f.r * fade(f)).max(view.px()), SNOW);
        }
        let t = get_time() as f32;
        let puffs: Vec<(Vec2, f32)> = puffs(world)
            .enumerate()
            .map(|(i, (at, r))| {
                let off = self.fog.get(i).map_or(Vec2::ZERO, |p| p.off);
                (
                    at + off,
                    r * (1.0 + 0.03 * (t * 0.7 + i as f32 * 1.7).sin()),
                )
            })
            .collect();
        for bank in puffs.chunks(PUFFS.len()) {
            fog_bank(bank, view);
        }
    }
}

/// Les boules de brouillard, chacune à sa place ; les bancs dérivent
/// lentement autour du sommet.
fn puffs(world: &World) -> impl Iterator<Item = (Vec2, f32)> {
    let t = get_time() as f32;
    let peaks = peaks(world);
    peaks.into_iter().enumerate().flat_map(move |(n, peak)| {
        BANKS
            .into_iter()
            .enumerate()
            .flat_map(move |(i, (x, y, w))| {
                let drift = 1.6 * (t * 0.11 + (n * 3 + i) as f32 * 2.1).sin();
                let at = peak + vec2(x + drift, y);
                PUFFS
                    .into_iter()
                    .map(move |(a, b, r)| (at + vec2(a, b) * w, r * w))
            })
    })
}

/// Un banc de brouillard, d'un seul tenant : les boules réunies, sans que
/// leurs recouvrements se voient. Il est presque transparent, et la page
/// claire qui se voit au travers du canevas l'éclaircit encore.
fn fog_bank(balls: &[(Vec2, f32)], view: View) {
    let color = Color::new(1.0, 1.0, 1.0, 0.14);
    let (left, right) = view.span();
    let x0 = balls.iter().map(|b| b.0.x - b.1).fold(f32::MAX, f32::min);
    let x1 = balls.iter().map(|b| b.0.x + b.1).fold(f32::MIN, f32::max);
    let (x0, x1) = (x0.max(left), x1.min(right));
    // Une colonne par pixel, pour un bord bien rond.
    let step = view.px();
    let count = ((x1 - x0) / step).ceil().max(0.0) as usize;
    let mut cuts: Vec<(f32, f32)> = Vec::new();
    for i in 0..count {
        let x = x0 + i as f32 * step;
        // Les hauteurs couvertes à cette abscisse, de bas en haut.
        cuts.clear();
        cuts.extend(balls.iter().filter_map(|&(c, r)| {
            let d = x + step / 2.0 - c.x;
            let h = (r * r - d * d).max(0.0).sqrt();
            (h > 0.0).then_some((c.y - h, c.y + h))
        }));
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut top = f32::MIN;
        for &(lo, hi) in &cuts {
            let lo = lo.max(top);
            if hi > lo {
                draw_rectangle(x, lo, step, hi - lo, color);
                top = hi;
            }
        }
    }
}
