//! Mode Entraînement : un archer, une cible, des tirs à volonté.

use crate::aim::Aim;
use crate::animals;
use crate::effects;
use crate::fire;
use crate::flight::Flight;
use crate::hills;
use crate::i18n::tr;
use crate::insects;
use crate::mountain;
use crate::offscreen;
use crate::render;
use crate::view::View;
use ballistic_core::{Config, Event, World};
use macroquad::prelude::*;

/// Durée de la vue d'ensemble au lancement d'une carte (s).
const INTRO_DURATION: f32 = 1.5;
/// Durée d'affichage du résultat avant de revenir à la visée (s).
const RESULT_DELAY: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Vue d'ensemble de la carte, avant de zoomer sur l'archer.
    Intro {
        remaining: f32,
    },
    Aiming,
    Flying {
        hit: bool,
    },
    Result {
        remaining: f32,
        hit: bool,
    },
}

pub struct Training {
    cfg: Config,
    flight: Flight,
    phase: Phase,
    aim: Aim,
    pub view: View,
    shots: u32,
    debug: bool,
    next_seed: u64,
}

impl Training {
    pub fn new(seed: u64, view: View) -> Self {
        let cfg = Config::default();
        let world = World::training(seed, &cfg);
        Self {
            cfg,
            flight: Flight::new(world),
            phase: Phase::Intro {
                remaining: INTRO_DURATION,
            },
            aim: Aim::default(),
            view,
            shots: 0,
            debug: false,
            next_seed: seed.wrapping_add(1),
        }
    }

    fn new_map(&mut self) {
        let seed = self.next_seed;
        self.next_seed = self.next_seed.wrapping_add(1);
        self.flight.reset(World::training(seed, &self.cfg));
        self.aim = Aim::default();
        self.phase = Phase::Intro {
            remaining: INTRO_DURATION,
        };
    }

    /// Avance d'une image. Renvoie vrai si le joueur veut revenir au menu.
    pub fn update(&mut self, frame_dt: f32) -> bool {
        self.flight.animate(frame_dt);
        self.flight.stir(frame_dt, self.view);
        if (is_key_pressed(KeyCode::Escape) || crate::mobile::back_pressed())
            && !self.aim.dragging()
        {
            return true;
        }
        if is_key_pressed(KeyCode::N) {
            self.new_map();
        }
        if is_key_pressed(KeyCode::R) && !matches!(self.phase, Phase::Flying { .. }) {
            let mut world = self.flight.world.clone();
            world.clear_arrows();
            self.flight.reset(world);
        }
        if is_key_pressed(KeyCode::D) {
            self.debug = !self.debug;
        }

        match self.phase {
            Phase::Intro { remaining } => {
                let remaining = remaining - frame_dt;
                // Un clic passe l'intro.
                self.phase = if remaining <= 0.0 || is_mouse_button_pressed(MouseButton::Left) {
                    Phase::Aiming
                } else {
                    Phase::Intro { remaining }
                };
            }
            Phase::Aiming => {
                if let Some(shot) = self.aim.update() {
                    self.flight.trails.clear();
                    self.flight.fire(0, shot, &self.cfg);
                    self.shots += 1;
                    self.phase = Phase::Flying { hit: false };
                }
            }
            Phase::Flying { hit } => {
                let events = self.flight.update(frame_dt, &self.cfg);
                let hit = hit || events.iter().any(|e| matches!(e, Event::HitTarget { .. }));
                self.phase = if self.flight.is_idle() {
                    self.flight.settle(&self.cfg);
                    Phase::Result {
                        remaining: RESULT_DELAY,
                        hit,
                    }
                } else {
                    Phase::Flying { hit }
                };
            }
            Phase::Result { remaining, hit } => {
                let remaining = remaining - frame_dt;
                self.phase = if remaining <= 0.0 {
                    Phase::Aiming
                } else {
                    Phase::Result { remaining, hit }
                };
            }
        }

        // Caméra : vue d'ensemble à l'intro et pendant le vol, serrée sur l'archer en visée.
        let goal = match self.phase {
            Phase::Aiming => View::aiming(&self.flight.world, 0, &self.cfg),
            _ => View::whole_map(&self.flight.world, &self.cfg),
        };
        self.view.approach(goal, frame_dt);
        false
    }

    pub fn draw(&self) {
        let world = &self.flight.world;
        hills::background(world, &self.flight.effects, self.view);
        mountain::background(world, &self.flight.effects, self.view);
        set_camera(&self.view.camera());
        let px = self.view.px();
        render::ground(world, &self.flight.effects, self.view);
        effects::pond(world, &self.flight.effects, self.view);
        self.flight.effects.snow.draw(world, self.view);
        animals::burrows(world, px);
        insects::draw(world, &self.flight.effects, self.view);
        self.flight.effects.draw_stones(px);
        for (i, trail) in &self.flight.trails {
            render::trail(world, *i, trail, px);
        }
        render::target(world, self.debug, px);
        let arrows = self.flight.displayed_arrows(&self.cfg);
        render::arrows(world, &arrows, &self.cfg, px);
        animals::draw(world, &self.flight.displayed_animals(), px);
        render::arrows_in_animals(world, &arrows, &self.cfg, px);
        fire::arrows(world, &self.flight.arrow_flames(&arrows), px);
        hills::foreground(world, &self.flight.effects, self.view);
        let shot = match self.phase {
            Phase::Aiming => self.aim.current(),
            _ => None,
        };
        let me = crate::picker::remembered_character();
        let look = render::Look::new(render::player_color(0), me, world);
        render::archer(&world.archers[0], &self.cfg, shot, look, px);

        set_default_camera();
        offscreen::draw(
            &self.flight.displayed_arrows(&self.cfg),
            self.view,
            View::whole_map(world, &self.cfg),
            &self.cfg,
        );
        let text = format!(
            "{}   {} {} / {} {}",
            tr("Entrainement", "Training"),
            tr("Touches :", "Hits:"),
            world.hits,
            self.shots,
            tr("tirs", "shots")
        );
        render::text(&text, 20.0, 34.0, 28.0, render::INK);
        if crate::mobile::touch() {
            render::text(
                tr(
                    "Pose le doigt et glisse vers l'arriere pour viser, leve-le pour tirer.",
                    "Put your finger down and drag back to aim, lift it to shoot.",
                ),
                20.0,
                screen_height() - 18.0,
                21.0,
                render::QUIET,
            );
        } else {
            render::text(
                tr(
                    "Clic + glisser vers l'arriere pour viser, relacher pour tirer.",
                    "Click and drag back to aim, release to shoot.",
                ),
                20.0,
                screen_height() - 44.0,
                21.0,
                render::QUIET,
            );
            render::text(
                tr(
                    "N : nouvelle carte   R : retirer les fleches   D : debug   M : son   Echap : menu",
                    "N: new map   R: clear arrows   D: debug   M: sound   Esc: menu",
                ),
                20.0,
                screen_height() - 18.0,
                21.0,
                render::QUIET,
            );
        }
        crate::mobile::draw_back("Menu");
        if let Phase::Result { hit: true, .. } = self.phase {
            render::centered_text(
                tr("Touche !", "Hit!"),
                screen_height() * 0.3,
                48.0,
                render::ACCENT,
            );
        }
    }
}
