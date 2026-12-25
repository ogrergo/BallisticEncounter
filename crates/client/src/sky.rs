//! Les nuages en boules et la brume. Une flèche qui passe écarte les boules
//! d'un nuage et ouvre un sillage dans la brume, qui se referment ensuite.
//! Pour les yeux seulement, et utilisable sur toutes les cartes.

use crate::hills::hash;
use crate::render::breeze;
use crate::scene::paint::{self, fade};
use crate::style::{mix, Pen};
use crate::view::View;
use ballistic_core::World;
use macroquad::prelude::*;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Hauteur moyenne du sol, pour poser le ciel (voir `Config::ground_base`).
pub const HORIZON: f32 = 10.0;
/// Largeur de vue (m) à laquelle une couche lointaine est à l'échelle du monde.
const REFERENCE: f32 = 110.0;
/// Parallaxe des nuages.
const DEPTH: f32 = 0.3;
/// Les nuages repassent de l'autre côté au bout de cette distance (m).
const CLOUD_LOOP: f32 = 240.0;
/// Nuages : place, hauteur au-dessus du sol, demi-largeur (m). Les bas se
/// voient aussi pendant la visée, les hauts seulement de loin.
const CLOUDS: [(f32, f32, f32); 9] = [
    (6.0, 21.0, 7.5),
    (30.0, 41.0, 9.5),
    (56.0, 25.5, 6.5),
    (86.0, 37.0, 8.0),
    (104.0, 20.0, 6.8),
    (136.0, 42.0, 10.0),
    (152.0, 24.0, 7.8),
    (194.0, 37.5, 8.6),
    (203.0, 19.5, 6.2),
];
/// Les boules d'un nuage : place et rayon, en part de sa demi-largeur.
const PUFFS: [(f32, f32, f32); 5] = [
    (-0.72, 0.0, 0.30),
    (-0.30, 0.20, 0.43),
    (0.27, 0.17, 0.38),
    (0.70, -0.01, 0.29),
    (0.0, -0.06, 0.36),
];
/// Volutes de brume derrière les flèches, puis devant.
const BEHIND: usize = 24;
const BEFORE: usize = 14;
/// Volutes au loin, entre les collines.
const FAR: usize = 14;
/// La brume repasse de l'autre côté au bout de cette distance (m).
const MIST_LOOP: f32 = 170.0;

/// Une boule de nuage ou une volute, écartée de sa place.
#[derive(Clone, Copy, Default)]
struct Pushed {
    off: Vec2,
    vel: Vec2,
    /// Volute : à quel point elle s'est ouverte (0 à 1).
    open: f32,
}

/// Le ciel en mouvement.
#[derive(Clone, Default)]
pub struct Sky {
    /// Chemin fait par le vent depuis le début de la manche.
    blown: f32,
    /// Tour fait par les ailes d'un moulin (rad).
    turned: f32,
    puffs: [[Pushed; PUFFS.len()]; CLOUDS.len()],
    behind: [Pushed; BEHIND],
    before: [Pushed; BEFORE],
}

impl Sky {
    /// Avance d'une image. `view` = ce que montre l'écran, pour savoir devant
    /// quel nuage passe une flèche.
    pub fn update(&mut self, dt: f32, world: &World, view: View) {
        let dt = dt.min(0.05);
        let wind = breeze(world);
        self.blown += wind * dt;
        self.turned -= wind.signum() * dt * (0.2 + 0.9 * wind.abs());
        let arrows: Vec<(Vec2, Vec2)> = (world.arrows.iter())
            .filter(|a| a.is_moving())
            .map(|a| (vec2(a.pos.x, a.pos.y), vec2(a.vel.x, a.vel.y)))
            .collect();

        let far = layer(world, view, DEPTH);
        let zoom = far.width / view.width;
        for (i, cloud) in CLOUDS.iter().enumerate() {
            let center = cloud_at(world, self.blown, cloud);
            for (p, &(a, b, r)) in self.puffs[i].iter_mut().zip(&PUFFS) {
                let home = center + vec2(a, b) * cloud.2;
                for &(at, vel) in &arrows {
                    // La flèche, ramenée dans la couche des nuages.
                    let at = far.center + (at - view.center) * zoom;
                    let away = home + p.off - at;
                    if away.length() < r * cloud.2 + 1.6 {
                        p.vel += (away.normalize_or_zero() * 9.0 + vel * 0.16) * dt * 3.0;
                        p.vel = p.vel.clamp_length_max(2.2);
                    }
                }
                p.vel -= (p.off * 2.2 + p.vel * 1.5) * dt;
                p.off += p.vel * dt;
            }
        }
        for (list, salt) in [(&mut self.behind[..], 0), (&mut self.before[..], 100)] {
            let n = list.len();
            for (i, p) in list.iter_mut().enumerate() {
                let m = volute(world, self.blown, i, n, salt);
                for &(at, vel) in &arrows {
                    let away = m.at + p.off - at;
                    let d = away * vec2(1.0, 1.8);
                    if d.length() < m.width * 0.45 {
                        p.vel += (vel * 0.2 + away.normalize_or_zero() * 6.0) * dt * 2.6;
                        p.vel = p.vel.clamp_length_max(5.0);
                        p.open = (p.open + dt * 5.0).min(0.75);
                    }
                }
                p.vel -= (p.off * 0.7 + p.vel * 1.1) * dt;
                p.off += p.vel * dt;
                p.open = (p.open - dt * 0.22).max(0.0);
            }
        }
    }

    /// Angle des ailes d'un moulin (rad).
    pub fn turned(&self) -> f32 {
        self.turned
    }

    /// Milieu et demi-largeur de l'ombre de chaque nuage au sol.
    pub fn shadows(&self, world: &World) -> impl Iterator<Item = (f32, f32)> {
        let at = |c| (cloud_at(world, self.blown, c).x, c.2 * 1.5);
        CLOUDS.iter().map(at).collect::<Vec<_>>().into_iter()
    }

    /// Les nuages, avec leur propre caméra. `color` = leur couleur, `ink` =
    /// leur contour.
    pub fn clouds(&self, world: &World, view: View, color: Color, dark: Color, ink: Color) {
        let v = layer(world, view, DEPTH);
        let (x0, x1) = v.span();
        set_camera(&v.camera());
        let pen = Pen::world(v.px()).ink(ink);
        let t = get_time() as f32;
        for (i, cloud) in CLOUDS.iter().enumerate() {
            let (c, w) = (cloud_at(world, self.blown, cloud), cloud.2);
            if c.x + 1.3 * w < x0 || c.x - 1.3 * w > x1 {
                continue;
            }
            // Il respire, et ondule un peu.
            let own = i as f32 * 1.7;
            let mut balls = [(Vec2::ZERO, 0.0); PUFFS.len()];
            for (n, ball) in balls.iter_mut().enumerate() {
                let (a, b, r) = PUFFS[n];
                let k = own + n as f32 * 1.3;
                let float = vec2((t * 0.5 + k).sin(), (t * 0.65 + k * 2.0).sin()) * 0.022 * w;
                let grow = 1.0 + 0.03 * (t * 0.7 + k).sin();
                *ball = (
                    c + vec2(a, b) * w + float + self.puffs[i][n].off,
                    r * w * grow,
                );
            }
            pen.blob_with(&balls, color, dark, 0.13 * w);
        }
    }

    /// La brume au loin, dans la couche `v`, dont la caméra est déjà en place ;
    /// `amount` de 0 à 1.
    pub fn far_mist(&self, world: &World, v: View, amount: f32) {
        let puffs = (0..FAR).map(|i| {
            let x = (i as f32 + 0.9 * hash(i as i32, 141)) / FAR as f32 * MIST_LOOP;
            Volute {
                at: vec2(
                    around(world, x + self.blown * 0.5, MIST_LOOP),
                    HORIZON + 4.0 + 7.0 * hash(i as i32, 142),
                ),
                width: 20.0 + 11.0 * hash(i as i32, 143),
                strength: 0.45 + 0.35 * hash(i as i32, 144),
                salt: i as i32 + 200,
            }
        });
        draw_mist(world, puffs.map(|m| (m, Pushed::default())), v, amount);
    }

    /// La brume du premier plan, caméra du monde en place : derrière les
    /// flèches, puis devant (`front`).
    pub fn mist(&self, world: &World, view: View, front: bool, amount: f32) {
        let (list, salt) = if front {
            (&self.before[..], 100)
        } else {
            (&self.behind[..], 0)
        };
        let n = list.len();
        let puffs =
            (list.iter().enumerate()).map(|(i, &p)| (volute(world, self.blown, i, n, salt), p));
        draw_mist(world, puffs, view, amount * if front { 0.6 } else { 1.0 });
    }
}

/// Vue d'une couche lointaine : elle glisse et grossit `k` fois moins que le
/// premier plan, et son horizon reste à la hauteur du vrai sol.
pub fn layer(world: &World, view: View, k: f32) -> View {
    let middle = middle(world);
    let width = REFERENCE * (view.width / REFERENCE).powf(k);
    View {
        center: vec2(
            middle + (view.center.x - middle) * k,
            HORIZON + (view.center.y - HORIZON) * width / view.width,
        ),
        width,
    }
}

/// Milieu de la carte (m).
pub fn middle(world: &World) -> f32 {
    (world.terrain.min_x() + world.terrain.max_x()) / 2.0
}

/// Ramène `x` sur une boucle de longueur `span` centrée sur la carte.
fn around(world: &World, x: f32, span: f32) -> f32 {
    middle(world) - span / 2.0 + x.rem_euclid(span)
}

fn cloud_at(world: &World, blown: f32, &(x, y, _): &(f32, f32, f32)) -> Vec2 {
    let shift = hash(world.seed as i32, 23) * CLOUD_LOOP;
    vec2(
        around(world, x + shift + blown * 1.6, CLOUD_LOOP),
        HORIZON + y,
    )
}

/// Une volute de brume à sa place.
struct Volute {
    at: Vec2,
    width: f32,
    strength: f32,
    salt: i32,
}

/// La volute `i` sur `n` du premier plan : plus nombreuses en hauteur, là où
/// passent les tirs en cloche.
fn volute(world: &World, blown: f32, i: usize, n: usize, salt: i32) -> Volute {
    let own = |k: u32| hash(i as i32 + salt, k);
    let x = (i as f32 + 0.9 * own(151)) / n as f32 * MIST_LOOP;
    let speed = 0.6 + 0.8 * own(152);
    // Une sur trois traîne près du sol.
    let high = if i.is_multiple_of(3) {
        2.5 + 5.0 * own(153)
    } else {
        12.0 + 24.0 * own(153)
    };
    Volute {
        at: vec2(
            around(world, x + blown * 1.7 * speed, MIST_LOOP),
            HORIZON + high,
        ),
        width: 15.0 + 11.0 * own(154),
        strength: 0.4 + 0.3 * own(155),
        salt: i as i32 + salt,
    }
}

/// Dessine des volutes ; `view` = ce que montre la caméra en place.
fn draw_mist(
    world: &World,
    puffs: impl Iterator<Item = (Volute, Pushed)>,
    view: View,
    amount: f32,
) {
    if amount <= 0.01 {
        return;
    }
    let mist = MIST.get_or_init(Mist::new);
    let t = get_time() as f32;
    let (x0, x1) = view.span();
    let loop_start = middle(world) - MIST_LOOP / 2.0;
    mist.material.set_uniform("Tint", Vec4::ONE);
    gl_use_material(&mist.material);
    for (m, p) in puffs {
        let breath = 1.0 + 0.06 * (t * 0.35 + hash(m.salt, 156) * TAU).sin();
        let size = vec2(
            m.width * breath * (1.0 + p.open * 0.25),
            m.width * 0.42 * (2.0 - breath),
        );
        let at = m.at + p.off - size / 2.0;
        // Une volute apparaît et disparaît en fondu aux deux bouts de sa boucle.
        let left = (m.at.x - loop_start).rem_euclid(MIST_LOOP) / MIST_LOOP;
        let ends = (left.min(1.0 - left) * 14.0).min(1.0);
        let alpha = m.strength * amount * (1.0 - p.open) * ends;
        if alpha < 0.01 || at.x > x1 || at.x + size.x < x0 {
            continue;
        }
        let params = DrawTextureParams {
            dest_size: Some(size),
            // L'axe y du monde monte.
            flip_y: true,
            ..Default::default()
        };
        let puff = &mist.puffs[(hash(m.salt, 157) * mist.puffs.len() as f32) as usize];
        draw_texture_ex(puff, at.x, at.y, fade(WHITE, alpha), params);
    }
    gl_use_default_material();
}

/// Les images de brume, faites une seule fois, et de quoi les dessiner sans
/// rendre le canevas transparent.
struct Mist {
    puffs: Vec<Texture2D>,
    material: Material,
}

static MIST: OnceLock<Mist> = OnceLock::new();

impl Mist {
    fn new() -> Self {
        Self {
            puffs: (0..5).map(puff_texture).collect(),
            material: paint::material(miniquad::BlendValue::SourceAlpha, false),
        }
    }
}

/// Une volute : une densité tirée d'un bruit fractal, éclairée en suivant la
/// lumière à travers la matière, d'en haut à gauche.
fn puff_texture(salt: i32) -> Texture2D {
    const W: usize = 144;
    const H: usize = 84;
    let smooth = |k: f32| {
        let k = k.clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let noise = |x: f32, y: f32| {
        let (i, j) = (x.floor(), y.floor());
        let at = |a: f32, b: f32| hash((i + a) as i32 * 157 + (j + b) as i32, salt as u32 + 160);
        let (u, v) = (smooth(x - i), smooth(y - j));
        let row = |b: f32| at(0.0, b) + (at(1.0, b) - at(0.0, b)) * u;
        row(0.0) + (row(1.0) - row(0.0)) * v
    };
    let mut density = vec![0.0_f32; W * H];
    for y in 0..H {
        for x in 0..W {
            let (u, v) = (x as f32 / W as f32, y as f32 / H as f32);
            let edge = 1.0 - vec2(u - 0.5, v - 0.5).length() * 2.0;
            if edge <= 0.0 {
                continue;
            }
            let (mut n, mut part, mut scale) = (0.0, 0.5, 5.0);
            for octave in 0..5 {
                n += part * noise(u * scale + octave as f32 * 9.0, v * scale * 0.8);
                part *= 0.5;
                scale *= 2.05;
            }
            density[y * W + x] = smooth(edge * 1.5) * smooth((n + edge * 0.42 - 0.42) / 0.42);
        }
    }
    let (low, high) = (
        Color::from_rgba(205, 216, 222, 255),
        Color::from_rgba(255, 250, 238, 255),
    );
    let mut image = Image::gen_image_color(W as u16, H as u16, Color::new(1.0, 1.0, 1.0, 0.0));
    for y in 0..H {
        for x in 0..W {
            let shadow: f32 = (1..8)
                .filter(|k| x >= k * 2 && y >= k * 4)
                .map(|k| density[(y - k * 4) * W + x - k * 2])
                .sum();
            let color = mix(low, high, (-0.42 * shadow).exp());
            let alpha = density[y * W + x] * 0.92;
            image.set_pixel(x as u32, y as u32, fade(color, alpha));
        }
    }
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Linear);
    texture
}

#[cfg(test)]
mod tests {
    use super::*;
    use ballistic_core::{ArrowKind, Config, Shot, Vec2 as V};

    #[test]
    fn an_arrow_pushes_a_cloud_which_then_closes() {
        let cfg = Config::default();
        let mut world = World::duel(3, &cfg);
        world.arrow_kind = Some(ArrowKind::Normal);
        let view = View {
            center: vec2(50.0, 40.0),
            width: 110.0,
        };
        let mut sky = Sky::default();
        let far = layer(&world, view, DEPTH);
        world.launch(
            0,
            Shot {
                angle: 1.0,
                power: 1.0,
            },
            &cfg,
        );
        let widest = |sky: &Sky| {
            let puffs = sky.puffs.iter().flatten();
            puffs.map(|p| p.off.length()).fold(0.0, f32::max)
        };
        // Loin de tout nuage, rien ne bouge.
        world.arrows[0].pos = V::new(-900.0, -900.0);
        sky.update(0.016, &world, view);
        assert_eq!(widest(&sky), 0.0);
        // Elle traverse un nuage : la même place à l'écran.
        for step in -20..20 {
            let c = cloud_at(&world, sky.blown, &CLOUDS[0]);
            let at = view.center + (c - far.center) * view.width / far.width;
            world.arrows[0].pos = V::new(at.x + step as f32 * 0.6, at.y);
            world.arrows[0].vel = V::new(36.0, 0.0);
            sky.update(0.016, &world, view);
        }
        assert!(widest(&sky) > 0.3, "écarté de {} m", widest(&sky));
        world.arrows.clear();
        for _ in 0..600 {
            sky.update(0.016, &world, view);
        }
        assert!(widest(&sky) < 0.05, "resté écarté de {} m", widest(&sky));
    }
}
