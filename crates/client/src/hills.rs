//! Le décor de la carte Collines, en « Carnet rond » : ciel, soleil, nuages,
//! collines lointaines et moulin en parallaxe, herbe au vent, ombre des
//! nuages. La lumière change à chaque manche.
//!
//! Tout est cosmétique : rien ici ne touche à la partie, et tout se déduit de
//! la graine de la carte et de l'heure.

use crate::render::breeze;
use crate::style::{mix, rgb, Pen};
use crate::view::View;
use ballistic_core::{MapKind, World};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Contour adouci de ce qui est loin.
const FAR_INK: Color = rgb(0x8fa39a);
const GRASS: Color = rgb(0x8aa566);
const PETALS: [Color; 3] = [rgb(0xfffaf0), rgb(0xf0b3a6), rgb(0xf7d584)];
/// Hauteur moyenne du sol, pour poser le décor lointain (voir `Config::ground_base`).
const HORIZON: f32 = 10.0;
/// Largeur de vue (m) à laquelle le décor lointain est à l'échelle du monde.
const REFERENCE: f32 = 110.0;
/// Les nuages repassent de l'autre côté au bout de cette distance (m).
const CLOUD_LOOP: f32 = 240.0;
/// Nuages : place, hauteur au-dessus du sol, demi-largeur (m).
const CLOUDS: [(f32, f32, f32); 7] = [
    (6.0, 40.0, 7.5),
    (44.0, 30.0, 6.0),
    (78.0, 42.0, 8.5),
    (112.0, 32.0, 6.5),
    (146.0, 39.0, 8.0),
    (182.0, 29.0, 6.0),
    (214.0, 43.0, 7.5),
];

/// La lumière d'une manche.
#[derive(Clone, Copy)]
struct Light {
    /// Ciel, du haut vers l'horizon.
    sky: [Color; 3],
    sun: Option<Color>,
    /// Multiplie les couleurs du décor.
    tint: Color,
    /// Brume : les lointains se fondent dans le ciel (0 à 1).
    haze: f32,
    rain: bool,
}

/// Plein jour (une manche sur deux environ), fin d'après-midi, petite pluie,
/// matin brumeux.
fn light(world: &World) -> Light {
    match (hash(world.seed as i32, 11) * 5.0) as u32 {
        2 => Light {
            sky: [rgb(0xc9d6dc), rgb(0xf4e2d0), rgb(0xfcebcb)],
            sun: Some(rgb(0xfddfae)),
            tint: rgb(0xfff3e4),
            haze: 0.1,
            rain: false,
        },
        3 => Light {
            sky: [rgb(0xb4c4ca), rgb(0xccd8d6), rgb(0xdfe4dc)],
            sun: None,
            tint: rgb(0xe8eef0),
            haze: 0.25,
            rain: true,
        },
        4 => Light {
            sky: [rgb(0xc6d6dc), rgb(0xe7e6e2), rgb(0xf5e6dc)],
            sun: Some(rgb(0xfff0dc)),
            tint: rgb(0xf3f2f3),
            haze: 0.5,
            rain: false,
        },
        _ => Light {
            sky: [rgb(0xbfdadb), rgb(0xe4ecdd), rgb(0xfaeed6)],
            sun: Some(rgb(0xfff4d2)),
            tint: WHITE,
            haze: 0.0,
            rain: false,
        },
    }
}

impl Light {
    fn on(&self, c: Color) -> Color {
        Color::new(c.r * self.tint.r, c.g * self.tint.g, c.b * self.tint.b, 1.0)
    }

    /// Couleur d'un objet lointain.
    fn far(&self, c: Color) -> Color {
        mix(self.on(c), self.sky[2], self.haze)
    }

    /// Couleur du ciel à la hauteur `k` (0 = haut de l'écran, 1 = bas).
    fn sky_at(&self, k: f32) -> Color {
        if k < 0.55 {
            mix(self.sky[0], self.sky[1], k / 0.55)
        } else {
            mix(self.sky[1], self.sky[2], ((k - 0.55) / 0.35).min(1.0))
        }
    }
}

/// La carte a-t-elle ce décor ?
pub fn is_here(world: &World) -> bool {
    world.map == MapKind::Hills
}

/// Couleur du sol.
pub fn ground_color(world: &World) -> Color {
    light(world).on(rgb(0xb2c088))
}

/// Teinte une couleur du décor avec la lumière de la manche.
pub fn tint(world: &World, c: Color) -> Color {
    if is_here(world) {
        light(world).on(c)
    } else {
        c
    }
}

/// Petit hasard fixe, de 0 à 1.
pub fn hash(i: i32, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65536.0
}

/// Vue d'une couche lointaine : elle glisse et grossit `k` fois moins que le
/// premier plan, et son horizon reste à la hauteur du vrai sol.
fn layer(world: &World, view: View, k: f32) -> View {
    let middle = (world.terrain.min_x() + world.terrain.max_x()) / 2.0;
    let width = REFERENCE * (view.width / REFERENCE).powf(k);
    View {
        center: vec2(
            middle + (view.center.x - middle) * k,
            HORIZON + (view.center.y - HORIZON) * width / view.width,
        ),
        width,
    }
}

/// Le fond, derrière tout le reste. À dessiner avant le monde ; laisse la
/// caméra par défaut.
pub fn background(world: &World, view: View) {
    if !is_here(world) {
        return;
    }
    let light = light(world);
    let t = get_time() as f32;
    let wind = breeze(world);
    let (sw, sh) = (screen_width(), screen_height());
    set_default_camera();
    const BANDS: usize = 72;
    for i in 0..BANDS {
        let (y0, y1) = (i as f32 / BANDS as f32, (i + 1) as f32 / BANDS as f32);
        // Un pixel de plus, pour qu'aucun trait ne passe entre deux bandes.
        draw_rectangle(0.0, y0 * sh, sw, (y1 - y0) * sh + 1.0, light.sky_at(y0));
    }
    let middle = (world.terrain.min_x() + world.terrain.max_x()) / 2.0;

    if let Some(sun) = light.sun {
        let v = layer(world, view, 0.15);
        set_camera(&v.camera());
        Pen::world(v.px()).dot(vec2(middle + 24.0, HORIZON + 35.0), 3.6, sun);
    }
    if light.rain {
        set_default_camera();
        rain(&light, wind, t);
    }

    let v = layer(world, view, 0.5);
    set_camera(&v.camera());
    let pen = far_pen(v, &light);
    for (i, &(x, y, w)) in CLOUDS.iter().enumerate() {
        let x = cloud_x(world, x, wind, t);
        let bob = |k: f32| 1.0 + 0.02 * (t * 0.7 + k + i as f32).sin();
        let balls = [
            (-0.72, 0.0, 0.30),
            (-0.30, 0.20, 0.43),
            (0.27, 0.17, 0.38),
            (0.70, -0.01, 0.29),
            (0.0, -0.06, 0.36),
        ]
        .map(|(a, b, r)| (vec2(x + a * w, HORIZON + y + b * w), r * w * bob(a * 9.0)));
        // Les nuages gardent presque leur blanc, même par temps gris.
        pen.blob(&balls, mix(light.on(WHITE), WHITE, 0.6), 0.1 * w);
    }

    // Deux rangs de collines, à plat ; le moulin est posé sur le premier.
    for (k, rise, amp, freq, color) in [
        (0.35, 6.0, 2.6, 0.045, rgb(0xc9d9d2)),
        (0.55, 2.8, 2.0, 0.07, rgb(0xb7ccb5)),
    ] {
        let v = layer(world, view, k);
        set_camera(&v.camera());
        let phase = hash(world.seed as i32, 21) * TAU + freq * 70.0;
        let crest = |x: f32| {
            let u = (x - middle) * freq;
            HORIZON + rise + amp * (u + phase).sin() + amp * 0.4 * (u * 2.3 + phase * 2.0).sin()
        };
        if k < 0.5 {
            let x = middle + (hash(world.seed as i32, 22) - 0.5) * 30.0;
            mill(far_pen(v, &light), &light, vec2(x, crest(x)), wind, t);
        }
        let color = light.far(color);
        let (x0, x1) = v.span();
        let bottom = v.center.y - v.width;
        let step = 1.5;
        let mut x = (x0 / step).floor() * step;
        while x < x1 {
            let (a, b) = (vec2(x, crest(x)), vec2(x + step, crest(x + step)));
            draw_triangle(a, b, vec2(b.x, bottom), color);
            draw_triangle(a, vec2(b.x, bottom), vec2(a.x, bottom), color);
            x += step;
        }
    }
    set_default_camera();
}

fn far_pen(v: View, light: &Light) -> Pen {
    Pen::world(v.px()).ink(light.far(FAR_INK))
}

/// Abscisse d'un nuage, poussé lentement par le vent.
fn cloud_x(world: &World, x: f32, wind: f32, t: f32) -> f32 {
    let middle = (world.terrain.min_x() + world.terrain.max_x()) / 2.0;
    let shift = hash(world.seed as i32, 23) * CLOUD_LOOP;
    middle - CLOUD_LOOP / 2.0 + (x + shift + t * wind * 0.9).rem_euclid(CLOUD_LOOP)
}

/// Un moulin dont les ailes suivent le vent ; `foot` = son pied.
fn mill(pen: Pen, light: &Light, foot: Vec2, wind: f32, t: f32) {
    const K: f32 = 1.6;
    let at = |x: f32, y: f32| foot + vec2(x, y) * K;
    let c = |hex: u32| light.far(rgb(hex));
    let hub = at(0.0, 4.5);
    pen.shape(
        &[
            at(-1.05, -1.0),
            at(-0.66, 4.3),
            at(0.66, 4.3),
            at(1.05, -1.0),
        ],
        c(0xeceee3),
        0.25 * K,
    );
    let roof: Vec<Vec2> = (0..=10)
        .map(|i| i as f32 / 10.0 * PI)
        .map(|a| at(0.0, 4.25) + Vec2::from_angle(a) * 0.85 * K)
        .collect();
    pen.shape(&roof, c(0xd9b08e), 0.12 * K);
    let turn = 0.4 - wind.signum() * t * (0.2 + 0.9 * wind.abs());
    for i in 0..4 {
        let d = Vec2::from_angle(turn + i as f32 * FRAC_PI_2);
        let n = d.perp();
        let p = |a: f32, b: f32| hub + (d * a + n * b) * K;
        pen.shape(
            &[p(0.0, -0.07), p(3.0, -0.07), p(3.0, 0.55), p(0.8, 0.55)],
            c(0xfbf8ec),
            0.0,
        );
    }
    pen.blob(&[(hub, 0.2 * K)], c(0xd9b08e), 0.0);
}

/// Petite pluie, en traits fins derrière le premier plan (écran).
fn rain(light: &Light, wind: f32, t: f32) {
    let (sw, sh) = (screen_width(), screen_height());
    let len = sh * 0.03;
    for i in 0..90 {
        let speed = sh * (0.7 + 0.3 * hash(i, 31));
        let span = sh + len;
        let y = (hash(i, 32) * span + t * speed) % span - len;
        let x = (hash(i, 33) * sw + wind * 0.3 * y).rem_euclid(sw);
        let color = mix(light.sky_at(y / sh), WHITE, 0.55);
        draw_line(x, y, x + wind * 0.3 * len, y + len, 1.5, color);
    }
}

/// L'herbe et les fleurs, à dessiner avant le sol, qui cache leur pied.
pub fn grass(world: &World, view: View) {
    if !is_here(world) {
        return;
    }
    let light = light(world);
    let pen = Pen::world(view.px());
    let t = get_time() as f32;
    let wind = breeze(world);
    let (x0, x1) = view.span();
    const STEP: f32 = 1.25;
    let color = light.on(GRASS);
    let width = (0.08_f32).max(view.px() * 1.3);
    let first = (x0 / STEP).floor() as i32 - 1;
    for i in first..=(x1 / STEP).ceil() as i32 + 1 {
        // Des touffes par groupes, avec des trous entre eux.
        let clump = (i as f32 * 0.42 + hash(world.seed as i32, 41) * 9.0).sin();
        let x = (i as f32 + hash(i, 42) * 0.7) * STEP;
        let stony = world.rock_zones.iter().any(|&(a, b)| x > a && x < b);
        let wet = world.pond.is_some_and(|p| p.near(x, 0.2));
        if clump < -0.1 || stony || wet {
            continue;
        }
        let gust = wind * (0.75 + 0.35 * (x * 0.13 * wind.signum() - t * 1.3).sin());
        let sway = gust * 0.55 + 0.05 * (t * 4.0 + i as f32).sin();
        let tall = 0.45 + 0.35 * hash(i, 43);
        let mut top = Vec2::ZERO;
        for b in -1_i32..=1 {
            let lean = b as f32 * 0.32 + sway;
            let h = tall * (1.0 - 0.18 * b.abs() as f32);
            let foot_x = x + b as f32 * 0.14;
            let foot = vec2(foot_x, world.terrain.height_at(foot_x) - 0.08);
            // Un brin qui se courbe de plus en plus vers sa pointe.
            let bend = |k: f32| foot + vec2((lean * k).sin(), (lean * k).cos()) * (h * k);
            let tip = bend(1.0);
            pen.stroke(&[foot, bend(0.4), bend(0.7), tip], width, color);
            if b == 0 {
                top = tip;
            }
        }
        if hash(i, 44) < 0.16 {
            let petal = PETALS[(hash(i, 45) * 3.0) as usize % 3];
            pen.blob(&[(top, 0.13)], light.on(petal), 0.0);
        }
    }
}

/// L'ombre des nuages, qui glisse sur le sol en suivant le relief. À dessiner
/// juste après le remplissage du sol.
pub fn cloud_shadows(world: &World, view: View) {
    let color = mix(ground_color(world), rgb(0x5c704a), 0.16);
    let (wind, t) = (breeze(world), get_time() as f32);
    let (x0, x1) = view.span();
    for &(x, _, w) in &CLOUDS {
        let (c, half) = (cloud_x(world, x, wind, t), w * 1.5);
        if c + half < x0 || c - half > x1 {
            continue;
        }
        const N: usize = 24;
        let edge = |i: usize| {
            let u = i as f32 / N as f32 * 2.0 - 1.0;
            let top = vec2(c + u * half, world.terrain.height_at(c + u * half));
            (top, top - vec2(0.0, 2.2 * (1.0 - u * u).max(0.0).sqrt()))
        };
        for i in 0..N {
            let ((a, d), (b, e)) = (edge(i), edge(i + 1));
            draw_triangle(a, b, e, color);
            draw_triangle(a, e, d, color);
        }
    }
}
