//! La petite maison de Collines, en « Carnet rond » : murs clairs, porte,
//! fenêtre allumée, cheminée et toit de chaume. Le toit brûle morceau par
//! morceau ; il reste des murs noircis et une charpente.

use crate::effects::Effects;
use crate::fire;
use crate::hills::{self, hash};
use crate::render::breeze;
use crate::style::{self, mix, rgb, Pen};
use ballistic_core::World;
use macroquad::prelude::*;

const PLASTER: Color = rgb(0xf6ecd8);
const THATCH: Color = rgb(0xdba56e);
const DOOR: Color = rgb(0x8fb2b6);
const WINDOW: Color = rgb(0xffe3a0);
const SOOT: Color = rgb(0x3a3634);
/// Épaisseur du chaume (m).
const THICK: f32 = 0.36;
/// Morceaux du toit qui brûlent chacun leur tour.
const PIECES: usize = 14;
/// Temps que met le feu pour gagner tout le toit, puis que met un morceau à
/// disparaître (s). La simulation enlève le toit au bout de 3,5 s.
const SPREAD: f32 = 1.4;
const PIECE_TIME: f32 = 2.1;
/// Durée des flammes d'un morceau (s).
const FLAMES: f32 = 3.4;

/// La maison, dont les murs sont l'obstacle `k`.
struct House {
    lo: Vec2,
    hi: Vec2,
    /// Bord gauche du toit, faîte, bord droit.
    roof: [Vec2; 3],
    salt: i32,
}

impl House {
    fn new(world: &World, k: usize) -> Self {
        let b = world.obstacles[k].aabb;
        Self {
            lo: vec2(b.min.x, b.min.y),
            hi: vec2(b.max.x, b.max.y),
            roof: world.roof(k).map(|p| vec2(p.x, p.y)),
            salt: (b.min.x * 97.0) as i32,
        }
    }

    /// Point du toit, de 0 (bord gauche) à 1 (bord droit).
    fn on_roof(&self, u: f32) -> Vec2 {
        let [left, top, right] = self.roof;
        if u < 0.5 {
            left.lerp(top, u * 2.0)
        } else {
            top.lerp(right, u * 2.0 - 1.0)
        }
    }

    /// Âge du feu du morceau `i`, si celui du toit est `age`.
    fn piece_age(&self, i: usize, age: f32) -> f32 {
        let start = hash(self.salt, 61);
        let u = (i as f32 + 0.5) / PIECES as f32;
        age - (u - start).abs() * SPREAD
    }
}

/// Dessine la maison, à passer avant le sol, qui cache le bas des murs.
pub fn draw(world: &World, effects: &Effects, k: usize, pen: Pen) {
    let h = House::new(world, k);
    let age = effects.wood_age(world, k + 1).unwrap_or(-1.0);
    let burnt = (age / 3.5).clamp(0.0, 1.0);
    let c = |color: Color, soot: f32| hills::tint(world, mix(color, style::CHAR, burnt * soot));
    let [left, top, right] = h.roof;
    let x = top.x;

    // La cheminée, derrière le toit, et sa fumée tant que la maison va bien.
    let chimney = style::round_rect(
        vec2(x + 0.6, h.hi.y - 0.2),
        vec2(x + 1.05, top.y + 0.1),
        0.05,
    );
    if burnt == 0.0 {
        fire::smoke(world, pen, vec2(x + 0.82, top.y + 0.15), 0.8, h.salt);
    }
    pen.shape(&chimney, c(style::STONE, 0.7), 0.08);

    // La charpente, que le chaume cache.
    if burnt > 0.0 {
        let wood = c(style::WOOD, 1.0);
        for u in [0.25, 0.75] {
            let p = h.on_roof(u);
            pen.limb(&[p, vec2(p.x, h.hi.y - 0.1)], 0.1, wood);
        }
        pen.limb(&[top, vec2(x, h.hi.y - 0.1)], 0.1, wood);
        pen.limb(&[left, top, right], 0.13, wood);
    }

    // Le pignon disparaît avec le toit : les flèches y passent ensuite.
    let wall = c(PLASTER, 0.72);
    if burnt < 0.75 {
        let gable = [
            vec2(h.lo.x, h.hi.y - 0.1),
            vec2(x, top.y - 0.15),
            vec2(h.hi.x, h.hi.y - 0.1),
        ];
        pen.shape(&gable, wall, 0.0);
    }
    let corners = [h.lo, vec2(h.lo.x, h.hi.y), h.hi, vec2(h.hi.x, h.lo.y)];
    pen.shape(&corners, wall, 0.16);
    if burnt < 0.75 {
        // Pas de trait entre les murs et le pignon.
        let m = pen.line;
        let (w, y) = (h.hi.x - h.lo.x, h.hi.y - m);
        draw_rectangle(h.lo.x, y, w - 0.1, m * 2.0, wall);
    }

    let thin = pen.thin(0.75);
    // La porte et la fenêtre sont posées sur le sol du milieu.
    let floor = world.terrain.height_at(x);
    let (d0, d1) = (x + 0.25, x + 0.95);
    let mut door = vec![vec2(d1, h.lo.y), vec2(d1, floor + 0.9)];
    door.extend((1..8).map(|i| {
        let a = i as f32 / 8.0 * std::f32::consts::PI;
        vec2((d0 + d1) / 2.0, floor + 0.9) + Vec2::from_angle(a) * 0.35
    }));
    door.extend([vec2(d0, floor + 0.9), vec2(d0, h.lo.y)]);
    thin.shape(&door, c(DOOR, 1.0), 0.08);
    let glass = if burnt > 0.4 { SOOT } else { WINDOW };
    let window = style::round_rect(
        vec2(x - 1.05, floor + 0.72),
        vec2(x - 0.35, floor + 1.35),
        0.1,
    );
    thin.shape(&window, glass, 0.0);

    thatch(world, &h, age, pen);
}

/// Le chaume : contour de tous les morceaux d'abord, puis leur couleur, pour
/// qu'ils ne fassent qu'une forme.
fn thatch(world: &World, h: &House, age: f32, pen: Pen) {
    let pieces: Vec<(usize, f32)> = (0..PIECES)
        .map(|i| (i, (h.piece_age(i, age) / PIECE_TIME).clamp(0.0, 1.0)))
        .filter(|p| p.1 < 0.97)
        .collect();
    // Dessus et dessous du chaume en `u`.
    let edge = |u: f32, q: f32, grow: f32| {
        let p = h.on_roof(u);
        let thick = THICK * (1.0 - q);
        (
            p + vec2(0.0, 0.14 * (1.0 - q) + grow),
            p - vec2(0.0, thick + grow),
        )
    };
    let quad = |i: usize, q: f32, grow: f32, color: Color, low: f32| {
        // Le contour dépasse aux deux bouts du toit, et là où il manque un
        // morceau.
        let side = grow / (h.roof[2].x - h.roof[0].x);
        let (u0, u1) = (
            i as f32 / PIECES as f32 - side,
            (i + 1) as f32 / PIECES as f32 + side,
        );
        let ((a, b), (d, e)) = (edge(u0.max(0.0), q, grow), edge(u1.min(1.0), q, grow));
        let out = |p: Vec2, u: f32| p + vec2(if u < 0.0 { -grow } else { 0.0 }, 0.0);
        let far = |p: Vec2, u: f32| p + vec2(if u > 1.0 { grow } else { 0.0 }, 0.0);
        let (a, b, d, e) = (out(a, u0), out(b, u0), far(d, u1), far(e, u1));
        let (a, d) = (a.lerp(b, low), d.lerp(e, low));
        draw_triangle(a, b, e, color);
        draw_triangle(a, e, d, color);
    };
    for &(i, q) in &pieces {
        quad(i, q, pen.line, pen.ink, 0.0);
    }
    let color = |q: f32| hills::tint(world, mix(THATCH, style::CHAR, (q * 1.7).min(1.0)));
    for &(i, q) in &pieces {
        quad(i, q, 0.0, color(q), 0.0);
    }
    for &(i, q) in &pieces {
        quad(i, q, 0.0, style::shade(color(q)), 0.68);
    }
}

/// Les flammes de la maison, dont le toit brûle depuis `age` secondes.
pub fn blaze(world: &World, k: usize, age: f32, pen: Pen) {
    if !(0.0..12.0).contains(&age) {
        return;
    }
    let h = House::new(world, k);
    let lean = breeze(world) * 0.7;
    let left = ((12.0 - age) / 6.0).min(1.0) * (age * 2.0).min(1.0);
    for (n, u) in [0.3, 0.5, 0.72].into_iter().enumerate() {
        smoke_over(world, pen, h.on_roof(u), left, h.salt + n as i32);
    }
    for i in (0..PIECES).step_by(2).chain((1..PIECES).step_by(2)) {
        let k = h.piece_age(i, age) / FLAMES;
        let at = h.on_roof((i as f32 + 0.5) / PIECES as f32) - vec2(0.0, 0.15);
        let size = 1.0 + 0.7 * hash(h.salt + i as i32, 62);
        fire::flame(pen, at, size * fire::rise(k), lean, i as f32 * 1.3);
        if i % 4 == 0 && (0.05..0.9).contains(&k) {
            fire::embers(world, pen, at, 0.6, h.salt + i as i32);
        }
    }
    // Une flamme sort par la fenêtre.
    let k = (age - 1.2) / 4.0;
    let window = vec2(
        h.roof[1].x - 0.7,
        world.terrain.height_at(h.roof[1].x) + 0.8,
    );
    fire::flame(pen, window, 0.8 * fire::rise(k), lean, 3.0);
}

fn smoke_over(world: &World, pen: Pen, at: Vec2, strength: f32, salt: i32) {
    fire::smoke(world, pen, at + vec2(0.0, 0.5), strength * 1.6, salt);
}
