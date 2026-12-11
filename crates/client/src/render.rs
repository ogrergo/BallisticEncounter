//! Dessin du monde, en formes simples. Unités : mètres.

use ballistic_core::{
    Archer, Arrow, ArrowKind, ArrowState, Config, ObstacleLook, Shot, Side, Vec2 as V, World,
};
use macroquad::prelude::*;

pub const BACKGROUND: Color = Color::new(0.92, 0.92, 0.89, 1.0);
pub const INK: Color = Color::new(0.12, 0.12, 0.12, 1.0);
pub const QUIET: Color = Color::new(0.42, 0.42, 0.40, 1.0);
pub const ACCENT: Color = Color::new(0.80, 0.25, 0.15, 1.0);
const GROUND: Color = Color::new(0.62, 0.60, 0.52, 1.0);
const ROCK: Color = Color::new(0.45, 0.45, 0.47, 1.0);
const WOOD: Color = Color::new(0.45, 0.33, 0.22, 1.0);
const LEAVES: Color = Color::new(0.35, 0.55, 0.30, 1.0);
const BALLOON: Color = Color::new(0.95, 0.75, 0.15, 1.0);

/// Couleur d'une flèche spéciale (empennage, et marques à l'écran).
pub fn kind_color(kind: ArrowKind) -> Color {
    match kind {
        ArrowKind::Normal => ACCENT,
        ArrowKind::Heavy => Color::new(0.25, 0.25, 0.30, 1.0),
        ArrowKind::Explosive => Color::new(0.95, 0.45, 0.05, 1.0),
        ArrowKind::Teleport => Color::new(0.55, 0.30, 0.80, 1.0),
        ArrowKind::Bouncy => Color::new(0.15, 0.60, 0.35, 1.0),
    }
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

pub fn terrain(world: &World) {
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
            ObstacleLook::Rock | ObstacleLook::Wall => ROCK,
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

/// Trace légère du dernier tir.
pub fn trail(points: &[V], px: f32) {
    let w = (LINE * 0.5).max(px * 1.5);
    let color = Color::new(QUIET.r, QUIET.g, QUIET.b, 0.35);
    for pair in points.windows(2) {
        let (a, b) = (v(pair[0]), v(pair[1]));
        draw_line(a.x, a.y, b.x, b.y, w, color);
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

pub fn arrows(arrows: &[Arrow], cfg: &Config, px: f32) {
    for arrow in arrows {
        if arrow.state == ArrowState::Gone {
            continue;
        }
        draw_arrow(v(arrow.tail(cfg)), v(arrow.pos), arrow.kind, px);
    }
}

/// Flèche de la queue à la pointe ; le trait garde au moins 2 pixels de large.
/// L'empennage prend la couleur du pouvoir de la flèche.
fn draw_arrow(tail: Vec2, tip: Vec2, kind: ArrowKind, px: f32) {
    let shaft = if kind == ArrowKind::Heavy {
        ARROW_SHAFT * 1.8
    } else {
        ARROW_SHAFT
    };
    draw_line(tail.x, tail.y, tip.x, tip.y, shaft.max(px * 2.5), INK);
    let dir = (tip - tail).normalize_or_zero();
    let side = vec2(-dir.y, dir.x);
    let base = tip - dir * 0.28;
    draw_triangle(tip, base + side * 0.12, base - side * 0.12, INK);
    // Empennage.
    let f = tail + dir * 0.22;
    let color = kind_color(kind);
    let fletch = if kind == ArrowKind::Normal {
        LINE
    } else {
        (LINE * 2.0).max(px * 2.5)
    };
    for s in [1.0, -1.0] {
        let end = f + side * (0.14 * s);
        draw_line(tail.x, tail.y, end.x, end.y, fletch, color);
    }
    if kind == ArrowKind::Explosive {
        draw_circle(base.x, base.y, 0.12_f32.max(px * 3.0), color);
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
    let h = cfg.archer_height;
    let hip = feet + vec2(0.0, h * 0.5);
    let neck = feet + vec2(0.0, h * 0.8);
    let head = feet + vec2(0.0, h * 0.9);

    // Jambes, corps, tête.
    draw_line(hip.x, hip.y, feet.x - 0.2, feet.y, LINE, color);
    draw_line(hip.x, hip.y, feet.x + 0.2, feet.y, LINE, color);
    draw_line(hip.x, hip.y, neck.x, neck.y, LINE, color);
    draw_circle_lines(head.x, head.y, h * 0.09, LINE, color);

    let rest = match archer.side {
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
            draw_line(q.x, q.y, p.x, p.y, LINE * 1.3, color);
        }
        prev = Some(p);
    }
    let tip_a = grip + side * half - dir * bend;
    let tip_b = grip - side * half - dir * bend;
    let nock = v(pose.nock);
    draw_line(tip_a.x, tip_a.y, nock.x, nock.y, LINE * 0.4, QUIET);
    draw_line(tip_b.x, tip_b.y, nock.x, nock.y, LINE * 0.4, QUIET);

    // Bras : l'un tient l'arc, l'autre tire la corde.
    draw_line(shoulder.x, shoulder.y, grip.x, grip.y, LINE, color);
    draw_line(shoulder.x, shoulder.y, nock.x, nock.y, LINE, color);

    // Flèche encochée pendant la visée.
    if shot.is_some() {
        draw_arrow(nock, v(pose.tip), kind, px);
    }
}

/// Points de vie : une pastille par PV au-dessus de la tête.
pub fn hp_pips(archer: &Archer, cfg: &Config, px: f32) {
    let r = (0.12_f32).max(px * 4.0);
    let gap = r * 2.6;
    let y = archer.pos.y + cfg.archer_height + 0.5 + r;
    let n = cfg.archer_hp as i32;
    for i in 0..n {
        let x = archer.pos.x + (i as f32 - (n - 1) as f32 / 2.0) * gap;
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
    let size = measure_text(label, None, 30, 1.0);
    draw_text(
        label,
        center.x - size.width / 2.0,
        center.y + size.offset_y / 2.0 - 2.0,
        30.0,
        INK,
    );
    hover && is_mouse_button_pressed(MouseButton::Left)
}

/// Texte centré horizontalement, en coordonnées écran.
pub fn centered_text(text: &str, y: f32, size: f32, color: Color) {
    let m = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (screen_width() - m.width) / 2.0, y, size, color);
}

/// Cercle qui marque un impact (choc de flèches, archer touché), `t` de 0 à 1
/// pour l'animation d'apparition.
pub fn impact(at: V, color: Color, t: f32, px: f32) {
    let at = v(at);
    let r = 0.5 + 0.4 * t.clamp(0.0, 1.0);
    draw_circle_lines(at.x, at.y, r, (px * 2.5).max(LINE), color);
}

/// Explosion : un disque qui s'efface, de la taille de la zone touchée.
pub fn explosion(at: V, radius: f32, t: f32) {
    let t = t.clamp(0.0, 1.0);
    let c = kind_color(ArrowKind::Explosive);
    draw_circle(
        at.x,
        at.y,
        radius * (0.4 + 0.6 * t),
        Color::new(c.r, c.g, c.b, 0.5 * (1.0 - t)),
    );
}

/// Case à cocher avec un titre et une ligne d'explication, en coordonnées
/// écran. Renvoie vrai si elle est cliquée.
pub fn toggle(label: &str, detail: &str, on: bool, center: Vec2, width: f32) -> bool {
    let h = 58.0;
    let rect = Rect::new(center.x - width / 2.0, center.y - h / 2.0, width, h);
    let hover = rect.contains(Vec2::from(mouse_position()));
    let alpha = if hover { 1.0 } else { 0.75 };
    draw_rectangle(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        Color::new(1.0, 1.0, 1.0, alpha),
    );
    draw_rectangle_lines(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        2.0,
        if on { ACCENT } else { INK },
    );

    let size = 26.0;
    let (bx, by) = (rect.x + 16.0, center.y - size / 2.0);
    draw_rectangle_lines(bx, by, size, size, 2.0, INK);
    if on {
        draw_rectangle(bx + 5.0, by + 5.0, size - 10.0, size - 10.0, ACCENT);
    }
    let tx = bx + size + 16.0;
    draw_text(label, tx, center.y - 4.0, 26.0, INK);
    draw_text(detail, tx, center.y + 18.0, 18.0, QUIET);
    let state = if on { "OUI" } else { "NON" };
    let m = measure_text(state, None, 22, 1.0);
    draw_text(
        state,
        rect.x + rect.w - m.width - 16.0,
        center.y + 7.0,
        22.0,
        if on { ACCENT } else { QUIET },
    );
    hover && is_mouse_button_pressed(MouseButton::Left)
}

/// Trajectoire prévue pendant la visée : des points espacés.
pub fn preview(points: &[V], px: f32) {
    let r = (LINE * 1.2).max(px * 3.0);
    let color = Color::new(ACCENT.r, ACCENT.g, ACCENT.b, 0.8);
    for p in points.iter().step_by(3) {
        draw_circle(p.x, p.y, r, color);
    }
}

/// Indicateur de vent en coordonnées écran : une flèche dont la longueur suit
/// la force, et la valeur.
pub fn wind(wind: f32, wind_max: f32, center: Vec2) {
    let label = if wind.abs() < 0.05 {
        "Vent : calme".to_string()
    } else {
        format!("Vent : {:.1}", wind.abs())
    };
    let m = measure_text(&label, None, 20, 1.0);
    draw_text(&label, center.x - m.width / 2.0, center.y, 20.0, QUIET);
    if wind.abs() < 0.05 {
        return;
    }
    let len = 80.0 * (wind.abs() / wind_max.max(0.01)).min(1.0);
    let dir = wind.signum();
    let y = center.y + 14.0;
    let (a, b) = (center.x - dir * len / 2.0, center.x + dir * len / 2.0);
    draw_line(a, y, b, y, 3.0, ACCENT);
    draw_triangle(
        vec2(b + dir * 8.0, y),
        vec2(b - dir * 2.0, y - 6.0),
        vec2(b - dir * 2.0, y + 6.0),
        ACCENT,
    );
}
