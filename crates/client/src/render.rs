//! Dessin du monde, en formes simples. Unités : mètres.

use ballistic_core::{ArrowState, Config, Shot, Vec2 as V, World};
use macroquad::prelude::*;

pub const BACKGROUND: Color = Color::new(0.92, 0.92, 0.89, 1.0);
pub const INK: Color = Color::new(0.12, 0.12, 0.12, 1.0);
pub const QUIET: Color = Color::new(0.42, 0.42, 0.40, 1.0);
pub const ACCENT: Color = Color::new(0.80, 0.25, 0.15, 1.0);
const GROUND: Color = Color::new(0.62, 0.60, 0.52, 1.0);

/// Épaisseur des traits (m).
const LINE: f32 = 0.06;

fn v(p: V) -> Vec2 {
    vec2(p.x, p.y)
}

pub fn terrain(world: &World, cfg: &Config) {
    let bottom = cfg.kill_y;
    for (a, b) in world.terrain.segments() {
        let (a, b) = (v(a), v(b));
        draw_triangle(a, b, vec2(b.x, bottom), GROUND);
        draw_triangle(a, vec2(b.x, bottom), vec2(a.x, bottom), GROUND);
        draw_line(a.x, a.y, b.x, b.y, LINE * 2.0, INK);
    }
}

pub fn target(world: &World, debug: bool) {
    let t = world.target;
    let b = t.aabb();
    let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
    draw_rectangle(b.min.x, b.min.y, w, h, WHITE);
    draw_rectangle_lines(b.min.x, b.min.y, w, h, LINE, INK);
    let c = vec2(t.pos.x, t.pos.y + t.height * 0.65);
    draw_circle(c.x, c.y, t.half_width * 0.8, ACCENT);
    draw_circle(c.x, c.y, t.half_width * 0.4, WHITE);
    if debug {
        draw_rectangle_lines(b.min.x, b.min.y, w, h, LINE * 0.5, GREEN);
    }
}

pub fn arrows(world: &World, cfg: &Config) {
    for arrow in &world.arrows {
        if arrow.state == ArrowState::Gone {
            continue;
        }
        draw_arrow(v(arrow.tail(cfg)), v(arrow.pos));
    }
}

fn draw_arrow(tail: Vec2, tip: Vec2) {
    draw_line(tail.x, tail.y, tip.x, tip.y, LINE, INK);
    let dir = (tip - tail).normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    let base = tip - dir * 0.15;
    draw_triangle(tip, base + side * 0.06, base - side * 0.06, INK);
    // Empennage.
    let f = tail + dir * 0.12;
    draw_line(
        tail.x,
        tail.y,
        f.x + side.x * 0.08,
        f.y + side.y * 0.08,
        LINE * 0.6,
        ACCENT,
    );
    draw_line(
        tail.x,
        tail.y,
        f.x - side.x * 0.08,
        f.y - side.y * 0.08,
        LINE * 0.6,
        ACCENT,
    );
}

/// Stickman avec son arc. `shot` = réglage en cours, pour bander l'arc.
pub fn archer(world: &World, cfg: &Config, shot: Option<Shot>) {
    let feet = v(world.archer.pos);
    let h = cfg.archer_height;
    let hip = feet + vec2(0.0, h * 0.5);
    let neck = feet + vec2(0.0, h * 0.8);
    let head = feet + vec2(0.0, h * 0.9);

    // Jambes, corps, tête.
    draw_line(hip.x, hip.y, feet.x - 0.2, feet.y, LINE, INK);
    draw_line(hip.x, hip.y, feet.x + 0.2, feet.y, LINE, INK);
    draw_line(hip.x, hip.y, neck.x, neck.y, LINE, INK);
    draw_circle_lines(head.x, head.y, h * 0.09, LINE, INK);

    let (angle, power) = shot.map_or((0.3, 0.0), |s| (s.angle, s.power));
    let dir = vec2(angle.cos(), angle.sin());
    let side = vec2(-dir.y, dir.x);
    let shoulder = v(world.archer.bow(cfg)) + vec2(0.0, 0.25);

    // Arc : la courbure augmente avec la puissance, la corde recule.
    let grip = shoulder + dir * 0.55;
    let half = 0.55;
    let bend = 0.15 + 0.2 * power;
    let mut prev = None;
    for i in 0..=12 {
        let t = i as f32 / 6.0 - 1.0;
        let p = grip + side * (half * t) - dir * (bend * t * t);
        if let Some(q) = prev {
            let q: Vec2 = q;
            draw_line(q.x, q.y, p.x, p.y, LINE * 1.3, INK);
        }
        prev = Some(p);
    }
    let tip_a = grip + side * half - dir * bend;
    let tip_b = grip - side * half - dir * bend;
    let nock = grip - dir * (bend + 0.05 + 0.5 * power);
    draw_line(tip_a.x, tip_a.y, nock.x, nock.y, LINE * 0.4, QUIET);
    draw_line(tip_b.x, tip_b.y, nock.x, nock.y, LINE * 0.4, QUIET);

    // Bras : l'un tient l'arc, l'autre tire la corde.
    draw_line(shoulder.x, shoulder.y, grip.x, grip.y, LINE, INK);
    draw_line(shoulder.x, shoulder.y, nock.x, nock.y, LINE, INK);

    // Flèche encochée pendant la visée.
    if shot.is_some() {
        draw_arrow(nock, nock + dir * cfg.arrow_length);
    }
}
