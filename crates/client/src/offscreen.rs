//! Flèches sorties de l'écran : une bulle au bord, du côté où elles sont,
//! montre la flèche, son orientation et sa distance au bord en mètres.

use crate::{render, view::View};
use ballistic_core::{Arrow, ArrowKind, Config};
use macroquad::prelude::*;

/// Rayon d'une bulle (points écran).
pub const RADIUS: f32 = 34.0;
/// Place entre le centre d'une bulle et le bord de l'écran : le rayon, le
/// triangle qui montre la direction et l'étiquette de distance.
const INSET: f32 = RADIUS + 22.0;
/// Hauteur prise par le score en haut de l'écran.
const HUD: f32 = 76.0;
/// En haut à gauche, les textes et les flèches du crescendo descendent
/// plus bas, jusqu'à cette largeur.
const HUD_LEFT: Vec2 = vec2(230.0, 114.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bubble {
    /// Centre de la bulle (coordonnées écran).
    pub at: Vec2,
    /// Vers la flèche, à l'écran (unitaire, y vers le bas).
    pub toward: Vec2,
    /// Orientation de la flèche (radians, y vers le haut).
    pub angle: f32,
    pub kind: ArrowKind,
    pub owner: usize,
    /// Distance entre la flèche et le bord de l'écran (m).
    pub distance: f32,
    /// Flèches du même tireur regroupées dans cette bulle.
    pub count: u32,
}

/// Bulles des flèches en vol hors de l'écran, de taille `screen`. `goal` est
/// le cadrage vers lequel va la caméra : une flèche qu'il montre va bientôt
/// apparaître, elle n'a pas besoin de bulle.
pub fn bubbles(
    arrows: &[Arrow],
    view: View,
    goal: View,
    cfg: &Config,
    screen: Vec2,
) -> Vec<Bubble> {
    let mut out: Vec<Bubble> = Vec::new();
    for arrow in arrows.iter().filter(|a| a.is_moving()) {
        let ends = [arrow.tail(cfg), arrow.pos].map(|p| vec2(p.x, p.y));
        // Encore un bout de flèche visible : pas de bulle.
        let seen = |v: View| ends.iter().any(|&p| beyond(p, v, screen) == Vec2::ZERO);
        if seen(view) || seen(goal) {
            continue;
        }
        let center = (ends[0] + ends[1]) / 2.0;
        let distance = beyond(center, view, screen).length();
        let offset = (center - view.center) * (screen.x / view.width);
        let target = screen / 2.0 + vec2(offset.x, -offset.y);
        let at = place(target, screen);
        // Flèches proches (gerbe) : une seule bulle, avec leur nombre.
        if let Some(b) = out
            .iter_mut()
            .find(|b| b.owner == arrow.owner && b.at.distance(at) < RADIUS * 2.0)
        {
            b.count += 1;
            continue;
        }
        out.push(Bubble {
            at,
            toward: (target - at).normalize_or_zero(),
            angle: arrow.angle,
            kind: arrow.kind,
            owner: arrow.owner,
            distance,
            count: 1,
        });
    }
    out
}

/// De combien `p` dépasse du cadrage `view`, sur chaque axe (m).
fn beyond(p: Vec2, view: View, screen: Vec2) -> Vec2 {
    let half = vec2(view.width, view.width * screen.y / screen.x) / 2.0;
    ((p - view.center).abs() - half).max(Vec2::ZERO)
}

/// Le point de l'écran le plus proche de `target` où une bulle tient en
/// entier, sans cacher les textes du haut.
fn place(target: Vec2, screen: Vec2) -> Vec2 {
    let x = target.x.clamp(INSET, screen.x - INSET);
    // Descend en pente douce vers le coin gauche, pour que la bulle ne saute pas.
    let k = ((HUD_LEFT.x + INSET * 2.0 - x) / INSET).clamp(0.0, 1.0);
    let top = HUD + (HUD_LEFT.y - HUD) * k + INSET;
    vec2(x, target.y.clamp(top, screen.y - INSET))
}

/// Dessine les bulles (caméra par défaut, en coordonnées écran).
pub fn draw(arrows: &[Arrow], view: View, goal: View, cfg: &Config) {
    let screen = vec2(screen_width(), screen_height());
    for bubble in bubbles(arrows, view, goal, cfg, screen) {
        render::offscreen_bubble(&bubble);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ballistic_core::{ArrowState, Shot, Vec2 as V, World};

    const SCREEN: Vec2 = vec2(1280.0, 720.0);
    /// 128 m sur 72 m : l'écran va de -64 à 64 et de -36 à 36.
    const VIEW: View = View {
        center: Vec2::ZERO,
        width: 128.0,
    };

    fn arrow(x: f32, y: f32) -> Arrow {
        let cfg = Config::default();
        let mut world = World::duel(1, &cfg);
        let shot = Shot {
            angle: 0.5,
            power: 0.5,
        };
        world.launch(0, shot, &cfg);
        Arrow {
            pos: V::new(x, y),
            angle: 0.0,
            ..world.arrows[0]
        }
    }

    fn show(arrows: &[Arrow]) -> Vec<Bubble> {
        bubbles(arrows, VIEW, VIEW, &Config::default(), SCREEN)
    }

    #[test]
    fn only_moving_arrows_out_of_the_screen_get_a_bubble() {
        assert!(show(&[arrow(0.0, 0.0)]).is_empty());
        // La queue se voit encore.
        assert!(show(&[arrow(64.5, 0.0)]).is_empty());
        let mut stuck = arrow(80.0, 0.0);
        stuck.state = ArrowState::Stuck;
        let mut gone = arrow(80.0, 0.0);
        gone.state = ArrowState::Gone;
        assert!(show(&[stuck, gone]).is_empty());
        assert_eq!(show(&[arrow(80.0, 0.0)]).len(), 1);
    }

    #[test]
    fn bubble_sits_on_the_side_of_the_arrow_with_its_distance() {
        let half = Config::default().arrow_length / 2.0;
        let right = show(&[arrow(84.0 + half, 0.0)])[0];
        assert!((right.distance - 20.0).abs() < 1e-3);
        assert_eq!(right.at, vec2(SCREEN.x - INSET, SCREEN.y / 2.0));
        assert!(right.toward.x > 0.99);

        let above = show(&[arrow(half, 46.0)])[0];
        assert!((above.distance - 10.0).abs() < 1e-3);
        assert!((above.at.x - SCREEN.x / 2.0).abs() < 1e-2);
        assert!(above.toward.y < -0.99);
    }

    #[test]
    fn arrows_the_camera_is_about_to_show_get_no_bubble() {
        let close = View {
            width: 25.0,
            ..VIEW
        };
        let a = [arrow(40.0, 0.0)];
        assert!(bubbles(&a, close, VIEW, &Config::default(), SCREEN).is_empty());
    }

    #[test]
    fn a_volley_shares_one_bubble_per_shooter() {
        let mut other = arrow(80.0, 1.0);
        other.owner = 1;
        let b = show(&[arrow(80.0, 0.0), arrow(81.0, 1.0), other]);
        assert_eq!(b.iter().map(|b| b.count).collect::<Vec<_>>(), [2, 1]);
    }
}
