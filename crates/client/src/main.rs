//! Client du jeu : menu, modes de jeu, affichage.
//!
//! Le client ne fait aucun calcul de règles ni de physique : il pilote
//! `ballistic-core` et dessine l'état.

mod aim;
mod backdrop;
mod dev;
mod duel;
mod flight;
mod lobby;
mod mobile;
mod net;
mod picker;
mod render;
mod setup;
mod training;
mod view;

use backdrop::Backdrop;
use ballistic_core::Rules;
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
        backdrop: Backdrop,
    },
    /// Créer ou rejoindre un salon en ligne. Le décor du menu devient la
    /// carte choisie dans le salon.
    Online {
        lobby: Box<Lobby>,
        backdrop: Backdrop,
    },
    /// Mode développeur : choix de la carte et des mécaniques avant une
    /// partie contre l'IA.
    AiSetup {
        backdrop: Backdrop,
        picker: picker::Picker,
    },
    Training(Box<Training>),
    Duel(Box<Duel>),
}

struct App {
    screen: Screen,
    next_seed: u64,
    /// Carte et mécaniques choisies pour jouer contre l'IA (mode
    /// développeur), gardées d'une partie à l'autre.
    ai_rules: Rules,
}

impl App {
    fn new(seed: u64) -> Self {
        let mut app = Self {
            screen: Screen::Menu {
                backdrop: Backdrop::random(seed, None),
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
        let backdrop = Backdrop::random(self.seed(), view);
        self.screen = Screen::Menu { backdrop };
    }

    /// Le décor de l'écran en cours, pour le passer à l'écran suivant.
    fn take_backdrop(backdrop: &mut Backdrop) -> Backdrop {
        std::mem::replace(backdrop, Backdrop::random(0, None))
    }

    fn frame(&mut self) {
        let dt = get_frame_time();
        clear_background(render::BACKGROUND);
        match &mut self.screen {
            Screen::Menu { backdrop } => {
                backdrop.draw(dt);
                render::centered_text(
                    "Ballistic Encounter",
                    screen_height() * 0.25,
                    72.0,
                    render::INK,
                );
                let c = vec2(screen_width() / 2.0, screen_height() * 0.42);
                let view = backdrop.view();
                if render::button("En ligne", c, 320.0) {
                    self.screen = Screen::Online {
                        lobby: Box::new(Lobby::new()),
                        backdrop: Self::take_backdrop(backdrop),
                    };
                } else if render::button("Contre l'IA", c + vec2(0.0, 76.0), 320.0) {
                    if dev::enabled() {
                        let mut backdrop = Self::take_backdrop(backdrop);
                        self.ai_rules
                            .map_seed
                            .get_or_insert_with(setup::new_map_seed);
                        backdrop.show(&self.ai_rules, 2);
                        self.screen = Screen::AiSetup {
                            backdrop,
                            picker: picker::Picker::new(),
                        };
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
            Screen::AiSetup { backdrop, picker } => {
                backdrop.draw(dt);
                let view = backdrop.view();
                let outcome = setup::draw(&mut self.ai_rules, picker);
                backdrop.show(&self.ai_rules, 2);
                match outcome {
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
            Screen::Online { lobby, backdrop } => {
                backdrop.draw(dt);
                let mut outcome = lobby.update();
                if let LobbyOutcome::Continue = outcome {
                    outcome = lobby.draw();
                }
                if let Some((rules, players)) = lobby.shown_map() {
                    backdrop.show(&rules, players);
                }
                let view = backdrop.view();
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
                        code,
                    } => {
                        self.screen = Screen::Duel(Box::new(Duel::online(
                            net, seed, you, players, rules, names, rest, code, view,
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
                    Outcome::BackToRoom {
                        net,
                        code,
                        rest,
                        notice,
                    } => {
                        self.screen = Screen::Online {
                            lobby: Box::new(Lobby::resume(net, code, rest, notice)),
                            backdrop: Backdrop::random(self.seed(), Some(view)),
                        };
                    }
                    Outcome::Settings => {
                        self.ai_rules = rules;
                        let mut backdrop = Backdrop::random(self.seed(), Some(view));
                        backdrop.show(&rules, 2);
                        self.screen = Screen::AiSetup {
                            backdrop,
                            picker: picker::Picker::new(),
                        };
                    }
                }
            }
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Graine de départ variable d'une session à l'autre.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
    render::load_font();
    let mut app = App::new(seed);
    loop {
        mobile::begin_frame();
        app.frame();
        mobile::end_frame();
        set_default_camera();
        render::version();
        next_frame().await;
    }
}
