//! Écrans avant un duel en ligne : créer un salon ou en rejoindre un avec son
//! code, puis choisir ensemble les mécaniques du match.

use crate::net::{Net, NetState};
use crate::render;
use ballistic_core::{Mechanic, Rules};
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
    /// Dans le salon : on attend l'adversaire et on règle les mécaniques.
    Waiting {
        net: Net,
        /// Code du salon (connu de celui qui l'a créé).
        code: Option<String>,
        /// Notre place : 0 si on a créé le salon, 1 si on l'a rejoint.
        me: usize,
        /// Dernier état reçu du serveur.
        room: Option<RoomState>,
    },
}

/// État du salon, tel que le serveur l'envoie.
struct RoomState {
    rules: Rules,
    players: u8,
    ready: [bool; 2],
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
        rules: Rules,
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
                    let me = match first {
                        ClientMsg::Create => 0,
                        _ => 1,
                    };
                    let Stage::Connecting { net, .. } =
                        std::mem::replace(&mut self.stage, Stage::Choose)
                    else {
                        unreachable!()
                    };
                    self.stage = Stage::Waiting {
                        net,
                        code: None,
                        me,
                        room: None,
                    };
                }
                NetState::Lost => self.fail("Impossible de joindre le serveur".into()),
            },
            Stage::Waiting {
                net, code, room, ..
            } => {
                if net.state() == NetState::Lost {
                    self.fail("Connexion au serveur perdue".into());
                    return LobbyOutcome::Continue;
                }
                let mut messages = net.poll().into_iter();
                while let Some(msg) = messages.next() {
                    match msg {
                        ServerMsg::Created { code: c } => *code = Some(c),
                        ServerMsg::Room {
                            mechanics,
                            players,
                            ready,
                        } => {
                            *room = Some(RoomState {
                                rules: Rules::from_ids(&mechanics),
                                players,
                                ready: [
                                    ready.first().copied().unwrap_or(false),
                                    ready.get(1).copied().unwrap_or(false),
                                ],
                            });
                        }
                        ServerMsg::Start {
                            seed,
                            you,
                            mechanics,
                        } => {
                            let Stage::Waiting { net, .. } =
                                std::mem::replace(&mut self.stage, Stage::Choose)
                            else {
                                unreachable!()
                            };
                            return LobbyOutcome::Start {
                                net,
                                seed,
                                you,
                                rules: Rules::from_ids(&mechanics),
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
                net,
                code,
                me,
                room: Some(room),
            } => draw_room(net, code.as_deref(), *me, room),
            Stage::Waiting { room: None, .. } => {
                render::centered_text("Connexion au salon...", c.y, 28.0, render::QUIET);
            }
        }
        LobbyOutcome::Continue
    }
}

/// Le salon : code à partager, mécaniques à cocher, bouton « prêt ».
///
/// Les clics partent au serveur, qui renvoie le nouvel état aux deux joueurs :
/// l'affichage suit toujours ce que le serveur a retenu.
fn draw_room(net: &Net, code: Option<&str>, me: usize, room: &RoomState) {
    let cx = screen_width() / 2.0;
    let h = screen_height();
    let alone = room.players < 2;
    match (code, alone) {
        (Some(code), true) => {
            let spaced: String = code.chars().flat_map(|ch| [ch, ' ']).collect();
            render::centered_text(
                &format!("Code du salon : {}", spaced.trim_end()),
                h * 0.30,
                40.0,
                render::ACCENT,
            );
        }
        (Some(code), false) => {
            render::centered_text(
                &format!("Salon {code} : ton adversaire est la"),
                h * 0.30,
                28.0,
                render::QUIET,
            );
        }
        (None, _) => {
            render::centered_text("Tu as rejoint le salon", h * 0.30, 28.0, render::QUIET);
        }
    }

    render::centered_text(
        "Mecaniques du match (les deux joueurs peuvent changer) :",
        h * 0.30 + 40.0,
        22.0,
        render::QUIET,
    );
    let top = h * 0.30 + 84.0;
    for (i, m) in Mechanic::ALL.into_iter().enumerate() {
        let on = room.rules.is_on(m);
        let at = vec2(cx, top + i as f32 * 66.0);
        if render::toggle(m.name(), m.description(), on, at, 560.0) {
            net.send(&ClientMsg::SetMechanic {
                id: m.id().to_string(),
                on: !on,
            });
        }
    }

    let y = top + Mechanic::ALL.len() as f32 * 66.0 + 20.0;
    if alone {
        render::centered_text(
            "En attente de ton adversaire...",
            y + 10.0,
            24.0,
            render::QUIET,
        );
    } else {
        let mine = room.ready[me];
        let label = if mine { "Annuler" } else { "Pret !" };
        if render::button(label, vec2(cx, y + 10.0), 320.0) {
            net.send(&ClientMsg::Ready { ready: !mine });
        }
        let status = match (mine, room.ready[1 - me]) {
            (true, true) => "C'est parti !",
            (true, false) => "En attente de ton adversaire...",
            (false, true) => "Ton adversaire est pret",
            (false, false) => "Le match commence quand les deux sont prets",
        };
        render::centered_text(status, y + 64.0, 22.0, render::QUIET);
    }
    hint("Changer une mecanique annule les \"pret\".    Echap : quitter le salon");
}

fn hint(text: &str) {
    draw_text(text, 20.0, screen_height() - 18.0, 20.0, render::QUIET);
}
