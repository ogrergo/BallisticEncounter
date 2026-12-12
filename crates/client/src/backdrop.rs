//! Décor du menu et des salons : une carte avec ses archers. Dans un salon,
//! c'est la carte choisie, et changer de carte la fait glisser de côté
//! pendant que la nouvelle arrive.

use crate::render;
use crate::view::View;
use ballistic_core::{Config, MapKind, World, MAX_PLAYERS};
use macroquad::prelude::*;

/// Durée du glissement d'une carte à l'autre (s).
const SLIDE_TIME: f32 = 0.55;
/// Largeur de la zone cliquable d'une grosse flèche, au bord de l'écran (px).
const ARROW_ZONE: f32 = 76.0;

/// Une carte prête à dessiner.
struct Scene {
    world: World,
    cfg: Config,
    view: View,
    /// Archers présents, dans leur couleur : les places libres sont en gris clair.
    present: usize,
}

impl Scene {
    fn new(map: MapKind, present: usize) -> Self {
        let players = present.clamp(2, MAX_PLAYERS);
        let cfg = Config {
            map,
            ..Config::default()
        }
        .with_players(players);
        // Même aperçu pour tout le monde : la graine ne dépend que de la carte.
        let world = World::duel(0x5A_1017 + map.index() as u64, &cfg);
        let view = View::whole_map(&world, &cfg);
        Self {
            world,
            cfg,
            view,
            present,
        }
    }

    /// Dessine la scène décalée de `offset` pixels vers la droite, coupée aux
    /// bords de l'écran (pour ne pas déborder sur l'autre carte).
    fn draw(&self, offset: f32) {
        let sw = screen_width();
        let (x0, x1) = (offset.max(0.0), (offset + sw).min(sw));
        if x1 <= x0 {
            return;
        }
        clip(x0, x1);
        let mut view = self.view;
        view.center.x -= offset * view.width / sw.max(1.0);
        set_camera(&view.camera());
        let px = view.width / sw.max(1.0);
        render::ground(&self.world, px);
        render::extras(&self.world, px);
        for (i, archer) in self.world.archers.iter().enumerate() {
            let color = if i < self.present {
                render::player_color(i)
            } else {
                render::GHOST
            };
            render::archer(archer, &self.cfg, None, color, px);
        }
        set_default_camera();
        unclip();
    }
}

/// Le glissement en cours : l'ancienne carte part vers `-dir`.
struct Slide {
    old: Scene,
    dir: f32,
    t: f32,
}

pub struct Backdrop {
    scene: Scene,
    /// Carte montrée dans un salon (`None` : décor du menu, au hasard).
    shown: Option<MapKind>,
    slide: Option<Slide>,
}

impl Backdrop {
    /// Décor du menu : des collines au hasard, sans place libre.
    pub fn random(seed: u64, view: Option<View>) -> Self {
        let cfg = Config::default();
        let world = World::duel(seed, &cfg);
        let view = view.unwrap_or_else(|| View::whole_map(&world, &cfg));
        Self {
            scene: Scene {
                world,
                cfg,
                view,
                present: MAX_PLAYERS,
            },
            shown: None,
            slide: None,
        }
    }

    pub fn view(&self) -> View {
        self.scene.view
    }

    /// Montre la carte `map` avec `present` archers. Une autre carte glisse
    /// de côté, du côté de la flèche qui mène à la nouvelle.
    pub fn show(&mut self, map: MapKind, present: usize) {
        let players = present.clamp(2, MAX_PLAYERS);
        if self.shown == Some(map) && self.scene.world.archers.len() == players {
            self.scene.present = present;
            return;
        }
        let mut scene = Scene::new(map, present);
        if self.shown == Some(map) {
            // Seul le nombre de joueurs change : même carte, sans glissement.
            scene.view = self.scene.view;
            self.scene = scene;
            return;
        }
        let dir = match self.shown {
            Some(old) => direction(old, map),
            None => 1.0,
        };
        let old = std::mem::replace(&mut self.scene, scene);
        self.slide = Some(Slide { old, dir, t: 0.0 });
        self.shown = Some(map);
    }

    pub fn draw(&mut self, dt: f32) {
        let goal = View::whole_map(&self.scene.world, &self.scene.cfg);
        self.scene.view.approach(goal, dt);
        let sw = screen_width();
        match &mut self.slide {
            Some(slide) => {
                slide.t += dt / SLIDE_TIME;
                let p = ease(slide.t.min(1.0));
                // La nouvelle carte arrive du côté de `dir`, l'ancienne part de l'autre.
                slide.old.draw(-slide.dir * p * sw);
                self.scene.draw(slide.dir * (1.0 - p) * sw);
                // Un trait à la jointure, comme deux cartes posées côte à côte.
                let seam = if slide.dir > 0.0 {
                    (1.0 - p) * sw
                } else {
                    p * sw
                };
                draw_line(seam, 0.0, seam, screen_height(), 3.0, render::INK);
                if slide.t >= 1.0 {
                    self.slide = None;
                }
            }
            None => self.scene.draw(0.0),
        }
    }
}

/// Sens du glissement de `from` à `to` : +1 si `to` est « à droite » dans
/// l'ordre des cartes (au plus court, en boucle), sinon -1.
fn direction(from: MapKind, to: MapKind) -> f32 {
    let n = MapKind::ALL.len() as i32;
    let d = (to.index() as i32 - from.index() as i32).rem_euclid(n);
    if d == 0 || d * 2 <= n {
        1.0
    } else {
        -1.0
    }
}

/// Départ et arrivée en douceur.
fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Ne dessine plus qu'entre les abscisses écran `x0` et `x1`.
fn clip(x0: f32, x1: f32) {
    let dpi = screen_dpi_scale();
    let h = (screen_height() * dpi) as i32;
    let rect = ((x0 * dpi) as i32, 0, ((x1 - x0) * dpi).ceil() as i32, h);
    unsafe { get_internal_gl() }.quad_gl.scissor(Some(rect));
}

fn unclip() {
    unsafe { get_internal_gl() }.quad_gl.scissor(None);
}

/// Bandeau du choix de carte : son nom et sa description en haut de
/// l'écran, et deux grosses flèches sur les bords quand il y a plusieurs
/// cartes à choisir. Renvoie -1 ou +1 quand on clique une flèche (ou
/// appuie sur ← / →).
pub fn map_picker(map: MapKind, top: f32, choices: bool) -> Option<i32> {
    render::centered_text(&format!("Carte : {}", map.name()), top, 34.0, render::INK);
    render::centered_text(map.description(), top + 26.0, 20.0, render::QUIET);
    if !choices {
        return None;
    }
    let mut step = None;
    if big_arrow(-1.0) || is_key_pressed(KeyCode::Left) {
        step = Some(-1);
    }
    if big_arrow(1.0) || is_key_pressed(KeyCode::Right) {
        step = Some(1);
    }
    step
}

/// Grosse flèche au bord gauche (`dir` = -1) ou droit (+1) de l'écran, à
/// hauteur de la carte, sous les cases des mécaniques.
fn big_arrow(dir: f32) -> bool {
    let (sw, sh) = (screen_width(), screen_height());
    let cy = (sh - 160.0).max(sh * 0.5);
    let x_edge = if dir < 0.0 { 0.0 } else { sw - ARROW_ZONE };
    let zone = Rect::new(x_edge, cy - 110.0, ARROW_ZONE, 220.0);
    let hover = zone.contains(Vec2::from(mouse_position()));
    let cx = x_edge + ARROW_ZONE / 2.0;
    let (w, h) = (
        if hover { 30.0 } else { 26.0 },
        if hover { 64.0 } else { 56.0 },
    );
    let tip = vec2(cx + dir * w / 2.0, cy);
    let top = vec2(cx - dir * w / 2.0, cy - h);
    let bottom = vec2(cx - dir * w / 2.0, cy + h);
    let color = if hover { render::ACCENT } else { render::INK };
    // Un liseré blanc d'abord, pour rester lisible sur le sol et les archers.
    for (thick, c) in [(16.0, WHITE), (9.0, color)] {
        draw_line(top.x, top.y, tip.x, tip.y, thick, c);
        draw_line(tip.x, tip.y, bottom.x, bottom.y, thick, c);
        draw_circle(tip.x, tip.y, thick / 2.0, c);
        draw_circle(top.x, top.y, thick / 2.0, c);
        draw_circle(bottom.x, bottom.y, thick / 2.0, c);
    }
    hover && is_mouse_button_pressed(MouseButton::Left)
}
