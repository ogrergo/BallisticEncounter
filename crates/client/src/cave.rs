//! Le décor de la carte Grotte, en « Carnet rond » : une grotte endormie, qui
//! s'allume au passage des flèches. Colonnes et sortie du tunnel en parallaxe,
//! cristaux, lucioles, et le dessin des stalactites et des champignons.
//!
//! Ce qui compte pour la partie (stalactites, champignons, chauves-souris) est
//! dans la simulation ; le reste est cosmétique.

use crate::hills::hash;
use crate::mountain::strip;
use crate::scene::paint::{self, fade};
use crate::sky::{layer, middle, HORIZON};
use crate::style::{mix, rgb, Pen};
use crate::view::View;
use ballistic_core::{Event, MapKind, Mushroom, StalactiteState, Vec2 as V, World};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Contour de la roche.
pub const LINE: Color = rgb(0x2b2740);
/// Roche en surface, puis en profondeur.
pub const EARTH: Color = rgb(0x7a6a8e);
pub const DEEP: Color = rgb(0x625376);
/// Le fond, du haut vers le bas.
const AIR: [Color; 3] = [rgb(0x3c4768), rgb(0x567891), rgb(0x8fb3b3)];
/// Couleur moyenne du fond, pour l'aperçu.
pub const BACKDROP: Color = rgb(0x567891);
/// Fût des flèches et leur trace, clairs sur le fond sombre.
pub const ARROW: Color = rgb(0xf6e8cd);
pub const TRAIL: Color = rgb(0xc3cfcd);
/// Colonnes lointaines, puis proches.
const ROWS: [Color; 2] = [rgb(0x5f7f95), rgb(0x51698a)];

/// Cristaux allumés, puis éteints : turquoise, rose, jaune.
const LIT: [Color; 3] = [rgb(0x9beae0), rgb(0xf6b3cf), rgb(0xffdf9a)];
const DIM: [Color; 3] = [rgb(0x6cc9c6), rgb(0xdc8fb4), rgb(0xeebf6c)];
/// Lueur d'un cristal que rien n'a allumé.
const ASLEEP: f32 = 0.15;
/// Une flèche qui passe plus près que ça allume un cristal (m).
const NEAR: f32 = 6.0;

const CAP: Color = rgb(0xee9f7c);
const STEM: Color = rgb(0xf6e6cf);
const SPOTS: Color = rgb(0xfdeccb);
const FIREFLY: Color = rgb(0xffe9a0);

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Cave
}

fn v(p: V) -> Vec2 {
    vec2(p.x, p.y)
}

/// Un cristal posé au sol ou pendu à la voûte.
#[derive(Clone, Copy)]
struct Crystal {
    at: Vec2,
    /// Vers sa pointe (unitaire).
    up: Vec2,
    size: f32,
    hue: usize,
}

/// Les cristaux de la carte : ils ne dépendent que de sa roche et de ses
/// champignons, donc tout le monde voit les mêmes.
fn crystals(world: &World) -> Vec<Crystal> {
    let salt = (world.terrain.height_at(0.0) * 1000.0) as i32;
    let mut all = Vec::new();
    let hue = |i: i32| (hash(salt + i, 103) * 3.0) as usize % 3;
    for i in -4..17 {
        let x = i as f32 * 7.5 + 4.5 * hash(salt + i, 101);
        let ground = |x: f32| world.terrain.height_at(x);
        let near = |m: &Mushroom| (m.foot.x - x).abs() < 1.6;
        if hash(salt + i, 102) < 0.2 || world.mushrooms.iter().any(near) {
            continue;
        }
        let slope = (ground(x + 0.4) - ground(x - 0.4)) / 0.8;
        all.push(Crystal {
            at: vec2(x, ground(x) - 0.15),
            up: vec2(-slope, 1.0).normalize(),
            size: 0.9 + 0.6 * hash(salt + i, 104),
            hue: hue(i),
        });
    }
    let Some(vault) = &world.vault else {
        return all;
    };
    for i in 50..64 {
        // Entre deux places où dort une chauve-souris (tous les 2,5 m).
        let n = (i - 53) as f32 * 4.0 + (3.0 * hash(salt + i, 101)).floor();
        let x = (n + 0.5) * 2.5;
        let near = |s: &ballistic_core::Stalactite| (s.x - x).abs() < s.half + 0.9;
        if !world.stalactites.iter().any(near) {
            all.push(Crystal {
                at: vec2(x, vault.height_at(x) + 0.15),
                up: vec2(0.0, -1.0),
                size: 1.0 + 0.5 * hash(salt + i, 104),
                hue: hue(i),
            });
        }
    }
    all
}

/// Ce qui bouge dans la grotte sans changer la partie.
#[derive(Clone, Default)]
pub struct Cavern {
    /// Lumière de chaque cristal, de 0 à 1 (un peu plus après une explosion).
    glow: Vec<f32>,
    /// Chaque chapeau : à quel point il est écrasé, et à quelle vitesse.
    caps: Vec<(f32, f32)>,
}

impl Cavern {
    pub fn add(&mut self, event: &Event, world: &World) {
        if !is_here(world) {
            return;
        }
        match *event {
            Event::Bounce { at, .. } | Event::HitObstacle { at, .. } => {
                self.caps.resize(world.mushrooms.len(), (0.0, 0.0));
                if let Some(k) = cap_at(world, at) {
                    self.caps[k].1 -= 7.0;
                }
            }
            Event::Explosion { at, .. } => {
                for (k, c) in self.glow.iter_mut().zip(crystals(world)) {
                    if c.at.distance(v(at)) < 16.0 {
                        *k = 1.3;
                    }
                }
            }
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        if !is_here(world) {
            return;
        }
        let dt = dt.min(0.05);
        let crystals = crystals(world);
        self.glow.resize(crystals.len(), ASLEEP);
        for (k, c) in self.glow.iter_mut().zip(&crystals) {
            *k += (ASLEEP - *k) * dt * 0.16;
            let heart = c.at + c.up * c.size;
            let flying = world.arrows.iter().filter(|a| a.is_moving());
            if flying.into_iter().any(|a| heart.distance(v(a.pos)) < NEAR) {
                *k = k.max((*k + dt * 4.0).min(1.0));
            }
        }
        for (squash, speed) in &mut self.caps {
            *speed += (-*squash * 160.0 - *speed * 7.0) * dt;
            *squash += *speed * dt;
        }
    }
}

/// Le champignon dont le chapeau est touché en `at`.
pub fn cap_at(world: &World, at: V) -> Option<usize> {
    (world.mushrooms.iter()).position(|m| {
        let d = at - m.cap();
        d.x.abs() < m.radius + 0.1 && d.y > -0.1 && d.y < m.dome() + 0.1
    })
}

/// Une lueur ronde.
struct Halo {
    at: Vec2,
    r: f32,
    color: Color,
    /// Force, de 0 à 1 ou un peu plus.
    k: f32,
}

/// Dessine ce que fait `light` par transparence, sans que la page, blanche, ne
/// se voie à travers le canevas.
fn glowing(light: impl FnOnce()) {
    static GLOW: OnceLock<Material> = OnceLock::new();
    let glow = GLOW.get_or_init(|| paint::material(miniquad::BlendValue::SourceAlpha, false));
    glow.set_uniform("Tint", Vec4::ONE);
    gl_use_material(glow);
    light();
    gl_use_default_material();
}

fn halos(pen: Pen, all: impl Iterator<Item = Halo>) {
    glowing(|| {
        for h in all {
            let k = h.k.clamp(0.0, 1.3);
            for (part, alpha) in [(1.0, 0.16), (0.6, 0.22)] {
                pen.dot(h.at, h.r * part, fade(h.color, alpha * k));
            }
        }
    });
}

/// Le fond, derrière tout le reste. À dessiner avant le monde ; laisse la
/// caméra par défaut.
pub fn background(world: &World, view: View) {
    if !is_here(world) {
        return;
    }
    let (sw, sh) = (screen_width(), screen_height());
    set_default_camera();
    const BANDS: usize = 72;
    // Le dégradé suit la caméra : sombre sous la voûte, clair au sol.
    let height = view.width * sh / sw;
    for i in 0..BANDS {
        let (y0, y1) = (i as f32 / BANDS as f32, (i + 1) as f32 / BANDS as f32);
        let y = view.center.y + (0.5 - y0) * height;
        let k = ((HORIZON + 22.0 - y) / 24.0).clamp(0.0, 1.0);
        let color = if k < 0.5 {
            mix(AIR[0], AIR[1], k * 2.0)
        } else {
            mix(AIR[1], AIR[2], k * 2.0 - 1.0)
        };
        draw_rectangle(0.0, y0 * sh, sw, (y1 - y0) * sh + 1.0, color);
    }
    way_out(world, layer(world, view, 0.15));
    row(world, layer(world, view, 0.3), 0);
    row(world, layer(world, view, 0.55), 1);
    set_default_camera();
}

/// Au bout du tunnel : le jour, et Collines.
fn way_out(world: &World, view: View) {
    set_camera(&view.camera());
    let pen = Pen::world(view.px());
    let side = hash(world.seed as i32, 105) - 0.5;
    let c = vec2(middle(world) + 24.0 * side, HORIZON - 3.0);
    let (half, tall) = (8.5, 18.0);
    let arch = |x: f32, grow: f32| {
        let u = ((x - c.x) / (half + grow)).abs().min(1.0);
        c.y + (tall + grow) * (1.0 - u.powf(2.6)).powf(0.45)
    };
    let step = 0.25_f32.max(view.px() * 2.0);
    let light = rgb(0xe9f3dc);
    glowing(|| {
        for (grow, alpha) in [(7.0, 0.16), (3.5, 0.22)] {
            let edges = |x: f32| (arch(x, grow), c.y);
            let (x0, x1) = (c.x - half - grow, c.x + half + grow);
            strip(x0, x1, step, edges, fade(light, alpha));
        }
    });
    let (x0, x1) = (c.x - half, c.x + half);
    strip(x0, x1, step, |x| (arch(x, 0.0), c.y), rgb(0xcfe6df));
    pen.dot(c + vec2(3.4, 12.4), 1.5, rgb(0xfff4d2));
    for (x, y, r) in [(-3.6, 12.2, 0.8), (-2.7, 12.7, 1.0), (-1.7, 12.2, 0.8)] {
        pen.dot(c + vec2(x, y), r, WHITE);
    }
    let far = |x: f32| c.y + 7.2 + 1.2 * ((x - c.x) * 0.24 + 1.2).sin();
    let near = |x: f32| c.y + 5.4 + 1.2 * ((x - c.x) * 0.27 - 0.9).sin();
    strip(
        x0,
        x1,
        step,
        |x| (far(x).min(arch(x, 0.0)), c.y),
        rgb(0xb7ccb5),
    );
    let foot = vec2(c.x + 4.2, near(c.x + 4.2) - 0.1);
    pen.stroke(&[foot, foot + vec2(0.0, 1.8)], 0.3, rgb(0x9a7a5f));
    for (x, y, r) in [(-0.7, 2.2, 0.8), (0.1, 2.9, 0.95), (0.8, 2.2, 0.75)] {
        pen.dot(foot + vec2(x, y), r, rgb(0xa3bd80));
    }
    strip(
        x0,
        x1,
        step,
        |x| (near(x).min(arch(x, 0.0)), c.y),
        rgb(0xb2c088),
    );
}

/// Un rang de colonnes, avec son sol et son plafond, à plat.
fn row(world: &World, view: View, n: usize) {
    set_camera(&view.camera());
    let color = ROWS[n];
    let salt = world.seed as i32 + 50 * n as i32;
    let o = hash(salt, 106) * TAU;
    let (low, high) = (HORIZON + 0.5 - 1.5 * n as f32, HORIZON + 20.5 + n as f32);
    let floor = |x: f32| low + 0.9 * (x * 0.3 + o).sin() + 0.5 * (x * 0.8 + o * 2.0).sin();
    let roof = |x: f32| high + 0.8 * (x * 0.27 + o * 3.0).sin() + 0.5 * (x * 0.9 + o).sin();
    let (x0, x1) = view.span();
    let step = 0.5_f32.max(view.px() * 4.0);
    let (x0, x1) = ((x0 / step).floor() * step, (x1 / step).ceil() * step);
    let (bottom, top) = (view.center.y - view.width, view.center.y + view.width);
    strip(x0, x1, step, |x| (floor(x), bottom), color);
    strip(x0, x1, step, |x| (top, roof(x)), color);
    let gap = 15.0 - 2.0 * n as f32;
    let mid = middle(world);
    let (first, last) = ((x0 - mid) / gap, (x1 - mid) / gap);
    for i in first.floor() as i32 - 1..=last.ceil() as i32 + 1 {
        let x = mid + gap * (i as f32 + 0.6 * hash(salt + i, 107));
        let w = 1.0 + 1.1 * hash(salt + i, 108);
        // Fine au milieu, évasée en haut et en bas.
        const PARTS: usize = 16;
        let at = |j: usize| {
            let u = 2.0 * j as f32 / PARTS as f32 - 1.0;
            let y = (low + high) / 2.0 + u * ((high - low) / 2.0 + 1.0);
            (y, w * (0.6 + 0.4 * u * u + 1.2 * u.powi(6)))
        };
        for j in 0..PARTS {
            let ((ya, a), (yb, b)) = (at(j), at(j + 1));
            let (p, q) = (vec2(x - a, ya), vec2(x + b, yb));
            draw_triangle(p, vec2(x + a, ya), q, color);
            draw_triangle(p, q, vec2(x - b, yb), color);
        }
    }
}

/// La roche claire sous la surface du sol. À dessiner entre son remplissage et
/// son contour.
pub fn floor(world: &World, view: View) {
    let (x0, x1) = view.span();
    let step = 0.35_f32.max(view.px() * 3.0);
    let edges = |x: f32| {
        let y = world.terrain.height_at(x);
        let thick = 2.1 + 0.5 * (x * 0.6).sin() + 0.3 * (x * 1.3).sin();
        (y, y - thick)
    };
    strip(x0, x1, step, edges, EARTH);
}

/// Les cristaux et leur lumière. À dessiner avant les champignons et le sol,
/// qui cachent leur pied.
pub fn crystals_and_glow(world: &World, cavern: &Cavern, px: f32) {
    if !is_here(world) {
        return;
    }
    let pen = Pen::world(px).ink(LINE);
    let t = get_time() as f32;
    let all = crystals(world);
    let glow = |i: usize| {
        let k = cavern.glow.get(i).copied().unwrap_or(ASLEEP);
        k + 0.05 * (t * 1.1 + i as f32 * 1.7).sin()
    };
    let light = |(i, c): (usize, &Crystal)| Halo {
        at: c.at + c.up * c.size,
        r: 2.0 + c.size * 2.6 * (0.5 + glow(i)),
        color: LIT[c.hue],
        k: 0.35 + glow(i),
    };
    halos(pen, all.iter().enumerate().map(light));
    // Un cristal s'efface derrière un archer, qui reste bien lisible.
    let hidden = |c: &Crystal| {
        let near = |a: &ballistic_core::Archer| v(a.pos).distance(c.at) < 1.7;
        world.archers.iter().any(|a| a.is_alive() && near(a))
    };
    for (i, c) in all.iter().enumerate().filter(|(_, c)| !hidden(c)) {
        let k = glow(i).clamp(0.0, 1.0);
        let color = mix(DIM[c.hue], LIT[c.hue], (0.35 + k).min(1.0));
        let color = mix(color, WHITE, 0.35 * k);
        for (lean, long, wide) in [(-0.55, 0.95, 0.26), (0.5, 1.1, 0.28), (-0.04, 1.7, 0.34)] {
            let dir = Vec2::from_angle(lean).rotate(c.up);
            let side = dir.perp();
            let (l, w) = (long * c.size, wide * c.size);
            let at = |x: f32, y: f32| c.at + side * (x * w) + dir * y;
            let shape = [
                at(-0.7, -0.1),
                at(-1.0, l * 0.7),
                at(0.0, l),
                at(1.0, l * 0.7),
                at(0.7, -0.1),
            ];
            pen.shape(&shape, color, 0.0);
            let dark = [
                shape[2],
                shape[3],
                shape[4],
                at(0.2, -0.1),
                at(0.3, l * 0.66),
            ];
            pen.fill(&dark, mix(DIM[c.hue], color, 0.7 * k));
        }
    }
}

/// Les gros champignons, qui s'écrasent sous une flèche et la renvoient. À
/// dessiner avant le sol.
pub fn mushrooms(world: &World, cavern: &Cavern, px: f32) {
    let pen = Pen::world(px).ink(LINE);
    let light = |m: &Mushroom| Halo {
        at: v(m.cap()),
        r: m.radius * 2.1,
        color: rgb(0xffd9a0),
        k: 0.45,
    };
    if !world.mushrooms.is_empty() {
        halos(pen, world.mushrooms.iter().map(light));
    }
    for (i, m) in world.mushrooms.iter().enumerate() {
        let squash = cavern.caps.get(i).map_or(0.0, |c| c.0).clamp(-0.4, 0.4);
        let (r, h) = (
            m.radius * (1.0 - squash * 0.3),
            m.dome() * (1.0 + squash * 0.6),
        );
        let foot = v(m.foot);
        let c = foot + vec2(0.0, m.height * (1.0 + squash * 0.3));
        pen.limb(&[foot - vec2(0.0, 0.3), c], m.radius * 0.4, STEM);
        let mut cap: Vec<Vec2> = (0..=20)
            .map(|k| k as f32 / 20.0 * PI)
            .map(|a| c + vec2(a.cos() * r, a.sin() * h))
            .collect();
        cap.extend((1..8).map(|k| {
            let u = k as f32 / 4.0 - 1.0;
            c + vec2(u * r, -0.12 * r * (1.0 - u * u))
        }));
        pen.shape(&cap, CAP, 0.14 * m.radius);
        for (x, y, q) in [(-0.5, 0.42, 0.13), (0.05, 0.66, 0.17), (0.52, 0.36, 0.11)] {
            pen.dot(c + vec2(x * r, y * h), q * m.radius, SPOTS);
        }
    }
}

/// La voûte et ses stalactites.
pub fn ceiling(world: &World, view: View) {
    let Some(vault) = &world.vault else {
        return;
    };
    let px = view.px();
    let pen = Pen::world(px).ink(LINE);
    let t = get_time() as f32;
    let up = |x: f32| vault.height_at(x);
    let hangs =
        |s: StalactiteState| matches!(s, StalactiteState::Hanging | StalactiteState::Shaking(_));
    for s in &world.stalactites {
        let shake = match s.state {
            StalactiteState::Broken => continue,
            StalactiteState::Shaking(_) => 0.09 * (t * 70.0).sin(),
            _ => 0.0,
        };
        let tip = vec2(s.x + shake, s.tip());
        // Accrochée, son haut est caché par la voûte.
        let root = |x: f32| {
            if hangs(s.state) {
                up(x) + 0.4
            } else {
                s.root - s.drop
            }
        };
        let (a, b) = (s.x - s.half, s.x + s.half);
        let slope = s.half / s.length;
        let shape = [
            vec2(a + shake, root(a)),
            tip + vec2(-0.1, 0.1 / slope.max(0.1)),
            tip,
            tip + vec2(0.1, 0.1 / slope.max(0.1)),
            vec2(b + shake, root(b)),
        ];
        pen.shape(&shape, EARTH, 0.25);
    }
    let (x0, x1) = view.span();
    let step = 0.25_f32.max(px * 3.0);
    let (x0, x1) = ((x0 / step).floor() * step, (x1 / step).ceil() * step);
    let top = view.center.y + view.width;
    let skin = |x: f32| up(x) + 1.3 + 0.4 * (x * 0.7).sin();
    strip(x0, x1, step, |x| (skin(x) + px, up(x)), DEEP);
    strip(x0, x1, step, |x| (top.max(skin(x)), skin(x)), EARTH);
    // Le trait s'ouvre là où pend une stalactite.
    let count = ((x1 - x0) / step) as usize;
    let line = 0.12_f32.max(px * 2.0);
    for i in 0..count {
        let (a, b) = (x0 + i as f32 * step, x0 + (i + 1) as f32 * step);
        let open = |x: f32| {
            (world.stalactites.iter()).any(|s| hangs(s.state) && (s.x - x).abs() < s.half * 0.98)
        };
        if open(a) && open(b) {
            continue;
        }
        draw_line(a, up(a), b, up(b), line, LINE);
        pen.dot(vec2(b, up(b)), line / 2.0, LINE);
    }
}

/// Les lucioles, devant le décor.
pub fn fireflies(world: &World, px: f32) {
    if !is_here(world) {
        return;
    }
    let pen = Pen::world(px);
    let t = get_time() as f32;
    let fly = |i: i32| {
        let own = i as f32 * 2.3;
        let x = -8.0 + 116.0 * hash(i, 109) + 2.4 * (t * 0.37 + own).sin();
        let y = world.terrain.height_at(x) + 2.0 + 9.0 * hash(i, 110);
        let at = vec2(x, y + 1.2 * (t * 0.6 + own * 2.0).sin());
        let k = 0.5 + 0.5 * (t * 1.7 + own * 3.0).sin();
        Halo {
            at,
            r: 0.55_f32.max(px * 5.0),
            color: FIREFLY,
            k: 1.3 * k,
        }
    };
    halos(pen, (0..26).map(fly));
    for i in 0..26 {
        pen.dot(fly(i).at, 0.09_f32.max(px * 1.1), rgb(0xfff3c4));
    }
}
