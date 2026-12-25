//! L'archer de la scène : le même personnage que dans le jeu (`style`), avec
//! les poses du menu et du salon. On passe d'une pose à l'autre en continu.

use super::shapes::{arrow, CREAM};
use crate::style::{bow, round_rect, Figure, Pen, WOOD};
use ballistic_core::Character;
use macroquad::prelude::*;
use std::f32::consts::PI;

/// Hauteur de l'archer, en mètres de la scène.
const HEIGHT: f32 = 2.35;

#[derive(Clone, Copy)]
pub struct Actor {
    pub feet: Vec2,
    /// Pixels par mètre.
    pub s: f32,
    /// Vers où il regarde : -1 ou 1.
    pub dir: f32,
    pub color: Color,
    pub character: Character,
    /// Poses, de 0 à 1.
    pub aim: bool,
    pub run: f32,
    pub sit: f32,
    pub wave: f32,
    /// Phase de la course.
    pub phase: f32,
    /// Direction de visée et recul de la corde (m) ; flèche encochée ou non.
    pub angle: f32,
    pub pull: f32,
    pub nocked: bool,
    /// Longueur du bâton à guimauve (0 : pas de bâton).
    pub stick: f32,
    /// Vent dans l'écharpe, vers la droite s'il est positif.
    pub wind: f32,
}

impl Actor {
    pub fn seated(feet: Vec2, s: f32, dir: f32, color: Color, character: Character) -> Self {
        Self {
            feet,
            s,
            dir,
            color,
            character,
            aim: false,
            run: 0.0,
            sit: 1.0,
            wave: 0.0,
            phase: 0.0,
            angle: 0.0,
            pull: 0.0,
            nocked: false,
            stick: 1.5,
            wind: -0.4 * dir,
        }
    }

    /// Bout de l'arc d'où part la flèche.
    pub fn muzzle(&self) -> Vec2 {
        let d = vec2(self.angle.cos() * self.dir, -self.angle.sin());
        self.feet - vec2(0.0, 1.42 * self.s) + d * 1.5 * self.s
    }

    pub fn draw(&self, t: f32) {
        let Self {
            s, dir, run, sit, ..
        } = *self;
        let breath = 0.02 * (t * 2.0 + self.feet.x * 0.01).sin() * (1.0 - run);
        let y = breath - 0.5 * sit + 0.13 * self.phase.sin().abs() * run;
        let lean = run * 0.13;
        // `q` suit le corps (accroupi, penché) ; `ground` reste au sol.
        let ground = |u: f32, v: f32| self.feet + vec2(u * dir, -v) * s;
        let q = |u: f32, v: f32| ground(u + lean * v, v + y);
        let (ca, sa) = (self.angle.cos(), self.angle.sin());
        // Repère de l'arc : `u` vers la cible, `v` au-dessus.
        let aim = |u: f32, v: f32| ground(ca * u - sa * v, 1.42 + y + sa * u + ca * v);

        let front = vec2(dir, 0.0);
        let body = Figure {
            feet: ground(0.0, y),
            up: (vec2(0.0, -1.0) + front * lean).normalize(),
            front,
            height: HEIGHT * s,
            color: self.color,
            character: self.character,
            ghost: false,
            scarecrow: false,
        };
        let pen = Pen::screen((0.055 * s).clamp(1.5, 3.4));
        let (skin, leg, arm) = (body.skin(), body.limb_width(), body.limb_width() * 0.9);
        let shoulder = q(0.0, 1.42);

        body.scarf(pen, self.wind, t + self.feet.x * 0.01);
        let string = aim(0.7 - self.pull, 0.0);
        let height = HEIGHT * s;
        if self.aim {
            let (grip, ahead) = (aim(1.04, 0.0), vec2(ca * dir, -sa));
            bow(pen, grip, ahead, height, self.pull, Some(string), WOOD);
        } else {
            // En bandoulière, le haut derrière l'épaule ; assis, il est
            // remonté pour ne pas toucher le sol.
            let grip = q(-0.6, 1.2 + 0.3 * sit);
            let back = (q(-0.95, 0.35) - q(0.0, 0.0)).normalize();
            bow(pen, grip, back, height, 0.0, None, WOOD);
        }

        for (side, phase) in [(-1.0, self.phase + PI), (1.0, self.phase)] {
            let stand = [q(0.0, 0.82), q(side * 0.1, 0.45), ground(side * 0.3, 0.02)];
            let (step, lift) = (0.52 * phase.sin(), 0.42 * phase.cos().max(0.0));
            let stride = [
                q(0.0, 0.82),
                q(step * 0.5 + 0.12, 0.46 + lift * 0.2),
                ground(step, 0.04 + lift),
            ];
            let seat = if side > 0.0 {
                [q(0.0, 0.82), q(0.56, 0.68), q(0.6, 0.06)]
            } else {
                [q(0.0, 0.82), q(0.36, 0.7), q(0.38, 0.04)]
            };
            pen.limb(&blend(blend(stand, stride, run), seat, sit), leg, skin);
        }

        // Un bras qui balance en courant, ou pend.
        let swing = |phase: f32, side: f32| {
            let h = 0.42 * phase.sin();
            blend(
                [shoulder, q(side * 0.36, 1.12), q(side * 0.4, 0.86)],
                [
                    shoulder,
                    q(h * 0.5 - 0.1, 1.12),
                    q(h + 0.12, 1.06 + h.max(0.0) * 0.5),
                ],
                run,
            )
        };
        if self.aim {
            pen.limb(&[shoulder, aim(-0.32, -0.12), string], arm, skin);
        } else {
            pen.limb(&swing(self.phase, -1.0), arm, skin);
        }
        body.tunic(pen);
        body.head(pen);

        if self.aim {
            pen.limb(&[shoulder, aim(0.82, 0.0)], arm, skin);
            if self.nocked {
                let angle = if dir > 0.0 {
                    self.angle
                } else {
                    PI - self.angle
                };
                arrow(aim(0.7 - self.pull + 1.45, 0.0), angle, s, 1.45, false);
            }
            return;
        }
        let stick = self.stick * sit * (1.0 - self.wave);
        if stick > 0.05 {
            let end = 0.62 + (self.stick - 0.62) * ((sit - 0.5) * 2.0).clamp(0.0, 1.0);
            let bob = 0.02 * (t * 2.0 + self.feet.x).sin();
            pen.limb(&[q(0.4, 1.0), q(end, 1.35 + bob)], 0.045 * s, WOOD);
            let (c, half) = (q(end, 1.37 + bob), vec2(0.14, 0.12) * s);
            pen.shape(&round_rect(c - half, c + half, 0.07 * s), CREAM, 0.05 * s);
        }
        let hold = [shoulder, q(0.35, 1.02), q(0.62, 1.12)];
        let up = [
            shoulder,
            q(0.5, 1.6),
            q(0.66 + 0.08 * (t * 9.0).sin(), 2.05),
        ];
        let front_arm = blend(blend(swing(self.phase + PI, 1.0), hold, sit), up, self.wave);
        pen.limb(&front_arm, arm, skin);
    }
}

fn blend(a: [Vec2; 3], b: [Vec2; 3], k: f32) -> [Vec2; 3] {
    [a[0].lerp(b[0], k), a[1].lerp(b[1], k), a[2].lerp(b[2], k)]
}
