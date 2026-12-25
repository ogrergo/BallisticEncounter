//! Le style « Carnet rond », commun à toutes les cartes : des formes rondes,
//! un seul trait de contour, une couleur à plat et une ombre nette du côté
//! opposé au soleil (en bas à droite). Peu de détails.
//!
//! Couleurs opaques seulement : une transparence laisserait voir le blanc de
//! la page à travers le canevas WebGL.

use ballistic_core::Character;
use macroquad::prelude::*;
use std::f32::consts::PI;

/// Trait de contour.
pub const OUTLINE: Color = rgb(0x4a4f45);
pub const SKIN: Color = rgb(0xf7ecd9);
pub const WOOD: Color = rgb(0x9a7a5f);
/// La paille de l'épouvantail.
pub const STRAW: Color = rgb(0xe2c8a5);
pub const STONE: Color = rgb(0xcfccbe);
pub const LEAVES: [Color; 2] = [rgb(0xa3bd80), rgb(0xb9c98a)];
/// Bois et herbe brûlés.
pub const CHAR: Color = rgb(0x5d564f);
const STEEL: Color = rgb(0xc3cad0);
const HORN: Color = rgb(0xfaf0d8);
const RANGER: Color = rgb(0x8fb07a);
const WIZARD: Color = rgb(0x9a83c4);
const FEATHER: Color = rgb(0xe07a6c);
const GOLD: Color = rgb(0xf5c95c);

/// Couleur opaque depuis un code hexadécimal.
pub const fn rgb(hex: u32) -> Color {
    Color::new(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    )
}

/// Mélange opaque de `a` vers `b` (`k` de 0 à 1).
pub fn mix(a: Color, b: Color, k: f32) -> Color {
    let m = |x: f32, y: f32| x + (y - x) * k;
    Color::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), 1.0)
}

/// L'ombre d'une couleur : un peu plus sombre et plus chaude.
pub fn shade(c: Color) -> Color {
    Color::new(c.r * 0.84, c.g * 0.84, c.b * 0.80, 1.0)
}

/// De quoi dessiner dans ce style. Marche dans le monde (y vers le haut) comme
/// à l'écran (y vers le bas).
#[derive(Clone, Copy)]
pub struct Pen {
    /// Épaisseur du contour, autour de la forme.
    pub line: f32,
    /// Taille d'un pixel, dans l'unité du dessin.
    pub px: f32,
    pub ink: Color,
    /// Sens de « vers le bas de l'écran » sur l'axe y.
    down: f32,
}

impl Pen {
    /// Dans le monde, en mètres ; `px` = taille d'un pixel.
    pub fn world(px: f32) -> Self {
        Self {
            line: (0.045_f32).max(px * 1.1),
            px,
            ink: OUTLINE,
            down: -1.0,
        }
    }

    /// À l'écran, en pixels.
    pub fn screen(line: f32) -> Self {
        Self {
            line,
            px: 1.0,
            ink: OUTLINE,
            down: 1.0,
        }
    }

    pub fn ink(self, ink: Color) -> Self {
        Self { ink, ..self }
    }

    /// Contour `k` fois plus épais (ou plus fin).
    pub fn thin(self, k: f32) -> Self {
        Self {
            line: self.line * k,
            ..self
        }
    }

    /// Un disque bien rond quelle que soit sa taille à l'écran.
    pub fn dot(&self, c: Vec2, r: f32, color: Color) {
        let sides = (6.0 + 3.5 * (r / self.px).max(0.0).sqrt()).min(64.0);
        draw_poly(c.x, c.y, sides as u8, r, 0.0, color);
    }

    /// Largeur de l'ombre au bord d'une forme, là où la normale est `n`.
    fn shade_at(&self, n: Vec2, depth: f32) -> f32 {
        (n.dot(vec2(0.6, 0.8 * self.down)) * depth).max(0.0)
    }

    /// Des boules fondues en une seule forme : un contour autour de
    /// l'ensemble, et l'ombre le long de sa silhouette.
    pub fn blob(&self, balls: &[(Vec2, f32)], color: Color, depth: f32) {
        self.blob_with(balls, color, shade(color), depth);
    }

    /// Comme `blob`, avec une ombre de couleur `dark`.
    pub fn blob_with(&self, balls: &[(Vec2, f32)], color: Color, dark: Color, depth: f32) {
        for &(c, r) in balls {
            self.dot(c, r + self.line, self.ink);
        }
        if depth <= 0.0 {
            for &(c, r) in balls {
                self.dot(c, r, color);
            }
            return;
        }
        // La partie éclairée est la même forme, décalée vers le soleil : tout
        // ce qui est à la fois dans une boule et dans une boule décalée.
        let off = vec2(-0.6, -0.8 * self.down) * depth;
        for &(c, r) in balls {
            self.dot(c, r, dark);
        }
        for (i, &a) in balls.iter().enumerate() {
            for (j, &(c, r)) in balls.iter().enumerate() {
                // Seule une boule plus près du soleil en éclaire une autre
                // au-delà de son propre bord.
                if i == j || (a.0 - c).dot(off) > 0.0 {
                    self.overlap(a, (c + off, r), color);
                }
            }
        }
    }

    /// Ce que deux disques ont en commun.
    fn overlap(&self, (a, ra): (Vec2, f32), (b, rb): (Vec2, f32), color: Color) {
        let d = a.distance(b);
        if d >= ra + rb {
            return;
        }
        if d <= (ra - rb).abs() {
            let (c, r) = if ra < rb { (a, ra) } else { (b, rb) };
            self.dot(c, r, color);
            return;
        }
        // Un arc de chaque cercle, entre leurs deux points communs.
        let arc = |c: Vec2, r: f32, toward: Vec2, other: f32| {
            let half = ((r * r + d * d - other * other) / (2.0 * r * d)).clamp(-1.0, 1.0);
            let half = half.acos();
            let middle = (toward - c).to_angle();
            let n = (4.0 + 2.0 * half * (r / self.px).max(0.0).sqrt()).min(40.0) as usize;
            (0..n).map(move |k| {
                let turn = middle + half * (2.0 * k as f32 / n as f32 - 1.0);
                c + Vec2::from_angle(turn) * r
            })
        };
        let points: Vec<Vec2> = arc(a, ra, b, rb).chain(arc(b, rb, a, ra)).collect();
        self.fill(&points, color);
    }

    /// Une forme fermée, convexe ou presque (visible en entier depuis son
    /// centre), avec contour et ombre.
    pub fn shape(&self, points: &[Vec2], color: Color, depth: f32) {
        let n = points.len();
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            draw_line(a.x, a.y, b.x, b.y, self.line * 2.0, self.ink);
            self.dot(a, self.line, self.ink);
        }
        self.fill(points, color);
        if depth <= 0.0 {
            return;
        }
        // Normale vers l'extérieur, selon le sens de parcours.
        let area: f32 = (0..n)
            .map(|i| points[i].perp_dot(points[(i + 1) % n]))
            .sum();
        let normal = |a: Vec2, b: Vec2| {
            let d = (b - a).normalize_or_zero();
            vec2(d.y, -d.x) * area.signum()
        };
        let inner: Vec<Vec2> = (0..n)
            .map(|i| {
                let (a, p, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
                let m = (normal(a, p) + normal(p, b)).normalize_or_zero();
                p - m * self.shade_at(m, depth)
            })
            .collect();
        let dark = shade(color);
        for i in 0..n {
            let j = (i + 1) % n;
            if inner[i] != points[i] || inner[j] != points[j] {
                draw_triangle(points[i], points[j], inner[j], dark);
                draw_triangle(points[i], inner[j], inner[i], dark);
            }
        }
    }

    /// Remplit une forme visible en entier depuis son centre.
    pub fn fill(&self, points: &[Vec2], color: Color) {
        let n = points.len();
        let c = points.iter().fold(Vec2::ZERO, |s, &p| s + p) / n as f32;
        for i in 0..n {
            draw_triangle(c, points[i], points[(i + 1) % n], color);
        }
    }

    /// Un trait rond et épais, avec son contour : bras, jambe, branche.
    pub fn limb(&self, points: &[Vec2], width: f32, color: Color) {
        for (w, c) in [(width + self.line * 2.0, self.ink), (width, color)] {
            self.stroke(points, w, c);
        }
    }

    /// Un trait à bouts ronds, sans contour.
    pub fn stroke(&self, points: &[Vec2], width: f32, color: Color) {
        for (i, &p) in points.iter().enumerate() {
            self.dot(p, width / 2.0, color);
            if let Some(q) = points.get(i + 1) {
                draw_line(p.x, p.y, q.x, q.y, width, color);
            }
        }
    }
}

/// Rectangle à coins ronds, en points.
pub fn round_rect(lo: Vec2, hi: Vec2, radius: f32) -> Vec<Vec2> {
    let r = radius.min((hi.x - lo.x) / 2.0).min((hi.y - lo.y) / 2.0);
    let corners = [
        (vec2(hi.x - r, hi.y - r), 0.0),
        (vec2(lo.x + r, hi.y - r), 0.5 * PI),
        (vec2(lo.x + r, lo.y + r), PI),
        (vec2(hi.x - r, lo.y + r), 1.5 * PI),
    ];
    corners
        .iter()
        .flat_map(|&(c, a)| {
            (0..=5).map(move |k| c + Vec2::from_angle(a + k as f32 * PI / 10.0) * r)
        })
        .collect()
}

/// L'arc, le même partout (menu, salon, partie, victoire) : tenu en `grip`,
/// tourné vers `dir` (unitaire), pour un archer de hauteur `height`. `draw` va
/// de 0 (au repos) à 1 (bandé à fond) ; `nock` = où la corde est tirée.
pub fn bow(
    pen: Pen,
    grip: Vec2,
    dir: Vec2,
    height: f32,
    draw: f32,
    nock: Option<Vec2>,
    wood: Color,
) {
    // Nombre pair de segments : un point tombe sur la poignée.
    const STEPS: usize = 32;
    let (half, bend) = (0.4 * height, (0.108 + 0.144 * draw) * height);
    let points: Vec<Vec2> = (0..=STEPS)
        .map(|i| 2.0 * i as f32 / STEPS as f32 - 1.0)
        .map(|k| grip + dir.perp() * (half * k) - dir * (bend * k * k))
        .collect();
    let (a, b) = (points[0], points[STEPS]);
    let string = (0.01 * height).max(pen.px);
    let nock = nock.unwrap_or(a.lerp(b, 0.5));
    for tip in [a, b] {
        draw_line(tip.x, tip.y, nock.x, nock.y, string, pen.ink);
    }
    pen.limb(&points, 0.038 * height, wood);
}

/// Un archer vu comme un petit personnage : tête ronde, tunique, membres
/// épais. Le même sur toutes les cartes et sur l'écran de victoire.
#[derive(Clone, Copy)]
pub struct Figure {
    pub feet: Vec2,
    /// Vers la tête (unitaire).
    pub up: Vec2,
    /// Vers où il regarde (unitaire).
    pub front: Vec2,
    /// Hauteur, des pieds au sommet de la tête.
    pub height: f32,
    /// Couleur du joueur.
    pub color: Color,
    pub character: Character,
    /// Place libre d'un salon : tout en gris clair.
    pub ghost: bool,
    /// L'IA : un épouvantail de paille planté sur un piquet.
    pub scarecrow: bool,
}

impl Figure {
    /// Point du corps : `u` vers le haut et `f` vers l'avant, en fraction de
    /// la hauteur.
    pub fn at(&self, u: f32, f: f32) -> Vec2 {
        self.feet + (self.up * u + self.front * f) * self.height
    }

    /// La couleur du joueur, adoucie pour le tissu.
    pub fn cloth(&self) -> Color {
        if self.ghost {
            self.color
        } else {
            mix(self.color, WHITE, 0.24)
        }
    }

    pub fn skin(&self) -> Color {
        if self.ghost {
            mix(self.color, WHITE, 0.5)
        } else if self.scarecrow {
            STRAW
        } else {
            SKIN
        }
    }

    /// Couleur des bras : des bâtons pour l'épouvantail.
    pub fn arm(&self) -> Color {
        if self.scarecrow && !self.ghost {
            WOOD
        } else {
            self.skin()
        }
    }

    pub fn pen(&self, pen: Pen) -> Pen {
        if self.ghost {
            pen.ink(mix(self.color, OUTLINE, 0.25))
        } else {
            pen
        }
    }

    /// Épaisseur d'un bras ou d'une jambe.
    pub fn limb_width(&self) -> f32 {
        0.075 * self.height
    }

    /// L'épaule dessinée, sous la tête.
    pub fn shoulder(&self) -> Vec2 {
        self.at(0.62, 0.0)
    }

    /// Les jambes, écartées de `spread`, ou le piquet de l'épouvantail.
    pub fn legs(&self, pen: Pen, spread: f32) {
        let pen = self.pen(pen);
        if self.scarecrow {
            let post = [self.at(0.0, 0.0), self.at(0.6, 0.0)];
            pen.limb(&post, self.limb_width(), self.arm());
            return;
        }
        for f in [-spread, spread] {
            pen.limb(
                &[self.at(0.03, f), self.at(0.38, f * 0.3)],
                self.limb_width(),
                self.skin(),
            );
        }
    }

    pub fn tunic(&self, pen: Pen) {
        // Demi-profil, du bas vers le col.
        const SIDE: [(f32, f32); 6] = [
            (0.27, 0.165),
            (0.38, 0.155),
            (0.50, 0.135),
            (0.60, 0.105),
            (0.68, 0.06),
            (0.71, 0.0),
        ];
        let mut points = vec![self.at(0.245, 0.0)];
        points.extend(SIDE.iter().map(|&(u, f)| self.at(u, f)));
        points.extend(SIDE.iter().rev().skip(1).map(|&(u, f)| self.at(u, -f)));
        self.pen(pen)
            .shape(&points, self.cloth(), 0.055 * self.height);
    }

    /// Tête, œil et couvre-chef.
    pub fn head(&self, pen: Pen) {
        let r = 0.15 * self.height;
        head(
            self.pen(pen),
            self.at(0.84, 0.01),
            self.up,
            self.front,
            r,
            self.skin(),
            self.cloth(),
            self.character,
        );
        if self.scarecrow {
            let mouth = [self.at(0.765, 0.045), self.at(0.765, 0.125)];
            let pen = self.pen(pen);
            pen.stroke(&mouth, pen.line.max(0.02 * self.height), pen.ink);
        }
    }

    /// Écharpe au vent : `wind` pousse vers la droite de l'écran s'il est
    /// positif (de -1 à 1), `t` = temps (s).
    /// L'épouvantail n'en porte pas.
    pub fn scarf(&self, pen: Pen, wind: f32, t: f32) {
        if self.scarecrow {
            return;
        }
        let h = self.height;
        // Sans vent, elle pend derrière lui ; avec du vent, elle le suit.
        let calm = -self.front * (1.0 - wind.abs()).max(0.0) * 0.35;
        let push = (vec2(wind, 0.0) + calm) * 0.105 * h;
        let droop = -self.up * 0.035 * h * (1.0 - 0.8 * wind.abs().min(1.0));
        let points: Vec<Vec2> = (0..7)
            .map(|i| {
                let i = i as f32;
                let wave = (t * 7.0 - i * 1.1).sin() * 0.014 * h * i * (0.3 + wind.abs());
                self.at(0.70, -0.02) + (push + droop) * i + self.up * wave
            })
            .collect();
        self.pen(pen).limb(&points, 0.075 * h, shade(self.cloth()));
    }
}

/// Une tête de centre `c` et de rayon `r`, tournée vers `front`, avec le
/// couvre-chef du personnage (la capuche prend la couleur du joueur).
#[allow(clippy::too_many_arguments)]
pub fn head(
    pen: Pen,
    c: Vec2,
    up: Vec2,
    front: Vec2,
    r: f32,
    skin: Color,
    cloth: Color,
    character: Character,
) {
    let at = |u: f32, f: f32| c + (up * u + front * f) * r;
    let depth = r * 0.28;
    // Calotte de l'angle `a0` à l'angle `a1` (0 = devant, π/2 = en haut).
    let cap = |a0: f32, a1: f32, k: f32| -> Vec<Vec2> {
        (0..=14)
            .map(|i| a0 + (a1 - a0) * i as f32 / 14.0)
            .map(|a| at(a.sin() * k, a.cos() * k))
            .collect()
    };
    pen.blob(&[(c, r)], skin, depth);
    let eye = || pen.dot(at(0.04, 0.52), r * 0.13, pen.ink);
    match character {
        Character::Archer => {
            // Capuche dont la pointe part derrière.
            let mut hood = cap(0.42, 3.4, 1.07);
            hood.push(at(0.12, -2.0));
            pen.shape(&hood, cloth, depth);
            eye();
        }
        Character::Ranger => {
            // Chapeau pointu à bord, plume rouge.
            pen.limb(&[at(0.9, -0.1), at(2.0, -0.95)], r * 0.16, FEATHER);
            pen.shape(
                &[
                    at(0.35, 1.0),
                    at(1.05, 0.55),
                    at(1.65, -0.75),
                    at(1.0, -0.95),
                    at(0.35, -1.05),
                ],
                RANGER,
                depth,
            );
            pen.limb(&[at(0.35, 1.45), at(0.35, -1.35)], r * 0.2, RANGER);
            eye();
        }
        Character::Knight => {
            // Casque fermé : une fente devant, un plumet derrière.
            pen.limb(
                &[at(1.0, -0.1), at(1.55, -0.5), at(1.45, -1.1)],
                r * 0.32,
                FEATHER,
            );
            pen.blob(&[(at(0.05, 0.0), r * 1.1)], STEEL, depth);
            pen.stroke(&[at(0.1, 0.2), at(0.1, 1.0)], r * 0.22, pen.ink);
        }
        Character::Viking => {
            for f in [-1.0, 1.0] {
                pen.shape(
                    &[
                        at(0.4, 0.75 * f),
                        at(0.7, 1.45 * f),
                        at(1.55, 1.65 * f),
                        at(1.05, 1.05 * f),
                        at(0.85, 0.6 * f),
                    ],
                    HORN,
                    0.0,
                );
            }
            pen.shape(&cap(0.25, PI - 0.25, 1.08), STEEL, depth);
            eye();
        }
        Character::Wizard => {
            // Grand chapeau pointu à large bord, une étoile dorée.
            pen.shape(
                &[
                    at(0.4, 0.95),
                    at(1.25, 0.45),
                    at(2.25, -0.75),
                    at(1.2, -0.7),
                    at(0.4, -0.95),
                ],
                WIZARD,
                depth,
            );
            pen.limb(&[at(0.4, 1.6), at(0.4, -1.6)], r * 0.22, WIZARD);
            pen.dot(at(1.05, -0.1), r * 0.2, GOLD);
            eye();
        }
    }
}
