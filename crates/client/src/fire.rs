//! Le feu, en « Carnet rond » : torches, flammes, fumée, braises. Pour les
//! yeux seulement ; où et quand ça brûle vient de `World::fire`.

use crate::effects::Effects;
use crate::hills::{self, hash};
use crate::house;
use crate::render::breeze;
use crate::style::{self, mix, rgb, Pen};
use ballistic_core::{ObstacleLook, Vec2 as V, World, TORCH_FLAME};
use macroquad::prelude::*;

const OUTER: Color = rgb(0xec8f63);
const INNER: Color = rgb(0xfbd98f);
const SMOKE: Color = rgb(0xd3d0c6);
/// Durée des flammes d'une touffe, puis d'un feuillage (s).
pub const GRASS_TIME: f32 = 2.4;
pub const LEAVES_TIME: f32 = 1.85;
/// Durée des flammes le long des branches (s).
const BRANCH_TIME: f32 = 4.5;

/// Une flamme de pied `foot` et de hauteur `h`, penchée de `lean` ; `salt`
/// décale son battement.
pub fn flame(pen: Pen, foot: Vec2, h: f32, lean: f32, salt: f32) {
    if h < pen.px * 2.0 {
        return;
    }
    let t = get_time() as f32;
    // Une goutte : ronde en bas, pointue en haut.
    let drop = |k: f32, phase: f32| -> Vec<Vec2> {
        let h = h * k * (0.88 + 0.16 * (t * 11.0 + salt * 3.0 + phase).sin());
        let w = h * 0.3;
        let tip = lean * h * 0.6 + h * 0.08 * (t * 8.0 + salt + phase).sin();
        let half = [0.55, 0.9, 1.0, 0.78, 0.42];
        let at = |side: f32, i: usize| {
            let y = i as f32 / half.len() as f32;
            foot + vec2(side * w * half[i] + tip * y * y, h * y)
        };
        let right = (0..half.len()).map(|i| at(1.0, i));
        let left = (0..half.len()).rev().map(|i| at(-1.0, i));
        right
            .chain([foot + vec2(tip, h)])
            .chain(left)
            .chain([foot + vec2(0.0, -h * 0.06)])
            .collect()
    };
    pen.shape(&drop(1.0, 0.0), OUTER, 0.0);
    pen.fill(&drop(0.55, 1.0), INNER);
}

/// Des bouffées qui montent de `from`, poussées par le vent, de plus en plus
/// petites ; `strength` de 0 à 1.
pub fn smoke(world: &World, pen: Pen, from: Vec2, strength: f32, salt: i32) {
    let (t, wind) = (get_time() as f32, breeze(world));
    let color = hills::tint(world, SMOKE);
    for n in 0..3 {
        let k = (t * 0.45 + n as f32 / 3.0 + hash(salt, 51)).fract();
        let sway = 0.15 * (t * 1.7 + n as f32 * 2.0 + salt as f32).sin();
        let p = from + vec2((wind * 0.9 + sway) * k, 1.9 * k);
        let r = 0.2 * strength * (k * 5.0).min(1.0) * (1.0 - k).sqrt();
        if r > pen.px {
            pen.dot(p, r, color);
        }
    }
}

/// De petites braises qui s'envolent.
pub fn embers(world: &World, pen: Pen, from: Vec2, reach: f32, salt: i32) {
    let (t, wind) = (get_time() as f32, breeze(world));
    for n in 0..3 {
        let s = salt * 5 + n;
        let k = (t * (0.7 + 0.4 * hash(s, 52)) + hash(s, 53)).fract();
        let side = (hash(s, 54) - 0.5) * 2.0;
        let p = from + vec2(side * reach + wind * 0.8 * k, reach * 0.4 + 1.4 * k);
        let r = (0.05 * (1.0 - k)).max(pen.px * 0.8 * (1.0 - k));
        pen.dot(p, r, mix(INNER, OUTER, k));
    }
}

/// Les torches, à dessiner avant le sol, qui cache leur pied.
pub fn torches(world: &World, px: f32) {
    let pen = Pen::world(px);
    let lean = breeze(world) * 0.5;
    for (n, foot) in world.fire.torches.iter().enumerate() {
        let foot = vec2(foot.x, foot.y);
        let salt = n as i32 + (foot.x * 7.0) as i32;
        let cup = foot + vec2(0.0, TORCH_FLAME - 0.55);
        let wood = hills::tint(world, style::WOOD);
        pen.limb(&[foot - vec2(0.0, 0.2), cup], 0.12, wood);
        let fire = cup + vec2(0.0, 0.08);
        smoke(world, pen, fire + vec2(lean * 0.3, 0.8), 0.6, salt);
        flame(pen, fire, 1.0, lean, salt as f32);
        embers(world, pen, fire + vec2(0.0, 0.3), 0.2, salt);
        let bowl = [
            cup + vec2(-0.27, 0.2),
            cup + vec2(-0.15, -0.2),
            cup + vec2(0.15, -0.2),
            cup + vec2(0.27, 0.2),
        ];
        pen.shape(&bowl, hills::tint(world, style::STONE), 0.08);
    }
}

/// Monte vite, puis s'éteint doucement ; `k` de 0 à 1.
pub fn rise(k: f32) -> f32 {
    if !(0.0..1.0).contains(&k) {
        return 0.0;
    }
    (k * 6.0).min(1.0) * ((1.0 - k) * 2.5).min(1.0)
}

/// L'herbe et les arbres en feu, à dessiner après le sol.
pub fn blazes(world: &World, effects: &Effects, px: f32) {
    let pen = Pen::world(px).thin(0.8);
    let lean = breeze(world) * 0.7;
    for (i, age) in effects.grass_fires(world) {
        let k = age / GRASS_TIME;
        let Some(x) = world.tuft(i).filter(|_| (0.0..2.0).contains(&k)) else {
            continue;
        };
        let foot = vec2(x, world.terrain.height_at(x));
        if k > 0.3 {
            let left = (2.0 - k).min(1.0) * 0.8;
            smoke(world, pen, foot + vec2(0.0, 0.7), left, i);
        }
        let h = (0.8 + 0.4 * hash(i, 55)) * rise(k);
        flame(pen, foot - vec2(0.0, 0.03), h, lean, i as f32);
        if (0.1..0.9).contains(&k) {
            embers(world, pen, foot, 0.4, i);
        }
    }
    for (n, age) in effects.tree_fires(world) {
        if n > 0 && world.obstacles[n - 1].look == ObstacleLook::House {
            house::blaze(world, n - 1, age, pen);
            continue;
        }
        let k = age / BRANCH_TIME;
        if !(0.0..2.0).contains(&k) {
            continue;
        }
        let b = world.obstacles[n].aabb;
        let (w, foot) = (
            b.max.x - b.min.x,
            vec2((b.min.x + b.max.x) / 2.0, b.min.y + 0.1),
        );
        let salt = n as i32 + (foot.x * 7.0) as i32;
        let left = (2.0 - k).min(1.0);
        smoke(world, pen, foot + vec2(0.0, 1.4), left * 1.5, salt);
        smoke(world, pen, foot + vec2(0.5, 0.9), left, salt + 1);
        // Sur les branches et entre elles, celles du fond d'abord.
        for (j, (x, y, size)) in [
            (-0.3, 1.0, 1.5),
            (0.28, 0.9, 1.6),
            (0.0, 1.0, 1.9),
            (-0.16, 0.35, 1.3),
            (0.17, 0.3, 1.2),
        ]
        .into_iter()
        .enumerate()
        {
            let at = foot + vec2(x * w, y);
            let h = size * rise(k * 1.15 - j as f32 * 0.03);
            flame(pen, at, h, lean, (salt + j as i32) as f32);
        }
        if k < 0.9 {
            embers(world, pen, foot + vec2(0.0, 0.8), 1.2, salt);
            embers(world, pen, foot + vec2(0.0, 0.4), 0.8, salt + 9);
        }
    }
}

/// La flamme au bout des flèches allumées : pointe et taille.
pub fn arrows(world: &World, flames: &[(V, f32)], px: f32) {
    let pen = Pen::world(px).thin(0.8);
    let lean = breeze(world) * 0.5;
    for (n, &(at, size)) in flames.iter().enumerate() {
        // Visible même vue de loin.
        let h = 0.75_f32.max(px * 11.0) * size;
        let foot = vec2(at.x, at.y - h * 0.15);
        flame(pen, foot, h, lean, n as f32 * 1.7);
        if size >= 1.0 {
            embers(world, pen, foot, 0.12, n as i32);
        }
    }
}
