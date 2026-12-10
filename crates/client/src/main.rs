//! Client du jeu : affichage, visée et caméra.
//!
//! Le client ne fait aucun calcul de physique : il appelle `World::step` à pas
//! fixe et dessine l'état. Toute la logique est dans `ballistic-core`.

mod aim;
mod render;
mod view;

use aim::Aim;
use ballistic_core::{Config, Event, World};
use macroquad::prelude::*;
use view::View;

/// Durée d'affichage du résultat avant de revenir à la visée (s).
const RESULT_DELAY: f32 = 1.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "Ballistic Encounter".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

/// Phase du tir d'entraînement.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Aiming,
    Flying,
    Result { remaining: f32, hit: bool },
}

struct Game {
    cfg: Config,
    world: World,
    phase: Phase,
    aim: Aim,
    view: View,
    /// Temps de simulation en retard sur l'affichage (s).
    accumulator: f32,
    shots: u32,
    debug: bool,
    next_seed: u64,
}

impl Game {
    fn new(seed: u64) -> Self {
        let cfg = Config::default();
        let world = World::new(seed, &cfg);
        let view = View::aiming(&world, &cfg);
        Self {
            cfg,
            world,
            phase: Phase::Aiming,
            aim: Aim::default(),
            view,
            accumulator: 0.0,
            shots: 0,
            debug: false,
            next_seed: seed.wrapping_add(1),
        }
    }

    fn new_map(&mut self) {
        let seed = self.next_seed;
        self.next_seed = self.next_seed.wrapping_add(1);
        self.world = World::new(seed, &self.cfg);
        self.phase = Phase::Aiming;
        self.aim = Aim::default();
        self.view = View::aiming(&self.world, &self.cfg);
    }

    fn update(&mut self, frame_dt: f32) {
        if is_key_pressed(KeyCode::N) {
            self.new_map();
        }
        if is_key_pressed(KeyCode::R) {
            self.world.clear_arrows();
        }
        if is_key_pressed(KeyCode::D) {
            self.debug = !self.debug;
        }

        match self.phase {
            Phase::Aiming => {
                if let Some(shot) = self.aim.update() {
                    self.world.fire(shot, &self.cfg);
                    self.shots += 1;
                    self.accumulator = 0.0;
                    self.phase = Phase::Flying;
                }
            }
            Phase::Flying => {
                // Pas fixe : la simulation ne dépend pas du nombre d'images par seconde.
                self.accumulator += frame_dt.min(0.25);
                let mut hit = false;
                while self.accumulator >= self.cfg.dt && !self.world.is_idle() {
                    self.accumulator -= self.cfg.dt;
                    for event in self.world.step(&self.cfg) {
                        hit |= matches!(event, Event::HitTarget { .. });
                    }
                }
                if self.world.is_idle() {
                    self.phase = Phase::Result {
                        remaining: RESULT_DELAY,
                        hit,
                    };
                }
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

        // Caméra : serrée sur l'archer en visée, carte entière dès que la flèche part.
        let goal = match self.phase {
            Phase::Aiming => View::aiming(&self.world, &self.cfg),
            Phase::Flying | Phase::Result { .. } => View::whole_map(&self.world, &self.cfg),
        };
        self.view.approach(goal, frame_dt);
    }

    fn draw(&self) {
        clear_background(render::BACKGROUND);

        set_camera(&self.view.camera());
        render::terrain(&self.world, &self.cfg);
        render::target(&self.world, self.debug);
        render::arrows(&self.world, &self.cfg);
        let shot = match self.phase {
            Phase::Aiming => self.aim.current(),
            _ => None,
        };
        render::archer(&self.world, &self.cfg, shot);

        set_default_camera();
        self.draw_hud();
    }

    fn draw_hud(&self) {
        let text = format!(
            "Touches : {} / {} tirs   Graine : {}",
            self.world.hits, self.shots, self.world.seed
        );
        draw_text(&text, 20.0, 34.0, 28.0, render::INK);
        draw_text(
            "Clic + glisser vers l'arriere pour viser, relacher pour tirer.  N : nouvelle carte   R : retirer les fleches   D : debug",
            20.0,
            screen_height() - 18.0,
            20.0,
            render::QUIET,
        );
        if let Phase::Result { hit: true, .. } = self.phase {
            let msg = "Touche !";
            let size = measure_text(msg, None, 48, 1.0);
            draw_text(
                msg,
                (screen_width() - size.width) / 2.0,
                screen_height() * 0.3,
                48.0,
                render::ACCENT,
            );
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Graine de départ variable d'une session à l'autre.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
    let mut game = Game::new(seed);

    loop {
        game.update(get_frame_time());
        game.draw();
        next_frame().await;
    }
}
