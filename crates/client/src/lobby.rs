//! Écrans avant un duel en ligne : créer un salon ou en rejoindre un avec son code.

use crate::net::{Net, NetState};
use crate::render;
use ballistic_proto::{ClientMsg, ServerMsg};
use macroquad::prelude::*;

/// Longueur des codes de salon.
const CODE_LEN: usize = 4;

enum Stage {
    /// Choix entre créer et rejoindre.
    Choose,
    /// Saisie du code.
    Typing { code: String },
    /// Connexion au serveur, puis envoi de `first`.
    Connecting { net: Net, first: ClientMsg },
    /// Salon créé : on attend l'adversaire.
    Waiting { net: Net, code: Option<String> },
}

/// Ce que l'écran demande à l'application.
pub enum LobbyOutcome {
    Continue,
    Back,
    /// Le match commence.
    Start {
        net: Net,
        seed: u64,
        you: usize,
        rest: Vec<ServerMsg>,
    },
}

pub struct Lobby {
    stage: Stage,
    error: Option<String>,
}

impl Lobby {
    pub fn new() -> Self {
        Self {
            stage: Stage::Choose,
            error: None,
        }
    }

    fn connect(&mut self, first: ClientMsg) {
        match Net::server_url() {
            Some(url) => {
                self.error = None;
                self.stage = Stage::Connecting {
                    net: Net::connect(&url),
                    first,
                };
            }
            None => {
                self.error = Some("Le serveur en ligne n'est pas encore configure".into());
                self.stage = Stage::Choose;
            }
        }
    }

    fn fail(&mut self, message: String) {
        self.error = Some(message);
        self.stage = Stage::Choose;
    }

    pub fn update(&mut self) -> LobbyOutcome {
        if is_key_pressed(KeyCode::Escape) {
            return match self.stage {
                Stage::Choose => LobbyOutcome::Back,
                _ => {
                    self.stage = Stage::Choose;
                    LobbyOutcome::Continue
                }
            };
        }
        match &mut self.stage {
            Stage::Choose => {}
            Stage::Typing { code } => {
                while let Some(c) = get_char_pressed() {
                    if c.is_ascii_alphabetic() && code.len() < CODE_LEN {
                        code.push(c.to_ascii_uppercase());
                    }
                }
                if is_key_pressed(KeyCode::Backspace) {
                    code.pop();
                }
                if is_key_pressed(KeyCode::Enter) && code.len() == CODE_LEN {
                    let code = code.clone();
                    self.connect(ClientMsg::Join { code });
                }
            }
            Stage::Connecting { net, first } => match net.state() {
                NetState::Connecting => {}
                NetState::Open => {
                    net.send(first);
                    let Stage::Connecting { net, .. } =
                        std::mem::replace(&mut self.stage, Stage::Choose)
                    else {
                        unreachable!()
                    };
                    self.stage = Stage::Waiting { net, code: None };
                }
                NetState::Lost => self.fail("Impossible de joindre le serveur".into()),
            },
            Stage::Waiting { net, code } => {
                if net.state() == NetState::Lost {
                    self.fail("Connexion au serveur perdue".into());
                    return LobbyOutcome::Continue;
                }
                let mut messages = net.poll().into_iter();
                while let Some(msg) = messages.next() {
                    match msg {
                        ServerMsg::Created { code: c } => *code = Some(c),
                        ServerMsg::Start { seed, you } => {
                            let Stage::Waiting { net, .. } =
                                std::mem::replace(&mut self.stage, Stage::Choose)
                            else {
                                unreachable!()
                            };
                            return LobbyOutcome::Start {
                                net,
                                seed,
                                you,
                                rest: messages.collect(),
                            };
                        }
                        ServerMsg::Error { message } => {
                            self.fail(message);
                            return LobbyOutcome::Continue;
                        }
                        _ => {}
                    }
                }
            }
        }
        LobbyOutcome::Continue
    }

    /// Dessine l'écran (par-dessus le décor du menu).
    pub fn draw(&mut self) -> LobbyOutcome {
        let c = vec2(screen_width() / 2.0, screen_height() * 0.42);
        render::centered_text("Duel en ligne", screen_height() * 0.22, 56.0, render::INK);
        if let Some(error) = &self.error {
            render::centered_text(error, screen_height() * 0.3, 24.0, render::ACCENT);
        }
        match &self.stage {
            Stage::Choose => {
                if render::button("Creer un salon", c, 320.0) {
                    self.connect(ClientMsg::Create);
                } else if render::button("Rejoindre un salon", c + vec2(0.0, 76.0), 320.0) {
                    self.error = None;
                    // Vide les touches tapées avant d'arriver ici.
                    while get_char_pressed().is_some() {}
                    self.stage = Stage::Typing {
                        code: String::new(),
                    };
                } else if render::button("Retour", c + vec2(0.0, 152.0), 320.0) {
                    return LobbyOutcome::Back;
                }
            }
            Stage::Typing { code } => {
                render::centered_text("Tape le code du salon :", c.y - 40.0, 28.0, render::QUIET);
                let shown: String = (0..CODE_LEN)
                    .map(|i| code.chars().nth(i).unwrap_or('_'))
                    .flat_map(|ch| [ch, ' '])
                    .collect();
                render::centered_text(shown.trim_end(), c.y + 30.0, 72.0, render::INK);
                if code.len() == CODE_LEN {
                    let code = code.clone();
                    if render::button("Rejoindre", c + vec2(0.0, 120.0), 320.0) {
                        self.connect(ClientMsg::Join { code });
                    }
                }
                hint("Entree : rejoindre    Echap : retour");
            }
            Stage::Connecting { .. } => {
                render::centered_text("Connexion au serveur...", c.y, 28.0, render::QUIET);
            }
            Stage::Waiting {
                code: Some(code), ..
            } => {
                render::centered_text(
                    "Donne ce code a ton adversaire :",
                    c.y - 40.0,
                    28.0,
                    render::QUIET,
                );
                let spaced: String = code.chars().flat_map(|ch| [ch, ' ']).collect();
                render::centered_text(spaced.trim_end(), c.y + 40.0, 96.0, render::ACCENT);
                render::centered_text(
                    "En attente de ton adversaire...",
                    c.y + 110.0,
                    24.0,
                    render::QUIET,
                );
                hint("Echap : annuler");
            }
            Stage::Waiting { code: None, .. } => {
                render::centered_text("Connexion au salon...", c.y, 28.0, render::QUIET);
            }
        }
        LobbyOutcome::Continue
    }
}

fn hint(text: &str) {
    draw_text(text, 20.0, screen_height() - 18.0, 20.0, render::QUIET);
}
