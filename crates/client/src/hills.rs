//! Le décor de la carte Collines, en « Carnet rond » : ciel, soleil, nuages,
//! collines lointaines et moulin en parallaxe, herbe au vent, ombre des
//! nuages. La lumière change à chaque manche.
//!
//! Tout est cosmétique : rien ici ne touche à la partie, et tout se déduit de
//! la graine de la carte et de l'heure.

use crate::effects::Effects;
use crate::render::breeze;
use crate::sky::{layer, middle, HORIZON};
use crate::style::{self, mix, rgb, Pen};
use crate::view::View;
pub use ballistic_core::hash;
use ballistic_core::{MapKind, World, TUFT_STEP};
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Contour adouci de ce qui est loin.
const FAR_INK: Color = rgb(0x8fa39a);
const GRASS: Color = rgb(0x8aa566);
const PETALS: [Color; 3] = [rgb(0xfffaf0), rgb(0xf0b3a6), rgb(0xf7d584)];
/// La lumière d'une manche.
#[derive(Clone, Copy)]
struct Light {
    /// Ciel, du haut vers l'horizon.
    sky: [Color; 3],
    sun: Option<Color>,
    /// Multiplie les couleurs du décor.
    tint: Color,
    /// Les lointains se fondent dans le ciel (0 à 1).
    haze: f32,
    /// Volutes de brume (0 à 1).
    mist: f32,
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
            mist: 0.4,
            rain: false,
        },
        3 => Light {
            sky: [rgb(0xb4c4ca), rgb(0xccd8d6), rgb(0xdfe4dc)],
            sun: None,
            tint: rgb(0xe8eef0),
            haze: 0.25,
            mist: 0.55,
            rain: true,
        },
        4 => Light {
            sky: [rgb(0xc6d6dc), rgb(0xe7e6e2), rgb(0xf5e6dc)],
            sun: Some(rgb(0xfff0dc)),
            tint: rgb(0xf3f2f3),
            haze: 0.4,
            mist: 1.0,
            rain: false,
        },
        _ => Light {
            sky: [rgb(0xbfdadb), rgb(0xe4ecdd), rgb(0xfaeed6)],
            sun: Some(rgb(0xfff4d2)),
            tint: WHITE,
            haze: 0.0,
            mist: 0.25,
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

/// Pleut-il pendant cette manche ?
pub fn is_rainy(world: &World) -> bool {
    light(world).rain
}

/// La touffe numéro `i` porte-t-elle une fleur ?
pub fn has_flower(i: i32) -> bool {
    hash(i, 44) < 0.16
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

/// Le fond, derrière tout le reste. À dessiner avant le monde ; laisse la
/// caméra par défaut.
pub fn background(world: &World, effects: &Effects, view: View) {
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
    let middle = middle(world);

    if let Some(sun) = light.sun {
        let v = layer(world, view, 0.15);
        set_camera(&v.camera());
        Pen::world(v.px()).dot(vec2(middle + 24.0, HORIZON + 35.0), 3.6, sun);
    }
    if light.rain {
        set_default_camera();
        rain(&light, wind, t);
    }

    // Les nuages gardent presque leur blanc, même par temps gris.
    let white = mix(light.on(WHITE), WHITE, 0.7);
    let dark = light.on(rgb(0xdfe7ea));
    (effects.sky).clouds(world, view, white, dark, light.far(FAR_INK));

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
            let foot = vec2(x, crest(x));
            mill(far_pen(v, &light), &light, foot, effects.sky.turned());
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
        // La brume dort entre les deux rangs de collines.
        if k < 0.5 {
            effects.sky.far_mist(world, v, light.mist);
        }
    }
    set_camera(&view.camera());
    effects.sky.mist(world, view, false, light.mist);
    set_default_camera();
}

/// La brume devant les flèches. À dessiner après elles, avant l'interface ;
/// la caméra du monde est en place.
pub fn foreground(world: &World, effects: &Effects, view: View) {
    if is_here(world) {
        let amount = light(world).mist;
        effects.sky.mist(world, view, true, amount);
    }
}

fn far_pen(v: View, light: &Light) -> Pen {
    Pen::world(v.px()).ink(light.far(FAR_INK))
}

/// Un moulin ; `foot` = son pied, `turned` = angle de ses ailes.
fn mill(pen: Pen, light: &Light, foot: Vec2, turned: f32) {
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
    for i in 0..4 {
        let d = Vec2::from_angle(0.4 + turned + i as f32 * FRAC_PI_2);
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

/// L'herbe et les fleurs, à dessiner avant le sol, qui cache leur pied. Une
/// touffe brûlée n'est plus que quelques tiges noires qui ne bougent presque
/// plus.
pub fn grass(world: &World, effects: &Effects, view: View) {
    if !is_here(world) {
        return;
    }
    let light = light(world);
    let pen = Pen::world(view.px());
    let t = get_time() as f32;
    let wind = breeze(world);
    let (x0, x1) = view.span();
    let color = light.on(GRASS);
    let width = (0.08_f32).max(view.px() * 1.3);
    let char = light.on(style::CHAR);
    let first = (x0 / TUFT_STEP).floor() as i32 - 1;
    for i in first..=(x1 / TUFT_STEP).ceil() as i32 + 1 {
        let Some(x) = world.tuft(i) else {
            continue;
        };
        let burnt = effects.grass_burnt(world, i);
        let color = mix(color, char, (burnt * 1.6).min(1.0));
        let gust = wind * (0.75 + 0.35 * (x * 0.13 * wind.signum() - t * 1.3).sin());
        let sway = (gust * 0.55 + 0.05 * (t * 4.0 + i as f32).sin()) * (1.0 - 0.85 * burnt);
        let tall = (0.45 + 0.35 * hash(i, 43)) * (1.0 - 0.45 * burnt);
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
        if has_flower(i) && burnt < 0.3 {
            let petal = PETALS[(hash(i, 45) * 3.0) as usize % 3];
            pen.blob(&[(top, 0.13)], light.on(petal), 0.0);
        }
    }
}

/// L'ombre des nuages, qui glisse sur le sol en suivant le relief. À dessiner
/// juste après le remplissage du sol.
pub fn cloud_shadows(world: &World, effects: &Effects, view: View) {
    let color = mix(ground_color(world), rgb(0x5c704a), 0.16);
    let (x0, x1) = view.span();
    for (c, half) in effects.sky.shadows(world) {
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
