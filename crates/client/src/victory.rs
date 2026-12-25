//! Écran de victoire, après la manche finale : le gagnant saute sur un
//! podium, arc levé, et tous les petits archers autour font la fête sous
//! les confettis. Dessin en coordonnées écran (y vers le bas), couleurs
//! opaques seulement (voir le piège de transparence dans `render`).

use std::f32::consts::{PI, TAU};

use ballistic_core::Character;
use macroquad::prelude::*;

use crate::render;
use crate::style::{self, rgb, Figure, Pen};

/// Un archer du match sur l'écran de victoire.
pub struct Guest {
    pub color: Color,
    pub character: Character,
    pub name: String,
    /// L'IA : un épouvantail.
    pub scarecrow: bool,
}

const GOLD: Color = rgb(0xf5c95c);
const GROUND: Color = rgb(0xb2c088);
/// Couleurs pâles (opaques) de la foule du fond.
const CROWD: [Color; 6] = [
    Color::new(0.60, 0.70, 0.88, 1.0),
    Color::new(0.88, 0.62, 0.64, 1.0),
    Color::new(0.58, 0.80, 0.66, 1.0),
    Color::new(0.94, 0.78, 0.55, 1.0),
    Color::new(0.74, 0.66, 0.88, 1.0),
    Color::new(0.66, 0.66, 0.62, 1.0),
];
const CONFETTI: [Color; 6] = [
    Color::new(0.13, 0.38, 0.80, 1.0),
    Color::new(0.80, 0.14, 0.20, 1.0),
    Color::new(0.08, 0.55, 0.30, 1.0),
    Color::new(0.88, 0.50, 0.02, 1.0),
    Color::new(0.95, 0.75, 0.15, 1.0),
    Color::new(0.55, 0.30, 0.80, 1.0),
];

/// Petit hasard fixe, de 0 à 1, pour placer confettis et foule sans tirage.
fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Dessine la fête. `winner` sur le podium, `others` autour, `t` = temps
/// depuis l'ouverture de l'écran (s).
pub fn draw(winner: &Guest, others: &[Guest], t: f32) {
    let (w, h) = (screen_width(), screen_height());
    clear_background(render::BACKGROUND);
    let ground = h * 0.86;

    // La foule du fond, petite et pâle, plus haut (plus loin).
    let back = ground - h * 0.06;
    let n = ((w / (h * 0.075)) as u32).max(8);
    for i in 0..n {
        let x = (i as f32 + 0.5 + (hash(i, 1) - 0.5) * 0.6) * w / n as f32;
        let color = CROWD[(hash(i, 2) * CROWD.len() as f32) as usize % CROWD.len()];
        let character = Character::ALL[i as usize % Character::ALL.len()];
        let facing = if x < w / 2.0 { 1.0 } else { -1.0 };
        cheer(
            vec2(x, back),
            h * (0.085 + hash(i, 3) * 0.02),
            color,
            character,
            false,
            t,
            hash(i, 4) * TAU,
            facing,
            Mood::Crowd,
        );
    }
    draw_rectangle(0.0, ground, w, h - ground, GROUND);
    draw_line(0.0, ground, w, ground, 3.0, style::OUTLINE);

    // Le podium au centre.
    let (pw, ph) = (h * 0.26, h * 0.13);
    let top = ground - ph;
    let pen = Pen::screen(2.0);
    let (lo, hi) = (
        vec2(w - pw, top * 2.0) / 2.0,
        vec2(w + pw, ground * 2.0) / 2.0,
    );
    pen.shape(&style::round_rect(lo, hi, 8.0), style::WOOD, 7.0);
    let edge = vec2(hi.x, top + ph * 0.16);
    pen.shape(&style::round_rect(lo, edge, 6.0), GOLD, 3.0);
    let label = "1";
    let m = render::measure(label, ph * 0.6);
    render::text(
        label,
        w / 2.0 - m.width / 2.0,
        top + ph * 0.5 + m.height / 2.0,
        ph * 0.6,
        GOLD,
    );

    // Les autres archers du match, de part et d'autre, qui applaudissent.
    for (k, g) in others.iter().enumerate() {
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let rank = (k / 2) as f32;
        let x = w / 2.0 + side * (pw * 0.5 + h * (0.12 + rank * 0.13));
        let size = h * 0.17;
        cheer(
            vec2(x, ground),
            size,
            g.color,
            g.character,
            g.scarecrow,
            t,
            k as f32 * 1.7,
            -side,
            Mood::Clap,
        );
        name_tag(
            &g.name,
            vec2(x, ground + (h - ground) * 0.55),
            22.0,
            g.color,
        );
    }

    // Le gagnant, plus grand, qui saute sur le podium.
    let size = h * 0.22;
    cheer(
        vec2(w / 2.0, top),
        size,
        winner.color,
        winner.character,
        winner.scarecrow,
        t,
        0.0,
        1.0,
        Mood::Champion,
    );
    name_tag(
        &winner.name,
        vec2(w / 2.0, top - size * 1.75),
        30.0,
        winner.color,
    );

    fireworks(t, w, h);
    confetti(t, w, h);
}

fn name_tag(name: &str, center: Vec2, size: f32, color: Color) {
    let m = render::measure(name, size);
    render::text(
        name,
        center.x - m.width / 2.0,
        center.y + m.height / 2.0,
        size,
        color,
    );
}

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    /// Saute haut, arc brandi au-dessus de la tête.
    Champion,
    /// Applaudit en sautillant.
    Clap,
    /// Bras en l'air, sauts décalés.
    Crowd,
}

/// Un petit archer qui fait la fête, pieds en `feet`, de hauteur `size`,
/// tourné vers `facing` (1 = droite, -1 = gauche).
#[allow(clippy::too_many_arguments)]
fn cheer(
    feet: Vec2,
    size: f32,
    color: Color,
    character: Character,
    scarecrow: bool,
    t: f32,
    phase: f32,
    facing: f32,
    mood: Mood,
) {
    let speed = match mood {
        Mood::Champion => 5.0,
        Mood::Clap => 7.0,
        Mood::Crowd => 6.0,
    };
    let beat = (t * speed + phase).sin();
    let hop = match mood {
        Mood::Champion => 0.35,
        Mood::Clap => 0.12,
        Mood::Crowd => 0.18,
    } * size
        * beat.abs();
    let me = Figure {
        feet: feet - vec2(0.0, hop),
        up: vec2(0.0, -1.0),
        front: vec2(facing, 0.0),
        height: size,
        color,
        character,
        ghost: false,
        scarecrow,
    };
    let pen = Pen::screen((size * 0.016).max(1.2));
    let (width, skin) = (me.limb_width() * 0.9, me.arm());
    let shoulder = me.shoulder();
    let arm = size * 0.42;
    let reach = |angle: f32| shoulder + Vec2::from_angle(angle) * arm;
    if mood != Mood::Crowd {
        me.scarf(pen, -facing * 0.6, t + phase);
    }
    // Bras levés : derrière la tête, qui est large.
    if mood == Mood::Crowd {
        for s in [-1.0, 1.0] {
            let a = -PI / 2.0 + s * (0.85 + 0.25 * (t * 8.0 + phase + s).sin());
            pen.limb(&[shoulder, reach(a)], width, skin);
        }
    }
    // Jambes : écartées en l'air, serrées à l'atterrissage.
    me.legs(pen, 0.09 + 0.07 * beat.abs());
    me.tunic(pen);
    me.head(pen);
    match mood {
        Mood::Champion => {
            // Un bras brandit l'arc bien haut, l'autre fait un V.
            let wave = 0.2 * (t * 3.0).sin();
            let grip = reach(-PI / 2.0 + facing * (0.95 + wave));
            pen.limb(&[shoulder, grip], width, skin);
            // Arc debout, tourné vers l'avant, tenu au bout du bras.
            let ahead = if facing > 0.0 { 0.0 } else { PI };
            bow(pen, grip, ahead, size);
            let hand = reach(-PI / 2.0 - facing * 0.95);
            pen.limb(&[shoulder, hand], width, skin);
        }
        Mood::Clap => {
            // Les mains se rejoignent devant la poitrine au rythme des sauts.
            let open = 0.10 + 0.16 * (t * 14.0 + phase).sin().abs();
            let center = shoulder + vec2(facing * arm * 0.6, -arm * 0.1);
            for s in [-1.0, 1.0] {
                let hand = center + vec2(0.0, s * open * arm);
                pen.limb(&[shoulder, hand], width, skin);
            }
        }
        Mood::Crowd => {}
    }
}

/// Un arc tenu en `grip`, pointé dans la direction `angle`.
fn bow(pen: Pen, grip: Vec2, angle: f32, size: f32) {
    let dir = Vec2::from_angle(angle);
    let side = vec2(-dir.y, dir.x);
    let (half, bend) = (size * 0.28, size * 0.1);
    let points: Vec<Vec2> = (0..=12)
        .map(|i| i as f32 / 6.0 - 1.0)
        .map(|k| grip + side * (half * k) - dir * (bend * k * k))
        .collect();
    let (a, b) = (points[0], points[12]);
    draw_line(a.x, a.y, b.x, b.y, pen.line, pen.ink);
    pen.limb(&points, size * 0.035, style::WOOD);
}

/// Des flèches qui montent et éclatent en étoiles, l'une après l'autre.
fn fireworks(t: f32, w: f32, h: f32) {
    const PERIOD: f32 = 1.6;
    const RISE: f32 = 0.6;
    for lane in 0..3u32 {
        let local = t - lane as f32 * PERIOD / 3.0;
        if local < 0.0 {
            continue;
        }
        let shot = (local / PERIOD) as u32;
        let age = local - shot as f32 * PERIOD;
        let id = shot * 3 + lane;
        // Sur les côtés, pour ne pas cacher les textes du milieu.
        let edge = w * (0.06 + 0.22 * hash(id, 7));
        let x = if id.is_multiple_of(2) { edge } else { w - edge };
        let peak = h * (0.16 + 0.16 * hash(id, 8));
        let color = CONFETTI[id as usize % CONFETTI.len()];
        let start = h * 0.8;
        if age < RISE {
            // La flèche qui monte.
            let k = age / RISE;
            let y = start + (peak - start) * (1.0 - (1.0 - k) * (1.0 - k));
            draw_line(x, y, x, y + h * 0.04, 3.0, render::INK);
            draw_triangle(
                vec2(x, y - 8.0),
                vec2(x - 5.0, y),
                vec2(x + 5.0, y),
                render::INK,
            );
        } else {
            // L'étoile qui s'ouvre puis retombe.
            let k = ((age - RISE) / (PERIOD - RISE)).min(1.0);
            let radius = h * 0.1 * (1.0 - (1.0 - k) * (1.0 - k));
            let fall = h * 0.05 * k * k;
            let rays = 12;
            for j in 0..rays {
                let a = j as f32 / rays as f32 * TAU;
                let p = vec2(x + a.cos() * radius, peak + a.sin() * radius + fall);
                let dot = 4.0 * (1.0 - k) + 1.0;
                draw_circle(p.x, p.y, dot, color);
            }
        }
    }
}

/// Des confettis qui tombent en boucle en tournoyant.
fn confetti(t: f32, w: f32, h: f32) {
    let n = 90;
    for i in 0..n {
        let speed = h * (0.12 + 0.12 * hash(i, 10));
        let fall = h * 1.1;
        let y = (hash(i, 11) * fall + t * speed) % fall - h * 0.05;
        let sway = (t * (1.5 + hash(i, 12) * 2.0) + hash(i, 13) * TAU).sin();
        let x = hash(i, 14) * w + sway * h * 0.02;
        let spin = (t * (3.0 + hash(i, 15) * 4.0) + hash(i, 16) * TAU).cos();
        let (cw, ch) = (h * 0.012 * spin.abs().max(0.15), h * 0.007);
        let color = CONFETTI[i as usize % CONFETTI.len()];
        draw_rectangle(x - cw / 2.0, y - ch / 2.0, cw, ch, color);
    }
}
