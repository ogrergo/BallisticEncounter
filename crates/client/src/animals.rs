//! Les lapins et les oiseaux, dessinés en ronds dans le style « Carnet rond ».
//!
//! La simulation décide où ils sont et s'ils sont touchés ; ici on ne fait que
//! les animer. Entre deux tours, quand elle est arrêtée, les oiseaux
//! continuent leur ronde et les lapins broutent sur place.

use crate::hills;
use crate::style::{mix, rgb, shade, Pen, OUTLINE};
use ballistic_core::{Animal, AnimalKind, AnimalState, Vec2 as V, World};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const FUR: [Color; 3] = [rgb(0xf7ecd9), rgb(0xd8c0a3), rgb(0xfffaf0)];
const PLUMAGE: [Color; 3] = [rgb(0xe39a7f), rgb(0x8fb0d2), rgb(0xefc777)];
const TAIL: Color = rgb(0xfffdf6);
const BEAK: Color = rgb(0xf0b45f);
/// Taille du dessin.
const RABBIT: f32 = 1.2;
const BIRD: f32 = 1.75;
/// Durée de la bouffée de poils ou de plumes (s).
const FLUFF_TIME: f32 = 0.9;

/// Un animal tel qu'on le montre à cet instant.
#[derive(Debug, Clone, Copy)]
pub struct Shown {
    /// Centre du corps (m).
    pub at: V,
    /// Côté où il regarde, de -1 à 1 : un oiseau qui tourne passe par 0.
    pub facing: f32,
    /// Vitesse verticale (m/s), pour l'incliner.
    pub climb: f32,
    /// Depuis combien de temps il est mort (s), infini si c'est vieux.
    pub dead_for: f32,
}

impl Shown {
    /// L'animal `a`, `part` pas après le pas `tick`.
    pub fn new(a: &Animal, tick: u64, part: f32, dead_for: f32) -> Self {
        let bird = a.kind == AnimalKind::Bird && a.is_alive();
        let heading = a.heading(tick, part);
        Self {
            at: a.center(tick, part),
            facing: if bird {
                (heading.x / 0.045).clamp(-1.0, 1.0)
            } else {
                a.facing
            },
            climb: if bird { heading.y * 60.0 } else { a.vel.y },
            dead_for,
        }
    }
}

/// Les animaux d'un monde qui ne joue pas (aperçu de la carte).
pub fn resting(world: &World) -> Vec<Shown> {
    let clock = get_time() as f32 * 60.0;
    let tick = world.tick + clock as u64;
    let part = clock.fract();
    let shown = |a| Shown::new(a, tick, part, f32::INFINITY);
    world.animals.iter().map(shown).collect()
}

/// À dessiner après les flèches, et avant celles plantées dans un animal.
pub fn draw(world: &World, shown: &[Shown], px: f32) {
    let t = get_time() as f32;
    for (i, (a, s)) in world.animals.iter().zip(shown).enumerate() {
        let own = i as f32 * 2.7;
        match a.kind {
            AnimalKind::Rabbit => rabbit(world, a, s, FUR[i % 3], px, t + own),
            AnimalKind::Bird => bird(world, a, s, PLUMAGE[i % 3], px, t + own),
        }
        if !a.is_alive() && s.dead_for < FLUFF_TIME {
            let color = match a.kind {
                AnimalKind::Rabbit => FUR[i % 3],
                AnimalKind::Bird => PLUMAGE[i % 3],
            };
            fluff(vec2(s.at.x, s.at.y), color, s.dead_for, px);
        }
    }
}

/// Un repère posé sur l'animal : place, sens et inclinaison du dessin.
struct Pose {
    origin: Vec2,
    /// Vers l'avant et vers le haut du dessin, à l'échelle.
    front: Vec2,
    up: Vec2,
}

impl Pose {
    fn new(origin: Vec2, scale: f32, facing: f32, tilt: f32) -> Self {
        // Jamais tout à fait de face, sinon le dessin s'aplatit.
        let side = if facing < 0.0 { -1.0 } else { 1.0 };
        let wide = side * facing.abs().max(0.35);
        let dir = Vec2::from_angle(tilt * side);
        Self {
            origin,
            front: dir * wide * scale,
            up: dir.perp() * scale,
        }
    }

    fn at(&self, x: f32, y: f32) -> Vec2 {
        self.origin + self.front * x + self.up * y
    }
}

fn eye(pen: Pen, pose: &Pose, x: f32, y: f32, r: f32, dead: bool) {
    let r = r.max(pen.px * 0.7);
    if !dead {
        pen.dot(pose.at(x, y), r, pen.ink);
        return;
    }
    let c = pose.at(x, y);
    let d = r * 1.5;
    for k in [-1.0, 1.0] {
        let (a, b) = (c + vec2(-d, -d * k), c + vec2(d, d * k));
        draw_line(a.x, a.y, b.x, b.y, r * 0.9, pen.ink);
    }
}

/// `t` : temps propre à ce lapin (s).
fn rabbit(world: &World, a: &Animal, s: &Shown, fur: Color, px: f32, t: f32) {
    let dead = !a.is_alive();
    let air = !dead && a.vel != V::ZERO;
    let scared = !dead && a.fear > 0;
    let pen = Pen::world(px).thin(0.9);
    let ground = |x: f32| world.terrain.height_at(x);
    let tilt = if dead {
        // Il bascule sur le dos.
        PI * (1.0 - (-5.0 * s.dead_for).exp())
    } else if air {
        (s.climb * 0.12).clamp(-0.35, 0.35)
    } else {
        let slope = ground(s.at.x + 0.4) - ground(s.at.x - 0.4);
        (slope / 0.8).atan() * s.facing.signum()
    };
    let pose = Pose::new(vec2(s.at.x, s.at.y), RABBIT, s.facing, tilt);
    // Tout est placé depuis les pieds, sous le centre du corps.
    let at = |x: f32, y: f32| pose.at(x, y - 0.34);
    let r = |k: f32| k * RABBIT;

    // Il broute de temps en temps, sinon il guette ; une oreille tressaille.
    let grazing = !dead && !air && !scared && (t * 0.55).sin() > 0.25;
    let ears = if dead {
        1.5
    } else if scared || air {
        -0.75
    } else {
        let twitch = if (t * 0.9).sin() > 0.93 { 0.35 } else { 0.0 };
        0.12 + 0.1 * (t * 1.7).sin() + twitch
    };
    let (hx, hy) = if grazing {
        (0.42, 0.27 + 0.02 * (t * 9.0).sin())
    } else if dead {
        (0.42, 0.24)
    } else {
        (0.33, 0.52)
    };
    let breath = 0.012 * (t * 3.0).sin();
    let stretch = if air { 0.07 } else { 0.0 };

    let fur = hills::tint(world, fur);
    let tail = (at(-0.47 - stretch, 0.3), r(0.11));
    pen.blob(&[tail], hills::tint(world, TAIL), 0.0);
    let feet = [
        (at(-0.2, 0.08 - stretch * 0.4), r(0.1)),
        (at(0.2 + stretch, 0.07), r(0.085)),
    ];
    pen.blob(&feet, fur, 0.0);
    let ear = |side: f32| {
        let lean = ears * 1.1 + side * 1.6 - 0.25;
        [0.1, 0.48].map(|k| at(hx - 0.05 + side + lean.sin() * k, hy + lean.cos() * k))
    };
    for side in [0.07, -0.08] {
        pen.limb(&ear(side), r(0.15), fur);
    }
    let body = [
        (at(-0.16 - stretch, 0.29), r(0.27 + breath)),
        (at(0.08, 0.27), r(0.21 + breath)),
        (at(hx, hy), r(0.18)),
        (at(hx + 0.1, hy - 0.04), r(0.11)),
    ];
    pen.blob(&body, fur, 0.09);
    // Les oreilles se fondent dans la tête.
    for side in [0.07, -0.08] {
        pen.stroke(&ear(side), r(0.15), fur);
    }
    let look = Pose {
        origin: at(0.0, 0.0),
        ..pose
    };
    eye(pen, &look, hx + 0.07, hy + 0.035, r(0.034), dead);
}

/// `t` : temps propre à cet oiseau (s).
fn bird(world: &World, a: &Animal, s: &Shown, plumage: Color, px: f32, t: f32) {
    let dead = !a.is_alive();
    let pen = Pen::world(px).thin(0.8);
    let tilt = if dead {
        // Il tombe en faisant un tour, et finit la tête basse.
        -(TAU + 0.5) * (1.0 - (-2.5 * s.dead_for).exp())
    } else {
        (s.climb * 0.12).clamp(-0.35, 0.35)
    };
    let pose = Pose::new(vec2(s.at.x, s.at.y), BIRD, s.facing, tilt);
    let r = |k: f32| k * BIRD;
    let color = hills::tint(world, plumage);

    pen.shape(
        &[
            pose.at(0.23, 0.18),
            pose.at(0.38, 0.12),
            pose.at(0.23, 0.07),
        ],
        hills::tint(world, BEAK),
        0.0,
    );
    pen.shape(
        &[
            pose.at(-0.08, 0.08),
            pose.at(-0.36, 0.11),
            pose.at(-0.36, 0.0),
            pose.at(-0.08, -0.07),
        ],
        color,
        0.0,
    );
    let body = [
        (pose.at(0.0, 0.0), r(0.16)),
        (pose.at(0.15, 0.12), r(0.115)),
    ];
    pen.blob(&body, color, 0.07);
    eye(pen, &pose, 0.19, 0.145, r(0.024), dead);

    // L'aile bat ; par terre, elle est repliée.
    let beat = match a.state {
        AnimalState::Alive => (t * 15.0).sin(),
        AnimalState::Falling => 0.9,
        AnimalState::Down => 0.1,
    };
    let wing = [
        (0.07, 0.03),
        (0.0, 0.05 + beat * 0.2),
        (-0.12, 0.05 + beat * 0.38),
        (-0.22, 0.04 + beat * 0.42),
        (-0.17, 0.02 + beat * 0.16),
        (-0.09, -0.03),
    ]
    .map(|(x, y)| pose.at(x, y));
    pen.thin(0.8).shape(&wing, shade(color), 0.0);
}

/// Quelques poils ou plumes qui s'envolent quand un animal est touché.
fn fluff(at: Vec2, color: Color, age: f32, px: f32) {
    let k = age / FLUFF_TIME;
    let pen = Pen::world(px).thin(0.6).ink(mix(OUTLINE, color, 0.3));
    for i in 0..7 {
        let a = i as f32 * 0.9 + 0.3;
        let out = 1.5 * (1.0 - (1.0 - k) * (1.0 - k));
        let p = at + vec2(a.cos(), a.sin() * 0.8 + 0.35 - k * k) * out;
        pen.blob(&[(p, 0.12 * (1.0 - k * k))], color, 0.0);
    }
}
