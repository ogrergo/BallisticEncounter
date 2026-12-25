//! Ce que les flèches font au décor : pierres d'un muret qui tombent, eau qui
//! éclabousse. Pour les yeux seulement : la simulation ne connaît que la
//! nouvelle hauteur du muret et l'endroit du plouf.

use crate::cave::{self, Cavern};
use crate::dream::Passages;
use crate::fire;
use crate::hills::{self, hash};
use crate::isles::Depths;
use crate::mountain::Snow;
use crate::planets::Sinking;
use crate::render;
use crate::sky::Sky;
use crate::style::{mix, rgb, Pen, OUTLINE};
use crate::toybox::Toys;
use crate::trees;
use crate::view::View;
use ballistic_core::{Event, World};
use macroquad::prelude::*;

const WATER: Color = rgb(0xa9d3d6);
const REED: Color = rgb(0x8aa566);
const CATTAIL: Color = rgb(0x9a7a5f);
const LILY: Color = rgb(0x94b48c);

const GRAVITY: f32 = 9.81;
/// Pas de simulation par seconde.
const TICK_RATE: f32 = 60.0;
/// Durée des gouttes et des vagues d'un plouf (s).
const SPLASH_TIME: f32 = 2.5;
/// Au-delà, les plus vieilles pierres tombées disparaissent.
const MAX_STONES: usize = 60;

struct Stone {
    at: Vec2,
    vel: Vec2,
    half: Vec2,
    turn: f32,
    spin: f32,
    color: Color,
    still: bool,
}

struct Splash {
    at: Vec2,
    age: f32,
}

#[derive(Default)]
pub struct Effects {
    stones: Vec<Stone>,
    splashes: Vec<Splash>,
    /// Depuis combien de temps brûle chaque touffe et chaque feuillage de
    /// `World::fire` (s) ; négatif si le feu n'y est pas encore.
    grass: Vec<f32>,
    trees: Vec<f32>,
    /// Neige et brouillard de la Montagne.
    pub snow: Snow,
    /// Cristaux et champignons de la Grotte.
    pub cavern: Cavern,
    /// Planètes qui reculent sous un choc.
    pub sinking: Sinking,
    /// Coussins et mobiles du Cube.
    pub toys: Toys,
    /// Anneaux de la Boucle.
    pub passages: Passages,
    /// Mer de nuages des Îles flottantes.
    pub depths: Depths,
    /// Nuages, brume.
    pub sky: Sky,
    /// Coups reçus par les arbres : où, et depuis combien de temps (s).
    shakes: Vec<(Vec2, f32)>,
}

impl Effects {
    /// Lance ce que montre un événement de la simulation.
    pub fn add(&mut self, event: &Event, world: &World) {
        self.snow.add(event, world);
        self.cavern.add(event, world);
        self.sinking.add(event, world);
        self.toys.add(event, world);
        match *event {
            Event::HitObstacle { at, .. } | Event::Explosion { at, .. } => {
                let at = vec2(at.x, at.y);
                // Les flèches d'une gerbe comptent pour un seul coup.
                let again = |s: &(Vec2, f32)| s.1 < 0.3 && s.0.distance(at) < 2.0;
                if !self.shakes.iter().any(again) {
                    self.shakes.push((at, 0.0));
                }
            }
            Event::Splash { at, .. } => self.splashes.push(Splash {
                at: vec2(at.x, at.y),
                age: 0.0,
            }),
            Event::WallBroken { wall, at, top } => {
                let o = &world.obstacles[wall];
                let (lo, hi) = (o.aabb.min, o.aabb.max);
                let (rows, w) = (o.rows(), hi.x - lo.x);
                let row = (hi.y - lo.y) / rows as f32;
                let count = ((top - hi.y) / row).round() as i32;
                // Les pierres partent du côté opposé au coup.
                let away = if at.x < (lo.x + hi.x) / 2.0 {
                    1.0
                } else {
                    -1.0
                };
                for j in 0..count {
                    let center = vec2(lo.x + w / 2.0, hi.y + (j as f32 + 0.5) * row);
                    let n = rows as i32 + j;
                    for (x0, x1, color) in render::wall_row(lo.x, hi.x, n) {
                        let salt = n * 7 + ((x0 - lo.x) * 10.0) as i32;
                        // Celles du bas reçoivent le choc, les autres tombent.
                        let kick = 1.0 / (1.0 + j as f32 * 0.6);
                        let side = away * (0.4 + 3.2 * kick * hash(salt, 71));
                        self.stones.push(Stone {
                            at: vec2((x0 + x1) / 2.0, center.y),
                            vel: vec2(side, 2.5 * kick * hash(salt, 72)),
                            half: vec2(x1 - x0, row) / 2.0,
                            turn: 0.0,
                            spin: (hash(salt, 73) - 0.5) * 9.0,
                            color: hills::tint(world, color),
                            still: false,
                        });
                    }
                }
                let extra = self.stones.len().saturating_sub(MAX_STONES);
                self.stones.drain(..extra);
            }
            Event::StalactiteBroken { stalactite, at } => {
                let s = &world.stalactites[stalactite];
                let salt = (s.x * 31.0) as i32;
                for i in 0..12 {
                    let up = hash(salt + i, 111);
                    let side = 2.0 * hash(salt + i, 112) - 1.0;
                    let size = 0.12 + 0.16 * hash(salt + i, 113);
                    self.stones.push(Stone {
                        at: vec2(at.x + side * s.half * up, at.y + 0.2 + up * s.length * 0.8),
                        vel: vec2(side * 3.0, 1.0 + 3.0 * hash(salt + i, 114)),
                        half: vec2(size * 1.2, size),
                        turn: side,
                        spin: side * 6.0,
                        color: if i % 3 == 0 { cave::DEEP } else { cave::EARTH },
                        still: false,
                    });
                }
                let extra = self.stones.len().saturating_sub(MAX_STONES);
                self.stones.drain(..extra);
            }
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        self.snow.update(dt, world);
        self.cavern.update(dt, world);
        self.sinking.update(dt);
        self.toys.update(dt, world);
        self.passages.update(dt, world);
        self.depths.update(dt, world);
        // Le feu suit la simulation pendant le vol, puis continue seul.
        let since = |at: u64| (world.tick as f32 - at as f32) / TICK_RATE;
        fn track(ages: &mut Vec<f32>, dt: f32, starts: impl Iterator<Item = f32>) {
            for age in ages.iter_mut() {
                *age += dt;
            }
            for (n, start) in starts.enumerate() {
                match ages.get_mut(n) {
                    Some(age) => *age = age.max(start),
                    None => ages.push(start),
                }
            }
        }
        let fire = &world.fire;
        track(&mut self.grass, dt, fire.grass.iter().map(|g| since(g.1)));
        track(&mut self.trees, dt, fire.trees.iter().map(|t| since(t.1)));
        for s in &mut self.splashes {
            s.age += dt;
        }
        self.splashes.retain(|s| s.age < SPLASH_TIME);
        for shake in &mut self.shakes {
            shake.1 += dt;
        }
        // Le temps que les feuilles arrivent au sol et disparaissent.
        self.shakes.retain(|s| s.1 < trees::SHAKE_TIME * 3.0);
        let dt = dt.min(0.05);
        for s in self.stones.iter_mut().filter(|s| !s.still) {
            s.vel.y -= GRAVITY * dt;
            s.at += s.vel * dt;
            s.turn += s.spin * dt;
            let mut floor = world.terrain.height_at(s.at.x);
            // Elles roulent aussi sur ce qui reste du muret.
            for o in &world.obstacles {
                let over = s.at.x > o.aabb.min.x - 0.1 && s.at.x < o.aabb.max.x + 0.1;
                if o.is_wall() && over && s.at.y > o.aabb.max.y {
                    floor = floor.max(o.aabb.max.y);
                    s.vel.x += if s.vel.x < 0.0 { -2.0 } else { 2.0 } * dt;
                }
            }
            floor += s.half.min_element() * 0.8;
            if s.at.y < floor {
                s.at.y = floor;
                s.vel = vec2(s.vel.x * 0.55, -s.vel.y * 0.25);
                s.spin *= 0.5;
                let ground = world.terrain.height_at(s.at.x) + s.half.min_element();
                if s.vel.length() < 0.6 && floor <= ground {
                    s.still = true;
                }
            }
        }
    }

    /// Les pierres tombées, à dessiner par-dessus le sol.
    pub fn draw_stones(&self, px: f32) {
        let pen = Pen::world(px).thin(0.7);
        for s in &self.stones {
            let d = Vec2::from_angle(s.turn);
            let points: Vec<Vec2> = crate::style::round_rect(-s.half, s.half, 0.13)
                .iter()
                .map(|&p| s.at + d.rotate(p))
                .collect();
            pen.shape(&points, s.color, 0.06);
        }
    }

    /// Âge du feu de chaque touffe et de chaque feuillage (s). Ceux qu'on n'a
    /// pas vus commencer ont fini depuis longtemps.
    pub fn grass_fires(&self, world: &World) -> impl Iterator<Item = (i32, f32)> + '_ {
        let ids: Vec<i32> = world.fire.grass.iter().map(|g| g.0).collect();
        let age = |n: usize| self.grass.get(n).copied().unwrap_or(f32::INFINITY);
        ids.into_iter().enumerate().map(move |(n, i)| (i, age(n)))
    }

    pub fn tree_fires(&self, world: &World) -> impl Iterator<Item = (usize, f32)> + '_ {
        let ids: Vec<usize> = world.fire.trees.iter().map(|t| t.0).collect();
        let age = |n: usize| self.trees.get(n).copied().unwrap_or(f32::INFINITY);
        ids.into_iter().enumerate().map(move |(n, k)| (k, age(n)))
    }

    /// Part brûlée de la touffe `i` (0 à 1).
    pub fn grass_burnt(&self, world: &World, i: i32) -> f32 {
        let age = self.grass_fires(world).find(|f| f.0 == i).map(|f| f.1);
        age.map_or(0.0, |a| (a / fire::GRASS_TIME).clamp(0.0, 1.0))
    }

    /// Depuis combien de temps brûle le feuillage ou le toit `k` (indice de
    /// l'obstacle).
    pub fn wood_age(&self, world: &World, k: usize) -> Option<f32> {
        self.tree_fires(world).find(|f| f.0 == k).map(|f| f.1)
    }

    /// Part brûlée du feuillage `k`.
    pub fn tree_burnt(&self, world: &World, k: usize) -> f32 {
        let age = self.wood_age(world, k);
        age.map_or(0.0, |a| (a / fire::LEAVES_TIME).clamp(0.0, 1.0))
    }

    /// Coups reçus par les arbres : où, et depuis combien de temps (s).
    pub fn shakes(&self) -> &[(Vec2, f32)] {
        &self.shakes
    }

    /// Hauteur des vagues en `x`.
    fn wave(&self, x: f32) -> f32 {
        let one = |s: &Splash| {
            let d = (x - s.at.x).abs();
            let front = s.age * 3.5;
            let reach = (1.0 - (d - front).abs() / 1.6).max(0.0);
            0.22 * reach * (-1.6 * s.age).exp() * ((d - front) * 4.0).cos()
        };
        self.splashes.iter().map(one).sum::<f32>().clamp(-0.3, 0.3)
    }
}

/// La mare : l'eau, ses vagues, quelques roseaux et des nénuphars. À dessiner
/// juste après le sol.
pub fn pond(world: &World, effects: &Effects, view: View) {
    let Some(pond) = world.pond else {
        return;
    };
    let px = view.px();
    let pen = Pen::world(px);
    let t = get_time() as f32;
    let wind = render::breeze(world);
    let water = hills::tint(world, WATER);
    let deep = mix(water, rgb(0x5f8f98), 0.28);
    let foam = mix(water, WHITE, 0.6);
    let width = pond.max_x - pond.min_x;
    const N: usize = 48;
    let x = |i: usize| pond.min_x + width * i as f32 / N as f32;
    let bed = |x: f32| world.terrain.height_at(x);
    let top = |i: usize| {
        let edge = (i.min(N - i) as f32 / 4.0).min(1.0);
        let calm = 0.025 * (x(i) * 1.7 + t * 2.0 * wind.signum()).sin();
        (pond.level + edge * (calm + effects.wave(x(i)))).max(bed(x(i)))
    };
    // L'eau, puis une ombre nette le long du fond.
    for i in 0..N {
        let (a, b) = (vec2(x(i), top(i)), vec2(x(i + 1), top(i + 1)));
        let (c, d) = (vec2(a.x, bed(a.x)), vec2(b.x, bed(b.x)));
        draw_triangle(a, b, d, water);
        draw_triangle(a, d, c, water);
        let low = |p: Vec2| vec2(p.x, (p.y + 0.42).min(pond.level - 0.25).max(p.y));
        let (e, f) = (low(c), low(d));
        draw_triangle(e, f, d, deep);
        draw_triangle(e, d, c, deep);
    }
    // Le trait du fond, que l'eau a mordu, puis celui de la surface.
    let line = pen.line * 1.4;
    for i in 0..N {
        let (a, b) = (x(i), x(i + 1));
        draw_line(a, bed(a), b, bed(b), line * 1.3, OUTLINE);
        draw_line(a, top(i), b, top(i + 1), line * 0.8, OUTLINE);
    }
    for (k, len) in [(0.3, 0.9), (0.62, 1.3)] {
        let c = pond.min_x + width * k + 0.3 * (t * 0.5 + k * 9.0).sin();
        let y = pond.level - 0.17;
        pen.stroke(&[vec2(c, y), vec2(c + len, y)], (0.05_f32).max(px), foam);
    }
    // Nénuphars, qui montent et descendent avec les vagues.
    let salt = (pond.min_x * 31.0) as i32;
    for (k, i) in [(0, N / 4), (1, N * 2 / 3)] {
        let c = vec2(x(i), top(i) + 0.03);
        let half = 0.3 + 0.12 * hash(salt + k, 81);
        pen.limb(
            &[c - vec2(half, 0.0), c + vec2(half, 0.0)],
            0.1,
            hills::tint(world, LILY),
        );
        if k == 1 {
            let flower = c + vec2(0.05, 0.16);
            pen.blob(&[(flower, 0.12)], hills::tint(world, rgb(0xf0b3a6)), 0.0);
        }
    }
    reeds(world, pond.min_x, 1.0, pen, wind, t);
    reeds(world, pond.max_x, -1.0, pen, wind, t);
    for s in &effects.splashes {
        drops(s, pen, foam);
    }
}

/// Une touffe de roseaux sur une rive ; `inside` = sens vers l'eau.
fn reeds(world: &World, bank: f32, inside: f32, pen: Pen, wind: f32, t: f32) {
    let salt = (bank * 13.0) as i32;
    let color = hills::tint(world, REED);
    for i in 0..4 {
        let x = bank + inside * (0.35 - 0.24 * i as f32);
        let foot = vec2(x, world.terrain.height_at(x) - 0.05);
        let tall = 1.0 + 0.55 * hash(salt + i, 91);
        let sway = wind * 0.28 + 0.05 * (t * 2.2 + i as f32 * 1.3).sin();
        let at = |k: f32| foot + vec2((sway * k * k) * tall, k * tall);
        let points = [at(0.0), at(0.35), at(0.7), at(1.0)];
        pen.stroke(&points, (0.07_f32).max(pen.px * 1.2), color);
        if i % 2 == 0 {
            let brown = hills::tint(world, CATTAIL);
            pen.thin(0.8).limb(&[at(0.86), at(1.04)], 0.12, brown);
        }
    }
}

/// Les gouttes d'un plouf.
fn drops(s: &Splash, pen: Pen, color: Color) {
    let pen = pen.thin(0.6).ink(mix(OUTLINE, color, 0.35));
    for i in 0..11 {
        let side = (i as f32 - 5.0) / 5.0;
        let vel = vec2(
            side * (1.2 + hash(i, 95)),
            4.6 - 1.8 * side.abs() - 1.2 * hash(i, 96),
        );
        let p = s.at + vel * s.age - vec2(0.0, 0.5 * GRAVITY * s.age * s.age);
        if p.y > s.at.y - 0.05 {
            pen.blob(&[(p, 0.07 + 0.07 * hash(i, 97))], color, 0.0);
        }
    }
}
