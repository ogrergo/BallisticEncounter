//! Écrans avant un duel en ligne : créer un salon ou en rejoindre un avec son
//! code, puis choisir ensemble la carte et les mécaniques du match.

use crate::backdrop::map_picker;
use crate::dev;
use crate::net::{Net, NetState};
use crate::render;
use ballistic_core::{Level, MapKind, Mechanic, Rules, MAX_PLAYERS};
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
        /// Code du salon (reçu à la création, ou tapé pour rejoindre).
        code: Option<String>,
        /// Dernier état reçu du serveur.
        room: Option<RoomState>,
    },
}

/// Réglages d'un salon, depuis les identifiants reçus du serveur (une carte
/// inconnue donne la carte par défaut).
pub fn rules_of(mechanics: &[String], map: &str) -> Rules {
    Rules::from_ids(mechanics).with_map(MapKind::from_id(map).unwrap_or_default())
}

/// État du salon, tel que le serveur l'envoie.
struct RoomState {
    rules: Rules,
    players: u8,
    /// Qui est prêt, dans l'ordre des joueurs présents.
    ready: Vec<bool>,
    /// Notre place dans `ready`.
    you: usize,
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
        players: usize,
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
                    let code = match first {
                        ClientMsg::Join { code } => Some(code.clone()),
                        _ => None,
                    };
                    let Stage::Connecting { net, .. } =
                        std::mem::replace(&mut self.stage, Stage::Choose)
                    else {
                        unreachable!()
                    };
                    self.stage = Stage::Waiting {
                        net,
                        code,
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
                            you,
                            map,
                        } => {
                            *room = Some(RoomState {
                                rules: rules_of(&mechanics, &map),
                                players,
                                ready,
                                you,
                            });
                        }
                        ServerMsg::Start {
                            seed,
                            you,
                            mechanics,
                            players,
                            map,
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
                                players,
                                rules: rules_of(&mechanics, &map),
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

    /// Carte et nombre de joueurs du salon, pour le décor (dans un salon seulement).
    pub fn shown_map(&self) -> Option<(MapKind, usize)> {
        match &self.stage {
            Stage::Waiting {
                room: Some(room), ..
            } => Some((room.rules.map, room.players as usize)),
            _ => None,
        }
    }

    /// Dessine l'écran (par-dessus le décor : celui du menu, puis la carte
    /// du salon).
    pub fn draw(&mut self) -> LobbyOutcome {
        let c = vec2(screen_width() / 2.0, screen_height() * 0.42);
        // Dans le salon, le titre laisse la place à la carte et aux cases.
        let in_room = matches!(self.stage, Stage::Waiting { room: Some(_), .. });
        if !in_room {
            render::centered_text("Duel en ligne", screen_height() * 0.22, 56.0, render::INK);
        }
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
                room: Some(room),
            } => draw_room(net, code.as_deref(), room),
            Stage::Waiting { room: None, .. } => {
                render::centered_text("Connexion au salon...", c.y, 28.0, render::QUIET);
            }
        }
        LobbyOutcome::Continue
    }
}

/// Le salon : code à partager, carte, mécaniques à cocher, bouton « prêt ».
///
/// Les clics partent au serveur, qui renvoie le nouvel état à tous les
/// joueurs : l'affichage suit toujours ce que le serveur a retenu.
fn draw_room(net: &Net, code: Option<&str>, room: &RoomState) {
    let cx = screen_width() / 2.0;
    let h = screen_height();
    let alone = room.players < 2;
    let top = h * 0.07;
    let who = format!("{} / {} joueurs", room.players, MAX_PLAYERS);
    match code {
        Some(code) => {
            let spaced: String = code.chars().flat_map(|ch| [ch, ' ']).collect();
            render::centered_text(
                &format!("Code du salon : {}    ({who})", spaced.trim_end()),
                top,
                34.0,
                render::ACCENT,
            );
        }
        None => render::centered_text(&format!("Dans le salon ({who})"), top, 28.0, render::QUIET),
    }

    let map = room.rules.map;
    let choices = map.cycle(1, dev::enabled()) != map;
    if let Some(step) = map_picker(map, top + 46.0, choices) {
        net.send(&ClientMsg::SetMap {
            id: map.cycle(step, dev::enabled()).id().to_string(),
        });
    }

    let title = if dev::enabled() {
        "Mecaniques du match (tout le monde peut changer) - mode developpeur, * = en essai :"
    } else {
        "Mecaniques du match (tout le monde peut changer) :"
    };
    render::centered_text(title, top + 110.0, 22.0, render::QUIET);
    let (clicked, y) = mechanic_toggles(&room.rules, top + 154.0);
    if let Some(m) = clicked {
        net.send(&ClientMsg::SetMechanic {
            id: m.id().to_string(),
            on: !room.rules.is_on(m),
        });
    }

    if alone {
        render::centered_text(
            "En attente d'autres joueurs (2 a 4)...",
            y + 10.0,
            24.0,
            render::QUIET,
        );
    } else {
        let mine = room.ready.get(room.you).copied().unwrap_or(false);
        let label = if mine { "Annuler" } else { "Pret !" };
        if render::button(label, vec2(cx, y + 10.0), 320.0) {
            net.send(&ClientMsg::Ready { ready: !mine });
        }
        let n = room.ready.len();
        let others_ready = room
            .ready
            .iter()
            .enumerate()
            .filter(|&(i, &r)| r && i != room.you)
            .count();
        let status = if mine && others_ready + 1 == n {
            "C'est parti !".to_string()
        } else if n == 2 {
            match (mine, others_ready == 1) {
                (true, _) => "En attente de ton adversaire...".to_string(),
                (false, true) => "Ton adversaire est pret".to_string(),
                (false, false) => "Le match commence quand les deux sont prets".to_string(),
            }
        } else {
            format!(
                "Prets : {} / {}. Le match commence quand tout le monde est pret",
                others_ready + usize::from(mine),
                n
            )
        };
        render::centered_text(&status, y + 56.0, 22.0, render::QUIET);
    }
    hint("Changer la carte ou une mecanique annule les \"pret\".    Echap : quitter le salon");
}

/// Les cases des mécaniques, en colonnes autant que la largeur le permet, à
/// partir de `first` (centre de la première ligne). Renvoie la mécanique
/// cliquée et le bas des cases.
///
/// Sans le mode développeur, seules les mécaniques validées sont proposées,
/// plus celles déjà cochées par quelqu'un qui l'a (voir [`Mechanic::shown`]).
pub fn mechanic_toggles(rules: &Rules, first: f32) -> (Option<Mechanic>, f32) {
    let dev = dev::enabled();
    let shown: Vec<Mechanic> = Mechanic::ALL
        .into_iter()
        .filter(|m| m.shown(dev, rules))
        .collect();
    let cx = screen_width() / 2.0;
    let cols = if screen_width() >= 1260.0 {
        3
    } else if screen_width() >= 840.0 {
        2
    } else {
        1
    }
    .min(shown.len().max(1));
    let width = ((screen_width() - 40.0) / cols as f32 - 12.0).min(400.0);
    let rows = shown.len().div_ceil(cols);
    let mut clicked = None;
    for (i, &m) in shown.iter().enumerate() {
        let (col, row) = (i / rows, i % rows);
        let x = cx + (col as f32 - (cols as f32 - 1.0) / 2.0) * (width + 12.0);
        // En mode développeur, les mécaniques en essai sont marquées d'une étoile.
        let name = match m.level() {
            Level::Dev if dev => format!("{} *", m.name()),
            _ => m.name().to_string(),
        };
        let on = rules.is_on(m);
        let at = vec2(x, first + row as f32 * 64.0);
        if render::toggle(&name, m.description(), on, at, width) {
            clicked = Some(m);
        }
    }
    (clicked, first + rows as f32 * 64.0 + 4.0)
}

fn hint(text: &str) {
    render::text(text, 20.0, screen_height() - 18.0, 21.0, render::QUIET);
}
