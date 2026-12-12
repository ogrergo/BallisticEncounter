//! Client du jeu : menu, modes de jeu, affichage.
//!
//! Le client ne fait aucun calcul de règles ni de physique : il pilote
//! `ballistic-core` et dessine l'état.

mod aim;
mod dev;
mod duel;
mod flight;
mod lobby;
mod net;
mod render;
mod setup;
mod training;
mod view;

use ballistic_core::{Config, Rules, World};
use duel::{Duel, Outcome};
use lobby::{Lobby, LobbyOutcome};
use macroquad::prelude::*;
use setup::SetupOutcome;
use training::Training;
use view::View;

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
    /// Créer ou rejoindre un salon en ligne, sur le même décor que le menu.
    Online {
        lobby: Box<Lobby>,
        backdrop: World,
        view: View,
    },
    /// Mode développeur : choix des mécaniques avant une partie contre l'IA.
    AiSetup {
        backdrop: World,
        view: View,
    },
    Training(Box<Training>),
    Duel(Box<Duel>),
}

struct App {
    cfg: Config,
    screen: Screen,
    next_seed: u64,
    /// Mécaniques choisies pour jouer contre l'IA (mode développeur), gardées
    /// d'une partie à l'autre.
    ai_rules: Rules,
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
            ai_rules: Rules::default(),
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
                if render::button("En ligne", c, 320.0) {
                    let backdrop = std::mem::replace(backdrop, World::duel(0, &self.cfg));
                    self.screen = Screen::Online {
                        lobby: Box::new(Lobby::new()),
                        backdrop,
                        view,
                    };
                } else if render::button("Contre l'IA", c + vec2(0.0, 76.0), 320.0) {
                    if dev::enabled() {
                        let backdrop = std::mem::replace(backdrop, World::duel(0, &self.cfg));
                        self.screen = Screen::AiSetup { backdrop, view };
                    } else {
                        let seed = self.seed();
                        self.screen =
                            Screen::Duel(Box::new(Duel::vs_ai(seed, Rules::default(), view)));
                    }
                } else if render::button("Entrainement", c + vec2(0.0, 152.0), 320.0) {
                    let seed = self.seed();
                    self.screen = Screen::Training(Box::new(Training::new(seed, view)));
                }
            }
            Screen::AiSetup { backdrop, view } => {
                view.approach(View::whole_map(backdrop, &self.cfg), dt);
                draw_menu_backdrop(backdrop, view, &self.cfg);
                set_default_camera();
                let view = *view;
                match setup::draw(&mut self.ai_rules) {
                    SetupOutcome::Continue => {}
                    SetupOutcome::Back => self.go_to_menu(Some(view)),
                    SetupOutcome::Play(rules) => {
                        let seed = self.seed();
                        self.screen = Screen::Duel(Box::new(Duel::vs_ai(seed, rules, view)));
                    }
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
            Screen::Online {
                lobby,
                backdrop,
                view,
            } => {
                view.approach(View::whole_map(backdrop, &self.cfg), dt);
                draw_menu_backdrop(backdrop, view, &self.cfg);
                set_default_camera();
                let mut outcome = lobby.update();
                if let LobbyOutcome::Continue = outcome {
                    outcome = lobby.draw();
                }
                let view = *view;
                match outcome {
                    LobbyOutcome::Continue => {}
                    LobbyOutcome::Back => self.go_to_menu(Some(view)),
                    LobbyOutcome::Start {
                        net,
                        seed,
                        you,
                        players,
                        rules,
                        names,
                        rest,
                    } => {
                        self.screen = Screen::Duel(Box::new(Duel::online(
                            net, seed, you, players, rules, names, rest, view,
                        )));
                    }
                }
            }
            Screen::Duel(game) => {
                let mut outcome = game.update(dt);
                if let Outcome::Continue = outcome {
                    outcome = game.draw();
                } else {
                    game.draw();
                }
                let (view, rules) = (game.view, game.rules());
                match outcome {
                    Outcome::Continue => {}
                    Outcome::BackToMenu => self.go_to_menu(Some(view)),
                    Outcome::Restart => {
                        let seed = self.seed();
                        self.screen = Screen::Duel(Box::new(Duel::vs_ai(seed, rules, view)));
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
    for (i, archer) in world.archers.iter().enumerate() {
        render::archer(archer, cfg, None, render::player_color(i), px);
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Graine de départ variable d'une session à l'autre.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
    render::load_font();
    let mut app = App::new(seed);
    loop {
        app.frame();
        set_default_camera();
        render::version();
        next_frame().await;
    }
}
