//! Dessin du monde, en formes simples. Unités : mètres.

use crate::cave;
use crate::effects::Effects;
use crate::fire;
use crate::hills;
use crate::house;
use crate::mountain;
use crate::offscreen::{self, Bubble};
use crate::planets;
use crate::style::{self, Figure, Pen};
use crate::toybox;
use crate::trees;
use crate::view::View;
use ballistic_core::{
    Aabb, Archer, Arrow, ArrowKind, ArrowState, Character, Config, Obstacle, ObstacleLook, Shape,
    Shot, Side, Vec2 as V, World, BLACK_HOLE_SWALLOW,
};
use macroquad::prelude::*;
use std::f32::consts::PI;

pub const BACKGROUND: Color = Color::new(0.92, 0.92, 0.89, 1.0);
pub const INK: Color = Color::new(0.12, 0.12, 0.12, 1.0);
pub const QUIET: Color = Color::new(0.30, 0.30, 0.28, 1.0);
pub const ACCENT: Color = Color::new(0.80, 0.25, 0.15, 1.0);
/// Place libre dans un salon : un archer gris clair (opaque, voir le piège
/// de transparence plus bas).
pub const GHOST: Color = Color::new(0.72, 0.72, 0.69, 1.0);
const GROUND: Color = Color::new(0.62, 0.60, 0.52, 1.0);
const ROCK: Color = Color::new(0.45, 0.45, 0.47, 1.0);
const BALLOON: Color = style::rgb(0xf5c95c);
/// Hors de la boîte de la carte Boucle : le fond, assombri (opaque).
const OUTSIDE: Color = Color::new(0.80, 0.80, 0.77, 1.0);

/// Couleur propre à chaque joueur (stickman, nom au-dessus, score), selon son
/// numéro : le joueur garde sa couleur même quand il change de place (flèche de
/// téléportation, places tirées au sort). Couleurs opaques (voir `text`).
pub fn player_color(i: usize) -> Color {
    const COLORS: [Color; 4] = [
        Color::new(0.13, 0.38, 0.80, 1.0), // bleu
        Color::new(0.80, 0.14, 0.20, 1.0), // rouge
        Color::new(0.08, 0.55, 0.30, 1.0), // vert
        Color::new(0.88, 0.50, 0.02, 1.0), // orange
    ];
    COLORS[i % COLORS.len()]
}

/// Couleur d'une flèche spéciale (empennage, et marques à l'écran).
pub fn kind_color(kind: ArrowKind) -> Color {
    match kind {
        ArrowKind::Normal => ACCENT,
        ArrowKind::Explosive => Color::new(0.95, 0.45, 0.05, 1.0),
        ArrowKind::Teleport => Color::new(0.55, 0.30, 0.80, 1.0),
        ArrowKind::Bouncy => Color::new(0.15, 0.60, 0.35, 1.0),
        ArrowKind::Shotgun => Color::new(0.80, 0.15, 0.45, 1.0),
        ArrowKind::BlackHole => Color::new(0.42, 0.20, 0.62, 1.0),
    }
}

/// Police du jeu : Fredoka (sous-ensemble latin, licence OFL dans assets/), la
/// même qu'au menu.
static FONT: std::sync::OnceLock<Font> = std::sync::OnceLock::new();

/// Charge la police. À appeler une fois au démarrage, avant tout texte.
pub fn load_font() {
    if let Ok(font) = load_ttf_font_from_bytes(include_bytes!("../assets/Fredoka-SemiBold.ttf")) {
        let _ = FONT.set(font);
    }
}

fn font() -> Option<&'static Font> {
    FONT.get()
}

/// Taille d'un texte dans la police du jeu.
pub fn measure(text: &str, size: f32) -> TextDimensions {
    measure_text(text, font(), size as u16, 1.0)
}

/// Texte en coordonnées écran, avec un liseré clair autour des lettres pour qu'il
/// reste lisible sur le sol, les archers ou les flèches.
pub fn text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let params = |color| TextParams {
        font: font(),
        font_size: size as u16,
        color,
        ..Default::default()
    };
    let r = (size * 0.06).clamp(1.5, 2.5);
    let halo = Color::new(1.0, 1.0, 1.0, color.a);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        draw_text_ex(text, x + r * a.cos(), y + r * a.sin(), params(halo));
    }
    draw_text_ex(text, x, y, params(color));
}

/// Épaisseur des traits (m).
const LINE: f32 = 0.06;
/// Épaisseur du fût d'une flèche (m).
const ARROW_SHAFT: f32 = 0.055;

fn v(p: V) -> Vec2 {
    vec2(p.x, p.y)
}

/// Au-delà des extrémités du terrain, le sol continue à plat jusqu'à cette distance (m) :
/// aucune caméra ne voit de bord.
const HORIZON: f32 = 5000.0;
/// Profondeur du remplissage du sol (m).
const DEPTH: f32 = 500.0;

/// Le sol de la carte : le terrain, ou les corps solides (planètes, îles) sur les cartes qui n'ont pas de sol continu.
/// Les obstacles et l'herbe passent avant, pour que leur pied soit dans la terre.
pub fn ground(world: &World, effects: &Effects, view: View) {
    let px = view.px();
    toybox::room(world, &effects.toys, view);
    cave::crystals_and_glow(world, &effects.cavern, px);
    obstacles(world, effects, px);
    fire::torches(world, px);
    hills::grass(world, effects, view);
    if toybox::is_here(world) {
        toybox::front(world, &effects.toys, view);
    } else if world.bodies.is_empty() {
        terrain(world, effects, view);
    } else {
        if planets::is_here(world) {
            planets::planets(world, &effects.sinking, px);
        } else {
            bodies(world, px);
        }
    }
    cave::ceiling(world, view);
    cave::fireflies(world, px);
    fire::blazes(world, effects, px);
    trees::leaves(world, effects, px);
}

/// Carte Boucle : on assombrit tout ce qui est hors de la boîte et on borde
/// la boîte d'un pointillé, pour montrer où la carte « se referme ». À
/// dessiner après les flèches : une flèche à cheval sur un bord n'en montre
/// que la partie dedans (l'autre est dessinée de l'autre côté).
pub fn wrap_frame(world: &World, px: f32) {
    let Some(b) = world.wrap else {
        return;
    };
    let far = HORIZON;
    let (lo, hi) = (v(b.min), v(b.max));
    // Quatre bandes autour de la boîte.
    draw_rectangle(lo.x - far, hi.y, 2.0 * far, far, OUTSIDE);
    draw_rectangle(lo.x - far, lo.y - far, 2.0 * far, far, OUTSIDE);
    draw_rectangle(lo.x - far, lo.y, far, hi.y - lo.y, OUTSIDE);
    draw_rectangle(hi.x, lo.y, far, hi.y - lo.y, OUTSIDE);
    let w = (LINE * 1.5).max(px * 2.0);
    let corners = [lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y)];
    for i in 0..4 {
        let (a, c) = (corners[i], corners[(i + 1) % 4]);
        let len = a.distance(c);
        let dir = (c - a) / len;
        let (dash, gap) = (px * 14.0, px * 10.0);
        let mut s = 0.0;
        while s < len {
            let e = (s + dash).min(len);
            let (p, q) = (a + dir * s, a + dir * e);
            draw_line(p.x, p.y, q.x, q.y, w, QUIET);
            s = e + gap;
        }
    }
}

/// Décalages où redessiner une flèche proche d'un bord de la boîte `wrap`
/// (carte Boucle), pour qu'elle apparaisse de l'autre côté en même temps.
fn wrap_copies(wrap: Option<Aabb>, p: V, reach: f32) -> Vec<V> {
    let mut out = vec![V::new(0.0, 0.0)];
    let Some(b) = wrap else {
        return out;
    };
    let size = b.max - b.min;
    let xs: Vec<f32> = [0.0, size.x, -size.x]
        .into_iter()
        .filter(|&dx| {
            dx == 0.0 || (dx > 0.0 && p.x - b.min.x < reach) || (dx < 0.0 && b.max.x - p.x < reach)
        })
        .collect();
    let ys: Vec<f32> = [0.0, size.y, -size.y]
        .into_iter()
        .filter(|&dy| {
            dy == 0.0 || (dy > 0.0 && p.y - b.min.y < reach) || (dy < 0.0 && b.max.y - p.y < reach)
        })
        .collect();
    out.clear();
    for &dx in &xs {
        for &dy in &ys {
            out.push(V::new(dx, dy));
        }
    }
    out
}

/// Planètes, îles : formes pleines bordées d'un trait.
fn bodies(world: &World, px: f32) {
    let line = (LINE * 2.0).max(px * 2.0);
    for body in &world.bodies {
        match &body.shape {
            Shape::Disc { center, radius } => {
                let c = v(*center);
                draw_poly(c.x, c.y, 64, *radius, 0.0, GROUND);
                draw_poly_lines(c.x, c.y, 64, *radius, 0.0, line, INK);
            }
            Shape::Poly(points) => {
                let pts: Vec<Vec2> = points.iter().map(|&p| v(p)).collect();
                // Polygone convexe : un éventail de triangles depuis le premier sommet.
                for i in 1..pts.len().saturating_sub(1) {
                    draw_triangle(pts[0], pts[i], pts[i + 1], GROUND);
                }
                for i in 0..pts.len() {
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    draw_line(a.x, a.y, b.x, b.y, line, INK);
                    draw_circle(a.x, a.y, line / 2.0, INK);
                }
            }
        }
    }
}

fn terrain(world: &World, effects: &Effects, view: View) {
    let t = &world.terrain;
    let hills = hills::is_here(world);
    let snowy = mountain::is_here(world);
    let dark = cave::is_here(world);
    let (fill, ink) = if hills {
        (hills::ground_color(world), style::OUTLINE)
    } else if snowy {
        (mountain::ROCK, mountain::LINE)
    } else if dark {
        (cave::DEEP, cave::LINE)
    } else {
        (GROUND, INK)
    };
    let first = t.points[0];
    let last = t.points[t.points.len() - 1];
    let left = V::new(first.x - HORIZON, first.y);
    let right = V::new(last.x + HORIZON, last.y);
    let segments = || {
        std::iter::once((left, first))
            .chain(t.segments())
            .chain(std::iter::once((last, right)))
            .map(|(a, b)| (v(a), v(b)))
    };
    for (a, b) in segments() {
        let bottom = a.y.min(b.y) - DEPTH;
        draw_triangle(a, b, vec2(b.x, bottom), fill);
        draw_triangle(a, vec2(b.x, bottom), vec2(a.x, bottom), fill);
    }
    if hills {
        hills::cloud_shadows(world, effects, view);
    }
    if snowy {
        mountain::slopes(world, view);
    }
    if dark {
        cave::floor(world, view);
    }
    let line = (LINE * 2.0).max(view.px() * 2.0);
    for (a, b) in segments() {
        draw_line(a.x, a.y, b.x, b.y, line, ink);
        // Un joint rond : pas d'encoche entre deux segments.
        draw_circle(b.x, b.y, line / 2.0, ink);
    }
}

/// Rochers, murets et arbres. Les formes remplissent leur boîte de collision :
/// ce qu'on voit est ce que les flèches touchent.
fn obstacles(world: &World, effects: &Effects, px: f32) {
    let pen = Pen::world(px);
    let wind = breeze(world);
    let tint = |c| hills::tint(world, c);
    for (i, o) in world.obstacles.iter().enumerate() {
        let (lo, hi) = (v(o.aabb.min), v(o.aabb.max));
        let (w, h) = (hi.x - lo.x, hi.y - lo.y);
        match o.look {
            // Les coussins, dans `toybox`.
            ObstacleLook::CubeWall if toybox::is_here(world) => {}
            ObstacleLook::CubeWall => {
                draw_rectangle(lo.x, lo.y, w, h, ROCK);
                draw_rectangle_lines(lo.x, lo.y, w, h, LINE.max(px * 1.5), INK);
            }
            ObstacleLook::Rock => {
                let points = style::round_rect(lo, hi, h.min(w) * 0.45);
                pen.shape(&points, tint(style::STONE), 0.3);
            }
            ObstacleLook::Wall | ObstacleLook::BrokenWall => stone_wall(pen, o, wind, tint),
            // Les rangs du toit sont dessinés avec les murs.
            ObstacleLook::House => house::draw(world, effects, i, pen),
            ObstacleLook::Thatch | ObstacleLook::BurntThatch => {}
            // Les arbres sont dessinés en entier dans `trees`.
            ObstacleLook::Trunk | ObstacleLook::Foliage | ObstacleLook::BurntFoliage => {}
            // Les champignons, dans `cave`.
            ObstacleLook::Stem | ObstacleLook::Cap => {}
        }
    }
    trees::draw(world, effects, px);
    cave::mushrooms(world, &effects.cavern, px);
}

/// Les pierres du rang `j` d'un muret : bord gauche, bord droit, couleur.
/// Un rang garde les mêmes quand le haut du muret tombe.
pub fn wall_row(x0: f32, x1: f32, j: i32) -> Vec<(f32, f32, Color)> {
    let salt = (x0 * 97.0) as i32 + j * 7;
    let mut row = Vec::new();
    let mut a = x0;
    while a < x1 {
        let n = row.len() as i32;
        // Des largeurs inégales, et un rang sur deux commence par une petite
        // pierre : les joints ne s'alignent pas.
        let mut wide = 0.42 + 0.3 * hills::hash(salt + n, 2);
        if n == 0 && j % 2 == 0 {
            wide *= 0.65;
        }
        let b = if x1 - a - wide < 0.3 { x1 } else { a + wide };
        let k = 0.07 * hills::hash(salt + n, 3);
        row.push((a, b, style::mix(style::STONE, INK, k)));
        a = b;
    }
    row
}

/// Un vieux muret de pierres sèches, avec du lierre qui retombe d'un côté s'il
/// est entier.
fn stone_wall(pen: Pen, o: &Obstacle, wind: f32, tint: impl Fn(Color) -> Color) {
    let (lo, hi) = (v(o.aabb.min), v(o.aabb.max));
    let rows = o.rows() as i32;
    let row_h = (hi.y - lo.y) / rows as f32;
    let salt = (lo.x * 97.0) as i32;
    // Des joints sombres entre les pierres.
    let inside = style::round_rect(lo + vec2(0.1, 0.0), hi - vec2(0.1, 0.12), 0.1);
    pen.thin(0.2).shape(&inside, pen.ink, 0.0);
    let thin = pen.thin(0.75);
    for j in 0..rows {
        let y = lo.y + (j as f32 + 0.5) * row_h;
        for (n, (x0, x1, color)) in wall_row(lo.x, hi.x, j).into_iter().enumerate() {
            let c = vec2((x0 + x1) / 2.0, y);
            let half = vec2(x1 - x0 - 0.04, row_h - 0.03) / 2.0;
            // Posée un peu de travers.
            let tilt = 0.1 * (hills::hash(salt + j * 11 + n as i32, 4) - 0.5);
            let turn = Vec2::from_angle(tilt);
            let points: Vec<Vec2> = style::round_rect(-half, half, 0.15)
                .into_iter()
                .map(|p| c + turn.rotate(p))
                .collect();
            thin.shape(&points, tint(color), 0.08);
        }
    }
    if o.look == ObstacleLook::BrokenWall {
        return;
    }
    let t = get_time() as f32;
    let flip = if hills::hash(salt, 5) < 0.5 {
        1.0
    } else {
        -1.0
    };
    let edge = if flip > 0.0 { hi.x } else { lo.x };
    let ivy = [
        (-0.85, 0.02, 0.2),
        (-0.55, 0.0, 0.3),
        (-0.15, -0.1, 0.34),
        (0.02, -0.52, 0.28),
        (-0.04, -0.92, 0.24),
        (0.05, -1.28, 0.17),
    ]
    .map(|(x, y, r)| {
        let own = t * 2.0 + y * 7.0;
        let sway = vec2(wind * 0.05 + 0.02 * own.sin(), 0.015 * own.cos());
        (vec2(edge + x * flip, hi.y + y) + sway, r)
    });
    pen.blob(&ivy, tint(style::LEAVES[0]), 0.1);
}

/// Ce que les mécaniques ajoutent à la carte : zones de roche, ballons.
pub fn extras(world: &World, px: f32) {
    let rock = style::shade(hills::tint(world, style::STONE));
    for &(x0, x1) in &world.rock_zones {
        for (a, b) in world.terrain.segments_between(x0, x1) {
            let (a, b) = (
                V::new(a.x.max(x0), world.terrain.height_at(a.x.max(x0))),
                V::new(b.x.min(x1), world.terrain.height_at(b.x.min(x1))),
            );
            let (a, b) = (v(a), v(b));
            // Une bande de roche sous la surface, bien visible de loin, qui
            // s'amincit à ses deux bouts.
            let depth = |x: f32| {
                let edge = ((x - x0).min(x1 - x) / 1.5).clamp(0.0, 1.0);
                (0.8_f32).max(px * 7.0) * edge.sqrt()
            };
            let low = |p: Vec2| vec2(p.x, p.y - depth(p.x));
            draw_triangle(a, b, low(b), rock);
            draw_triangle(a, low(b), low(a), rock);
            draw_line(
                a.x,
                a.y,
                b.x,
                b.y,
                (LINE * 2.5).max(px * 3.0),
                style::OUTLINE,
            );
        }
    }
    let pen = Pen::world(px);
    for b in &world.balloons {
        let c = v(b.pos);
        let foot = c - vec2(0.0, b.radius);
        let string = (LINE * 0.5).max(px);
        draw_line(foot.x, foot.y, foot.x, foot.y - 1.2, string, pen.ink);
        pen.blob(&[(c, b.radius)], BALLOON, b.radius * 0.35);
        let shine = c + vec2(-0.35, 0.35) * b.radius;
        pen.dot(shine, b.radius * 0.18, WHITE);
    }
}

/// Trace du dernier tir : de petits tirets fins et discrets. La couleur est
/// opaque, mélangée à la main entre le fond et le gris (une transparence
/// laisserait voir le blanc de la page à travers le canevas WebGL).
pub fn trail(world: &World, arrow: usize, points: &[V], px: f32) {
    if planets::is_here(world) {
        let moving = world.arrows.get(arrow).is_some_and(Arrow::is_moving);
        planets::trail(points, moving, px);
        return;
    }
    const TRAIL_JUMP: f32 = 8.0;
    let color = if cave::is_here(world) {
        cave::TRAIL
    } else if toybox::is_here(world) {
        toybox::TRAIL
    } else {
        Color::new(0.62, 0.62, 0.59, 1.0)
    };
    let w = px * 1.2;
    // Tirets et espaces de longueur fixe à l'écran, quelle que soit la vitesse.
    let (dash, gap) = (px * 5.0, px * 6.0);
    let period = dash + gap;
    let mut along = 0.0_f32;
    for pair in points.windows(2) {
        let (a, b) = (v(pair[0]), v(pair[1]));
        let len = a.distance(b);
        // Un saut (carte Boucle : la flèche sort d'un côté et revient de
        // l'autre) n'est pas tracé.
        if len <= 0.0 || len > TRAIL_JUMP {
            continue;
        }
        let dir = (b - a) / len;
        let mut s = 0.0;
        while s < len {
            let phase = (along + s) % period;
            let step = if phase < dash {
                let end = (s + dash - phase).min(len);
                let (p, q) = (a + dir * s, a + dir * end);
                draw_line(p.x, p.y, q.x, q.y, w, color);
                end - s
            } else {
                (period - phase).min(len - s)
            };
            s += step.max(1e-4);
        }
        along = (along + len) % period;
    }
}

pub fn target(world: &World, debug: bool, px: f32) {
    let Some(t) = world.target else {
        return;
    };
    let b = t.aabb();
    let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
    let pen = Pen::world(px);
    let board = style::round_rect(v(b.min), v(b.max), 0.18);
    pen.shape(&board, style::SKIN, 0.09);
    let c = vec2(t.pos.x, t.pos.y + t.height * 0.65);
    pen.dot(c, t.half_width * 0.78, ACCENT);
    pen.dot(c, t.half_width * 0.5, style::SKIN);
    pen.dot(c, t.half_width * 0.24, ACCENT);
    if debug {
        draw_rectangle_lines(b.min.x, b.min.y, w, h, LINE * 0.5, GREEN);
    }
}

/// Fût clair des flèches et sombre qui le cerne, sur les cartes sombres.
fn light_arrows(world: &World) -> Option<(Color, Color)> {
    if cave::is_here(world) {
        Some((cave::ARROW, cave::LINE))
    } else if planets::is_here(world) {
        Some((planets::ARROW, planets::LINE))
    } else {
        None
    }
}

/// Les flèches ; sur la carte Boucle, une flèche près d'un bord est
/// aussi dessinée de l'autre côté.
pub fn arrows(world: &World, arrows: &[Arrow], cfg: &Config, px: f32) {
    let wrap = world.wrap;
    let light = light_arrows(world);
    for arrow in arrows {
        if arrow.state == ArrowState::Gone || arrow.in_animal.is_some() {
            continue;
        }
        let (tail, tip) = (arrow.tail(cfg), arrow.pos);
        if arrow.kind == ArrowKind::BlackHole {
            // Le puits d'abord, sous la flèche et à part : il déborde
            // largement de la flèche.
            let c = arrow.well_center(cfg);
            for d in wrap_copies(wrap, c, BLACK_HOLE_HALO) {
                draw_black_hole(v(c + d), arrow.well, px, get_time() as f32);
            }
        }
        for d in wrap_copies(wrap, tip, cfg.arrow_length + 0.2) {
            let (tail, tip) = (v(tail + d), v(tip + d));
            if let Some((shaft, line)) = light {
                // Claire et cernée de sombre : lisible sur la roche comme
                // devant la sortie de la grotte ou l'espace.
                for turn in 0..4 {
                    let off = Vec2::from_angle(turn as f32 * PI / 2.0 + PI / 4.0) * px * 1.5;
                    draw_inked_arrow(tail + off, tip + off, arrow.kind, line, px, 1.0);
                }
                draw_inked_arrow(tail, tip, arrow.kind, shaft, px, 1.0);
            } else {
                draw_arrow_scaled(tail, tip, arrow.kind, px, 1.0);
            }
        }
    }
}

/// Les flèches plantées dans un animal, à dessiner après lui : la pointe est
/// dans le corps, on ne la voit pas.
pub fn arrows_in_animals(world: &World, arrows: &[Arrow], cfg: &Config, px: f32) {
    let ink = light_arrows(world).map_or_else(arrow_ink, |(shaft, _)| shaft);
    for arrow in arrows.iter().filter(|a| a.in_animal.is_some()) {
        let end = arrow.pos - V::from_angle(arrow.angle) * 0.25;
        draw_shaft(v(arrow.tail(cfg)), v(end), arrow.kind, ink, px, 1.0);
    }
}

/// Rayon du halo dessiné autour d'un trou noir actif (m), pour le dessin
/// seulement : l'attraction porte bien plus loin (`BLACK_HOLE_REACH`).
const BLACK_HOLE_HALO: f32 = 3.0;

/// Trou noir centré sur `c` (mètres). Actif (`well`) : un disque noir cerclé
/// de violet, et quelques points qui s'enroulent vers lui dans un halo
/// discret. Éteint : seulement un petit disque sombre. Couleurs opaques,
/// mélangées à la main (voir le piège de transparence WebGL).
fn draw_black_hole(c: Vec2, well: bool, px: f32, t: f32) {
    let color = kind_color(ArrowKind::BlackHole);
    if !well {
        draw_circle(c.x, c.y, 0.22_f32.max(px * 3.0), INK);
        draw_circle_lines(c.x, c.y, 0.22_f32.max(px * 3.0), px * 1.5, color);
        return;
    }
    // Un halo discret, bien plus petit que la portée réelle (qui couvre
    // presque tout l'écran en vol) : un cercle pâle et quelques points qui
    // s'enroulent lentement vers le centre.
    let pale = Color::new(0.86, 0.82, 0.92, 1.0);
    let mid = Color::new(0.70, 0.60, 0.82, 1.0);
    let halo = BLACK_HOLE_HALO;
    draw_circle_lines(c.x, c.y, halo, px, pale);
    let arms = 3;
    let dots = 6;
    for arm in 0..arms {
        for k in 0..dots {
            // u va de 0 (bord du halo) à 1 (centre) et avance avec le temps.
            let u = ((k as f32 + t * 1.2) / dots as f32).fract();
            let r = (halo - BLACK_HOLE_SWALLOW) * (1.0 - u) + BLACK_HOLE_SWALLOW;
            let a = arm as f32 * std::f32::consts::TAU / arms as f32 + u * 3.0 + t * 0.6;
            let p = c + vec2(a.cos(), a.sin()) * r;
            let col = if u < 0.5 { mid } else { color };
            draw_circle(p.x, p.y, (0.03 + 0.04 * u).max(px * 1.2), col);
        }
    }
    let core = BLACK_HOLE_SWALLOW.max(px * 5.0);
    draw_circle(c.x, c.y, core * 1.2, color);
    draw_circle(c.x, c.y, core, INK);
}

/// Flèche de la queue à la pointe, avec les détails (pointe, empennage,
/// épaisseurs) multipliés par `k` : sert à dessiner une flèche en grand, à
/// l'écran. Le trait garde au moins 2 pixels de large.
fn draw_arrow_scaled(tail: Vec2, tip: Vec2, kind: ArrowKind, px: f32, k: f32) {
    draw_inked_arrow(tail, tip, kind, arrow_ink(), px, k);
}

/// La même, d'encre `ink`. L'empennage prend la couleur du pouvoir.
fn draw_inked_arrow(tail: Vec2, tip: Vec2, kind: ArrowKind, ink: Color, px: f32, k: f32) {
    let dir = (tip - tail).normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    // Le fût s'arrête dans la pointe, qui reste bien fine.
    draw_shaft(tail, tip - dir * (0.15 * k), kind, ink, px, k);
    // Pointe : sombre, ou de la couleur du pouvoir, cernée de sombre.
    let long = (0.27 * k).max(px * 4.0);
    let head = |grow: f32, c: Color| {
        let front = tip + dir * grow * 1.8;
        let base = tip - dir * (long + grow);
        let half = side * (long * 0.36 + grow);
        draw_triangle(front, base + half, base - half, c);
    };
    if kind == ArrowKind::Normal {
        head(0.0, ink);
    } else {
        head((0.025 * k).max(px * 0.8), ink);
        head(0.0, kind_color(kind));
    }
    if kind == ArrowKind::Explosive {
        let base = tip - dir * (0.28 * k);
        let r = (0.095 * k).max(px * 2.4);
        draw_circle(base.x, base.y, r + (0.025 * k).max(px * 0.8), ink);
        draw_circle(base.x, base.y, r, kind_color(kind));
    }
}

fn arrow_ink() -> Color {
    style::mix(style::OUTLINE, INK, 0.45)
}

/// Couleur de l'empennage : celle du trait, ou celle du pouvoir de la flèche.
fn feather_color(kind: ArrowKind, ink: Color) -> Color {
    if kind == ArrowKind::Normal {
        ink
    } else {
        kind_color(kind)
    }
}

/// Le fût et l'empennage d'une flèche, sans sa pointe.
fn draw_shaft(tail: Vec2, tip: Vec2, kind: ArrowKind, ink: Color, px: f32, k: f32) {
    let shaft = (ARROW_SHAFT * k).max(px * 1.5);
    draw_line(tail.x, tail.y, tip.x, tip.y, shaft, ink);
    let dir = (tip - tail).normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    // Empennage : deux chevrons aussi fins que le fût.
    let color = feather_color(kind, ink);
    let feather = (0.045 * k).max(px * 1.1);
    let size = k.max(px * 7.0);
    for back in [0.0, 0.15] {
        let root = tail + dir * (back * size);
        for s in [1.0, -1.0] {
            let end = root + (side * (0.12 * s) - dir * 0.14) * size;
            draw_line(root.x, root.y, end.x, end.y, feather, color);
        }
    }
}

/// Bulle d'une flèche sortie de l'écran (voir `offscreen`), cerclée de la
/// couleur du tireur : la flèche telle qu'elle vole, un triangle de son côté
/// et sa distance.
pub fn offscreen_bubble(b: &Bubble) {
    let (c, r) = (b.at, offscreen::RADIUS);
    let color = player_color(b.owner);
    let side = vec2(-b.toward.y, b.toward.x);
    let base = c + b.toward * (r + 2.0);
    draw_triangle(
        c + b.toward * (r + 17.0),
        base + side * 12.0,
        base - side * 12.0,
        color,
    );
    draw_poly(c.x, c.y, 48, r, 0.0, color);
    draw_poly(c.x, c.y, 48, r - 3.5, 0.0, WHITE);

    // L'axe Y de l'écran va vers le bas.
    let dir = vec2(b.angle.cos(), -b.angle.sin());
    let len = r * 1.25;
    draw_arrow_scaled(
        c - dir * (len / 2.0),
        c + dir * (len / 2.0),
        b.kind,
        1.0,
        len / 1.5,
    );
    if b.kind == ArrowKind::BlackHole {
        draw_circle(c.x, c.y, 7.0, kind_color(b.kind));
        draw_circle(c.x, c.y, 5.0, INK);
    }

    // La distance sur le bord de la bulle, à l'opposé si le triangle est en bas.
    let below = if b.toward.y > 0.5 { -1.0 } else { 1.0 };
    let label = format!("{} m", b.distance.round().max(1.0));
    let m = measure(&label, 20.0);
    let y = c.y + below * r;
    // Étiquette arrondie, posée sur le cercle.
    for (h, fill) in [(13.0, color), (10.5, WHITE)] {
        draw_rectangle(c.x - m.width / 2.0, y - h, m.width, h * 2.0, fill);
        for s in [-1.0, 1.0] {
            draw_poly(c.x + s * m.width / 2.0, y, 32, h, 0.0, fill);
        }
    }
    text(&label, c.x - m.width / 2.0, y + 7.0, 20.0, INK);
    if b.count > 1 {
        text(
            &format!("x{}", b.count),
            c.x + r * 0.6,
            c.y - below * r * 0.6 + 7.0,
            20.0,
            color,
        );
    }
}

/// Flèches par tir (crescendo) : `count` petites flèches debout, côte à
/// côte, à partir de `top_left` (coordonnées écran), hautes de `height`,
/// l'empennage dans la couleur du pouvoir `kind`. Renvoie la largeur occupée.
pub fn arrow_count(count: u32, kind: ArrowKind, top_left: Vec2, height: f32) -> f32 {
    let step = height * 0.45;
    let fletch = feather_color(kind, arrow_ink());
    for i in 0..count {
        let x = top_left.x + height * 0.2 + i as f32 * step;
        let (tip, tail) = (vec2(x, top_left.y), vec2(x, top_left.y + height));
        draw_line(x, tip.y + 2.0, x, tail.y, 2.0, INK);
        let head = height * 0.26;
        draw_triangle(
            tip,
            vec2(x - height * 0.1, tip.y + head),
            vec2(x + height * 0.1, tip.y + head),
            INK,
        );
        // Empennage : deux paires de plumes rabattues vers l'arrière.
        for back in [0.32, 0.16] {
            let y0 = tail.y - height * back;
            for s in [-1.0, 1.0] {
                let end = vec2(x + s * height * 0.15, y0 + height * 0.14);
                draw_line(x, y0, end.x, end.y, 2.0, fletch);
            }
        }
    }
    height * 0.4 + count.saturating_sub(1) as f32 * step
}

/// Petit dessin d'une flèche spéciale, en coordonnées écran, centré sur
/// `center` dans une case d'environ `size` × `size` pixels : la flèche telle
/// qu'elle apparaît en jeu, plus ce qu'elle fait (rebond, gerbe, souffle…).
pub fn arrow_icon(kind: ArrowKind, center: Vec2, size: f32) {
    let len = size * 0.8;
    // Pixels par mètre : la flèche de 1,1 m fait `len` pixels.
    let k = len / 1.1 * 0.75;
    let color = kind_color(kind);
    let flat = |c: Vec2, angle: f32, len: f32| {
        let d = vec2(angle.cos(), -angle.sin()) * (len / 2.0);
        (c - d, c + d)
    };
    match kind {
        ArrowKind::Shotgun => {
            // Une gerbe de cinq flèches en éventail.
            let from = center - vec2(size * 0.42, 0.0);
            for i in 0..5 {
                let a = (i as f32 - 2.0) * 0.22;
                let d = vec2(a.cos(), -a.sin());
                let tail = from + d * (size * 0.12);
                let tip = from + d * (size * 0.84);
                draw_arrow_scaled(tail, tip, kind, 1.0, k * 0.6);
            }
        }
        ArrowKind::Bouncy => {
            // Elle tombe, touche le sol et repart.
            let ground = center.y + size * 0.32;
            draw_line(
                center.x - size * 0.5,
                ground,
                center.x + size * 0.5,
                ground,
                3.0,
                GROUND,
            );
            let hit = vec2(center.x - size * 0.05, ground - 2.0);
            dotted(center + vec2(-size * 0.5, -size * 0.3), hit, color);
            let (tail, tip) = (
                hit + vec2(size * 0.06, -size * 0.06),
                hit + vec2(size * 0.45, -size * 0.55),
            );
            draw_arrow_scaled(tail, tip, kind, 1.0, k * 0.8);
        }
        ArrowKind::Explosive => {
            let (tail, tip) = flat(center - vec2(size * 0.12, 0.0), 0.0, len * 0.75);
            draw_arrow_scaled(tail, tip, kind, 1.0, k);
            // Le souffle autour de la pointe.
            for (r, w) in [(size * 0.16, 3.0), (size * 0.26, 2.0)] {
                draw_circle_lines(tip.x + size * 0.05, tip.y, r, w, color);
            }
        }
        ArrowKind::Teleport => {
            let (tail, tip) = flat(center - vec2(size * 0.15, size * 0.05), 0.0, len * 0.7);
            dotted(tip, tip + vec2(size * 0.22, size * 0.0), color);
            // L'archer réapparaît au bout.
            let feet = vec2(center.x + size * 0.38, center.y + size * 0.3);
            let h = size * 0.5;
            let hip = feet - vec2(0.0, h * 0.5);
            let neck = feet - vec2(0.0, h * 0.8);
            for (a, b) in [
                (hip, feet - vec2(h * 0.12, 0.0)),
                (hip, feet + vec2(h * 0.12, 0.0)),
                (hip, neck),
            ] {
                draw_line(a.x, a.y, b.x, b.y, 3.0, color);
            }
            draw_circle_lines(neck.x, neck.y - h * 0.1, h * 0.1, 3.0, color);
            draw_arrow_scaled(tail, tip, kind, 1.0, k * 0.9);
        }
        ArrowKind::BlackHole => {
            // Un disque noir cerclé de violet, et une flèche qui s'y enroule.
            let c = center + vec2(size * 0.18, 0.0);
            draw_circle_lines(
                c.x,
                c.y,
                size * 0.34,
                2.0,
                Color::new(0.80, 0.72, 0.88, 1.0),
            );
            let path = |u: f32| {
                let a = std::f32::consts::PI + u * 2.6;
                let r = size * (0.62 - 0.4 * u);
                c + vec2(a.cos(), -a.sin()) * r
            };
            for i in 0..10 {
                let p = path(0.15 + i as f32 * 0.07);
                draw_circle(p.x, p.y, 2.0, color);
            }
            let (tail, tip) = (path(0.0), path(0.1));
            let d = (tip - tail).normalize() * (len * 0.45);
            draw_arrow_scaled(tip - d, tip, ArrowKind::Normal, 1.0, k * 0.7);
            draw_circle(c.x, c.y, size * 0.17, color);
            draw_circle(c.x, c.y, size * 0.12, INK);
        }
        ArrowKind::Normal => {
            let (tail, tip) = flat(center, 0.0, len);
            draw_arrow_scaled(tail, tip, kind, 1.0, k * 1.2);
        }
    }
}

/// Cercle qui bat autour de chaque ballon, pour les repérer de loin en vue
/// d'ensemble.
pub fn balloon_halos(world: &World, px: f32) {
    let beat = (get_time() as f32 * 5.0).sin() * 0.5 + 0.5;
    for b in &world.balloons {
        let r = b.radius + px * (7.0 + 5.0 * beat);
        draw_circle_lines(b.pos.x, b.pos.y, r, px * 2.5, ACCENT);
    }
}

/// Ballon bonus en coordonnées écran, avec une flèche qui file vers lui.
pub fn balloon_icon(center: Vec2, size: f32) {
    let r = size * 0.2;
    let c = center + vec2(size * 0.22, -size * 0.1);
    draw_line(c.x, c.y + r, c.x - 4.0, c.y + r + size * 0.28, 2.0, QUIET);
    draw_circle(c.x, c.y, r, BALLOON);
    draw_circle_lines(c.x, c.y, r, 2.5, INK);
    draw_circle(c.x - r * 0.3, c.y - r * 0.3, r * 0.2, WHITE);
    let k = size / 1.1 * 0.5;
    let tail = center + vec2(-size * 0.5, size * 0.2);
    let tip = center + vec2(-size * 0.05, size * 0.0);
    draw_arrow_scaled(tail, tip, ArrowKind::Normal, 1.0, k);
}

/// Pointillés de `a` à `b`, en coordonnées écran.
fn dotted(a: Vec2, b: Vec2, color: Color) {
    let n = (a.distance(b) / 9.0).max(1.0) as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        draw_circle(p.x, p.y, 2.0, color);
    }
}

/// Ce qui change l'allure d'un archer, sans rien changer à la partie.
#[derive(Clone, Copy)]
pub struct Look {
    pub color: Color,
    pub character: Character,
    /// Pouvoir de la flèche encochée.
    pub kind: ArrowKind,
    /// Vent dans l'écharpe, de -1 (vers la gauche) à 1 (vers la droite).
    pub wind: f32,
    /// L'IA : un épouvantail.
    pub scarecrow: bool,
}

impl Look {
    pub fn new(color: Color, character: Character, world: &World) -> Self {
        Self {
            color,
            character,
            kind: ArrowKind::Normal,
            wind: breeze(world),
            scarecrow: false,
        }
    }
}

/// Vent le plus fort du jeu (m/s²), celui de la case « Vent ».
const FULL_WIND: f32 = 4.2;

/// Vent de la carte pour le décor et les écharpes, de -1 à 1 : toujours un
/// petit souffle sur les cartes à ciel ouvert, même sans vent dans la partie.
pub fn breeze(world: &World) -> f32 {
    let w = (world.wind / FULL_WIND).clamp(-1.0, 1.0);
    let open = world.bodies.is_empty() && !cave::is_here(world) && !toybox::is_here(world);
    if open && w.abs() < 0.25 {
        return if w < 0.0 { -0.25 } else { 0.25 };
    }
    w
}

/// Archer avec son arc. `shot` = réglage en cours, pour bander l'arc ;
/// sans réglage, l'arc est tenu au repos, tourné vers l'adversaire.
pub fn archer(archer: &Archer, cfg: &Config, shot: Option<Shot>, look: Look, px: f32) {
    let t = get_time() as f32;
    // Repère de l'archer : debout le long de `up` (tourné sur une planète).
    let up = v(archer.up);
    let right = vec2(up.y, -up.x);
    let frame = up.y.atan2(up.x) - std::f32::consts::FRAC_PI_2;
    let rest = frame
        + match archer.side {
            Side::Left => 0.3,
            Side::Right => std::f32::consts::PI - 0.3,
        };
    let (angle, power) = shot.map_or((rest, 0.0), |s| (s.angle, s.power));
    let pose = archer.bow_pose(angle, power, cfg);
    let (dir, grip, nock) = (v(pose.dir), v(pose.grip), v(pose.nock));
    // Il regarde du côté où il vise.
    let front = if dir.dot(right) < 0.0 { -right } else { right };

    let ghost = look.color == GHOST;
    let me = Figure {
        feet: v(archer.pos),
        up,
        front,
        height: cfg.archer_height,
        color: look.color,
        character: look.character,
        ghost,
        scarecrow: look.scarecrow,
    };
    let pen = me.pen(Pen::world(px));
    let (arm, skin) = (me.limb_width() * 0.9, me.arm());
    let shoulder = me.shoulder();

    me.scarf(pen, look.wind, t + archer.pos.x);
    me.legs(pen, 0.12);
    // Arc et corde derrière la tête, comme au menu : le visage reste lisible.
    let wood = if ghost { look.color } else { style::WOOD };
    style::bow(pen, grip, dir, cfg.archer_height, power, Some(nock), wood);
    if me.scarecrow {
        // L'autre bout du bâton qui lui sert de bras, tout droit derrière.
        let back = shoulder - (grip - shoulder).normalize() * 0.6;
        pen.limb(&[shoulder, back], arm, skin);
    } else {
        // Le bras arrière tire la corde, coude vers le bas.
        let elbow = nock - dir * 0.16 - up * 0.2;
        pen.limb(&[shoulder, elbow, nock], arm, skin);
    }
    // Flèche encochée pendant la visée ; elle passe derrière la tête, pour
    // que le visage reste lisible.
    if shot.is_some() {
        draw_arrow_scaled(nock, v(pose.tip), look.kind, px, 1.0);
    }
    me.tunic(pen);
    me.head(pen);
    // Le bras avant tient l'arc.
    pen.limb(&[shoulder, grip], arm, skin);
}

/// Points de vie : une pastille par PV au-dessus de la tête.
pub fn hp_pips(archer: &Archer, cfg: &Config, px: f32) {
    let r = (0.12_f32).max(px * 4.0);
    let gap = r * 2.6;
    // Au-dessus de la tête, le long de `up` ; les pastilles restent alignées
    // à l'horizontale de l'écran pour se lire d'un coup d'œil.
    let top = archer.pos + archer.up * (cfg.archer_height + 0.5 + r);
    let y = top.y;
    let n = cfg.archer_hp as i32;
    for i in 0..n {
        let x = top.x + (i as f32 - (n - 1) as f32 / 2.0) * gap;
        if (i as u8) < archer.hp {
            draw_circle(x, y, r, ACCENT);
        } else {
            draw_circle_lines(x, y, r, r * 0.3, QUIET);
        }
    }
}

/// Bouton texte en coordonnées écran. Renvoie vrai s'il est cliqué.
pub fn button(label: &str, center: Vec2, width: f32) -> bool {
    let h = 56.0;
    let rect = Rect::new(center.x - width / 2.0, center.y - h / 2.0, width, h);
    let hover = rect.contains(Vec2::from(mouse_position()));
    let fill = if hover {
        Color::new(1.0, 1.0, 1.0, 1.0)
    } else {
        Color::new(1.0, 1.0, 1.0, 0.75)
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, INK);
    let size = measure(label, 30.0);
    text(
        label,
        center.x - size.width / 2.0,
        center.y + size.offset_y / 2.0 - 2.0,
        30.0,
        INK,
    );
    hover && is_mouse_button_pressed(MouseButton::Left)
}

/// Texte centré horizontalement, en coordonnées écran.
pub fn centered_text(s: &str, y: f32, size: f32, color: Color) {
    let m = measure(s, size);
    text(s, (screen_width() - m.width) / 2.0, y, size, color);
}

/// Ligne centrée faite de morceaux de couleurs différentes.
pub fn centered_spans(spans: &[(String, Color)], y: f32, size: f32) {
    let width: f32 = spans.iter().map(|(s, _)| measure(s, size).width).sum();
    let mut x = (screen_width() - width) / 2.0;
    for (s, color) in spans {
        text(s, x, y, size, *color);
        x += measure(s, size).width;
    }
}

/// Cercle qui marque un impact (choc de flèches, archer touché), `t` de 0 à 1
/// pour l'animation d'apparition.
pub fn impact(at: V, color: Color, t: f32, px: f32) {
    let at = v(at);
    let r = 0.5 + 0.4 * t.clamp(0.0, 1.0);
    draw_circle_lines(at.x, at.y, r, (px * 2.5).max(LINE), color);
}

/// Explosion en deux temps, `t` de 0 à 1. D'abord le feu : un disque rouge
/// orangé de `fire` (la zone qui blesse) qui jaillit puis s'éteint. Puis le
/// souffle : une onde bleu gris qui part du bord du feu jusqu'à `blast` (la
/// zone qui repousse), avec le cercle de sa portée qui s'efface. Couleurs
/// opaques mélangées au fond à la main (la transparence laisse voir le blanc
/// de la page à travers le canevas).
pub fn explosion(at: V, fire: f32, blast: f32, t: f32, px: f32) {
    let t = t.clamp(0.0, 1.0);
    // Mélange de `c` avec le blanc du fond : k = 1 couleur pleine, 0 fond.
    let mix = |c: Color, k: f32| {
        let k = k.clamp(0.0, 1.0);
        Color::new(
            1.0 - (1.0 - c.r) * k,
            1.0 - (1.0 - c.g) * k,
            1.0 - (1.0 - c.b) * k,
            1.0,
        )
    };
    let smoke = Color::new(0.40, 0.50, 0.66, 1.0);
    let flame = Color::new(0.92, 0.22, 0.04, 1.0);
    let core = Color::new(1.0, 0.72, 0.10, 1.0);
    // Second temps, dessiné dessous : le souffle (de t = 0,15 à la fin).
    let u = ((t - 0.15) / 0.85).clamp(0.0, 1.0);
    if t >= 0.15 {
        let k = 1.0 - u;
        // Portée du souffle : un cercle fin qui s'efface.
        draw_circle_lines(
            at.x,
            at.y,
            blast,
            (px * 2.0).max(0.04),
            mix(smoke, 0.55 * k),
        );
        // L'onde qui part du bord du feu.
        let ease = 1.0 - (1.0 - u) * (1.0 - u);
        let r = fire + (blast - fire) * ease;
        let thick = (0.45 * k).max(px * 2.0);
        draw_circle_lines(at.x, at.y, r, thick, mix(smoke, k));
    }
    // Premier temps : le feu (de 0 à 0,55), au-dessus.
    let f = t / 0.55;
    if f < 1.0 {
        let grow = (f / 0.2).min(1.0);
        let k = if f < 0.4 { 1.0 } else { 1.0 - (f - 0.4) / 0.6 };
        let r = fire * (0.5 + 0.5 * grow);
        draw_circle(at.x, at.y, r, mix(flame, 0.85 * k));
        draw_circle(at.x, at.y, r * 0.55, mix(core, k));
        draw_circle_lines(at.x, at.y, r, (px * 2.5).max(0.06), mix(flame, k));
    }
}

/// Trajectoire prévue pendant la visée : des points espacés.
pub fn preview(points: &[V], px: f32) {
    let r = (LINE * 1.2).max(px * 3.0);
    let color = Color::new(ACCENT.r, ACCENT.g, ACCENT.b, 0.8);
    for p in points.iter().step_by(3) {
        draw_circle(p.x, p.y, r, color);
    }
}

/// Jauge de force en coordonnées écran, centrée sur `center` : remplissage à
/// `power` (0 à 1) dans la couleur du joueur, graduations tous les 25 %, la
/// force chiffrée à droite et un repère noir à la force du tir précédent.
pub fn power_gauge(center: Vec2, power: f32, prev: Option<f32>, color: Color) {
    let (w, h) = (180.0, 16.0);
    let (x, y) = (center.x - w / 2.0, center.y - h / 2.0);
    draw_rectangle(x, y, w, h, WHITE);
    draw_rectangle(x, y, w * power.clamp(0.0, 1.0), h, color);
    for i in 1..4 {
        let tx = x + w * i as f32 / 4.0;
        draw_line(tx, y + h * 0.55, tx, y + h, 1.5, INK);
    }
    draw_rectangle_lines(x, y, w, h, 2.0, INK);
    if let Some(p) = prev {
        // Repère du tir précédent : un trait qui dépasse, et un petit triangle dessus.
        let px = x + w * p.clamp(0.0, 1.0);
        draw_line(px, y - 5.0, px, y + h + 5.0, 3.0, INK);
        draw_triangle(
            vec2(px - 6.0, y - 13.0),
            vec2(px + 6.0, y - 13.0),
            vec2(px, y - 5.0),
            INK,
        );
        // Sa valeur au-dessus, pour viser un chiffre précis.
        let prev_label = format!("{}", (p * 100.0).round() as i32);
        let m = measure(&prev_label, 17.0);
        text(&prev_label, px - m.width / 2.0, y - 17.0, 17.0, INK);
    }
    let label = format!("{} %", (power * 100.0).round() as i32);
    let m = measure(&label, 24.0);
    text(
        &label,
        x + w + 10.0,
        center.y + m.offset_y / 2.0 - 1.0,
        24.0,
        INK,
    );
}

/// Numéro de version, discret, en bas à droite de l'écran.
pub fn version() {
    let label = concat!("v", env!("BALLISTIC_BUILD"));
    let size = 16.0;
    let m = measure(label, size);
    text(
        label,
        screen_width() - m.width - 12.0,
        screen_height() - 10.0,
        size,
        QUIET,
    );
}

/// Indicateur de vent en coordonnées écran, ancré en haut à droite : une grosse
/// flèche dont la longueur suit la force, sans texte ni cadre.
pub fn wind(wind: f32, wind_max: f32, top_right: Vec2) {
    let ratio = (wind.abs() / wind_max.max(0.01)).min(1.0);
    let w = 230.0;
    let (x, y) = (top_right.x - w, top_right.y);
    if ratio < 0.02 {
        return;
    }

    // Au moins un quart de la largeur, même par vent faible.
    let dir = wind.signum();
    let len = 50.0 + 140.0 * ratio;
    let (cx, cy) = (x + w / 2.0, y + 30.0);
    let (a, b) = (cx - dir * len / 2.0, cx + dir * len / 2.0);
    let head = 17.0;
    let color = ACCENT;
    draw_line(a, cy, b - dir * head, cy, 4.5, color);
    draw_triangle(
        vec2(b, cy),
        vec2(b - dir * head, cy - 8.5),
        vec2(b - dir * head, cy + 8.5),
        color,
    );
    // Petites barbes à la queue, comme un empennage, pour lire le sens d'un coup d'œil.
    for k in 0..2 {
        let tx = a + dir * (k as f32 * 9.0);
        draw_line(tx, cy, tx - dir * 10.0, cy - 9.0, 3.0, color);
        draw_line(tx, cy, tx - dir * 10.0, cy + 9.0, 3.0, color);
    }
}

/// Traînées de vent qui traversent l'écran dans le sens du vent, en coordonnées
/// écran. Leur nombre, leur longueur et leur vitesse suivent la force. Sans état :
/// les positions se déduisent de l'heure.
pub fn wind_streaks(wind: f32, wind_max: f32) {
    let ratio = (wind.abs() / wind_max.max(0.01)).min(1.0);
    if ratio < 0.02 {
        return;
    }
    let (sw, sh) = (screen_width(), screen_height());
    let t = get_time() as f32;
    let dir = wind.signum();
    let count = (6.0 + 18.0 * ratio) as usize;
    // Pseudo-hasard stable par traînée.
    let hash = |i: usize, k: u32| {
        let n = (i as u32)
            .wrapping_mul(2_654_435_761)
            .wrapping_add(k.wrapping_mul(40_503));
        let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    for i in 0..count {
        let len = (20.0 + 30.0 * hash(i, 1)) * (0.5 + ratio);
        let speed = (250.0 + 250.0 * hash(i, 2)) * (0.3 + ratio);
        let span = sw + 2.0 * len;
        let x = (hash(i, 3) * span + t * speed).rem_euclid(span) - len;
        let x = if dir > 0.0 { x } else { sw - x };
        // Légère ondulation verticale.
        let y = hash(i, 4) * sh * 0.9 + 6.0 * (t * 2.0 + i as f32).sin();
        // Couleurs opaques : une transparence laisserait voir le blanc de la
        // page à travers le canevas WebGL.
        let k = 0.15 + 0.15 * hash(i, 5);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let color = Color::new(
            mix(BACKGROUND.r, INK.r),
            mix(BACKGROUND.g, INK.g),
            mix(BACKGROUND.b, INK.b),
            1.0,
        );
        draw_line(x, y, x - dir * len, y, 1.5, color);
    }
}

/// Petit drapeau de langue dans `r` : tricolore français, ou drapeau
/// britannique simplifié pour l'anglais. Couleurs opaques.
pub fn flag(english: bool, r: Rect) {
    let white = WHITE;
    if english {
        let blue = Color::new(0.0, 0.14, 0.49, 1.0);
        let red = Color::new(0.78, 0.06, 0.18, 1.0);
        draw_rectangle(r.x, r.y, r.w, r.h, blue);
        for mirror in [false, true] {
            diagonal_band(r, r.h * 0.1, mirror, white);
            diagonal_band(r, r.h * 0.04, mirror, red);
        }
        let (c, t) = (r.center(), r.h / 3.0);
        draw_rectangle(c.x - t / 2.0, r.y, t, r.h, white);
        draw_rectangle(r.x, c.y - t / 2.0, r.w, t, white);
        let t = r.h / 5.0;
        draw_rectangle(c.x - t / 2.0, r.y, t, r.h, red);
        draw_rectangle(r.x, c.y - t / 2.0, r.w, t, red);
    } else {
        let w = r.w / 3.0;
        draw_rectangle(r.x, r.y, w, r.h, Color::new(0.0, 0.14, 0.58, 1.0));
        draw_rectangle(r.x + w, r.y, w, r.h, white);
        draw_rectangle(
            r.x + 2.0 * w,
            r.y,
            r.w - 2.0 * w,
            r.h,
            Color::new(0.94, 0.25, 0.21, 1.0),
        );
    }
}

/// Un haut-parleur dans `r` : des ondes quand le son est actif, une croix
/// quand il est coupé.
pub fn speaker(r: Rect, muted: bool) {
    let pen = Pen::screen(2.0);
    let at = |x: f32, y: f32| r.center() + vec2(x, y) * r.h / 36.0;
    pen.shape(
        &style::round_rect(r.point(), r.point() + r.size(), 6.0),
        WHITE,
        0.0,
    );
    let ink = style::OUTLINE;
    let cone = [
        at(-16.0, -5.0),
        at(-9.0, -5.0),
        at(-1.0, -11.0),
        at(-1.0, 11.0),
        at(-9.0, 5.0),
        at(-16.0, 5.0),
    ];
    pen.fill(&cone, ink);
    if muted {
        for k in [-1.0, 1.0] {
            pen.stroke(&[at(6.0, -5.0 * k), at(16.0, 5.0 * k)], 3.0, ink);
        }
        return;
    }
    for radius in [6.0, 12.0] {
        let wave: Vec<Vec2> = (-4..=4)
            .map(|i| i as f32 * 0.22)
            .map(|a| at(2.0 + radius * a.cos(), radius * a.sin()))
            .collect();
        pen.stroke(&wave, 2.6, ink);
    }
}

/// Bande de demi-largeur `half` le long d'une diagonale de `r` (du coin haut
/// gauche au coin bas droit, ou l'autre si `mirror`), coupée aux bords.
fn diagonal_band(r: Rect, half: f32, mirror: bool, color: Color) {
    let len = (r.w * r.w + r.h * r.h).sqrt();
    let (dx, dy) = (half * len / r.h, half * len / r.w);
    // Hexagone dans un repère où la diagonale va de (0, 0) à (w, h).
    let pts = [
        (0.0, 0.0),
        (dx, 0.0),
        (r.w, r.h - dy),
        (r.w, r.h),
        (r.w - dx, r.h),
        (0.0, dy),
    ]
    .map(|(x, y)| {
        let x = if mirror { r.w - x } else { x };
        vec2(r.x + x, r.y + y)
    });
    for i in 1..pts.len() - 1 {
        draw_triangle(pts[0], pts[i], pts[i + 1], color);
    }
}
