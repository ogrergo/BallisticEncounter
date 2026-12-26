//! La scène du menu et du salon, en « Carnet rond » : le jour, un poteau dont
//! les pancartes sont le menu ; la nuit, un feu de camp qui est le salon. On
//! passe de l'un à l'autre par un trajet de la caméra, avec des couches qui
//! glissent à des vitesses différentes pendant que le soleil se couche.
//!
//! Tout est cosmétique. Les écrans (`lobby`, `setup`, `main`) disent où aller
//! ([`Scene::update`]), ce qu'il y a au camp ([`Camp`]) et ce qui est écrit sur
//! les pancartes ([`Scene::signs`]).

mod actor;
pub mod paint;
pub mod shapes;
pub mod vignette;

use crate::hills;
use crate::mobile;
use crate::render;
use crate::style::{self, mix, rgb, Pen, OUTLINE};
use actor::Actor;
use ballistic_core::{Character, GameMode, Mechanic, Settings};
use macroquad::prelude::*;
use paint::{fade, gradient, Align, Frame, Paint, TEXT};
use shapes::{CREAM, GREEN, HONEY, PINK, PLANK, WALL, YELLOW};
use std::f32::consts::PI;

/// Contour adouci de ce qui est loin.
const FAR_INK: Color = rgb(0x8fa39a);
const BLUE: Color = rgb(0x5b8fd0);
const RED: Color = rgb(0xe07a6c);
const MOONLIGHT: Color = rgb(0xfff4d2);
const NIGHT: Color = rgb(0x35426c);

/// Distance entre le poteau et le feu (px de scène, au plan du sol).
const DISTANCE: f32 = 2500.0;
/// Durée du trajet (s).
const TRAVEL: f32 = 3.6;
/// Un clic pendant le trajet le raccourcit : il va tant de fois plus vite.
const HURRY: f32 = 3.0;
/// Vol de la flèche jusqu'à la pancarte, puis attente avant d'obéir (s).
const SHOT: f32 = 0.34;
const AFTER_SHOT: f32 = 0.34;
/// Une pancarte qui change de texte se retourne (s).
const FLIP: f32 = 0.32;

/// Le poteau, l'archer devant lui, et ses pancartes.
const POST_X: f32 = 850.0;
const HOME: Vec2 = Vec2::new(250.0, 92.0);
/// Pancartes : place par rapport au poteau, côté de la pointe, taille du texte.
const SIGNS: [(Rect, f32, f32); 3] = [
    (Rect::new(-150.0, 232.0, 356.0, 84.0), 1.0, 44.0),
    (Rect::new(-212.0, 334.0, 340.0, 78.0), -1.0, 36.0),
    (Rect::new(-130.0, 430.0, 330.0, 78.0), 1.0, 36.0),
];

/// Places autour du feu : les pieds, le côté regardé, et l'étiquette du nom.
/// La première est toujours la nôtre, la deuxième est en face.
const SEATS: [(Vec2, f32, Vec2); 4] = [
    (Vec2::new(285.0, 644.0), 1.0, Vec2::new(312.0, 420.0)),
    (Vec2::new(837.0, 670.0), -1.0, Vec2::new(843.0, 458.0)),
    (Vec2::new(443.0, 670.0), 1.0, Vec2::new(443.0, 458.0)),
    (Vec2::new(997.0, 644.0), -1.0, Vec2::new(972.0, 420.0)),
];
/// Place de l'adversaire contre l'IA.
const BOT_SEAT: usize = 1;

/// Les deux panneaux accrochés aux arbres du camp.
pub const MAP_BOARD: Rect = Rect::new(30.0, 300.0, 196.0, 176.0);
pub const MODE_BOARD: Rect = Rect::new(1062.0, 300.0, 196.0, 176.0);
/// Notre archer assis (cliquer dessus ouvre les chapeaux).
pub const MY_SEAT: Rect = Rect::new(232.0, 450.0, 118.0, 200.0);

/// Un joueur autour du feu.
#[derive(Clone)]
pub struct Guest {
    pub name: String,
    pub color: Color,
    pub character: Character,
    pub ready: bool,
    /// Déconnecté, sa place est gardée.
    pub away: bool,
}

/// Ce qu'il y a au camp.
pub struct Camp {
    /// Petite ligne et grand texte de la planche du haut.
    pub caption: String,
    pub title: String,
    pub settings: Settings,
    pub me: Guest,
    /// Les autres places, dans l'ordre ; `None` = place libre.
    pub others: Vec<Option<Guest>>,
    /// L'adversaire est l'IA : un épouvantail.
    pub bot: Option<Guest>,
}

/// Une flèche tirée sur une pancarte.
#[derive(Clone, Copy)]
struct Shot {
    sign: usize,
    t: f32,
    from: Vec2,
    /// Le choix a été transmis.
    done: bool,
}

/// L'image de la scène à un moment du trajet.
#[derive(Clone, Copy)]
struct Shift {
    k: f32,
    sway: f32,
}

impl Shift {
    /// Position à l'écran, dans la couche de vitesse `f`, d'un objet qu'on
    /// voit en `x` quand le trajet en est à `u`.
    fn x(self, f: f32, x: f32, u: f32) -> f32 {
        x + DISTANCE * f * (u - self.k) - self.sway * f * 14.0
    }

    /// L'inverse : l'abscisse, dans cette couche, de ce qu'on voit en `x`.
    fn world(self, f: f32, x: f32) -> f32 {
        x + DISTANCE * f * self.k + self.sway * f * 14.0
    }
}

pub struct Scene {
    pub paint: Paint,
    t: f32,
    /// Avancée du trajet : 0 au poteau, 1 au camp.
    k: f32,
    from: f32,
    goal: f32,
    elapsed: f32,
    speed: f32,
    /// La souris fait bouger un peu les couches (-1 à 1).
    sway: Vec2,
    /// Remontée de l'image quand le clavier du téléphone est ouvert (px).
    lift: f32,
    /// Pancarte visée.
    sel: usize,
    aim: f32,
    shot: Option<Shot>,
    labels: [String; 3],
    old_labels: [String; 3],
    flip: f32,
    /// Bras levé des archers prêts, par place.
    waves: [f32; 4],
    my_color: Option<Color>,
    /// Panneau du camp sous la souris ou choisi au clavier.
    pub hot: Option<Rect>,
    calm: bool,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            paint: Paint::new(),
            t: 2.0,
            k: 0.0,
            from: 0.0,
            goal: 0.0,
            elapsed: 0.0,
            speed: 1.0,
            sway: Vec2::ZERO,
            lift: 0.0,
            sel: 0,
            aim: 0.3,
            shot: None,
            labels: Default::default(),
            old_labels: Default::default(),
            flip: 1.0,
            waves: [0.0; 4],
            my_color: None,
            hot: None,
            calm: mobile::reduced_motion(),
        }
    }

    /// Arrive tout de suite au camp ou au poteau (retour d'une partie).
    pub fn jump(&mut self, camp: bool) {
        self.k = if camp { 1.0 } else { 0.0 };
        self.goal = self.k;
        self.shot = None;
        self.my_color = None;
    }

    pub fn at_post(&self) -> bool {
        self.k == 0.0 && self.goal == 0.0
    }

    pub fn at_camp(&self) -> bool {
        self.k == 1.0 && self.goal == 1.0
    }

    pub fn time(&self) -> f32 {
        self.t
    }

    /// La souris, en coordonnées de la scène.
    pub fn mouse(&self) -> Vec2 {
        self.paint
            .frame
            .get()
            .to_stage(Vec2::from(mouse_position()))
    }

    /// Fait avancer la scène vers le camp ou vers le poteau. `keep` : zone à
    /// garder au-dessus du clavier du téléphone.
    pub fn update(&mut self, dt: f32, camp: bool, keep: Option<Rect>) {
        let dt = dt.min(0.1);
        self.t += dt;
        let screen = vec2(screen_width(), screen_height());
        let target = if self.calm || mobile::touch() {
            Vec2::ZERO
        } else {
            let m = Vec2::from(mouse_position()) / screen * 2.0 - 1.0;
            m.clamp(Vec2::splat(-1.0), Vec2::ONE)
        };
        self.sway += (target - self.sway) * (1.0 - (-dt * 5.0).exp());

        let covered = keep.map_or(0.0, |r| {
            let bottom = Frame::fit(0.0).to_screen(r).bottom() + 24.0;
            (bottom - mobile::visible_height()).max(0.0)
        });
        self.lift += (covered - self.lift) * (1.0 - (-dt * 12.0).exp());
        self.paint.frame.set(Frame::fit(self.lift));

        let goal = if camp { 1.0 } else { 0.0 };
        if goal != self.goal {
            self.goal = goal;
            self.from = self.k;
            self.elapsed = 0.0;
            self.speed = 1.0;
            self.hot = None;
        }
        if self.k != self.goal {
            if is_mouse_button_pressed(MouseButton::Left) && self.elapsed > 0.1 {
                self.speed = HURRY;
            }
            self.elapsed += dt * self.speed;
            let span = (self.goal - self.from).abs();
            let u = self.elapsed / (TRAVEL * span).max(0.01);
            // Un trajet entier démarre et s'arrête en douceur ; un demi-tour
            // en route repart plus vite.
            let eased = if span > 0.95 { ease(u) } else { smooth(u) };
            self.k = if u >= 1.0 || self.calm {
                self.goal
            } else {
                self.from + (self.goal - self.from) * eased
            };
            if self.k > 0.02 {
                self.shot = self.shot.filter(|_| self.k < 0.6);
            } else if self.goal == 0.0 {
                self.shot = None;
            }
        }
        self.flip = (self.flip + dt / FLIP).min(1.0);
        if let Some(s) = &mut self.shot {
            s.t += dt;
        }
        // Il suit la pancarte visée.
        let want = {
            let hit = sign_hit(self.sel);
            let from = vec2(HOME.x, ground(HOME.x) - 1.42 * HOME.y);
            (from.y - hit.y).atan2(hit.x - from.x) + 0.13
        };
        self.aim += (want - self.aim) * (1.0 - (-dt * 9.0).exp());
    }

    /// Les pancartes du poteau : textes, et lesquelles répondent. Renvoie
    /// celle qu'on vient de choisir, une fois la flèche plantée. `quick` : ces
    /// pancartes-là obéissent sans attendre la flèche (« Retour »).
    pub fn signs(&mut self, labels: [&str; 3], on: [bool; 3], quick: [bool; 3]) -> Option<usize> {
        if self.labels.iter().zip(labels).any(|(a, b)| a != b) {
            // Un texte qui change en cours de saisie ne retourne rien.
            let turned = self.labels[2] != labels[2] || self.labels[1] != labels[1];
            if turned && !self.labels[0].is_empty() {
                self.old_labels = self.labels.clone();
                self.flip = 0.0;
                self.shot = None;
                self.sel = on.iter().position(|&o| o).unwrap_or(0);
            }
            self.labels = labels.map(str::to_string);
        }
        if !self.at_post() {
            return None;
        }
        if let Some(shot) = &mut self.shot {
            let (sign, t) = (shot.sign, shot.t);
            if t >= SHOT + AFTER_SHOT && !shot.done {
                shot.done = true;
                return Some(sign);
            }
            // Le choix n'a mené nulle part (serveur absent) : on recommence.
            if t > SHOT + AFTER_SHOT + 0.3 {
                self.shot = None;
            }
            return None;
        }
        if !on[self.sel] {
            self.sel = on.iter().position(|&o| o).unwrap_or(0);
        }
        let mouse = self.mouse();
        let over = (0..3).find(|&i| on[i] && sign_rect(i).contains(mouse));
        if let Some(i) = over {
            if mouse_delta_position() != Vec2::ZERO || is_mouse_button_pressed(MouseButton::Left) {
                self.sel = i;
            }
        }
        let step =
            i32::from(is_key_pressed(KeyCode::Down)) - i32::from(is_key_pressed(KeyCode::Up));
        if step != 0 {
            for _ in 0..3 {
                self.sel = (self.sel as i32 + step).rem_euclid(3) as usize;
                if on[self.sel] {
                    break;
                }
            }
        }
        let click = is_mouse_button_pressed(MouseButton::Left)
            .then_some(over)
            .flatten();
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        let chosen = click.or((enter && on[self.sel]).then_some(self.sel))?;
        self.sel = chosen;
        if quick[chosen] || self.calm {
            return Some(chosen);
        }
        self.shot = Some(Shot {
            sign: chosen,
            t: 0.0,
            from: self.archer_at_post().muzzle(),
            done: false,
        });
        None
    }

    fn archer_at_post(&self) -> Actor {
        let mut a = Actor::seated(
            vec2(HOME.x, ground(HOME.x) + 2.0),
            HOME.y,
            1.0,
            BLUE,
            Character::default(),
        );
        a.angle = self.aim;
        a
    }

    // ---------- Dessin ----------

    /// Peint toute la scène, et laisse le pinceau dans son repère pour
    /// l'interface. Finir par `paint.end()`.
    pub fn draw(&mut self, camp: &Camp) {
        self.follow(camp);
        self.paint_all(camp);
    }

    /// La couleur et les bras levés suivent en douceur ce que dit le salon.
    fn follow(&mut self, camp: &Camp) {
        // La couleur peut changer en route : le salon nous donne la nôtre.
        let goal = camp.me.color;
        self.my_color = Some(self.my_color.map_or(goal, |c| mix(c, goal, 0.08)));
        for (i, wave) in self.waves.iter_mut().enumerate() {
            let ready = match i {
                0 => camp.me.ready,
                _ => camp
                    .others
                    .get(i - 1)
                    .and_then(Option::as_ref)
                    .is_some_and(|g| g.ready),
            };
            *wave += (f32::from(u8::from(ready)) - *wave) * 0.15;
        }
    }

    fn paint_all(&self, camp: &Camp) {
        let (k, t) = (self.k, self.t);
        let night = step(0.22, 0.88, k);
        let gold = smooth(1.0 - (k - 0.42).abs() / 0.34) * 0.9;
        let paint = &self.paint;
        let frame = paint.frame.get();
        paint.begin(frame, self.sway.y * -5.0, night, gold);
        let seen = frame.visible();
        // Un peu de marge pour le mouvement de la souris.
        let (left, right) = (seen.x - 20.0, seen.right() + 20.0);
        let (top, bottom) = (seen.y - 10.0, seen.bottom() + 10.0);
        let sc = Shift {
            k,
            sway: self.sway.x,
        };
        let shown = |x: f32, m: f32| x > left - m && x < right + m;
        let wind = |x: f32| breeze(x, t);

        self.sky(Rect::new(left, top, right - left, bottom - top), gold);

        // Nuages : trois profondeurs.
        paint.light(0.3);
        for (f, x, y, s, u) in [
            (0.05, 430.0, 250.0, 15.0, 0.0),
            (0.05, 1010.0, 70.0, 14.0, 0.6),
            (0.09, 700.0, 120.0, 30.0, 0.0),
            (0.14, 1180.0, 90.0, 26.0, 0.5),
        ] {
            let drift = (t * (3.0 + f * 30.0) + x * 3.0).rem_euclid(480.0) - 240.0;
            let x = sc.x(f, x, u) + (drift.abs() - 120.0) * 0.5;
            if shown(x, 120.0) {
                shapes::cloud(x, y, s);
            }
        }
        paint.light(0.0);

        let land =
            |f: f32, crest: &dyn Fn(f32) -> f32, color: Color, line: Option<(Color, f32)>| {
                const STEP: f32 = 14.0;
                let n = ((right - left) / STEP).ceil() as i32;
                let at = |i: i32| {
                    let x = left + i as f32 * STEP;
                    vec2(x, crest(sc.world(f, x)))
                };
                for i in 0..n {
                    let (a, b) = (at(i), at(i + 1));
                    draw_triangle(a, b, vec2(b.x, bottom), color);
                    draw_triangle(a, vec2(b.x, bottom), vec2(a.x, bottom), color);
                }
                if let Some((ink, w)) = line {
                    for i in 0..n {
                        let (a, b) = (at(i), at(i + 1));
                        draw_line(a.x, a.y, b.x, b.y, w, ink);
                        Pen::screen(0.0).dot(b, w / 2.0, ink);
                    }
                }
            };

        // Collines lointaines et moulin.
        let crest = |x: f32| 430.0 - 34.0 * (x * 0.0042 + 1.2).sin() - 14.0 * (x * 0.0095).sin();
        land(0.12, &crest, rgb(0xc9d9d2), None);
        shapes::mill(sc.x(0.12, 1160.0, 0.0), crest(1160.0) + 8.0, 30.0, t);
        land(0.12, &|x| crest(x) + 9.0, rgb(0xc9d9d2), None);
        let crest = |x: f32| 505.0 - 28.0 * (x * 0.006 + 4.0).sin() - 9.0 * (x * 0.013 + 1.0).sin();
        land(0.3, &crest, rgb(0xb7ccb5), None);
        for (x, u, s) in [
            (330.0, 0.0, 8.0),
            (372.0, 0.0, 6.0),
            (60.0, 0.0, 7.0),
            (1050.0, 0.5, 9.0),
            (600.0, 0.5, 7.0),
            (640.0, 0.5, 9.0),
            (700.0, 1.0, 8.0),
            (745.0, 1.0, 6.0),
            (1010.0, 1.0, 8.0),
        ] {
            let x = sc.x(0.3, x, u);
            if shown(x, 60.0) {
                let l = shapes::Local::new(x, crest(sc.world(0.3, x)) + 2.0, s);
                let balls = [(-0.9, 1.1, 1.0), (0.2, 1.8, 1.35), (1.3, 1.1, 1.0)];
                l.blob(Pen::screen(0.0), balls, rgb(0xa5bda3), 0.0);
            }
        }

        // Collines moyennes : leurs arbres ont le pied derrière la crête.
        let crest = |x: f32| 574.0 - 22.0 * (x * 0.0065 + 0.6).sin() - 8.0 * (x * 0.015).sin();
        for (x, u, s) in [
            (700.0, 0.35, 18.0),
            (300.0, 0.62, 17.0),
            (520.0, 0.62, 13.0),
            (1100.0, 0.62, 18.0),
            (700.0, 1.0, 14.0),
        ] {
            let x = sc.x(0.6, x, u);
            if shown(x, 110.0) {
                let y = crest(sc.world(0.6, x)) + 3.0;
                shapes::tree(x, y, s, shapes::leaf(s as usize + 1), wind(x), t);
            }
        }
        for (x, u, s) in [(1000.0, 0.35, 20.0), (838.0, 1.0, 19.0)] {
            let x = sc.x(0.6, x, u);
            if shown(x, 110.0) {
                shapes::house(paint, x, crest(sc.world(0.6, x)) + 3.0, s, t);
            }
        }
        land(0.6, &crest, rgb(0xaec39a), Some((FAR_INK, 1.6)));

        // Le plan du jeu.
        let fire = step(0.8, 1.0, k);
        let near = fire * 0.8;
        let gx = |x: f32, u: f32| sc.x(1.0, x, u);
        let gy = |x: f32| ground(sc.world(1.0, x));
        for (x, s, leaf) in [(520.0, 27.0, 1), (1660.0, 34.0, 0), (2130.0, 28.0, 1)] {
            let x = gx(x, 0.0);
            if shown(x, 160.0) {
                shapes::tree(x, gy(x) + 4.0, s, shapes::leaf(leaf), wind(x), t);
            }
        }
        let x = gx(1130.0, 0.0);
        if shown(x, 160.0) {
            shapes::house(paint, x, gy(x) - 2.0, 30.0, t);
        }
        paint.light(near * 0.45);
        for (x, s) in [(60.0, 48.0), (1225.0, 46.0)] {
            let x = gx(x, 1.0);
            if shown(x, 260.0) {
                shapes::tree(x, gy(x) + 20.0, s, shapes::leaf(0), wind(x), t);
            }
        }
        for x in [1430.0, 1890.0, 2330.0] {
            // Chaque torche s'allume quand on passe devant.
            let on = step(0.0, 0.05, k - (x - 900.0) / DISTANCE * 0.92);
            let x = gx(x, 0.0);
            if shown(x, 160.0) {
                shapes::torch(paint, x, gy(x) + 4.0, 42.0, on, t);
            }
        }
        paint.light(0.0);
        land(1.0, &ground, rgb(0xb2c088), Some((OUTLINE, 2.4)));

        // La lueur du feu sur l'herbe.
        let fx = gx(640.0, 1.0);
        let flicker = 1.0 + 0.05 * (t * 11.0).sin() + 0.04 * (t * 17.3).sin();
        if shown(fx, 700.0) {
            paint.glow(
                vec2(fx, 672.0),
                vec2(620.0, 190.0) * flicker,
                0.62 * fire * night,
            );
            paint.glow(
                vec2(fx, 570.0),
                Vec2::splat(430.0 * flicker),
                0.36 * fire * night,
            );
        }

        for x in [
            60.0, 400.0, 610.0, 760.0, 1240.0, 1500.0, 1560.0, 1800.0, 1985.0, 2230.0, 2275.0,
        ] {
            let at = gx(x, 0.0);
            if shown(at, 60.0) {
                shapes::grass(at, ground(x) + 3.0, 40.0, shapes::GRASS, 3, wind(at));
            }
        }
        for (i, (x, s)) in [
            (450.0, 46.0),
            (480.0, 36.0),
            (700.0, 42.0),
            (1350.0, 42.0),
            (1385.0, 36.0),
            (1770.0, 44.0),
            (2050.0, 42.0),
            (2085.0, 38.0),
        ]
        .into_iter()
        .enumerate()
        {
            let at = gx(x, 0.0);
            if shown(at, 60.0) {
                shapes::flower(
                    at,
                    ground(x) + 4.0,
                    s,
                    [PINK, CREAM, HONEY][i % 3],
                    wind(at),
                );
            }
        }
        let x = gx(1540.0, 0.0);
        if shown(x, 160.0) {
            shapes::rock(x, gy(x) + 4.0, 34.0);
        }
        let x = gx(2010.0, 0.0);
        if shown(x, 160.0) {
            shapes::stone_wall(x, gy(x) + 8.0, 40.0);
        }

        let x = gx(POST_X, 0.0);
        if shown(x, 330.0) {
            self.post(x);
        }

        let back = self.goal < self.k;
        // Les lapins font le trajet aussi, derrière les personnages.
        paint.light(near * 0.5);
        for (a, z, s0, s1, fur, phase, seat_y) in [
            (940.0, 176.0, 56.0, 48.0, rgb(0xf7ecd9), 0.0, 618.0),
            (1020.0, 1100.0, 42.0, 46.0, rgb(0xd8c0a3), 1.7, 674.0),
        ] {
            let x = lerp(a, z, step(0.03, 0.97, k)) - sc.sway * 14.0;
            let w = sc.world(1.0, x);
            let y = lerp(ground(w) + 3.0, seat_y, step(0.85, 1.0, k));
            let moving = k > 0.02 && k < 0.98;
            let dir = if moving {
                if back {
                    -1.0
                } else {
                    1.0
                }
            } else if k < 0.5 || phase > 0.0 {
                -1.0
            } else {
                1.0
            };
            let hop = if moving { w * 0.017 + phase } else { 0.0 };
            shapes::rabbit(x, y, lerp(s0, s1, k), dir, fur, hop, t);
        }

        if shown(fx, 900.0) {
            self.camp(camp, &gx, near, fire, night);
        }
        self.me(camp, sc, near, back);

        if shown(fx, 900.0) {
            self.tags(camp, &gx);
            // Lucioles.
            let on = step(0.8, 1.0, k);
            for (i, (x, y)) in [
                (120.0, 520.0),
                (230.0, 590.0),
                (520.0, 600.0),
                (760.0, 560.0),
                (905.0, 600.0),
                (1150.0, 590.0),
                (1210.0, 520.0),
            ]
            .into_iter()
            .enumerate()
            {
                let i = i as f32;
                let at = vec2(
                    gx(x + (t * 0.6 + i * 2.0).sin() * 34.0, 1.0),
                    y + (t * 0.9 + i).sin() * 22.0,
                );
                let a = on * (t * 1.6 + i * 1.9).sin().max(0.0);
                paint.glow(at, Vec2::splat(16.0), 0.7 * a);
                paint.raw();
                Pen::screen(0.0).dot(at, 2.6, fade(rgb(0xfdf0b0), a));
            }
        }

        // Premier plan : passe très vite devant.
        paint.light(0.0);
        let f = 1.75;
        for (x, u, s) in [
            (-30.0, 0.0, 70.0),
            (1262.0, 0.0, 66.0),
            (700.0, 0.24, 120.0),
            (1180.0, 0.24, 130.0),
            (300.0, 0.42, 140.0),
            (980.0, 0.42, 110.0),
            (200.0, 0.62, 125.0),
            (900.0, 0.62, 140.0),
            (1268.0, 1.0, 70.0),
        ] {
            let x = sc.x(f, x, u);
            if shown(x, 200.0) {
                shapes::grass(x, bottom.max(740.0), s, shapes::FORE, 5, wind(x));
            }
        }
        for (x, u, s) in [
            (820.0, 0.33, 70.0),
            (600.0, 0.55, 84.0),
            (980.0, 0.74, 64.0),
        ] {
            let x = sc.x(f, x, u);
            if shown(x, 300.0) {
                shapes::bush(x, bottom, s);
            }
        }
        let x = sc.x(f, 640.0, 0.5);
        if shown(x, 560.0) {
            shapes::near_tree(x, bottom);
        }
        if k < 0.5 {
            let x = sc.x(1.25, 64.0, 0.0);
            paint.logo("Ballistic", vec2(x, 142.0), 104.0, BLUE);
            paint.logo("Encounter", vec2(x, 238.0), 104.0, RED);
        }
        // L'interface ne suit pas la souris.
        paint.stage_camera(0.0);
        paint.raw();
    }

    fn sky(&self, all: Rect, gold: f32) {
        const SKY: [(f32, [Color; 3]); 4] = [
            (0.0, [rgb(0xbfdadb), rgb(0xe4ecdd), rgb(0xfaeed6)]),
            (0.4, [rgb(0xa3b9d2), rgb(0xf0cbb6), rgb(0xfbd9a4)]),
            (0.68, [rgb(0x6474a2), rgb(0xbb95ac), rgb(0xf3b592)]),
            (1.0, [NIGHT, rgb(0x5b638f), rgb(0xa088a4)]),
        ];
        let (k, t, paint) = (self.k, self.t, &self.paint);
        let i = (1..3).find(|&i| k <= SKY[i].0).unwrap_or(3);
        let ((k0, a), (k1, b)) = (SKY[i - 1], SKY[i]);
        let c = |j: usize| mix(a[j], b[j], ((k - k0) / (k1 - k0)).clamp(0.0, 1.0));
        paint.raw();
        // L'horizon est vers 560, quelle que soit la forme de la fenêtre.
        let reach = ((560.0 - all.y) / all.h).clamp(0.2, 1.0);
        gradient(
            all,
            &[
                (0.0, c(0)),
                (0.55 * reach, c(1)),
                (reach, c(2)),
                (1.0, c(2)),
            ],
        );

        // Étoiles.
        let on = step(0.55, 0.95, k);
        if on > 0.0 {
            for i in 0..80 {
                let f = i as f32;
                let deep = i % 3;
                let x = all.x + hills::hash(i, 61) * all.w - k * 26.0 * (1 + deep) as f32 + 40.0;
                let y = all.y + hills::hash(i, 62) * (430.0 - all.y);
                let blink = 0.55 + 0.45 * (t * (1.0 + deep as f32 * 0.6) + f * 2.0).sin();
                let a = on * blink * (1.0 - step(250.0, 430.0, y));
                Pen::screen(0.0).dot(vec2(x, y), 1.2 + deep as f32 * 0.7, fade(MOONLIGHT, a));
            }
        }

        // Le soleil se couche, la lune se lève.
        let u = step(0.0, 0.62, k);
        if u < 1.0 {
            let c = vec2(
                lerp(1090.0, 930.0, u) - self.sway.x * 2.0,
                lerp(150.0, 560.0, u.powf(1.35)),
            );
            paint.haze(c, 300.0, rgb(0xffd696), 0.6 * gold);
            let color = mix(MOONLIGHT, rgb(0xfbb27c), step(0.1, 0.8, u));
            Pen::screen(0.0).dot(c, 62.0 + 14.0 * u, color);
        }
        let v = step(0.5, 1.0, k);
        if v > 0.0 {
            let c = vec2(
                lerp(560.0, 330.0, v) - self.sway.x * 2.0,
                lerp(560.0, 104.0, v),
            );
            paint.haze(c, 170.0, MOONLIGHT, 0.3);
            // Un croissant : la bande entre deux arcs.
            let edge = |i: i32| {
                let s = i as f32 / 15.0 - 1.0;
                let (a, b) = (s * 1.9, s * 1.45);
                (
                    c + vec2(-8.0, 0.0) + Vec2::from_angle(a) * 44.0,
                    c + vec2(-27.0, 0.0) + Vec2::from_angle(b) * 42.0,
                )
            };
            for i in 0..30 {
                let ((a, d), (b, e)) = (edge(i), edge(i + 1));
                draw_triangle(a, b, e, MOONLIGHT);
                draw_triangle(a, e, d, MOONLIGHT);
            }
        }
        paint.light(0.0);
    }

    /// Le poteau, ses pancartes, l'oiseau et la flèche plantée.
    fn post(&self, x: f32) {
        let (paint, t, k) = (&self.paint, self.t, self.k);
        let foot = ground(POST_X) + 14.0;
        let pole = style::round_rect(vec2(x - 15.0, 196.0), vec2(x + 15.0, foot), 12.0);
        Pen::screen(2.4).shape(&pole, style::WOOD, 7.0);
        let hit = self
            .shot
            .filter(|s| s.t >= SHOT)
            .map(|s| (s.sign, s.t - SHOT));
        for (i, (_, tip, size)) in SIGNS.into_iter().enumerate() {
            // La pancarte touchée tremble.
            let turn = match hit {
                Some((sign, dt)) if sign == i => 0.03 * (dt * 34.0).sin() * (-dt * 5.0).exp(),
                _ => 0.0,
            };
            // Elle se retourne quand son texte change.
            let same = self.old_labels[i] == self.labels[i];
            let open = if self.flip < 1.0 && !same {
                (self.flip * PI).cos().abs().max(0.04)
            } else {
                1.0
            };
            let old = self.flip < 0.5 && !same;
            let label = if old {
                &self.old_labels[i]
            } else {
                &self.labels[i]
            };
            let full = sign_rect(i);
            let shift = x - POST_X;
            let r = Rect::new(
                full.x + shift,
                full.center().y - full.h * open / 2.0,
                full.w,
                full.h * open,
            );
            let pivot = vec2(x, full.center().y);
            let color = if i == self.sel { YELLOW } else { PLANK };
            shapes::plank(r, tip, color, turn, pivot);
            if open > 0.6 && !label.is_empty() {
                let size = paint.fit(label, size, full.w - 70.0);
                let at = vec2(r.center().x - tip * 14.0, full.center().y - 1.0);
                let at = pivot + Vec2::from_angle(turn).rotate(at - pivot);
                paint.write(label, at, size, TEXT, Align::Center, false, turn);
            }
        }
        // L'oiseau s'envole au départ, et revient se poser.
        let u = k * 9.0;
        if k < 0.4 {
            let dir = if k > 0.0 && self.goal > 0.0 {
                1.0
            } else {
                -1.0
            };
            let y = 186.0 - u * 46.0 - (u * 3.0).sin() * 8.0 * f32::from(u8::from(u > 0.0));
            shapes::bird(x + 2.0 + u * 150.0, y, 46.0, dir, k > 0.0, t);
        }
        if let Some((sign, dt)) = hit {
            let v = 0.16 * (dt * 60.0).sin() * (-dt * 4.5).exp();
            let tip = sign_hit(sign) + vec2(x - POST_X + 8.0, 0.0);
            shapes::arrow(tip, -0.14 + v, 60.0, 1.5, true);
        }
    }

    /// Les bûches, le feu, les autres archers et les panneaux.
    fn camp(&self, camp: &Camp, gx: &dyn Fn(f32, f32) -> f32, near: f32, fire: f32, night: f32) {
        let (paint, t) = (&self.paint, self.t);
        let cx = |x: f32| gx(x, 1.0);
        paint.light(near);
        for (i, (x, y)) in [
            (292.0, 614.0),
            (450.0, 640.0),
            (830.0, 640.0),
            (990.0, 614.0),
        ]
        .into_iter()
        .enumerate()
        {
            if camp.bot.is_none() || i == 0 || i == 2 {
                shapes::log(cx(x), y, 112.0);
            }
        }
        if let Some(bot) = &camp.bot {
            shapes::scarecrow(cx(845.0), 668.0, 78.0, bot.color, bot.character, t);
        }
        for (i, guest) in camp.others.iter().enumerate().take(3) {
            let (feet, dir, _) = SEATS[i + 1];
            let feet = vec2(cx(feet.x), feet.y);
            match guest {
                Some(g) => {
                    let mut a = Actor::seated(feet, 74.0, dir, g.color, g.character);
                    a.wave = self.waves[i + 1];
                    a.wind = -dir * (0.4 + 0.1 * (t * 1.5 + i as f32).sin());
                    a.draw(t);
                }
                None => shapes::empty_seat(feet.x, feet.y, 74.0, t + i as f32),
            }
        }

        // Le foyer.
        for (x, y) in [
            (572.0, 664.0),
            (604.0, 678.0),
            (640.0, 682.0),
            (676.0, 678.0),
            (708.0, 664.0),
        ] {
            let l = shapes::Local::new(cx(x), y, 34.0);
            let stone = shapes::ellipse(l.at(0.0, 0.2), vec2(0.5, 0.36) * 34.0, 0.0);
            l.pen().shape(&stone, style::STONE, 3.4);
        }
        let hearth = shapes::Local::new(cx(640.0), 660.0, 62.0);
        hearth.limb(hearth.pen(), [(-0.75, 0.1), (0.6, 0.42)], 0.24, style::WOOD);
        hearth.limb(
            hearth.pen(),
            [(0.75, 0.1), (-0.6, 0.42)],
            0.24,
            style::shade(style::WOOD),
        );
        let burst = 1.0 + 0.12 * (fire * PI).sin();
        shapes::flame(paint, hearth, 0.0, 0.35, 3.3 * fire * burst, t);
        if fire > 0.3 {
            paint.raw();
            for i in 0..14 {
                let f = i as f32;
                let u = (t * (0.28 + (i % 4) as f32 * 0.05) + f * 0.37).fract();
                let x = cx(640.0) + (f * 5.0 + t * 1.3 + u * 4.0).sin() * (12.0 + u * 46.0);
                let color = if i % 2 == 0 {
                    shapes::FLAME
                } else {
                    rgb(0xffc56e)
                };
                let at = vec2(x, 470.0 - u * 300.0);
                Pen::screen(0.0).dot(at, 3.4 * (1.0 - u * 0.6), fade(color, (1.0 - u) * fire));
            }
        }

        // La planche du haut, pendue par deux cordes, et les deux panneaux.
        let lit = near.max(0.88);
        paint.light(lit * 0.8 * night.max(0.3));
        let top = paint.frame.get().visible().y - 20.0;
        for x in [570.0, 710.0] {
            let rope = [vec2(cx(x), top), vec2(cx(x), 96.0)];
            Pen::screen(2.0).limb(&rope, 4.0, WALL);
        }
        paint.light(lit);
        let title = Rect::new(cx(500.0), 92.0, 280.0, 78.0);
        shapes::plank(title, 0.0, PLANK, 0.0, title.center());
        paint.light(0.3);
        let c = title.center();
        let room = title.w - 24.0;
        if camp.caption.is_empty() {
            let size = paint.fit(&camp.title, 34.0, room);
            paint.text(&camp.title, c, size, TEXT, Align::Center);
        } else {
            let size = paint.fit(&camp.caption, 18.0, room);
            paint.text(
                &camp.caption,
                c - vec2(0.0, 20.0),
                size,
                TEXT,
                Align::Center,
            );
            let size = paint.fit(&camp.title, 36.0, room);
            paint.write(
                &camp.title,
                c + vec2(0.0, 13.0),
                size,
                TEXT,
                Align::Center,
                true,
                0.0,
            );
        }

        for board in [MAP_BOARD, MODE_BOARD] {
            paint.light(lit);
            let hot = self.hot == Some(board);
            let r = Rect::new(cx(board.x), board.y, board.w, board.h);
            paint.slab(r, 14.0, if hot { YELLOW } else { WALL });
        }
        let map = MAP_BOARD.offset(vec2(cx(0.0), 0.0));
        let picture = Rect::new(map.x + 12.0, map.y + 12.0, map.w - 24.0, 112.0);
        vignette::draw(paint, camp.settings.map, picture, t);
        paint.light(0.3);
        let name = crate::i18n::tr_fr(camp.settings.map.name());
        let at = vec2(map.center().x, map.y + 150.0);
        paint.text(
            &name,
            at,
            paint.fit(&name, 24.0, 172.0),
            TEXT,
            Align::Center,
        );
        self.mode_board(camp, MODE_BOARD.offset(vec2(cx(0.0), 0.0)), lit);
    }

    /// Le mode de jeu et les flèches cochées.
    fn mode_board(&self, camp: &Camp, r: Rect, lit: f32) {
        let paint = &self.paint;
        paint.light(0.3);
        let mode = camp.settings.mode();
        let name = crate::i18n::tr_fr(mode.name());
        let size = paint.fit(&name, 26.0, 172.0);
        paint.text(
            &name,
            vec2(r.center().x, r.y + 30.0),
            size,
            TEXT,
            Align::Center,
        );
        paint.light(lit);
        let icons: Vec<Mechanic> = Mechanic::MODIFIERS
            .into_iter()
            .filter(|&m| camp.settings.mods.is_on(m) && has_icon(m))
            .collect();
        let rows = icons.len().div_ceil(3).max(1);
        for (i, &m) in icons.iter().enumerate() {
            let row = i / 3;
            let in_row = (icons.len() - row * 3).min(3);
            let x = r.center().x + ((i % 3) as f32 - (in_row - 1) as f32 / 2.0) * 58.0;
            let y = r.y + 96.0 + (row as f32 - (rows - 1) as f32 / 2.0) * 46.0;
            mechanic_icon(m, vec2(x, y), 42.0);
        }
        paint.light(0.3);
        // Les règles sans dessin (mort subite…), en une ligne.
        let plain: Vec<String> = Mechanic::MODIFIERS
            .into_iter()
            .filter(|&m| camp.settings.mods.is_on(m) && !has_icon(m))
            .map(|m| crate::i18n::tr_fr(m.name()))
            .collect();
        let line = if plain.is_empty() && icons.is_empty() && mode == GameMode::Custom {
            crate::i18n::tr("rien de coché", "nothing checked").to_string()
        } else {
            plain.join(", ")
        };
        let size = paint.fit(&line, 17.0, 172.0);
        paint.text(
            &line,
            vec2(r.center().x, r.y + 155.0),
            size,
            TEXT,
            Align::Center,
        );
    }

    /// Notre archer : il vise au poteau, court avec la caméra, puis s'assoit.
    fn me(&self, camp: &Camp, sc: Shift, near: f32, back: bool) {
        let (k, t) = (self.k, self.t);
        let color = self.my_color.unwrap_or(camp.me.color);
        let sit = step(0.94, 1.0, k);
        let run = step(0.0, 0.05, k) * (1.0 - sit);
        let x = lerp(HOME.x, SEATS[0].0.x, smooth(k)) + 60.0 * (k * PI).sin();
        let w = sc.world(1.0, x);
        let feet = vec2(
            x - sc.sway * 14.0,
            lerp(ground(w) + 2.0, SEATS[0].0.y, step(0.86, 1.0, k)),
        );
        let dir = if back { -1.0 } else { 1.0 };
        let mut a = Actor::seated(
            feet,
            lerp(HOME.y, 74.0, step(0.2, 0.95, k)),
            dir,
            color,
            camp.me.character,
        );
        a.aim = k < 0.012;
        a.run = run;
        a.sit = sit;
        a.wave = self.waves[0] * sit;
        a.phase = w * 0.021;
        a.angle = self.aim;
        a.nocked = self.shot.is_none();
        a.pull = if a.nocked { 0.45 } else { 0.0 };
        a.stick = 1.35;
        a.wind = -dir
            * lerp(
                breeze(x, t),
                if sit > 0.5 { 0.4 } else { 1.05 },
                run.max(sit),
            );
        self.paint.light(near);
        a.draw(t);

        // La poussière de la course.
        if run > 0.5 && self.k != self.goal {
            for i in 0..4 {
                let u = (t * 2.6 + i as f32 / 4.0).fract();
                let at = feet + vec2(-dir * (26.0 + u * 60.0), -4.0 - u * 14.0);
                Pen::screen(0.0).dot(at, 5.0 + u * 6.0, fade(WHITE, 0.55 * (1.0 - u)));
            }
        }
        if let Some(shot) = self.shot.filter(|s| s.t < SHOT) {
            let hit = sign_hit(shot.sign);
            let path = |u: f32| shot.from.lerp(hit, u) - vec2(0.0, 68.0 * u * (1.0 - u));
            let u = shot.t / SHOT;
            let (p, q) = (path(u), path(u + 0.02));
            shapes::arrow(p, (p.y - q.y).atan2(q.x - p.x), 60.0, 1.45, false);
        }
    }

    /// Les noms au-dessus des têtes.
    fn tags(&self, camp: &Camp, gx: &dyn Fn(f32, f32) -> f32) {
        let on = step(0.95, 1.0, self.k);
        if on > 0.02 {
            let (_, _, at) = SEATS[0];
            let at = vec2(gx(at.x, 1.0), at.y + (1.0 - on) * 20.0);
            self.tag(Some(&camp.me), at, on);
        }
        if let Some(bot) = &camp.bot {
            let (_, _, at) = SEATS[BOT_SEAT];
            self.tag(Some(bot), vec2(gx(at.x, 1.0), at.y), 1.0);
        }
        for (i, guest) in camp.others.iter().enumerate().take(3) {
            let (_, _, at) = SEATS[i + 1];
            self.tag(guest.as_ref(), vec2(gx(at.x, 1.0), at.y), 1.0);
        }
    }

    fn tag(&self, guest: Option<&Guest>, c: Vec2, alpha: f32) {
        let paint = &self.paint;
        let free = crate::i18n::tr("Place libre", "Open spot");
        let name = guest.map_or(free, |g| g.name.as_str());
        let away = guest.is_some_and(|g| g.away);
        let ready = guest.is_some_and(|g| g.ready) && !away;
        let size = paint.fit(name, 20.0, 116.0);
        // Le maillon cassé est plus large que la pastille.
        let mark = if away { 40.0 } else { 32.0 };
        let w = paint.width(name, size) + mark + 18.0;
        let r = Rect::new(c.x - w / 2.0, c.y - 17.0, w, 34.0);
        paint.light(0.95);
        let points = style::round_rect(r.point(), r.point() + r.size(), 12.0);
        let pen = Pen::screen(2.4).ink(fade(OUTLINE, alpha));
        if alpha > 0.98 {
            pen.shape(&points, if ready { YELLOW } else { CREAM }, 4.0);
        } else {
            pen.fill(&points, fade(CREAM, alpha));
        }
        if ready {
            let check =
                [(11.0, 17.0), (16.0, 23.0), (25.0, 11.0)].map(|(x, y)| r.point() + vec2(x, y));
            Pen::screen(0.0).stroke(&check, 4.5, rgb(0x62946f));
        } else if away {
            paint.light(0.3);
            crate::render::broken_link(r.point() + vec2(21.0, 17.0), 23.0, crate::render::ACCENT);
        } else {
            let color = guest.map_or(HONEY, |g| mix(g.color, WHITE, 0.24));
            let dot = r.point() + vec2(18.0, 17.0);
            if guest.is_some() {
                Pen::screen(1.4).blob(&[(dot, 6.5)], fade(color, alpha), 0.0);
            } else {
                draw_circle_lines(dot.x, dot.y, 6.0, 2.0, OUTLINE);
            }
        }
        paint.light(0.3);
        let at = r.point() + vec2(mark, 17.0);
        paint.text(name, at, size, fade(TEXT, alpha), Align::Left);
    }

    // ---------- Interface ----------

    /// Bouton rond. Renvoie vrai s'il est cliqué.
    pub fn pill(&self, label: &str, r: Rect, color: Color, size: f32) -> bool {
        let hover = r.contains(self.mouse());
        self.pill_look(label, r, color, size, hover);
        hover && is_mouse_button_pressed(MouseButton::Left)
    }

    pub fn pill_look(&self, label: &str, r: Rect, color: Color, size: f32, hover: bool) {
        let color = if hover {
            mix(color, WHITE, 0.45)
        } else {
            color
        };
        self.paint.slab(r, r.h / 2.0, color);
        let size = self.paint.fit(label, size, r.w - r.h * 0.6);
        let at = r.center() - vec2(1.0, 2.0);
        self.paint.text(label, at, size, TEXT, Align::Center);
    }

    /// Un message dans une bulle, centré sur `at`.
    pub fn say(&self, text: &str, at: Vec2, size: f32, color: Color) {
        let size = self.paint.fit(text, size, 1100.0);
        let w = self.paint.width(text, size) + 40.0;
        let r = Rect::new(at.x - w / 2.0, at.y - size, w, size * 2.0);
        self.paint.slab(r, size * 0.9, color);
        self.paint
            .text(text, at - vec2(0.0, 1.0), size, TEXT, Align::Center);
    }
}

/// Le modificateur a-t-il un dessin (flèche spéciale ou ballons) ?
pub fn has_icon(m: Mechanic) -> bool {
    m.arrow_kind().is_some() || m == Mechanic::Balloons
}

pub fn mechanic_icon(m: Mechanic, c: Vec2, size: f32) {
    match m.arrow_kind() {
        Some(kind) => render::arrow_icon(kind, c, size),
        None => render::balloon_icon(c, size),
    }
}

pub const READY_ON: Color = GREEN;
pub const READY_OFF: Color = YELLOW;

pub fn sign_rect(i: usize) -> Rect {
    SIGNS[i].0.offset(vec2(POST_X, 0.0))
}

/// Où la flèche se plante dans une pancarte.
fn sign_hit(i: usize) -> Vec2 {
    let r = sign_rect(i);
    vec2(r.x + 10.0, r.center().y)
}

/// Hauteur du sol, dans le repère du poteau : une colline au départ, un
/// terrain presque plat au camp.
fn ground(x: f32) -> f32 {
    let hill = 606.0 - 34.0 * (x * 0.0046 + 0.5).sin() - 10.0 * (x * 0.011).sin();
    let flat = 566.0 - 14.0 * ((x - DISTANCE) * 0.005 + 0.4).sin();
    lerp(hill, flat, step(1450.0, 2200.0, x))
}

/// Le vent en `x`, toujours vers la gauche : une petite rafale qui passe.
fn breeze(x: f32, t: f32) -> f32 {
    0.5 + 0.2 * (x * 0.004 - t * 1.2).sin() + 0.1 * (x * 0.012 - t * 2.1).sin()
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// De 0 (avant `a`) à 1 (après `b`), en douceur.
fn step(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}

fn ease(u: f32) -> f32 {
    if u < 0.5 {
        4.0 * u * u * u
    } else {
        1.0 - (2.0 - 2.0 * u).max(0.0).powi(3) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_is_where_it_was_placed() {
        for f in [0.12, 1.0, 1.75] {
            for u in [0.0, 0.4, 1.0] {
                let sc = Shift { k: u, sway: 0.0 };
                assert!((sc.x(f, 300.0, u) - 300.0).abs() < 1e-3);
                // Aller à l'écran puis revenir à la couche ne change rien.
                let sc = Shift { k: 0.3, sway: 0.5 };
                let x = sc.x(f, 300.0, 0.0);
                assert!((sc.world(f, x) - 300.0).abs() < 1e-2);
            }
        }
    }

    #[test]
    fn the_trip_starts_and_ends_gently() {
        assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
        assert!(ease(0.05) < 0.01 && ease(0.95) > 0.99);
        let mut last = 0.0;
        for i in 0..=100 {
            let e = ease(i as f32 / 100.0);
            assert!(e >= last);
            last = e;
        }
    }

    #[test]
    fn name_tags_do_not_cover_the_boards() {
        for (_, _, at) in SEATS {
            let tag = Rect::new(at.x - 83.0, at.y - 17.0, 166.0, 34.0);
            assert!(!tag.overlaps(&MAP_BOARD) && !tag.overlaps(&MODE_BOARD));
        }
    }
}
