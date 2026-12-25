//! Les lapins et les oiseaux, dessinés en ronds dans le style « Carnet rond ».
//!
//! La simulation décide où ils sont et s'ils sont touchés ; ici on ne fait que
//! les animer. Entre deux tours, quand elle est arrêtée, les oiseaux
//! continuent leur ronde et les lapins broutent sur place.

use crate::dream;
use crate::hills;
use crate::isles;
use crate::style::{mix, rgb, shade, Pen, OUTLINE};
use ballistic_core::{Animal, AnimalKind, AnimalState, Vec2 as V, World, MOUSE_BODY, SHEEP_BODY};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const EARTH: Color = rgb(0xc7ab85);
const HOLE: Color = rgb(0x6b5c4c);

const FUR: [Color; 3] = [rgb(0xf7ecd9), rgb(0xd8c0a3), rgb(0xfffaf0)];
const PLUMAGE: [Color; 3] = [rgb(0xe39a7f), rgb(0x8fb0d2), rgb(0xefc777)];
const MARMOT_FUR: [Color; 3] = [rgb(0xb89878), rgb(0xa98a6c), rgb(0xc4a585)];
const BAT_FUR: Color = rgb(0xa596c4);
const BAT_WING: Color = rgb(0x8878a9);
const WOOL: Color = rgb(0xfffaf0);
const TIN: [Color; 2] = [rgb(0xa9b8cf), rgb(0xd9b3b9)];
const BRASS: Color = rgb(0xefc777);
const SCALES: [Color; 3] = [rgb(0xf4a28e), rgb(0x8fcdd0), rgb(0xf6d18e)];
const FEATHER: Color = rgb(0xfffdf8);
const GULL_WING: Color = rgb(0xc9d8e2);
const FIN: Color = rgb(0xfff7f3);
const SHEEP_FACE: Color = rgb(0x6b6480);
const BELLY: Color = rgb(0xead9bf);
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
    /// Un oiseau posé a les ailes repliées (0 = en vol, 1 = posé).
    pub perched: f32,
    /// Un lapin rentré dans son terrier (0 = dehors, 1 = dedans).
    pub hidden: f32,
    /// Un lapin qui court se cacher.
    pub running: bool,
    /// Depuis combien de temps il est mort (s), infini si c'est vieux.
    pub dead_for: f32,
}

impl Shown {
    /// L'animal `a`, `part` pas après le pas `tick`, montré à `drift` de sa
    /// vraie place et ramené vers elle à la vitesse `slide` (m par pas).
    pub fn new(a: &Animal, tick: u64, part: f32, drift: V, slide: V) -> Self {
        let at = a.center(tick, part) + drift;
        let mut shown = Self {
            at,
            facing: a.facing,
            climb: a.vel.y,
            perched: 0.0,
            hidden: 0.0,
            running: false,
            dead_for: f32::INFINITY,
        };
        if a.is_hidden() && slide.x != 0.0 {
            shown.facing = slide.x.signum();
        }
        if a.kind == AnimalKind::Fish && a.is_alive() {
            shown.facing = (a.vel.x / 0.8).clamp(-1.0, 1.0);
        }
        if a.kind.flies() && a.is_alive() {
            let heading = a.heading(tick, part) + slide;
            let near = |p: V| (1.0 - (at - p).length() / 0.6).max(0.0);
            let near = a.branch().map_or(0.0, near);
            let flying = (heading.x / 0.045).clamp(-1.0, 1.0);
            shown.facing = flying + (a.facing - flying) * near;
            shown.climb = heading.y * 60.0;
            // Il ouvre les ailes dès qu'il s'envole.
            shown.perched = if a.perched_at().is_some() { near } else { 0.0 };
        }
        shown
    }
}

/// Les animaux d'un monde qui ne joue pas (aperçu de la carte).
pub fn resting(world: &World) -> Vec<Shown> {
    let clock = get_time() as f32 * 60.0;
    let tick = world.tick + clock as u64;
    let part = clock.fract();
    let shown = |a| Shown::new(a, tick, part, V::ZERO, V::ZERO);
    world.animals.iter().map(shown).collect()
}

/// Place et sens d'un terrier dans le monde : il suit la pente.
fn burrow_pose(world: &World, foot: V) -> Pose {
    let ground = |x: f32| world.terrain.height_at(x);
    let slope = (ground(foot.x + 0.8) - ground(foot.x - 0.8)) / 1.6;
    Pose::new(vec2(foot.x, foot.y), 1.0, 1.0, slope.atan())
}

/// Les terriers : une petite butte de terre et son trou. À dessiner après le
/// sol, avant les flèches.
pub fn burrows(world: &World, px: f32) {
    let pen = Pen::world(px);
    let earth = hills::tint(world, EARTH);
    for &foot in &world.burrows {
        let pose = burrow_pose(world, foot);
        let mound: Vec<Vec2> = (0..=16)
            .map(|i| i as f32 / 16.0 * PI)
            .map(|a| pose.at(1.05 * a.cos(), 0.68 * a.sin().max(0.0).powf(0.8) - 0.08))
            .collect();
        pen.shape(&mound, earth, 0.12);
        let hole: Vec<Vec2> = (0..20)
            .map(|i| i as f32 / 20.0 * TAU)
            .map(|a| pose.at(0.42 * a.cos(), 0.27 + 0.24 * a.sin()))
            .collect();
        pen.fill(&hole, hills::tint(world, HOLE));
    }
}

/// Un lapin caché pointe le bout du nez de temps en temps, quand rien ne
/// vole. `t` : temps propre à ce lapin (s).
fn peek(world: &World, s: &Shown, fur: Color, px: f32, t: f32) {
    let out = ((t * 0.6).sin() * 2.5 - 0.8).clamp(0.0, 1.0);
    if out <= 0.0 || !world.is_idle() {
        return;
    }
    let foot = V::new(s.at.x, world.terrain.height_at(s.at.x));
    let pose = burrow_pose(world, foot);
    let pen = Pen::world(px).thin(0.8);
    let fur = hills::tint(world, fur);
    let y = 0.1 + 0.17 * out;
    for side in [-0.09, 0.09] {
        let lean = side * (1.2 + 0.5 * (t * 1.7).sin());
        let ear = [pose.at(side, y + 0.1), pose.at(side + lean, y + 0.42 * out)];
        pen.limb(&ear, 0.12 * out, fur);
    }
    pen.blob(&[(pose.at(0.0, y), 0.19 * out)], fur, 0.05);
    for side in [-0.08, 0.08] {
        let r = (0.032 * out).max(px * 0.6);
        pen.dot(pose.at(side, y + 0.04), r, pen.ink);
    }
}

/// À dessiner après les flèches, et avant celles plantées dans un animal.
pub fn draw(world: &World, shown: &[Shown], px: f32) {
    let t = get_time() as f32;
    for (i, (a, s)) in world.animals.iter().zip(shown).enumerate() {
        let own = i as f32 * 2.7;
        match a.kind {
            AnimalKind::Rabbit if s.hidden >= 1.0 => peek(world, s, FUR[i % 3], px, t + own),
            AnimalKind::Rabbit => rabbit(world, a, s, FUR[i % 3], px, t + own),
            AnimalKind::Bird => bird(world, a, s, PLUMAGE[i % 3], px, t + own),
            AnimalKind::Marmot => marmot(world, a, s, MARMOT_FUR[i % 3], px, t + own),
            AnimalKind::Bat => bat(a, s, px, t + own),
            AnimalKind::Sheep => sheep(a, s, px, t + own),
            AnimalKind::Gull => gull(a, s, px, t + own),
            AnimalKind::Fish => fish(a, s, SCALES[i % 3], px, t + own),
            AnimalKind::Mouse => mouse(a, s, TIN[i % 2], px, t + own),
        }
        if !a.is_alive() && s.dead_for < FLUFF_TIME {
            let color = match a.kind {
                AnimalKind::Rabbit => FUR[i % 3],
                AnimalKind::Bird => PLUMAGE[i % 3],
                AnimalKind::Marmot => MARMOT_FUR[i % 3],
                AnimalKind::Bat => BAT_FUR,
                AnimalKind::Sheep => WOOL,
                AnimalKind::Mouse => BRASS,
                AnimalKind::Fish => dream::foam(),
                AnimalKind::Gull => FEATHER,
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
    let air = !dead && (a.vel != V::ZERO || s.running);
    let scared = !dead && (a.fear > 0 || a.is_hidden());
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
    // Il rapetisse en entrant dans son terrier.
    let size = RABBIT * (1.0 - 0.7 * s.hidden);
    let pose = Pose::new(vec2(s.at.x, s.at.y - 0.18 * s.hidden), size, s.facing, tilt);
    // Tout est placé depuis les pieds, sous le centre du corps.
    let at = |x: f32, y: f32| pose.at(x, y - 0.34);
    let r = |k: f32| k * size;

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

/// Une marmotte debout, à moitié cachée par un petit tas de neige où elle
/// plonge. `t` : temps propre à cette marmotte (s).
fn marmot(world: &World, a: &Animal, s: &Shown, fur: Color, px: f32, t: f32) {
    let dead = !a.is_alive();
    let pen = Pen::world(px).thin(0.9);
    let ground = world.terrain.height_at(s.at.x);
    let hole = vec2(s.at.x, ground);
    // Morte, elle bascule sur le côté ; sinon elle se dresse, et plonge.
    let up = 1.0 - s.hidden;
    if up > 0.05 {
        let tilt = if dead {
            PI * 0.5 * (1.0 - (-5.0 * s.dead_for).exp())
        } else {
            0.05 * (t * 1.3).sin()
        };
        // Elle regarde tantôt d'un côté, tantôt de l'autre.
        let look = if dead || a.fear > 0 {
            1.0
        } else {
            ((t * 0.37).sin() * 14.0 + 5.0).clamp(-1.0, 1.0)
        };
        let foot = if dead {
            vec2(s.at.x, s.at.y - 0.3)
        } else {
            hole
        };
        let pose = Pose::new(foot, RABBIT, s.facing * look, tilt);
        // Tout descend ensemble dans la neige ; ce qui passerait sous le
        // sol est écrasé contre lui.
        let sink = |y: f32| {
            if dead {
                y
            } else {
                (y - 1.25 * s.hidden).max(0.05)
            }
        };
        let at = |x: f32, y: f32| pose.at(x, sink(y));
        let r = |k: f32| k * RABBIT * up.sqrt();
        let breath = 0.012 * (t * 3.0).sin();
        let ears = [(at(-0.13, 1.03), r(0.08)), (at(0.12, 1.04), r(0.08))];
        pen.blob(&ears, fur, 0.0);
        let body = [
            (at(0.0, 0.36), r(0.33 + breath)),
            (at(0.01, 0.6), r(0.27)),
            (at(0.02, 0.85), r(0.22)),
            (at(0.14, 0.8), r(0.12)),
        ];
        pen.blob(&body, fur, 0.08);
        pen.dot(at(0.08, 0.42), r(0.2), BELLY);
        for (x, y) in [(0.14, 0.55), (0.22, 0.52)] {
            pen.stroke(
                &[at(x - 0.1, y + 0.05), at(x, y - 0.06)],
                r(0.09),
                shade(fur),
            );
        }
        eye(pen, &pose, 0.09, sink(0.89), r(0.035), dead);
        pen.dot(at(0.25, 0.82), r(0.045), pen.ink);
    }
    if !dead {
        let snow = [(-0.25, 0.19), (0.0, 0.24), (0.27, 0.18)]
            .map(|(x, r)| (vec2(hole.x + x, world.terrain.height_at(hole.x + x)), r));
        pen.ink(crate::mountain::LINE).blob(&snow, WHITE, 0.0);
    }
}

/// Une chauve-souris : la tête en bas, roulée dans ses ailes quand elle dort.
/// `t` : temps propre à cette chauve-souris (s).
fn bat(a: &Animal, s: &Shown, px: f32, t: f32) {
    let dead = !a.is_alive();
    let asleep = !dead && s.perched > 0.5;
    let pen = Pen::world(px).thin(0.85).ink(crate::cave::LINE);
    let tilt = if dead {
        -(TAU + 0.6) * (1.0 - (-2.5 * s.dead_for).exp())
    } else if asleep {
        PI + 0.05 * (t * 0.9).sin()
    } else {
        (s.climb * 0.06).clamp(-0.25, 0.25)
    };
    const SIZE: f32 = 1.15;
    let pose = Pose::new(vec2(s.at.x, s.at.y), SIZE, 1.0, tilt);
    // Dessinée depuis les pattes, sous le milieu du corps.
    let at = |x: f32, y: f32| pose.at(x, y - 0.42);
    let r = |k: f32| k * SIZE;
    let beat = if dead { -0.5 } else { (t * 15.0).sin() };
    if !asleep {
        for k in [-1.0, 1.0] {
            let wing = [
                (0.2, 0.55),
                (0.65, 0.68 + beat * 0.35),
                (1.15, 0.5 + beat * 0.5),
                (0.8, 0.36 + beat * 0.24),
                (0.48, 0.28 + beat * 0.1),
                (0.18, 0.22),
            ]
            .map(|(x, y)| at(k * x, y));
            pen.shape(&wing, BAT_WING, 0.0);
        }
    }
    for k in [-1.0, 1.0] {
        let ear = [at(k * 0.06, 0.72), at(k * 0.26, 1.04), at(k * 0.3, 0.62)];
        pen.shape(&ear, BAT_FUR, 0.0);
    }
    let body = [(at(0.0, 0.3), r(0.24)), (at(0.0, 0.56), r(0.29))];
    pen.blob(&body, BAT_FUR, 0.06);
    if !asleep {
        for x in [-0.1, 0.12] {
            eye(pen, &pose, x, 0.18, r(0.045), dead);
        }
        return;
    }
    // Les ailes refermées devant elle, et les yeux clos.
    for k in [-1.0, 1.0] {
        let wing = [
            (0.02, 0.44),
            (0.3, 0.6),
            (0.35, 0.3),
            (0.2, 0.05),
            (0.02, -0.02),
        ]
        .map(|(x, y)| at(k * x, y));
        pen.shape(&wing, BAT_WING, 0.0);
    }
    for x in [-0.12, 0.12] {
        let lid = [at(x - 0.06, 0.68), at(x + 0.06, 0.68)];
        pen.stroke(&lid, (0.05_f32).max(px * 0.8), pen.ink);
    }
}

/// Un mouton, debout sur sa planète où qu'il soit. `t` : temps propre à ce
/// mouton (s).
fn sheep(a: &Animal, s: &Shown, px: f32, t: f32) {
    let dead = !a.is_alive();
    let walking = !dead && a.vel != V::ZERO;
    let pen = Pen::world(px).thin(0.85).ink(crate::planets::LINE);
    // Mort, il bascule sur le dos.
    let roll = if dead {
        PI * (1.0 - (-5.0 * s.dead_for).exp())
    } else {
        0.0
    };
    let up = Vec2::from_angle(roll).rotate(vec2(a.up.x, a.up.y));
    let side = if s.facing < 0.0 { 1.0 } else { -1.0 };
    let pose = Pose {
        origin: vec2(s.at.x, s.at.y),
        front: up.perp() * side,
        up,
    };
    let pace = if a.fear > 0 { 22.0 } else { 9.0 };
    let hop = if walking {
        0.07 * (t * pace).sin().abs()
    } else {
        0.0
    };
    let at = |x: f32, y: f32| pose.at(x, y - SHEEP_BODY + hop);
    // Il broute, et lève la tête de temps en temps.
    let grazing = !dead && !walking && (t * 0.5).sin() > -0.4;
    let head = if grazing {
        0.34 + 0.02 * (t * 9.0).sin()
    } else {
        0.68
    };
    for (i, x) in [-0.26, -0.1, 0.16, 0.3].into_iter().enumerate() {
        let step = if walking {
            0.09 * (t * pace + i as f32 * 2.0).sin()
        } else {
            0.0
        };
        let leg = [at(x, 0.3), at(x + step, 0.03 - hop)];
        pen.limb(&leg, 0.07, SHEEP_FACE);
    }
    let breath = 0.01 * (t * 2.6).sin();
    let wool = [
        (-0.3, 0.48, 0.23),
        (-0.12, 0.66, 0.24),
        (0.14, 0.66, 0.24),
        (0.3, 0.5, 0.22),
        (0.02, 0.42, 0.27),
    ]
    .map(|(x, y, r)| (at(x, y), r + breath));
    pen.blob(&wool, WOOL, 0.08);
    let face = [(at(0.5, head), 0.17), (at(0.58, head - 0.07), 0.13)];
    pen.blob(&face, SHEEP_FACE, 0.0);
    pen.limb(
        &[at(0.42, head + 0.05), at(0.3, head + 0.01)],
        0.08,
        SHEEP_FACE,
    );
    for (x, y, r) in [(0.44, 0.16, 0.1), (0.54, 0.16, 0.08)] {
        pen.dot(at(x, head + y), r, WOOL);
    }
    pen.dot(at(0.56, head + 0.03), 0.055_f32.max(px), WHITE);
    let look = Pose {
        origin: at(0.0, 0.0),
        ..pose
    };
    eye(pen, &look, 0.57, head + 0.03, 0.032, dead);
}

/// Une mouette, qui plane et bat des ailes en montant. `t` : temps propre à
/// cette mouette (s).
fn gull(a: &Animal, s: &Shown, px: f32, t: f32) {
    let dead = !a.is_alive();
    let pen = Pen::world(px).thin(0.85).ink(isles::LINE);
    let tilt = if dead {
        -(TAU + 0.5) * (1.0 - (-2.5 * s.dead_for).exp())
    } else {
        (s.climb * 0.12).clamp(-0.35, 0.35)
    };
    let pose = Pose::new(vec2(s.at.x, s.at.y), BIRD, s.facing, tilt);
    let all = |points: &[(f32, f32)]| -> Vec<Vec2> {
        points.iter().map(|&(x, y)| pose.at(x, y)).collect()
    };
    let beat = match a.state {
        AnimalState::Alive if s.climb > -0.3 => (t * 7.0).sin(),
        AnimalState::Alive => 0.35 + 0.1 * (t * 2.0).sin(),
        AnimalState::Falling => 0.9,
        AnimalState::Down => -0.1,
    };
    // L'aile du fond, puis le corps, puis l'aile de devant.
    let wing = |x: f32, k: f32| {
        all(&[
            (x + 0.1, 0.05),
            (x + 0.03, 0.1 + 0.2 * beat * k),
            (x - 0.18, 0.12 + 0.42 * beat * k),
            (x - 0.4, 0.06 + 0.5 * beat * k),
            (x - 0.2, 0.02 + 0.2 * beat * k),
            (x - 0.12, -0.02),
        ])
    };
    pen.shape(&wing(0.1, 0.85), GULL_WING, 0.0);
    pen.shape(&all(&[(0.29, 0.13), (0.43, 0.07), (0.28, 0.05)]), BEAK, 0.0);
    let tail = [(-0.15, 0.07), (-0.42, 0.07), (-0.4, -0.03), (-0.12, -0.07)];
    pen.shape(&all(&tail), FEATHER, 0.0);
    let r = |k: f32| k * BIRD;
    let body = [
        (pose.at(-0.1, 0.0), r(0.105)),
        (pose.at(0.04, 0.01), r(0.13)),
        (pose.at(0.22, 0.09), r(0.1)),
    ];
    pen.blob(&body, FEATHER, 0.05);
    eye(pen, &pose, 0.25, 0.11, r(0.022), dead);
    pen.shape(&wing(0.0, 1.0), GULL_WING, 0.0);
}

/// Un poisson volant, qui bat de ses nageoires. `t` : temps propre à ce
/// poisson (s).
fn fish(a: &Animal, s: &Shown, scales: Color, px: f32, t: f32) {
    let dead = !a.is_alive();
    let pen = Pen::world(px).thin(0.9).ink(dream::LINE);
    let tilt = if dead {
        PI * (1.0 - (-5.0 * s.dead_for).exp())
    } else {
        (s.climb * 0.14).clamp(-0.6, 0.6)
    };
    let bob = if dead { 0.0 } else { 0.08 * (t * 1.8).sin() };
    let pose = Pose::new(vec2(s.at.x, s.at.y + bob), RABBIT, s.facing, tilt);
    let at = |x: f32, y: f32| pose.at(x, y);
    // Il bat plus vite quand il fuit.
    let beat = if a.fear > 0 { 16.0 } else { 9.0 };
    let flap = if dead { 0.0 } else { (t * beat).sin() };
    let tail = [
        at(-0.36, 0.0),
        at(-0.82, 0.3 + 0.09 * flap),
        at(-0.7, 0.04 * flap),
        at(-0.82, -0.3 + 0.09 * flap),
    ];
    pen.shape(&tail, scales, 0.0);
    let body: Vec<Vec2> = (0..24)
        .map(|i| i as f32 / 24.0 * TAU)
        .map(|a| at(0.52 * a.cos(), 0.35 * a.sin()))
        .collect();
    pen.shape(&body, scales, 0.07);
    let fin = [
        at(0.08, 0.02),
        at(0.0, 0.16 + 0.24 * flap),
        at(-0.42, 0.26 + 0.42 * flap),
        at(-0.32, 0.08 + 0.16 * flap),
        at(-0.12, -0.06),
    ];
    pen.thin(0.8).shape(&fin, FIN, 0.0);
    eye(pen, &pose, 0.27, 0.07, 0.05 * RABBIT, dead);
}

/// Une souris mécanique, sa clé dans le dos. `t` : temps propre à cette souris
/// (s).
fn mouse(a: &Animal, s: &Shown, tin: Color, px: f32, t: f32) {
    let dead = !a.is_alive();
    let running = !dead && a.vel != V::ZERO;
    let pen = Pen::world(px).thin(0.85).ink(crate::toybox::LINE);
    let roll = if dead {
        PI * (1.0 - (-5.0 * s.dead_for).exp())
    } else if running {
        0.03 * (t * 22.0).sin()
    } else {
        0.0
    };
    // Renversée, elle repose sur sa clé.
    let lift = if dead { roll / PI * 0.4 } else { 0.0 };
    let pose = Pose::new(vec2(s.at.x, s.at.y + lift), RABBIT, s.facing, roll);
    let at = |x: f32, y: f32| pose.at(x, y - MOUSE_BODY / RABBIT);
    let r = |k: f32| k * RABBIT;
    let tail: Vec<Vec2> = (0..6)
        .map(|i| i as f32)
        .map(|i| at(-0.55 - i * 0.14, 0.2 + (t * 7.0 + i).sin() * 0.05 * i))
        .collect();
    pen.stroke(&tail, r(0.05).max(px), pen.ink);
    // La clé tourne quand elle roule.
    let speed = if a.fear > 0 { 16.0 } else { 7.0 };
    let turn = if running { (t * speed).cos() } else { 0.8 };
    pen.limb(&[at(-0.1, 0.62), at(-0.1, 0.9)], r(0.05), BRASS);
    for side in [-1.0, 1.0] {
        let ear = (at(-0.1 + side * 0.15 * turn, 0.98), r(0.12));
        pen.blob(&[ear], BRASS, 0.0);
    }
    let back: Vec<Vec2> = [
        (-0.58, 0.12),
        (-0.56, 0.38),
        (-0.42, 0.58),
        (-0.2, 0.68),
        (0.05, 0.66),
        (0.32, 0.52),
        (0.54, 0.34),
        (0.68, 0.22),
        (0.66, 0.13),
    ]
    .iter()
    .map(|&(x, y)| at(x, y))
    .collect();
    pen.shape(&back, tin, 0.07);
    pen.blob(&[(at(0.13, 0.66), r(0.17))], tin, 0.03);
    pen.dot(at(0.13, 0.66), r(0.08), rgb(0xf3d3cf));
    let look = Pose {
        origin: at(0.0, 0.0),
        ..pose
    };
    eye(pen, &look, 0.42, 0.36, r(0.04), dead);
    pen.dot(at(0.68, 0.21), r(0.055), pen.ink);
    for x in [-0.3, 0.25] {
        pen.blob(&[(at(x, 0.1), r(0.1))], BRASS, 0.0);
    }
}

/// `t` : temps propre à cet oiseau (s).
fn bird(world: &World, a: &Animal, s: &Shown, plumage: Color, px: f32, t: f32) {
    let dead = !a.is_alive();
    let pen = Pen::world(px).thin(0.8);
    let tilt = if dead {
        // Il tombe en faisant un tour, et finit la tête basse.
        -(TAU + 0.5) * (1.0 - (-2.5 * s.dead_for).exp())
    } else {
        // Posé, il se penche un peu de temps en temps.
        let nod = 0.12 + 0.25 * ((t * 0.8).sin() * 6.0 - 5.0).max(0.0);
        let flying = (s.climb * 0.12).clamp(-0.35, 0.35);
        flying * (1.0 - s.perched) - nod * s.perched
    };
    // Posé, il regarde tantôt d'un côté, tantôt de l'autre.
    let look = ((t * 0.31).sin() * 12.0 + 6.0).clamp(-1.0, 1.0);
    let facing = s.facing * (1.0 + (look - 1.0) * s.perched);
    let pose = Pose::new(vec2(s.at.x, s.at.y), BIRD, facing, tilt);
    let r = |k: f32| k * BIRD;
    let color = hills::tint(world, plumage);

    if s.perched > 0.5 {
        for x in [-0.03, 0.05] {
            let leg = [pose.at(x, -0.1), pose.at(x, -0.24)];
            pen.stroke(&leg, (0.05_f32).max(px), pen.ink);
        }
    }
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
        AnimalState::Alive => (t * 15.0).sin() * (1.0 - s.perched) - 0.1 * s.perched,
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
