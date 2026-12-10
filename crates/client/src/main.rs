//! Client du jeu : affichage, visée et caméra.
//!
//! Le client ne fait aucun calcul de physique : il appelle `World::step` à pas
//! fixe et dessine l'état. Toute la logique est dans `ballistic-core`.

mod aim;
mod render;
mod view;

use aim::Aim;
use ballistic_core::{Arrow, ArrowState, Config, Event, Vec2 as V, World};
use macroquad::prelude::*;
use view::View;

/// Durée de la vue d'ensemble au lancement d'une carte (s).
const INTRO_DURATION: f32 = 1.5;
/// Durée d'affichage du résultat avant de revenir à la visée (s).
const RESULT_DELAY: f32 = 1.0;
/// Le vol est joué un peu plus vite que le temps réel (même trajectoire).
const FLIGHT_TIME_SCALE: f32 = 1.3;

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
    /// Vue d'ensemble de la carte, avant de zoomer sur l'archer.
    Intro {
        remaining: f32,
    },
    Aiming,
    Flying,
    Result {
        remaining: f32,
        hit: bool,
    },
}

struct Game {
    cfg: Config,
    world: World,
    /// Flèches au pas précédent, pour interpoler l'affichage entre deux pas.
    prev_arrows: Vec<Arrow>,
    /// Points de passage du dernier tir, dessinés en trace légère.
    trail: Vec<V>,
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
        let world = World::training(seed, &cfg);
        let view = View::whole_map(&world, &cfg);
        Self {
            cfg,
            world,
            prev_arrows: Vec::new(),
            trail: Vec::new(),
            phase: Phase::Intro {
                remaining: INTRO_DURATION,
            },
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
        self.world = World::training(seed, &self.cfg);
        self.prev_arrows.clear();
        self.trail.clear();
        self.aim = Aim::default();
        self.phase = Phase::Intro {
            remaining: INTRO_DURATION,
        };
    }

    fn update(&mut self, frame_dt: f32) {
        if is_key_pressed(KeyCode::N) {
            self.new_map();
        }
        if is_key_pressed(KeyCode::R) {
            self.world.clear_arrows();
            self.prev_arrows.clear();
            self.trail.clear();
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
                    let i = self.world.fire(0, shot, &self.cfg);
                    self.prev_arrows = self.world.arrows.clone();
                    self.trail = vec![self.world.arrows[i].pos];
                    self.shots += 1;
                    self.accumulator = 0.0;
                    self.phase = Phase::Flying;
                }
            }
            Phase::Flying => {
                // Pas fixe : la simulation ne dépend pas du nombre d'images par seconde.
                self.accumulator += (frame_dt * FLIGHT_TIME_SCALE).min(0.25);
                let mut hit = false;
                while self.accumulator >= self.cfg.dt && !self.world.is_idle() {
                    self.accumulator -= self.cfg.dt;
                    self.prev_arrows.clone_from(&self.world.arrows);
                    for event in self.world.step(&self.cfg) {
                        hit |= matches!(event, Event::HitTarget { .. });
                    }
                    if let Some(a) = self.world.arrows.last() {
                        self.trail.push(a.pos);
                    }
                }
                if self.world.is_idle() {
                    self.prev_arrows.clone_from(&self.world.arrows);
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

        // Caméra : vue d'ensemble à l'intro et pendant le vol, serrée sur l'archer en visée.
        let goal = match self.phase {
            Phase::Aiming => View::aiming(&self.world, &self.cfg),
            _ => View::whole_map(&self.world, &self.cfg),
        };
        self.view.approach(goal, frame_dt);
    }

    /// Flèches à afficher, interpolées entre le pas précédent et le pas courant.
    ///
    /// La simulation tourne à 60 pas/s alors que l'écran peut rafraîchir plus
    /// vite ou de façon irrégulière : sans interpolation, la flèche saccade.
    fn displayed_arrows(&self) -> Vec<Arrow> {
        let alpha = match self.phase {
            Phase::Flying => (self.accumulator / self.cfg.dt).clamp(0.0, 1.0),
            _ => 1.0,
        };
        self.world
            .arrows
            .iter()
            .enumerate()
            .map(|(i, cur)| match self.prev_arrows.get(i) {
                Some(prev) if cur.state == ArrowState::Flying => {
                    let dir = V::from_angle(prev.angle).lerp(V::from_angle(cur.angle), alpha);
                    Arrow {
                        pos: prev.pos.lerp(cur.pos, alpha),
                        angle: dir.angle(),
                        ..*cur
                    }
                }
                _ => *cur,
            })
            .collect()
    }

    fn draw(&self) {
        clear_background(render::BACKGROUND);

        set_camera(&self.view.camera());
        // Taille d'un pixel en mètres, pour garder des traits lisibles de loin.
        let px = self.view.width / screen_width().max(1.0);
        render::terrain(&self.world);
        render::trail(&self.trail, px);
        render::target(&self.world, self.debug);
        render::arrows(&self.displayed_arrows(), &self.cfg, px);
        let shot = match self.phase {
            Phase::Aiming => self.aim.current(),
            _ => None,
        };
        render::archer(&self.world.archers[0], &self.cfg, shot, px);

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
