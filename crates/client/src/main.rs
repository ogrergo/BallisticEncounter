//! Client du jeu : menu, modes de jeu, affichage.
//!
//! Le client ne fait aucun calcul de règles ni de physique : il pilote
//! `ballistic-core` et dessine l'état.

mod aim;
mod flight;
mod render;
mod training;
mod view;
mod vs_ai;

use ballistic_core::{Config, World};
use macroquad::prelude::*;
use training::Training;
use view::View;
use vs_ai::{Outcome, VsAi};

fn window_conf() -> Conf {
    Conf {
        window_title: "Ballistic Encounter".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

enum Screen {
    /// Menu, sur une carte de duel en arrière-plan.
    Menu {
        backdrop: World,
        view: View,
    },
    Training(Box<Training>),
    VsAi(Box<VsAi>),
}

struct App {
    cfg: Config,
    screen: Screen,
    next_seed: u64,
}

impl App {
    fn new(seed: u64) -> Self {
        let mut app = Self {
            cfg: Config::default(),
            screen: Screen::Menu {
                backdrop: World::duel(seed, &Config::default()),
                view: View {
                    center: vec2(0.0, 0.0),
                    width: 1.0,
                },
            },
            next_seed: seed,
        };
        app.go_to_menu(None);
        app
    }

    fn seed(&mut self) -> u64 {
        self.next_seed = self.next_seed.wrapping_add(0x9E37_79B9);
        self.next_seed
    }

    /// Retour au menu, en gardant la caméra actuelle pour une transition fluide.
    fn go_to_menu(&mut self, view: Option<View>) {
        let backdrop = World::duel(self.seed(), &self.cfg);
        let view = view.unwrap_or_else(|| View::whole_map(&backdrop, &self.cfg));
        self.screen = Screen::Menu { backdrop, view };
    }

    fn frame(&mut self) {
        let dt = get_frame_time();
        clear_background(render::BACKGROUND);
        match &mut self.screen {
            Screen::Menu { backdrop, view } => {
                view.approach(View::whole_map(backdrop, &self.cfg), dt);
                draw_menu_backdrop(backdrop, view, &self.cfg);
                set_default_camera();
                render::centered_text(
                    "Ballistic Encounter",
                    screen_height() * 0.25,
                    72.0,
                    render::INK,
                );
                let c = vec2(screen_width() / 2.0, screen_height() * 0.42);
                let view = *view;
                if render::button("Contre l'IA", c, 320.0) {
                    let seed = self.seed();
                    self.screen = Screen::VsAi(Box::new(VsAi::new(seed, view)));
                } else if render::button("Entrainement", c + vec2(0.0, 76.0), 320.0) {
                    let seed = self.seed();
                    self.screen = Screen::Training(Box::new(Training::new(seed, view)));
                }
            }
            Screen::Training(game) => {
                let back = game.update(dt);
                game.draw();
                if back {
                    let view = game.view;
                    self.go_to_menu(Some(view));
                }
            }
            Screen::VsAi(game) => {
                let mut outcome = game.update(dt);
                if let Outcome::Continue = outcome {
                    outcome = game.draw();
                } else {
                    game.draw();
                }
                let view = game.view;
                match outcome {
                    Outcome::Continue => {}
                    Outcome::BackToMenu => self.go_to_menu(Some(view)),
                    Outcome::Restart => {
                        let seed = self.seed();
                        self.screen = Screen::VsAi(Box::new(VsAi::new(seed, view)));
                    }
                }
            }
        }
    }
}

fn draw_menu_backdrop(world: &World, view: &View, cfg: &Config) {
    set_camera(&view.camera());
    let px = view.width / screen_width().max(1.0);
    render::terrain(world);
    for archer in &world.archers {
        render::archer(archer, cfg, None, render::INK, px);
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Graine de départ variable d'une session à l'autre.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
    let mut app = App::new(seed);
    loop {
        app.frame();
        next_frame().await;
    }
}
