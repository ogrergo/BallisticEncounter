//! Dessin du monde, en formes simples. Unités : mètres.

use ballistic_core::{
    Aabb, Archer, Arrow, ArrowKind, ArrowState, Character, Config, ObstacleLook, Shape, Shot, Side,
    Vec2 as V, World, BLACK_HOLE_REACH, BLACK_HOLE_SWALLOW,
};
use macroquad::prelude::*;

pub const BACKGROUND: Color = Color::new(0.92, 0.92, 0.89, 1.0);
pub const INK: Color = Color::new(0.12, 0.12, 0.12, 1.0);
pub const QUIET: Color = Color::new(0.30, 0.30, 0.28, 1.0);
pub const ACCENT: Color = Color::new(0.80, 0.25, 0.15, 1.0);
/// Place libre dans un salon : un archer gris clair (opaque, voir le piège
/// de transparence plus bas).
pub const GHOST: Color = Color::new(0.72, 0.72, 0.69, 1.0);
const GROUND: Color = Color::new(0.62, 0.60, 0.52, 1.0);
const ROCK: Color = Color::new(0.45, 0.45, 0.47, 1.0);
const WOOD: Color = Color::new(0.45, 0.33, 0.22, 1.0);
const LEAVES: Color = Color::new(0.35, 0.55, 0.30, 1.0);
const BALLOON: Color = Color::new(0.95, 0.75, 0.15, 1.0);
/// Couvre-chefs des personnages (opaques).
const RANGER: Color = Color::new(0.20, 0.45, 0.20, 1.0);
const STEEL: Color = Color::new(0.62, 0.64, 0.68, 1.0);
const HORN: Color = Color::new(0.93, 0.89, 0.76, 1.0);
const WIZARD: Color = Color::new(0.36, 0.22, 0.58, 1.0);
/// Roche du plafond de la grotte.
const CAVE: Color = Color::new(0.50, 0.48, 0.45, 1.0);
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
        ArrowKind::Boomerang => Color::new(0.10, 0.55, 0.75, 1.0),
        ArrowKind::BlackHole => Color::new(0.42, 0.20, 0.62, 1.0),
    }
}

/// Police du jeu : Inter Bold (sous-ensemble latin, licence OFL dans assets/),
/// bien plus lisible que la police fine par défaut de macroquad.
static FONT: std::sync::OnceLock<Font> = std::sync::OnceLock::new();

/// Charge la police. À appeler une fois au démarrage, avant tout texte.
pub fn load_font() {
    if let Ok(font) = load_ttf_font_from_bytes(include_bytes!("../assets/Inter-Bold.otf")) {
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
const ARROW_SHAFT: f32 = 0.1;

fn v(p: V) -> Vec2 {
    vec2(p.x, p.y)
}

/// Au-delà des extrémités du terrain, le sol continue à plat jusqu'à cette distance (m) :
/// aucune caméra ne voit de bord.
const HORIZON: f32 = 5000.0;
/// Profondeur du remplissage du sol (m).
const DEPTH: f32 = 500.0;

/// Le sol de la carte : le terrain, ou les corps solides (planètes, îles) sur les cartes qui n'ont pas de sol continu.
pub fn ground(world: &World, px: f32) {
    if world.bodies.is_empty() {
        terrain(world);
    } else {
        bodies(world, px);
    }
    ceiling(world);
}

/// Plafond de la grotte : de la roche pleine au-dessus de la polyligne.
fn ceiling(world: &World) {
    let Some(c) = &world.ceiling else {
        return;
    };
    let first = c.points[0];
    let last = c.points[c.points.len() - 1];
    let left = V::new(first.x - HORIZON, first.y);
    let right = V::new(last.x + HORIZON, last.y);
    let segments = std::iter::once((left, first))
        .chain(c.segments())
        .chain(std::iter::once((last, right)));
    for (a, b) in segments {
        let (a, b) = (v(a), v(b));
        let top = a.y.max(b.y) + DEPTH;
        draw_triangle(a, b, vec2(b.x, top), CAVE);
        draw_triangle(a, vec2(b.x, top), vec2(a.x, top), CAVE);
        draw_line(a.x, a.y, b.x, b.y, LINE * 2.0, INK);
    }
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
                    // Base d'une montagne enfoncée dans la planète : pas de trait.
                    let mid = (points[i] + points[(i + 1) % points.len()]) * 0.5;
                    let buried = world
                        .bodies
                        .iter()
                        .any(|b| matches!(b.shape, Shape::Disc { .. }) && b.contains(mid));
                    if buried {
                        continue;
                    }
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    draw_line(a.x, a.y, b.x, b.y, line, INK);
                    draw_circle(a.x, a.y, line / 2.0, INK);
                }
            }
        }
    }
}

fn terrain(world: &World) {
    let t = &world.terrain;
    let first = t.points[0];
    let last = t.points[t.points.len() - 1];
    let left = V::new(first.x - HORIZON, first.y);
    let right = V::new(last.x + HORIZON, last.y);
    let segments = std::iter::once((left, first))
        .chain(t.segments())
        .chain(std::iter::once((last, right)));
    for (a, b) in segments {
        let (a, b) = (v(a), v(b));
        let bottom = a.y.min(b.y) - DEPTH;
        draw_triangle(a, b, vec2(b.x, bottom), GROUND);
        draw_triangle(a, vec2(b.x, bottom), vec2(a.x, bottom), GROUND);
        draw_line(a.x, a.y, b.x, b.y, LINE * 2.0, INK);
    }
}

/// Ce que les mécaniques ajoutent à la carte : roche, obstacles, ballons.
pub fn extras(world: &World, px: f32) {
    for &(x0, x1) in &world.rock_zones {
        for (a, b) in world.terrain.segments_between(x0, x1) {
            let (a, b) = (
                V::new(a.x.max(x0), world.terrain.height_at(a.x.max(x0))),
                V::new(b.x.min(x1), world.terrain.height_at(b.x.min(x1))),
            );
            let (a, b) = (v(a), v(b));
            // Une bande de roche grise sous la surface, bien visible de loin.
            let depth = (0.8_f32).max(px * 7.0);
            draw_triangle(a, b, vec2(b.x, b.y - depth), ROCK);
            draw_triangle(a, vec2(b.x, b.y - depth), vec2(a.x, a.y - depth), ROCK);
            draw_line(a.x, a.y, b.x, b.y, (LINE * 2.5).max(px * 3.0), INK);
        }
    }
    for o in &world.obstacles {
        let b = o.aabb;
        let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
        let fill = match o.look {
            ObstacleLook::Rock | ObstacleLook::Wall | ObstacleLook::CubeWall => ROCK,
            ObstacleLook::Trunk => WOOD,
            ObstacleLook::Foliage => LEAVES,
        };
        draw_rectangle(b.min.x, b.min.y, w, h, fill);
        draw_rectangle_lines(b.min.x, b.min.y, w, h, LINE.max(px * 1.5), INK);
        if o.look == ObstacleLook::Wall {
            // Joints de briques.
            let mut y = b.min.y + 0.5;
            while y < b.max.y {
                draw_line(b.min.x, y, b.max.x, y, LINE * 0.5, INK);
                y += 0.5;
            }
        }
    }
    for b in &world.balloons {
        let c = v(b.pos);
        draw_line(
            c.x,
            c.y - b.radius,
            c.x,
            c.y - b.radius - 1.2,
            LINE * 0.5,
            QUIET,
        );
        draw_circle(c.x, c.y, b.radius, BALLOON);
        draw_circle_lines(c.x, c.y, b.radius, LINE.max(px * 1.5), INK);
        draw_circle(
            c.x - b.radius * 0.3,
            c.y + b.radius * 0.3,
            b.radius * 0.2,
            WHITE,
        );
    }
}

/// Trace du dernier tir : de petits tirets fins et discrets. La couleur est
/// opaque, mélangée à la main entre le fond et le gris (une transparence
/// laisserait voir le blanc de la page à travers le canevas WebGL).
pub fn trail(points: &[V], px: f32) {
    const TRAIL_JUMP: f32 = 8.0;
    const TRAIL: Color = Color::new(0.62, 0.62, 0.59, 1.0);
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
                draw_line(p.x, p.y, q.x, q.y, w, TRAIL);
                end - s
            } else {
                (period - phase).min(len - s)
            };
            s += step.max(1e-4);
        }
        along = (along + len) % period;
    }
}

pub fn target(world: &World, debug: bool) {
    let Some(t) = world.target else {
        return;
    };
    let b = t.aabb();
    let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
    draw_rectangle(b.min.x, b.min.y, w, h, WHITE);
    draw_rectangle_lines(b.min.x, b.min.y, w, h, LINE, INK);
    let c = vec2(t.pos.x, t.pos.y + t.height * 0.65);
    draw_circle(c.x, c.y, t.half_width * 0.8, ACCENT);
    draw_circle(c.x, c.y, t.half_width * 0.4, WHITE);
    if debug {
        draw_rectangle_lines(b.min.x, b.min.y, w, h, LINE * 0.5, GREEN);
    }
}

/// Les flèches ; sur la carte Boucle (`wrap`), une flèche près d'un bord est
/// aussi dessinée de l'autre côté.
pub fn arrows(arrows: &[Arrow], cfg: &Config, wrap: Option<Aabb>, px: f32) {
    for arrow in arrows {
        if arrow.state == ArrowState::Gone {
            continue;
        }
        let (tail, tip) = (arrow.tail(cfg), arrow.pos);
        if arrow.kind == ArrowKind::BlackHole {
            // Le puits d'abord, sous la flèche et à part : il déborde
            // largement de la flèche.
            let c = arrow.well_center(cfg);
            for d in wrap_copies(wrap, c, BLACK_HOLE_REACH) {
                draw_black_hole(v(c + d), arrow.well, px, get_time() as f32);
            }
        }
        for d in wrap_copies(wrap, tip, cfg.arrow_length + 0.2) {
            if arrow.kind == ArrowKind::Boomerang {
                // Un vrai boomerang, centré sur la flèche qui sert à la
                // physique. En vol, il tourne sur lui-même.
                let angle = if arrow.state == ArrowState::Flying {
                    arrow.angle + arrow.age as f32 * cfg.dt * BOOMERANG_SPIN
                } else {
                    arrow.angle
                };
                draw_boomerang(v((tail + tip) * 0.5 + d), angle, px, 1.0);
            } else {
                draw_arrow(v(tail + d), v(tip + d), arrow.kind, px);
            }
        }
    }
}

/// Trou noir centré sur `c` (mètres). Actif (`well`) : un disque noir cerclé
/// de violet, et des points qui s'enroulent vers lui jusqu'au bord de sa
/// portée. Éteint : seulement un petit disque sombre. Couleurs opaques,
/// mélangées à la main (voir le piège de transparence WebGL).
fn draw_black_hole(c: Vec2, well: bool, px: f32, t: f32) {
    let color = kind_color(ArrowKind::BlackHole);
    if !well {
        draw_circle(c.x, c.y, 0.22_f32.max(px * 3.0), INK);
        draw_circle_lines(c.x, c.y, 0.22_f32.max(px * 3.0), px * 1.5, color);
        return;
    }
    // Repères de la portée : deux cercles pâles.
    let pale = Color::new(0.86, 0.82, 0.92, 1.0);
    let mid = Color::new(0.70, 0.60, 0.82, 1.0);
    draw_circle_lines(c.x, c.y, BLACK_HOLE_REACH, px * 1.2, pale);
    draw_circle_lines(c.x, c.y, BLACK_HOLE_REACH * 0.5, px * 1.2, mid);
    // Spirales de points qui tombent vers le centre.
    let arms = 4;
    let dots = 14;
    for arm in 0..arms {
        for k in 0..dots {
            // u va de 0 (bord) à 1 (centre) et avance avec le temps.
            let u = ((k as f32 + t * 3.0) / dots as f32).fract();
            let r = BLACK_HOLE_REACH * (1.0 - u) * 0.95 + BLACK_HOLE_SWALLOW;
            let a = arm as f32 * std::f32::consts::TAU / arms as f32 + u * 4.0 + t * 1.5;
            let p = c + vec2(a.cos(), a.sin()) * r;
            let col = if u < 0.5 { mid } else { color };
            draw_circle(p.x, p.y, (0.05 + 0.07 * u).max(px * 1.5), col);
        }
    }
    let core = BLACK_HOLE_SWALLOW.max(px * 5.0);
    draw_circle(c.x, c.y, core * 1.35, color);
    draw_circle(c.x, c.y, core, INK);
}

/// Rotation d'un boomerang en vol, pour le dessin seulement (rad/s).
const BOOMERANG_SPIN: f32 = 14.0;

/// Boomerang en forme de V, centré sur `center`, tourné de `angle` (radians,
/// repère du monde ; en coordonnées écran, passer l'angle opposé). `k`
/// multiplie sa taille (1 = à l'échelle du jeu, en mètres).
fn draw_boomerang(center: Vec2, angle: f32, px: f32, k: f32) {
    let color = kind_color(ArrowKind::Boomerang);
    let arm = 0.55 * k;
    let w = (0.13 * k).max(px * 3.0);
    let edge = (0.04 * k).max(px * 1.2);
    // Deux bras écartés d'environ 105°, le coude vers l'arrière.
    let dir = |a: f32| vec2(a.cos(), a.sin());
    let (d1, d2) = (dir(angle + 0.92), dir(angle - 0.92));
    let elbow = center - (d1 + d2) * (arm * 0.25);
    // Chaque bras est un peu courbé : trois segments.
    let arm_points = |d: Vec2| {
        let side = vec2(-d.y, d.x) * if d == d1 { -1.0 } else { 1.0 };
        [
            elbow,
            elbow + d * (arm * 0.35) + side * (arm * 0.05),
            elbow + d * (arm * 0.7) + side * (arm * 0.06),
            elbow + d * arm + side * (arm * 0.03),
        ]
    };
    for (width, c) in [(w + edge * 2.0, INK), (w, color)] {
        for d in [d1, d2] {
            let pts = arm_points(d);
            for pair in pts.windows(2) {
                draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, width, c);
                draw_circle(pair[1].x, pair[1].y, width / 2.0, c);
            }
        }
        draw_circle(elbow.x, elbow.y, width / 2.0, c);
    }
}

/// Flèche de la queue à la pointe ; le trait garde au moins 2 pixels de large.
/// L'empennage prend la couleur du pouvoir de la flèche.
fn draw_arrow(tail: Vec2, tip: Vec2, kind: ArrowKind, px: f32) {
    draw_arrow_scaled(tail, tip, kind, px, 1.0);
}

/// Comme `draw_arrow`, avec les détails (pointe, empennage, épaisseurs)
/// multipliés par `k` : sert à dessiner une flèche en grand, à l'écran.
fn draw_arrow_scaled(tail: Vec2, tip: Vec2, kind: ArrowKind, px: f32, k: f32) {
    if kind == ArrowKind::Boomerang {
        let d = tip - tail;
        draw_boomerang((tail + tip) * 0.5, d.y.atan2(d.x), px, k);
        return;
    }
    let shaft = ARROW_SHAFT * k;
    draw_line(tail.x, tail.y, tip.x, tip.y, shaft.max(px * 2.5), INK);
    let dir = (tip - tail).normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    let base = tip - dir * (0.28 * k);
    draw_triangle(tip, base + side * (0.12 * k), base - side * (0.12 * k), INK);
    // Empennage.
    let f = tail + dir * (0.22 * k);
    let color = kind_color(kind);
    let fletch = if kind == ArrowKind::Normal {
        LINE * k
    } else {
        (LINE * 2.0 * k).max(px * 2.5)
    };
    for s in [1.0, -1.0] {
        let end = f + side * (0.14 * s * k);
        draw_line(tail.x, tail.y, end.x, end.y, fletch, color);
    }
    if kind == ArrowKind::Explosive {
        draw_circle(base.x, base.y, (0.12 * k).max(px * 3.0), color);
    }
}

/// Flèches par tir (crescendo) : `count` petites flèches debout, côte à
/// côte, à partir de `top_left` (coordonnées écran), hautes de `height`,
/// l'empennage dans la couleur du pouvoir `kind` (toujours dessinées en
/// flèche, même boomerang, pour rester lisibles). Renvoie la largeur occupée.
pub fn arrow_count(count: u32, kind: ArrowKind, top_left: Vec2, height: f32) -> f32 {
    let step = height * 0.45;
    let fletch = kind_color(kind);
    for i in 0..count {
        let x = top_left.x + height * 0.2 + i as f32 * step;
        let (tip, tail) = (vec2(x, top_left.y), vec2(x, top_left.y + height));
        draw_line(x, tip.y + 2.0, x, tail.y, 2.5, INK);
        let head = height * 0.26;
        draw_triangle(
            tip,
            vec2(x - height * 0.13, tip.y + head),
            vec2(x + height * 0.13, tip.y + head),
            INK,
        );
        // Empennage : deux paires de plumes rabattues vers l'arrière.
        for back in [0.32, 0.16] {
            let y0 = tail.y - height * back;
            for s in [-1.0, 1.0] {
                let end = vec2(x + s * height * 0.15, y0 + height * 0.14);
                draw_line(x, y0, end.x, end.y, 3.0, fletch);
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
        ArrowKind::Boomerang => {
            // Il part vers la droite en montant, fait demi-tour et revient
            // vers la gauche, vers son point de départ.
            let p0 = center + vec2(-size * 0.42, size * 0.0);
            let p1 = center + vec2(size * 0.75, -size * 0.65);
            let p2 = center + vec2(size * 0.75, size * 0.45);
            let p3 = center + vec2(-size * 0.15, size * 0.35);
            let at = |t: f32| {
                let u = 1.0 - t;
                p0 * (u * u * u)
                    + p1 * (3.0 * u * u * t)
                    + p2 * (3.0 * u * t * t)
                    + p3 * (t * t * t)
            };
            let n = 16;
            for i in 2..n - 1 {
                let p = at(i as f32 / n as f32 * 0.92);
                draw_circle(p.x, p.y, 2.0, color);
            }
            // Une pointe au bout des pointillés : il revient vers son départ.
            let end = at(0.92);
            let back = (end - at(0.85)).normalize();
            let side = vec2(-back.y, back.x);
            for s in [1.0, -1.0] {
                let e = end - back * 7.0 + side * (6.0 * s);
                draw_line(end.x, end.y, e.x, e.y, 2.5, color);
            }
            draw_boomerang(p0, 0.6, 1.0, k * 0.8);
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

/// Stickman avec son arc. `shot` = réglage en cours, pour bander l'arc ;
/// sans réglage, l'arc est tenu au repos, tourné vers l'adversaire.
/// `kind` : pouvoir de la flèche encochée.
pub fn archer(archer: &Archer, cfg: &Config, shot: Option<Shot>, color: Color, px: f32) {
    archer_with(archer, cfg, shot, ArrowKind::Normal, color, px);
}

pub fn archer_with(
    archer: &Archer,
    cfg: &Config,
    shot: Option<Shot>,
    kind: ArrowKind,
    color: Color,
    px: f32,
) {
    let feet = v(archer.pos);
    // Repère de l'archer : debout le long de `up` (tourné sur une
    // planète).
    let up = v(archer.up);
    let right = vec2(up.y, -up.x);
    let h = cfg.archer_height;
    let hip = feet + up * (h * 0.5);
    let neck = feet + up * (h * 0.8);
    let head = feet + up * (h * 0.9);
    // Au moins 2 pixels d'épaisseur : la couleur du joueur reste visible de loin.
    let line = LINE.max(px * 2.0);

    // Jambes, corps, tête.
    let (foot_a, foot_b) = (feet - right * 0.2, feet + right * 0.2);
    draw_line(hip.x, hip.y, foot_a.x, foot_a.y, line, color);
    draw_line(hip.x, hip.y, foot_b.x, foot_b.y, line, color);
    draw_line(hip.x, hip.y, neck.x, neck.y, line, color);
    draw_circle_lines(head.x, head.y, h * 0.09, line, color);

    let frame = up.y.atan2(up.x) - std::f32::consts::FRAC_PI_2;
    let rest = frame
        + match archer.side {
            Side::Left => 0.3,
            Side::Right => std::f32::consts::PI - 0.3,
        };
    let (angle, power) = shot.map_or((rest, 0.0), |s| (s.angle, s.power));
    let pose = archer.bow_pose(angle, power, cfg);
    let (dir, shoulder, grip, bend) = (v(pose.dir), v(pose.shoulder), v(pose.grip), pose.bend);
    let side = vec2(-dir.y, dir.x);

    // Arc : la courbure augmente avec la puissance, la corde recule.
    let half = 0.55;
    let mut prev = None;
    for i in 0..=12 {
        let t = i as f32 / 6.0 - 1.0;
        let p = grip + side * (half * t) - dir * (bend * t * t);
        if let Some(q) = prev {
            let q: Vec2 = q;
            draw_line(q.x, q.y, p.x, p.y, line * 1.3, color);
        }
        prev = Some(p);
    }
    let tip_a = grip + side * half - dir * bend;
    let tip_b = grip - side * half - dir * bend;
    let nock = v(pose.nock);
    draw_line(tip_a.x, tip_a.y, nock.x, nock.y, LINE * 0.4, QUIET);
    draw_line(tip_b.x, tip_b.y, nock.x, nock.y, LINE * 0.4, QUIET);

    // Bras : l'un tient l'arc, l'autre tire la corde.
    draw_line(shoulder.x, shoulder.y, grip.x, grip.y, line, color);
    draw_line(shoulder.x, shoulder.y, nock.x, nock.y, line, color);

    // Flèche encochée pendant la visée.
    if shot.is_some() {
        draw_arrow(nock, v(pose.tip), kind, px);
    }
}

/// Couvre-chef du personnage, sur la tête d'un archer dessiné par [`archer`].
pub fn archer_hat(archer: &Archer, cfg: &Config, character: Character, px: f32) {
    let up = v(archer.up);
    let h = cfg.archer_height;
    let head = v(archer.pos) + up * (h * 0.9);
    let right = vec2(up.y, -up.x);
    let front = match archer.side {
        Side::Left => right,
        Side::Right => -right,
    };
    hat(character, head, up, front, h * 0.09, LINE.max(px * 2.0));
}

/// Couvre-chef d'un personnage sur une tête de centre `head` et de rayon
/// `r`, debout le long de `up` et tourné vers `front` (la plume et la
/// pointe partent derrière). Marche dans le monde (y vers le haut) comme à
/// l'écran (`up` = (0, -1)).
pub fn hat(character: Character, head: Vec2, up: Vec2, front: Vec2, r: f32, line: f32) {
    let at = |u: f32, f: f32| head + up * (r * u) + front * (r * f);
    let tri = |a: Vec2, b: Vec2, c: Vec2, color: Color| draw_triangle(a, b, c, color);
    match character {
        Character::Archer => {}
        Character::Ranger => {
            // Chapeau pointu vert, pointe vers l'arrière, plume rouge.
            tri(at(0.4, -1.3), at(0.4, 1.3), at(1.9, -1.6), RANGER);
            draw_line(
                at(0.4, -1.5).x,
                at(0.4, -1.5).y,
                at(0.4, 1.5).x,
                at(0.4, 1.5).y,
                line,
                RANGER,
            );
            let (a, b) = (at(0.8, -0.2), at(2.3, -0.9));
            draw_line(a.x, a.y, b.x, b.y, line, ACCENT);
        }
        Character::Knight => {
            // Casque gris fermé, fente noire devant.
            let c = at(0.1, 0.0);
            draw_circle(c.x, c.y, r * 1.25, STEEL);
            let (a, b) = (at(0.15, 0.1), at(0.15, 1.2));
            draw_line(a.x, a.y, b.x, b.y, line, INK);
            let (a, b) = (at(1.2, 0.0), at(2.0, -0.6));
            draw_line(a.x, a.y, b.x, b.y, line * 1.6, ACCENT);
        }
        Character::Viking => {
            // Calotte grise et deux cornes claires.
            tri(at(0.3, -1.2), at(0.3, 1.2), at(1.3, 0.0), STEEL);
            draw_circle(at(0.5, 0.0).x, at(0.5, 0.0).y, r * 0.75, STEEL);
            for f in [-1.0, 1.0] {
                tri(at(0.5, 0.8 * f), at(0.9, 0.8 * f), at(1.9, 1.7 * f), HORN);
            }
        }
        Character::Wizard => {
            // Grand chapeau pointu violet à large bord.
            tri(at(0.45, -1.1), at(0.45, 1.1), at(3.3, -0.5), WIZARD);
            let (a, b) = (at(0.45, -1.8), at(0.45, 1.8));
            draw_line(a.x, a.y, b.x, b.y, line * 1.5, WIZARD);
            let s = at(1.6, 0.05);
            draw_circle(s.x, s.y, r * 0.22, BALLOON);
        }
    }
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

    // Flèche épaisse : au moins un quart de la largeur, même par vent faible.
    let dir = wind.signum();
    let len = 50.0 + 140.0 * ratio;
    let (cx, cy) = (x + w / 2.0, y + 30.0);
    let (a, b) = (cx - dir * len / 2.0, cx + dir * len / 2.0);
    let head = 18.0;
    let color = ACCENT;
    draw_line(a, cy, b - dir * head, cy, 10.0, color);
    draw_triangle(
        vec2(b, cy),
        vec2(b - dir * head, cy - 14.0),
        vec2(b - dir * head, cy + 14.0),
        color,
    );
    // Petites barbes à la queue, comme un empennage, pour lire le sens d'un coup d'œil.
    for k in 0..2 {
        let tx = a + dir * (6.0 + k as f32 * 10.0);
        draw_line(tx, cy, tx - dir * 10.0, cy - 12.0, 4.0, color);
        draw_line(tx, cy, tx - dir * 10.0, cy + 12.0, 4.0, color);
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
