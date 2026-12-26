//! Le décor de la carte Cube, en « Carnet rond » : l'intérieur d'un coffre à
//! jouets. Papier peint, dessins des autres cartes au mur, parquet, et des
//! murs en coussins qui s'écrasent quand une flèche y rebondit.
//!
//! Les jouets du fond sont pâles et sans contour : les flèches passent
//! devant. Les boules et les cubes cernés, eux, sont solides et bougent : ils
//! viennent de la simulation (`World::toys`), comme les souris mécaniques
//! (voir `animals`). Le reste est cosmétique.

use crate::hills::hash;
use crate::style::{mix, rgb, round_rect, Pen};
use crate::view::View;
use ballistic_core::{Event, MapKind, ObstacleLook, Toy, ToyKind, World, CUBE_WALL};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Contour de ce qui est solide.
pub const LINE: Color = rgb(0x553a3a);
/// Trace des flèches.
pub const TRAIL: Color = rgb(0xb0907c);
/// Papier peint, puis ses rayures et ses points.
pub const PAPER: Color = rgb(0xf9e6c9);
const STRIPE: Color = rgb(0xf6dcb9);
const SPOT: Color = rgb(0xeec79c);
/// Le bois du coffre : bords, puis autour.
const CHEST: Color = rgb(0xa56c50);
const AROUND: Color = rgb(0x8a5a4a);
const PLANK: Color = rgb(0x7f5243);
const FLOOR: Color = rgb(0xdda574);
const FLOOR_SHADE: Color = rgb(0xc58b5b);
/// Tissu des coussins, puis ses plis.
pub const FABRIC: [Color; 3] = [rgb(0x8cc0b0), rgb(0xf0c36c), rgb(0xec9a80)];
const FOLDS: [Color; 3] = [rgb(0x6fa595), rgb(0xd9a955), rgb(0xd17f68)];
const CREAM: Color = rgb(0xfff3cf);

/// Longueur d'un coussin (m), à peu près : ils remplissent tout le mur.
const PAD: f32 = 4.6;
/// Épaisseur du parquet et du bois du coffre (m).
const BOARDS: f32 = 1.8;
const FRAME: f32 = 1.4;
/// Durée d'une étoile laissée par un rebond (s).
const MARK_TIME: f32 = 3.0;
/// Une flèche qui passe plus près que ça pousse le mobile (m).
const NEAR_MOBILE: f32 = 5.0;

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Cube
}

/// L'intérieur du coffre : ses coins en bas à gauche et en haut à droite, là
/// où rebondissent les flèches.
fn inside(world: &World) -> Option<(Vec2, Vec2)> {
    let top = (world.obstacles.iter())
        .filter(|o| o.look == ObstacleLook::CubeWall)
        .max_by(|a, b| a.aabb.max.y.total_cmp(&b.aabb.max.y))?;
    let lo = vec2(top.aabb.min.x + CUBE_WALL, world.terrain.height_at(0.0));
    Some((lo, vec2(top.aabb.max.x - CUBE_WALL, top.aabb.min.y)))
}

/// Un mur de coussins : où il commence, vers où il va, sa longueur et le côté
/// de la pièce.
struct Wall {
    from: Vec2,
    along: Vec2,
    long: f32,
    inward: Vec2,
}

impl Wall {
    fn count(&self) -> usize {
        (self.long / PAD).round().max(1.0) as usize
    }
}

fn walls((lo, hi): (Vec2, Vec2)) -> [Wall; 3] {
    let (w, h) = (hi.x - lo.x, hi.y - lo.y);
    let wall = |from, along, long, inward| Wall {
        from,
        along,
        long,
        inward,
    };
    [
        wall(lo, Vec2::Y, h, Vec2::X),
        wall(vec2(hi.x, lo.y), Vec2::Y, h, -Vec2::X),
        wall(vec2(lo.x, hi.y), Vec2::X, w, -Vec2::Y),
    ]
}

/// Place des mobiles, au plafond.
fn mobiles((lo, hi): (Vec2, Vec2)) -> [Vec2; 2] {
    [0.375, 0.645].map(|u| vec2(lo.x + (hi.x - lo.x) * u, hi.y))
}

/// Ce qui bouge dans le coffre sans changer la partie.
#[derive(Clone, Default)]
pub struct Toys {
    /// Chaque coussin de chaque mur : à quel point il est écrasé, et à quelle
    /// vitesse.
    pads: [Vec<(f32, f32)>; 3],
    /// Rebonds récents : où, et depuis combien de temps (s).
    marks: Vec<(Vec2, f32)>,
    /// Balancement des mobiles : angle et vitesse.
    swings: [(f32, f32); 2],
}

impl Toys {
    pub fn add(&mut self, event: &Event, world: &World) {
        if !is_here(world) {
            return;
        }
        let Some(room) = inside(world) else {
            return;
        };
        let (at, reach, push) = match *event {
            Event::Bounce { at, .. } | Event::HitObstacle { at, .. } => (at, 0.4, 9.0),
            Event::Explosion { at, .. } => (at, 7.0, 12.0),
            _ => return,
        };
        let at = vec2(at.x, at.y);
        let blast = matches!(event, Event::Explosion { .. });
        for (pads, wall) in self.pads.iter_mut().zip(walls(room)) {
            let count = wall.count();
            pads.resize(count, (0.0, 0.0));
            let from = at - wall.from;
            let away = from.dot(wall.inward).abs();
            if away > reach {
                continue;
            }
            let hit = from.dot(wall.along) / wall.long * count as f32;
            for (i, pad) in pads.iter_mut().enumerate() {
                let far = (i as f32 + 0.5 - hit).abs() - 0.5;
                if far <= 0.0 || (blast && far < 1.0) {
                    pad.1 += push * (1.0 - away / reach * 0.7);
                }
            }
            if !blast {
                self.marks.push((at, 0.0));
            }
        }
        for (swing, m) in self.swings.iter_mut().zip(mobiles(room)) {
            if blast && m.distance(at) < 25.0 {
                swing.1 += if at.x < m.x { 1.2 } else { -1.2 };
            }
        }
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        if !is_here(world) {
            return;
        }
        let dt = dt.min(0.03);
        for (squash, speed) in self.pads.iter_mut().flatten() {
            *speed -= (*squash * 150.0 + *speed * 7.0) * dt;
            *squash += *speed * dt;
        }
        for mark in &mut self.marks {
            mark.1 += dt;
        }
        self.marks.retain(|m| m.1 < MARK_TIME);
        let Some(room) = inside(world) else {
            return;
        };
        for (swing, m) in self.swings.iter_mut().zip(mobiles(room)) {
            for a in world.arrows.iter().filter(|a| a.is_moving()) {
                if m.distance(vec2(a.pos.x, a.pos.y + 4.0)) < NEAR_MOBILE {
                    swing.1 += a.vel.x.signum() * dt * 5.0;
                }
            }
            swing.1 -= (swing.0 * 2.4 + swing.1 * 0.25) * dt;
            swing.0 += swing.1 * dt;
        }
    }
}

/// Une couleur de jouet du fond : fondue dans le papier peint.
fn pale(color: Color) -> Color {
    mix(PAPER, color, 0.42)
}

fn rect(lo: Vec2, hi: Vec2, color: Color) {
    draw_rectangle(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y, color);
}

/// Un repère posé en `at`, tourné de `turn`, à l'échelle `k`.
#[derive(Clone, Copy)]
struct Place {
    at: Vec2,
    turn: Vec2,
    k: f32,
}

impl Place {
    fn new(at: Vec2, turn: f32, k: f32) -> Self {
        Self {
            at,
            turn: Vec2::from_angle(turn),
            k,
        }
    }

    fn p(&self, x: f32, y: f32) -> Vec2 {
        self.at + self.turn.rotate(vec2(x, y)) * self.k
    }

    fn all(&self, points: &[(f32, f32)]) -> Vec<Vec2> {
        points.iter().map(|&(x, y)| self.p(x, y)).collect()
    }

    fn rect(&self, lo: (f32, f32), hi: (f32, f32), r: f32) -> Vec<Vec2> {
        let points = round_rect(vec2(lo.0, lo.1), vec2(hi.0, hi.1), r);
        points.iter().map(|p| self.p(p.x, p.y)).collect()
    }

    /// Une étoile à quatre branches.
    fn star(&self, c: (f32, f32), r: f32) -> Vec<Vec2> {
        let tip = |i: usize| {
            let a = i as f32 * PI / 4.0;
            let r = if i.is_multiple_of(2) { r } else { r * 0.36 };
            self.p(c.0 + a.cos() * r, c.1 + a.sin() * r)
        };
        (0..8).map(tip).collect()
    }
}

/// Le fond du coffre. À dessiner avant tout le reste, avec la caméra du monde.
pub fn room(world: &World, toys: &Toys, view: View) {
    if !is_here(world) {
        return;
    }
    let Some(room) = inside(world) else {
        return;
    };
    let (lo, hi) = room;
    let pen = Pen::world(view.px()).ink(LINE);
    let t = get_time() as f32;
    let (c, w) = (view.center, view.width);
    // Le bois autour, en larges planches.
    rect(c - Vec2::splat(w), c + Vec2::splat(w), AROUND);
    let mut y = ((c.y - w) / 5.0).floor() * 5.0;
    while y < c.y + w {
        rect(vec2(c.x - w, y), vec2(c.x + w, y + 0.18), PLANK);
        y += 5.0;
    }
    let edge = Vec2::splat(CUBE_WALL + FRAME);
    let frame = round_rect(lo - edge - vec2(0.0, BOARDS - CUBE_WALL), hi + edge, 0.8);
    pen.thin(1.4).shape(&frame, CHEST, 0.0);

    let back = Vec2::splat(0.6);
    rect(lo - back, hi + back, PAPER);
    let (x0, x1) = view.span();
    for i in 0..((hi.x - lo.x) / 5.0).ceil() as i32 {
        let x = lo.x + i as f32 * 5.0;
        rect(vec2(x, lo.y), vec2((x + 2.5).min(hi.x), hi.y), STRIPE);
    }
    for i in 0..((hi.x - lo.x) / 2.5) as i32 {
        let x = lo.x + 1.25 + i as f32 * 2.5;
        if x < x0 || x > x1 {
            continue;
        }
        let mut y = lo.y + 2.0 + (i % 2) as f32 * 1.35;
        while y < hi.y {
            pen.dot(vec2(x, y), 0.13, SPOT);
            y += 2.7;
        }
    }
    drawings(room, pen);
    toys_behind(world, room, pen, t);
    for (i, m) in mobiles(room).into_iter().enumerate() {
        mobile(m, toys.swings[i].0, pen, t + i as f32 * 2.0);
    }
    for &(at, age) in &toys.marks {
        let size = 0.7 * (age * 7.0).min(1.0) * ((MARK_TIME - age) * 2.0).min(1.0);
        pen.thin(0.7)
            .shape(&Place::new(at, 0.0, 1.0).star((0.0, 0.0), size), CREAM, 0.0);
    }
}

/// Les dessins des autres cartes, punaisés au mur.
fn drawings((lo, hi): (Vec2, Vec2), pen: Pen) {
    let ink = mix(PAPER, LINE, 0.35);
    let wide = hi.x - lo.x;
    for (n, (u, y, turn)) in [
        (0.13, 12.0, 0.06),
        (0.25, 13.6, -0.05),
        (0.5, 12.4, 0.03),
        (0.79, 13.2, -0.04),
        (0.9, 11.6, 0.05),
    ]
    .into_iter()
    .enumerate()
    {
        let at = Place::new(vec2(lo.x + wide * u, lo.y + y), turn, 1.5);
        let pen = pen.ink(ink).thin(0.8);
        pen.shape(
            &at.rect((-2.5, -1.8), (2.5, 1.8), 0.12),
            rgb(0xfffaf0),
            0.12,
        );
        let sheet = |color| pen.fill(&at.rect((-2.2, -1.5), (2.2, 1.5), 0.05), color);
        let dot = |x: f32, y: f32, r: f32, c| pen.dot(at.p(x, y), r * at.k, c);
        // Un sol ondulé, qui ne dépasse pas de la feuille.
        let land = |base: f32, amp: f32, phase: f32, color| {
            let y = |x: f32| base + amp * (x * 1.3 + phase).sin();
            for i in 0..12 {
                let (a, b) = (
                    -2.2 + i as f32 * 4.4 / 12.0,
                    -2.2 + (i + 1) as f32 * 4.4 / 12.0,
                );
                pen.fill(
                    &at.all(&[(a, -1.5), (b, -1.5), (b, y(b)), (a, y(a))]),
                    color,
                );
            }
        };
        match n {
            0 => {
                sheet(rgb(0xd5e8e2));
                dot(1.2, 0.7, 0.4, rgb(0xfff0c0));
                land(-0.6, 0.3, 0.4, rgb(0xb2c088));
                pen.stroke(&at.all(&[(-0.9, -0.5), (-0.9, 0.1)]), 0.18, rgb(0x9a7a5f));
                for (x, y, r) in [(-1.15, 0.3, 0.32), (-0.65, 0.35, 0.34), (-0.9, 0.6, 0.3)] {
                    dot(x, y, r, rgb(0x94b46c));
                }
            }
            1 => {
                sheet(rgb(0xdfe4f0));
                pen.fill(
                    &at.all(&[(-2.1, -1.5), (-0.2, 1.1), (2.1, -1.5)]),
                    rgb(0xa7b2c8),
                );
                let snow = [(-0.95, 0.07), (-0.2, 1.1), (0.55, 0.07), (0.2, 0.25)];
                pen.fill(&at.all(&snow), WHITE);
            }
            2 => {
                sheet(rgb(0x567891));
                land(-1.0, 0.15, 0.0, rgb(0x7a6a8e));
                for x in [-1.5, -0.5, 0.9] {
                    let spike = [(x - 0.35, 1.5), (x + 0.35, 1.5), (x, 0.5)];
                    pen.fill(&at.all(&spike), rgb(0x7a6a8e));
                }
                for (x, c) in [(-1.2, 0x9beae0), (1.3, 0xf6b3cf)] {
                    let gem = [(x - 0.2, -1.0), (x + 0.2, -1.0), (x + 0.15, -0.3), (x, 0.0)];
                    pen.fill(&at.all(&gem), rgb(c));
                }
            }
            3 => {
                sheet(rgb(0x525a96));
                dot(-0.8, -0.2, 0.75, rgb(0xb2cc86));
                dot(1.2, 0.6, 0.45, rgb(0xf2c88f));
                for (x, y) in [(-1.7, 1.0), (0.1, 1.1), (1.9, -0.6), (0.5, -0.9)] {
                    pen.fill(&at.star((x, y), 0.2), rgb(0xfdf0c0));
                }
            }
            _ => {
                sheet(rgb(0xb9e0dc));
                for (x, y) in [(-1.0, -0.2), (1.0, 0.5)] {
                    let isle = [(x - 0.8, y), (x + 0.8, y), (x + 0.1, y - 0.8)];
                    pen.fill(&at.all(&isle), rgb(0xcda886));
                    dot(x, y + 0.35, 0.36, rgb(0xf6bccb));
                }
                for x in [-1.6, -0.8, 0.1, 0.9, 1.6] {
                    dot(x, -1.2, 0.3, WHITE);
                }
            }
        }
        pen.dot(at.p(0.0, 1.8), 0.24, FABRIC[2]);
    }
}

/// Toupies et diables, au fond de la pièce : ni boule ni cube, pour ne pas les
/// confondre avec ceux qui arrêtent les flèches.
fn toys_behind(world: &World, (lo, hi): (Vec2, Vec2), pen: Pen, t: f32) {
    let salt = world.seed as i32 % 1000;
    let wide = hi.x - lo.x;
    const PLACES: i32 = 5;
    let first = (hash(salt, 131) * 4.0) as i32;
    for i in 0..PLACES {
        let u = (i as f32 + 0.3 + 0.4 * hash(salt + i, 132)) / PLACES as f32;
        let at = Place::new(vec2(lo.x + wide * u, lo.y), 0.0, 1.6);
        if (first + i) % 2 == 0 {
            spinning_top(at, pen, t + i as f32);
        } else {
            gift(at, pen);
        }
    }
}

fn spinning_top(at: Place, pen: Pen, t: f32) {
    let at = Place::new(at.at, (t * 3.0).sin() * 0.09, at.k);
    let foot = [(-0.14, 0.5), (0.0, 0.0), (0.14, 0.5)];
    pen.fill(&at.all(&foot), pale(FABRIC[1]));
    pen.stroke(
        &at.all(&[(0.0, 1.7), (0.0, 2.25)]),
        0.13 * at.k,
        pale(CHEST),
    );
    let belly: Vec<Vec2> = (0..24)
        .map(|i| i as f32 / 24.0 * TAU)
        .map(|a| at.p(a.cos(), 1.05 + 0.7 * a.sin()))
        .collect();
    pen.fill(&belly, pale(FABRIC[0]));
    // Des carrés clairs qui défilent.
    for i in 0..4 {
        let u = (t * 1.6 + i as f32 * 0.5).rem_euclid(2.0) - 1.0;
        let half = 0.14 * (1.0 - u * u).max(0.0).sqrt();
        let x = u * 0.92;
        pen.fill(
            &at.all(&[
                (x - half, 1.0),
                (x + half, 1.0),
                (x + half, 1.3),
                (x - half, 1.3),
            ]),
            mix(PAPER, WHITE, 0.6),
        );
    }
}

/// La boîte du diable, bien fermée.
fn gift(at: Place, pen: Pen) {
    pen.fill(&at.rect((-1.0, 0.0), (1.0, 1.9), 0.15), pale(FABRIC[2]));
    pen.fill(&at.rect((-1.1, 1.75), (1.1, 2.05), 0.1), pale(FABRIC[1]));
    pen.fill(&at.star((0.0, 0.95), 0.6), mix(PAPER, WHITE, 0.6));
}

/// Les boules et les cubes qui bougent, tels que les touchent les flèches.
pub fn solid(toys: &[Toy], px: f32) {
    let pen = Pen::world(px).ink(LINE);
    for (i, toy) in toys.iter().enumerate() {
        let at = Place::new(vec2(toy.pos.x, toy.pos.y), toy.angle, toy.half);
        match toy.kind {
            ToyKind::Ball => ball(at, pen),
            ToyKind::Block => block(at, i, pen),
        }
    }
}

/// Un ballon de plage : six quartiers, un sur deux coloré.
fn ball(at: Place, pen: Pen) {
    pen.blob(&[(at.at, at.k)], CREAM, 0.0);
    for (i, color) in FABRIC.into_iter().enumerate() {
        let start = i as f32 * TAU / 3.0;
        let mut slice = vec![at.at];
        slice.extend((0..=12).map(|n| {
            let a = start + n as f32 / 12.0 * TAU / 6.0;
            at.p(a.cos(), a.sin())
        }));
        pen.fill(&slice, color);
    }
    pen.thin(0.7).blob(&[(at.at, 0.2 * at.k)], CREAM, 0.0);
    // Le reflet ne tourne pas avec elle.
    pen.dot(at.at + vec2(-0.45, 0.5) * at.k, 0.12 * at.k, WHITE);
}

/// Un cube en bois, avec son dessin sur la face.
fn block(at: Place, i: usize, pen: Pen) {
    let color = FABRIC[i % 3];
    pen.shape(&at.rect((-1.0, -1.0), (1.0, 1.0), 0.14), color, 0.12);
    pen.fill(&at.rect((-0.7, -0.7), (0.7, 0.7), 0.12), CREAM);
    match i % 3 {
        0 => pen.fill(&at.star((0.0, 0.0), 0.6), color),
        1 => pen.dot(at.at, 0.4 * at.k, color),
        _ => {
            let peak = [(-0.45, -0.35), (0.45, -0.35), (0.0, 0.45)];
            pen.fill(&at.all(&peak), color);
        }
    }
}

/// Un mobile pendu au plafond, qui se balance de l'angle `swing`.
fn mobile(hook: Vec2, swing: f32, pen: Pen, t: f32) {
    let string = mix(PAPER, LINE, 0.35);
    let thin = 0.05_f32.max(pen.px * 0.8);
    let sway = swing + 0.04 * (t * 0.7).sin();
    let top = Place::new(hook, sway * 0.3, 1.3);
    let line = |a: Vec2, b: Vec2, w: f32| draw_line(a.x, a.y, b.x, b.y, w, string);
    line(top.p(0.0, 0.0), top.p(0.0, -2.4), thin);
    pen.stroke(&top.all(&[(-3.6, -2.4), (3.6, -2.4)]), 0.17, pale(CHEST));
    for (i, (x, long)) in [(-3.5, 2.0), (-1.2, 3.1), (1.2, 2.3), (3.5, 3.0)]
        .into_iter()
        .enumerate()
    {
        let at = Place::new(
            top.p(x, -2.4),
            sway * 0.6 + 0.05 * (t * 1.1 + x).sin(),
            top.k,
        );
        line(at.p(0.0, 0.0), at.p(0.0, -long), thin);
        let mid = (0.0, -long - 0.55);
        match i {
            0 => pen.fill(&at.star(mid, 0.9), pale(FABRIC[1])),
            1 => pen.dot(at.p(mid.0, mid.1), 0.6 * at.k, pale(FABRIC[0])),
            2 => {
                pen.dot(at.p(mid.0, mid.1), 0.7 * at.k, mix(PAPER, WHITE, 0.7));
                pen.dot(at.p(mid.0 + 0.32, mid.1 + 0.14), 0.52 * at.k, PAPER);
            }
            _ => pen.fill(&at.star(mid, 0.9), pale(FABRIC[2])),
        }
    }
}

/// Le parquet et les coussins, devant le reste du décor.
pub fn front(world: &World, toys: &Toys, view: View) {
    let Some(room) = inside(world) else {
        return;
    };
    let (lo, hi) = room;
    let pen = Pen::world(view.px()).ink(LINE);
    // Le bois se voit aux deux coins du plafond.
    let corner = Vec2::splat(CUBE_WALL);
    rect(
        vec2(lo.x, hi.y) - corner * Vec2::X,
        vec2(lo.x, hi.y) + corner * Vec2::Y,
        CHEST,
    );
    rect(hi, hi + corner, CHEST);
    for (wall, squash) in walls(room).iter().zip(&toys.pads) {
        let count = wall.count();
        let long = wall.long / count as f32;
        for i in 0..count {
            let q = squash.get(i).map_or(0.0, |p| p.0 * 1.6).clamp(-0.4, 0.9);
            pad(wall, i, long, q, pen);
        }
    }
    let ends = vec2(CUBE_WALL, 0.0);
    let boards = round_rect(lo - ends - vec2(0.0, BOARDS), vec2(hi.x, lo.y) + ends, 0.1);
    pen.thin(1.3).shape(&boards, FLOOR, 0.0);
    let low = lo - ends - vec2(0.0, BOARDS);
    rect(low, vec2(hi.x + ends.x, low.y + 0.4), FLOOR_SHADE);
    let joint = 0.1_f32.max(pen.px);
    let mut x = lo.x + 2.4;
    while x < hi.x {
        draw_line(x, lo.y - 0.12, x, lo.y - BOARDS + 0.4, joint, FLOOR_SHADE);
        x += 3.6;
    }
}

/// Le coussin `i` d'un mur, écrasé de `q` (m).
fn pad(wall: &Wall, i: usize, long: f32, q: f32, pen: Pen) {
    let start = wall.from + wall.along * (i as f32 * long);
    // `u` le long du mur, `d` vers la pièce : 0 est là où l'on rebondit.
    let at = |u: f32, d: f32| start + wall.along * u + wall.inward * d;
    let color = i % 3;
    // Le devant est presque plat, arrondi aux deux bouts.
    let bulge = |k: f32| -(2.0 * k - 1.0).abs().powi(6) * 0.7 - q * (PI * k).sin().max(0.0);
    let mut points: Vec<Vec2> = (0..=16)
        .map(|n| n as f32 / 16.0)
        .map(|k| at(0.04 + k * (long - 0.08), bulge(k)))
        .collect();
    points.push(at(long - 0.04, -CUBE_WALL));
    points.push(at(0.04, -CUBE_WALL));
    pen.shape(&points, FABRIC[color], 0.18);
    let mid = -0.85 - q * 0.5;
    for s in [-1.0, 1.0] {
        let fold = [
            at(long / 2.0 + s * 0.45, mid),
            at(long / 2.0 + s * 1.2, mid - 0.14),
        ];
        pen.stroke(&fold, 0.11_f32.max(pen.px), FOLDS[color]);
    }
    pen.thin(0.7)
        .blob(&[(at(long / 2.0, mid), 0.2)], CREAM, 0.0);
}
