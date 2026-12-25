//! Les papillons qui vont de fleur en fleur, et les abeilles autour de leur
//! ruche, accrochée à un arbre. Pour les yeux seulement : tout se déduit de la
//! graine de la carte et de l'heure. Ils ne sortent pas sous la pluie.

use crate::effects::Effects;
use crate::hills::{self, hash};
use crate::render::breeze;
use crate::style::{mix, rgb, Pen};
use crate::view::View;
use ballistic_core::{ObstacleLook, World, TUFT_STEP};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const WINGS: [Color; 3] = [rgb(0xf0b3a6), rgb(0xfffaf0), rgb(0xa9c3e0)];
const HONEY: Color = rgb(0xe9bd6c);
const BEE: Color = rgb(0xf5c95c);
const BUTTERFLIES: i32 = 3;
const BEES: i32 = 3;
/// Un papillon change de fleur, et une abeille repart, à cet intervalle (s) ;
/// durée du trajet (s).
const VISIT: f32 = 11.0;
const TRIP: f32 = 5.0;
/// Hauteur d'une fleur au-dessus du sol (m).
const FLOWER: f32 = 0.65;

/// Une fleur, et à quel point elle a brûlé (0 à 1).
type Flower = (Vec2, f32);

/// À dessiner après le sol, avant les flèches.
pub fn draw(world: &World, effects: &Effects, view: View) {
    if !hills::is_here(world) || hills::is_rainy(world) {
        return;
    }
    let t = get_time() as f32;
    let wind = breeze(world);
    let pen = Pen::world(view.px()).thin(0.7);
    let (x0, x1) = (world.terrain.min_x(), world.terrain.max_x());
    let tufts = (x0 / TUFT_STEP) as i32 + 1..(x1 / TUFT_STEP) as i32 - 1;
    let flowers: Vec<Flower> = tufts
        .filter(|&i| hills::has_flower(i))
        .filter_map(|i| {
            let x = world.tuft(i)?;
            let at = vec2(x, world.terrain.height_at(x) + FLOWER);
            Some((at, effects.grass_burnt(world, i)))
        })
        .collect();
    let seed = world.seed as i32;

    if !flowers.is_empty() {
        for k in 0..BUTTERFLIES {
            let own = t + hash(seed ^ k, 81) * 60.0;
            // Chacun garde un coin de la carte : quelques fleurs voisines.
            let corner = (hash(seed ^ k, 82) * flowers.len() as f32) as usize;
            let stop = |n: i32| {
                let pick = corner + (hash(n * 7 + k, 83) * 3.0) as usize;
                rest_on(flowers[pick % flowers.len()])
            };
            let (at, trip) = travel(own, stop);
            let wide = trip * (1.0 - trip) * 4.0;
            let float = vec2(
                wind * 0.5 + (own * 1.7).sin() * 0.5,
                1.2 + (own * 3.1).sin() * 0.35,
            );
            // Posé, il ouvre et ferme doucement les ailes.
            let beat = if wide > 0.02 { 14.0 } else { 1.6 };
            butterfly(pen, at + float * wide, WINGS[k as usize % 3], own * beat);
        }
    }

    let tree = |o: &ballistic_core::Obstacle| o.look == ObstacleLook::Foliage;
    let Some(k) = world.obstacles.iter().position(tree) else {
        return;
    };
    let burnt = effects.tree_burnt(world, k);
    if burnt > 0.05 {
        return;
    }
    let leaves = world.obstacles[k].aabb;
    let hive = vec2(
        leaves.min.x + 0.24 * (leaves.max.x - leaves.min.x),
        leaves.min.y - 0.1,
    );
    draw_hive(world, pen, hive);
    // Elles butinent la fleur la plus proche.
    let near = |f: &&Flower| (f.0.distance(hive) * 100.0) as i32;
    let meal = flowers.iter().filter(|f| f.1 < 0.05).min_by_key(near);
    for k in 0..BEES {
        let own = t + k as f32 * 3.9;
        let stop = |n: i32| match meal {
            Some(&(at, _)) if n % 2 == 0 && at.distance(hive) < 25.0 => at + vec2(0.0, 0.3),
            _ => hive,
        };
        let (at, _) = travel(own, stop);
        // Chacune tourne à son rythme.
        let turn = own * (2.6 + 0.7 * k as f32) + 2.1 * k as f32;
        let hum = vec2(turn.sin() * 0.65, (turn * 1.4).cos() * 0.35);
        bee(pen, at + hum, own);
    }
}

/// Sur une fleur, ou au-dessus si elle a brûlé.
fn rest_on((at, burnt): Flower) -> Vec2 {
    at + vec2(0.0, 2.0 * burnt)
}

/// Où en est, à l'instant `t`, un insecte qui va d'un arrêt au suivant, et la
/// part du trajet faite (1 = arrivé).
fn travel(t: f32, stop: impl Fn(i32) -> Vec2) -> (Vec2, f32) {
    let n = (t / VISIT).floor();
    let k = ((t - n * VISIT) / TRIP).min(1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let (a, b) = (stop(n as i32), stop(n as i32 + 1));
    // Deux fois la même fleur : il ne la quitte pas.
    (a.lerp(b, k), if a == b { 1.0 } else { k })
}

fn butterfly(pen: Pen, at: Vec2, color: Color, beat: f32) {
    let open = 0.35 + 0.65 * beat.sin().abs();
    let wings = [(-1.0, 1.0), (1.0, 1.0), (-0.75, -0.6), (0.75, -0.6)]
        .map(|(x, y)| (at + vec2(x * 0.13 * open, y * 0.09), 0.115));
    let wings = wings.map(|(p, r)| (p, r * (0.6 + 0.4 * open)));
    pen.blob(&wings, color, 0.0);
    let body = [at - vec2(0.0, 0.13), at + vec2(0.0, 0.13)];
    pen.stroke(&body, (0.05_f32).max(pen.px), pen.ink);
}

fn draw_hive(world: &World, pen: Pen, at: Vec2) {
    let rope = [at + vec2(0.0, 0.5), at];
    pen.stroke(&rope, (0.05_f32).max(pen.px), pen.ink);
    let balls = [(0.12, 0.17), (-0.06, 0.24), (-0.25, 0.19)].map(|(y, r)| (at + vec2(0.0, y), r));
    pen.blob(&balls, hills::tint(world, HONEY), 0.08);
    pen.dot(at - vec2(0.0, 0.08), 0.06, pen.ink);
}

fn bee(pen: Pen, at: Vec2, t: f32) {
    let r = (0.09_f32).max(pen.px * 1.4);
    let flap = 0.6 + 0.4 * (t * 40.0 % TAU).sin();
    pen.dot(
        at + vec2(-0.2 * r, r * 1.1),
        r * 0.8 * flap,
        mix(BEE, WHITE, 0.9),
    );
    pen.thin(0.7)
        .blob(&[(at, r), (at + vec2(r, 0.0), r * 0.85)], BEE, 0.0);
    let stripe = [at + vec2(r * 0.4, -r * 0.7), at + vec2(r * 0.4, r * 0.7)];
    pen.stroke(&stripe, r * 0.45, pen.ink);
}
