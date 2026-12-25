//! Un petit dessin par type de carte, pour le panneau de carte du salon.

use super::paint::{Paint, TEXT};
use super::shapes::{curve, leaf, tree, CREAM};
use crate::cave;
use crate::dream;
use crate::isles;
use crate::planets;
use crate::style::{mix, rgb, round_rect, Pen};
use crate::toybox;
use ballistic_core::MapKind;
use macroquad::prelude::*;

const SKY: Color = rgb(0xcfe3df);
const SUN: Color = rgb(0xfff4d2);
const GROUND: Color = rgb(0xb2c088);
const FAR: Color = rgb(0xb7ccb5);
const ROCK: Color = rgb(0xb4b9c4);
const RED: Color = rgb(0xe07a6c);

/// Le fond de ciel d'une carte.
pub fn sky(map: MapKind) -> Color {
    match map {
        MapKind::Mountain => rgb(0xc3d3e6),
        MapKind::Planets => planets::BACKDROP,
        MapKind::Cave => cave::BACKDROP,
        MapKind::Cube => toybox::PAPER,
        MapKind::Loop => dream::BACKDROP,
        MapKind::Islands => isles::BACKDROP,
        _ => SKY,
    }
}

/// Dessine `map` dans `r`, sur un repère de 100 de large, y vers le haut.
pub fn draw(paint: &Paint, map: MapKind, r: Rect, t: f32) {
    let k = r.w / 100.0;
    let h = r.h / k;
    let at = |x: f32, y: f32| vec2(r.x + x * k, r.bottom() - y * k);
    let pen = Pen::screen(1.5);
    let frame = round_rect(r.point(), r.point() + r.size(), 10.0);
    pen.shape(&frame, sky(map), 0.0);
    paint.clip(Some(r));
    let depth = 2.5 * k;
    let shape = |points: &[(f32, f32)], color: Color| {
        let p: Vec<Vec2> = points.iter().map(|&(x, y)| at(x, y)).collect();
        pen.shape(&curve(&p, true), color, depth);
    };
    // Une bande de sol ondulée, avec son trait.
    let land = |base: f32, amp: f32, freq: f32, phase: f32, color: Color, line: bool| {
        let y = |x: f32| base + amp * (x * freq + phase).sin();
        for i in 0..25 {
            let (x0, x1) = (i as f32 * 4.0, (i + 1) as f32 * 4.0);
            let (a, b) = (at(x0, y(x0)), at(x1, y(x1)));
            draw_triangle(a, b, at(x1, -2.0), color);
            draw_triangle(a, at(x1, -2.0), at(x0, -2.0), color);
            if line {
                draw_line(a.x, a.y, b.x, b.y, 2.2, pen.ink);
                pen.dot(b, 1.1, pen.ink);
            }
        }
    };
    let ball = |x: f32, y: f32, q: f32, color: Color| pen.blob(&[(at(x, y), q * k)], color, depth);
    match map {
        MapKind::Hills => {
            pen.dot(at(76.0, h - 15.0), 8.0 * k, SUN);
            land(30.0, 6.0, 0.06, 1.0, FAR, false);
            let foot = at(30.0, 18.0);
            tree(foot.x, foot.y, k * 3.3, leaf(0), 0.4, t);
            land(18.0, 5.0, 0.07, 0.0, GROUND, true);
        }
        MapKind::Mountain => {
            land(22.0, 5.0, 0.07, 2.0, rgb(0xc9d9d2), false);
            shape(
                &[
                    (-8.0, -5.0),
                    (14.0, 24.0),
                    (28.0, 38.0),
                    (44.0, 20.0),
                    (60.0, -5.0),
                ],
                ROCK,
            );
            shape(
                &[
                    (22.0, -5.0),
                    (46.0, 34.0),
                    (62.0, 58.0),
                    (78.0, 34.0),
                    (108.0, -5.0),
                ],
                ROCK,
            );
            let snow = [
                (50.0, 41.0),
                (62.0, 58.0),
                (73.0, 42.0),
                (67.0, 38.0),
                (61.0, 44.0),
                (56.0, 37.0),
            ];
            shape(&snow, CREAM);
        }
        MapKind::Cube => {
            for i in 0..5 {
                let x = 10.0 + i as f32 * 18.0;
                let stripe = [at(x, 0.0), at(x + 9.0, 0.0), at(x + 9.0, h), at(x, h)];
                pen.fill(&stripe, rgb(0xf6dcb9));
            }
            let pad = |lo: Vec2, hi: Vec2, i: usize| {
                pen.shape(&round_rect(lo, hi, 4.0 * k), toybox::FABRIC[i % 3], 0.0);
            };
            for i in 0..5 {
                let x = i as f32 * 20.0;
                pad(at(x + 0.5, h + 5.0), at(x + 19.5, h - 9.0), i);
            }
            for i in 0..3 {
                let (y0, y1) = (8.0 + i as f32 * (h - 18.0) / 3.0, (h - 18.0) / 3.0);
                pad(at(-5.0, y0 + y1), at(8.0, y0), i + 1);
                pad(at(92.0, y0 + y1), at(105.0, y0), i + 2);
            }
            land(8.0, 0.0, 0.0, 0.0, rgb(0xdda574), true);
            let cube = |x: f32, y: f32, i: usize| {
                let (lo, hi) = (at(x, y + 13.0), at(x + 13.0, y));
                pen.shape(&round_rect(lo, hi, 2.0 * k), toybox::FABRIC[i], depth);
            };
            cube(30.0, 8.5, 0);
            cube(44.0, 8.5, 1);
            cube(37.0, 22.5, 2);
            ball(71.0, 17.5, 8.5, CREAM);
            pen.dot(at(71.0, 17.5), 3.5 * k, toybox::FABRIC[2]);
        }
        MapKind::Planets => {
            for (x, y) in [
                (8, 88),
                (22, 78),
                (52, 90),
                (56, 14),
                (92, 88),
                (94, 44),
                (6, 12),
            ] {
                pen.dot(at(x as f32, h * y as f32 / 100.0), 1.6, CREAM);
            }
            ball(32.0, h * 0.42, 17.0, rgb(0xb2cc86));
            for (x, y, q) in [(27.0, 0.46, 5.0), (31.0, 0.5, 4.0), (38.0, 0.28, 3.5)] {
                pen.dot(at(x, h * y), q * k, rgb(0xa9d3d6));
            }
            ball(74.0, h * 0.66, 10.0, rgb(0xf2c88f));
            ball(78.0, h * 0.22, 6.0, rgb(0xdcd6e6));
            for (x, y) in [(76.0, 0.25), (80.0, 0.17)] {
                pen.dot(at(x, h * y), 1.4 * k, rgb(0xb9b1cb));
            }
        }
        MapKind::Islands => {
            ball(80.0, h * 0.78, 8.0, rgb(0xfff6d8));
            for (x, y, z) in [(27.0, h * 0.5, 1.05), (72.0, h * 0.66, 0.9)] {
                let earth = [
                    at(x + 18.0 * z, y),
                    at(x - 18.0 * z, y),
                    at(x - 11.0 * z, y - 11.0 * z),
                    at(x, y - 19.0 * z),
                    at(x + 11.0 * z, y - 11.0 * z),
                ];
                pen.shape(&earth, isles::SOIL.earth, depth);
                let (lo, hi) = (at(x - 19.0 * z, y + 2.5), at(x + 19.0 * z, y - 3.0));
                pen.shape(&round_rect(lo, hi, 2.5 * k), isles::SOIL.turf, 0.0);
            }
            let sea = [(5.0, 4.0, 13.0), (27.0, 1.0, 14.0), (49.0, 5.0, 13.0)];
            let sea = sea.iter().chain(&[(72.0, 2.0, 14.0), (95.0, 4.0, 13.0)]);
            let sea: Vec<(Vec2, f32)> = sea.map(|&(x, y, r)| (at(x, y), r * k)).collect();
            pen.blob(&sea, WHITE, 0.0);
        }
        MapKind::Loop => {
            let isle = |x: f32, y: f32, z: f32| {
                let earth = [
                    at(x + 17.0 * z, y),
                    at(x - 17.0 * z, y),
                    at(x - 10.0 * z, y - 11.0 * z),
                    at(x, y - 20.0 * z),
                    at(x + 10.0 * z, y - 11.0 * z),
                ];
                pen.shape(&earth, dream::EARTH, depth);
                let turf = round_rect(
                    at(x - 18.0 * z, y + 2.5),
                    at(x + 18.0 * z, y - 3.0),
                    2.5 * k,
                );
                pen.shape(&turf, dream::TURF, 0.0);
            };
            let fall = [at(45.0, 0.0), at(55.0, 0.0), at(55.0, h), at(45.0, h)];
            pen.shape(&fall, dream::WATER, 0.0);
            isle(50.0, h * 0.72, 0.8);
            isle(24.0, h * 0.42, 0.9);
            isle(77.0, h * 0.5, 0.85);
            for x in [2.5, 97.5] {
                pen.limb(&[at(x, 0.0), at(x, h)], 3.0 * k, dream::SIDES);
            }
            for y in [2.5, h - 2.5] {
                pen.limb(&[at(0.0, y), at(100.0, y)], 3.0 * k, dream::TOP);
            }
        }
        MapKind::Cave => {
            for (x, color) in [(24.0, rgb(0x9beae0)), (32.0, rgb(0xf6b3cf))] {
                let gem = [
                    at(x - 4.0, 12.0),
                    at(x - 3.5, 25.0),
                    at(x, 32.0),
                    at(x + 3.5, 25.0),
                    at(x + 4.0, 12.0),
                ];
                pen.shape(&gem, color, 0.0);
            }
            pen.limb(&[at(68.0, 10.0), at(68.0, 27.0)], 5.0 * k, rgb(0xf6e6cf));
            let cap: Vec<Vec2> = (0..=16)
                .map(|i| i as f32 / 16.0 * std::f32::consts::PI)
                .map(|a| at(68.0 + 14.0 * a.cos(), 26.0 + 11.0 * a.sin()))
                .collect();
            pen.shape(&cap, rgb(0xee9f7c), depth);
            land(13.0, 3.0, 0.12, 1.0, cave::EARTH, true);
            // Le plafond : une bande de roche et ses stalactites.
            for (x, len) in [(17.0, 32.0), (50.0, 26.0), (81.0, 36.0)] {
                pen.shape(
                    &[
                        at(x - 9.0, h - 6.0),
                        at(x + 9.0, h - 6.0),
                        at(x + 1.0, h - len),
                    ],
                    cave::EARTH,
                    depth,
                );
            }
            pen.shape(
                &[
                    at(-4.0, h + 8.0),
                    at(104.0, h + 8.0),
                    at(104.0, h - 10.0),
                    at(-4.0, h - 11.0),
                ],
                cave::EARTH,
                0.0,
            );
        }
        MapKind::Random => dice(at(50.0, h / 2.0), 21.0 * k, RED),
    }
    paint.clip(None);
    // Le trait du cadre par-dessus ce qui déborde.
    let mut edge = frame;
    edge.push(edge[0]);
    pen.stroke(&edge, 2.6, mix(pen.ink, TEXT, 0.2));
}

/// Un dé, de demi-côté `half`.
pub fn dice(c: Vec2, half: f32, dots: Color) {
    let pen = Pen::screen((half * 0.12).clamp(1.6, 2.4));
    let d = Vec2::splat(half);
    pen.shape(&round_rect(c - d, c + d, half * 0.45), CREAM, half * 0.22);
    for (x, y) in [
        (-1.0, -1.0),
        (1.0, -1.0),
        (0.0, 0.0),
        (-1.0, 1.0),
        (1.0, 1.0),
    ] {
        pen.dot(c + vec2(x, y) * half * 0.5, half * 0.17, dots);
    }
}
