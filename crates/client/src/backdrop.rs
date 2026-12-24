//! Décor du menu et des salons : une carte avec ses archers. Dans un salon,
//! c'est la carte choisie, avec ses obstacles et sa roche : celle de la
//! première manche. Changer de carte la fait glisser de côté pendant que la
//! nouvelle arrive.

use crate::hills;
use crate::render;
use crate::view::View;
use ballistic_core::{Character, Config, MapKind, Settings, World, MAX_PLAYERS};
use macroquad::prelude::*;

/// Durée du glissement d'une carte à l'autre (s).
const SLIDE_TIME: f32 = 0.55;

/// Une carte prête à dessiner.
struct Scene {
    world: World,
    cfg: Config,
    view: View,
    /// Archers présents, dans leur couleur : les places libres sont en gris clair.
    present: usize,
    /// Réglages montrés (`None` : décor du menu).
    rules: Option<Settings>,
    /// Personnages des archers présents.
    characters: Vec<Character>,
}

impl Scene {
    fn new(rules: &Settings, present: usize, characters: &[Character]) -> Self {
        let players = present.clamp(2, MAX_PLAYERS);
        let cfg = rules.config_for(players);
        // Même aperçu pour tout le monde : la graine de la carte choisie dans
        // le salon (la carte du match), sinon une graine propre au type.
        let world = World::duel(0x5A_1017 + rules.map.index() as u64, &cfg);
        let view = View::whole_map(&world, &cfg);
        Self {
            world,
            cfg,
            view,
            present,
            rules: Some(*rules),
            characters: characters.to_vec(),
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
        hills::background(&self.world, view);
        set_camera(&view.camera());
        let px = view.px();
        render::ground(&self.world, view);
        render::extras(&self.world, px);
        render::wrap_frame(&self.world, px);
        for (i, archer) in self.world.archers.iter().enumerate() {
            let color = if i < self.present {
                render::player_color(i)
            } else {
                render::GHOST
            };
            let character = self.characters.get(i).copied().unwrap_or_default();
            let look = render::Look::new(color, character, &self.world);
            render::archer(archer, &self.cfg, None, look, px);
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
                rules: None,
                characters: Vec::new(),
            },
            slide: None,
        }
    }

    pub fn view(&self) -> View {
        self.scene.view
    }

    /// Montre la carte des réglages `rules` avec `present` archers, coiffés
    /// de leurs `characters`. Une autre carte (autre type ou autre graine)
    /// glisse de côté, du côté du type choisi ; un autre mode change la
    /// carte sur place (ballons…).
    pub fn show(&mut self, rules: &Settings, present: usize, characters: &[Character]) {
        let players = present.clamp(2, MAX_PLAYERS);
        let old = self.scene.rules;
        if old == Some(*rules) && self.scene.world.archers.len() == players {
            self.scene.present = present;
            self.scene.characters = characters.to_vec();
            return;
        }
        let mut scene = Scene::new(rules, present, characters);
        let same_map = old.is_some_and(|o| o.map == rules.map && o.map_seed == rules.map_seed);
        if same_map {
            // Seuls les joueurs ou les mécaniques changent : sans glissement.
            scene.view = self.scene.view;
            self.scene = scene;
            return;
        }
        let dir = match old {
            Some(o) if o.map != rules.map => direction(o.map, rules.map),
            _ => 1.0,
        };
        let old = std::mem::replace(&mut self.scene, scene);
        self.slide = Some(Slide { old, dir, t: 0.0 });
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
