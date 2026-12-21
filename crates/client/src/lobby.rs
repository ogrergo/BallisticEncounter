//! Écrans avant un duel en ligne : choisir son pseudo, créer un salon ou en
//! rejoindre un avec son code, puis choisir ensemble la carte et le mode de
//! jeu, et chacun son personnage.

use crate::i18n::tr;
use crate::mobile;
use crate::net::{Net, NetState};
use crate::picker::{remembered_character, Action, Picker};
use crate::render;
use ballistic_core::{Character, Settings, MAX_PLAYERS};
use ballistic_proto::{clean_name, name_char_ok, ClientMsg, ServerMsg, NAME_MAX};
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

/// Personnages, depuis les identifiants reçus du serveur (un inconnu donne
/// le personnage par défaut).
pub fn characters_of(ids: &[String]) -> Vec<Character> {
    ids.iter()
        .map(|id| Character::from_id(id).unwrap_or_default())
        .collect()
}

/// État du salon, tel que le serveur l'envoie.
struct RoomState {
    settings: Settings,
    /// Personnages, dans l'ordre des joueurs présents.
    characters: Vec<Character>,
    players: u8,
    /// Qui est prêt, dans l'ordre des joueurs présents.
    ready: Vec<bool>,
    /// Notre place dans `ready`.
    you: usize,
    /// Pseudos, dans le même ordre.
    names: Vec<String>,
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
        settings: Settings,
        /// Pseudos des archers, de gauche à droite.
        names: Vec<String>,
        /// Personnages des archers, de gauche à droite.
        characters: Vec<Character>,
        rest: Vec<ServerMsg>,
        /// Code du salon, pour y revenir après le match.
        code: Option<String>,
    },
}

pub struct Lobby {
    stage: Stage,
    error: Option<String>,
    /// Pseudo en cours de saisie (mémorisé d'une visite à l'autre).
    name: String,
    /// Messages déjà reçus du salon, à traiter avant les suivants.
    pending: Vec<ServerMsg>,
    /// Sélecteurs du salon (onglet ouvert, case en surbrillance).
    picker: Picker,
    /// Message affiché quelques secondes dans le salon (pourquoi on y est
    /// revenu), avec l'heure de fin.
    notice: Option<(String, f64)>,
}

/// Durée d'affichage d'un message dans le salon (s).
const NOTICE_TIME: f64 = 6.0;

impl Lobby {
    pub fn new() -> Self {
        Self {
            stage: Stage::Choose,
            error: None,
            name: clean_name(&Net::load_name()),
            pending: Vec::new(),
            picker: Picker::new(),
            notice: None,
        }
    }

    /// Retour dans le salon `code` pendant ou après un match, sur la même
    /// connexion. `pending` : messages déjà reçus (le premier est l'état du
    /// salon) ; `notice` : pourquoi on revient (un joueur est parti…).
    pub fn resume(
        net: Net,
        code: Option<String>,
        pending: Vec<ServerMsg>,
        notice: Option<String>,
    ) -> Self {
        Self {
            stage: Stage::Waiting {
                net,
                code,
                room: None,
            },
            error: None,
            name: clean_name(&Net::load_name()),
            pending,
            picker: Picker::new(),
            notice: notice.map(|n| (n, get_time() + NOTICE_TIME)),
        }
    }

    fn connect(&mut self, first: ClientMsg) {
        self.name = clean_name(&self.name);
        Net::save_name(&self.name);
        match Net::server_url() {
            Some(url) => {
                self.error = None;
                self.stage = Stage::Connecting {
                    net: Net::connect(&ballistic_proto::versioned_url(&url)),
                    first,
                };
            }
            None => {
                self.error = Some(
                    tr(
                        "Le serveur en ligne n'est pas encore configure",
                        "The online server is not set up yet",
                    )
                    .into(),
                );
                self.stage = Stage::Choose;
            }
        }
    }

    fn fail(&mut self, message: String) {
        self.error = Some(message);
        self.stage = Stage::Choose;
    }

    pub fn update(&mut self) -> LobbyOutcome {
        let back = matches!(self.stage, Stage::Typing { .. } | Stage::Waiting { .. })
            && mobile::back_pressed();
        if is_key_pressed(KeyCode::Escape) || back {
            return match self.stage {
                Stage::Choose => LobbyOutcome::Back,
                _ => {
                    self.stage = Stage::Choose;
                    LobbyOutcome::Continue
                }
            };
        }
        let center = self.layout_center();
        match &mut self.stage {
            Stage::Choose => {
                // Au doigt, toucher le champ fait sortir le clavier.
                mobile::text_field(name_rect(center));
                while let Some(c) = get_char_pressed() {
                    if name_char_ok(c) && self.name.chars().count() < NAME_MAX {
                        self.name.push(c);
                    }
                }
                if is_key_pressed(KeyCode::Backspace) {
                    self.name.pop();
                }
            }
            Stage::Typing { code } => {
                mobile::text_field(code_rect(center));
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
                    net.send(&ClientMsg::SetName {
                        name: self.name.clone(),
                    });
                    net.send(&ClientMsg::SetCharacter {
                        id: remembered_character().id().to_string(),
                    });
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
                NetState::Lost => self.fail(
                    tr(
                        "Impossible de joindre le serveur",
                        "Cannot reach the server",
                    )
                    .into(),
                ),
            },
            Stage::Waiting {
                net, code, room, ..
            } => {
                if net.state() == NetState::Lost {
                    self.fail(
                        tr(
                            "Connexion au serveur perdue",
                            "Lost connection to the server",
                        )
                        .into(),
                    );
                    return LobbyOutcome::Continue;
                }
                let mut received = std::mem::take(&mut self.pending);
                received.extend(net.poll());
                let mut messages = received.into_iter();
                while let Some(msg) = messages.next() {
                    match msg {
                        ServerMsg::Created { code: c } => *code = Some(c),
                        ServerMsg::Room {
                            mechanics,
                            mode: _,
                            players,
                            ready,
                            you,
                            map,
                            names,
                            map_seed,
                            characters,
                        } => {
                            *room = Some(RoomState {
                                settings: Settings::from_ids(&map, &mechanics, map_seed),
                                characters: characters_of(&characters),
                                players,
                                ready,
                                you,
                                names,
                            });
                        }
                        ServerMsg::Start {
                            seed,
                            you,
                            mechanics,
                            mode: _,
                            players,
                            map,
                            names,
                            map_seed,
                            characters,
                        } => {
                            let Stage::Waiting { net, code, .. } =
                                std::mem::replace(&mut self.stage, Stage::Choose)
                            else {
                                unreachable!()
                            };
                            return LobbyOutcome::Start {
                                code,
                                net,
                                seed,
                                you,
                                players,
                                settings: Settings::from_ids(&map, &mechanics, map_seed),
                                names,
                                characters: characters_of(&characters),
                                rest: messages.collect(),
                            };
                        }
                        ServerMsg::Error { message } => {
                            self.fail(crate::i18n::tr_fr(&message));
                            return LobbyOutcome::Continue;
                        }
                        _ => {}
                    }
                }
            }
        }
        LobbyOutcome::Continue
    }

    /// Réglages, nombre de joueurs et personnages du salon, pour le décor
    /// (dans un salon seulement) : la carte choisie, avec ses obstacles.
    pub fn shown_map(&self) -> Option<(Settings, usize, Vec<Character>)> {
        match &self.stage {
            Stage::Waiting {
                room: Some(room), ..
            } => Some((
                room.settings,
                room.players as usize,
                room.characters.clone(),
            )),
            _ => None,
        }
    }

    /// Dessine l'écran (par-dessus le décor : celui du menu, puis la carte
    /// du salon).
    /// Centre de la colonne de boutons. Quand le clavier virtuel cache le
    /// bas de l'écran, tout remonte au-dessus de lui.
    fn layout_center(&self) -> Vec2 {
        let visible = mobile::visible_height();
        let y = if keyboard_up() {
            visible * 0.55
        } else {
            screen_height() * 0.42
        };
        vec2(screen_width() / 2.0, y)
    }

    pub fn draw(&mut self) -> LobbyOutcome {
        let c = self.layout_center();
        // Dans le salon, le titre laisse la place à la carte et aux cases ;
        // le clavier virtuel ne lui laisse pas de place non plus.
        let in_room = matches!(self.stage, Stage::Waiting { room: Some(_), .. });
        if !in_room && !keyboard_up() {
            render::centered_text(
                tr("Duel en ligne", "Online duel"),
                screen_height() * 0.22,
                56.0,
                render::INK,
            );
        }
        if let Some(error) = &self.error {
            let y = if keyboard_up() {
                36.0
            } else {
                screen_height() * 0.3
            };
            render::centered_text(error, y, 24.0, render::ACCENT);
        }
        match &self.stage {
            Stage::Choose => {
                name_field(&self.name, c + vec2(0.0, -10.0));
                if render::button(
                    tr("Creer un salon", "Create a room"),
                    c + vec2(0.0, 76.0),
                    320.0,
                ) {
                    self.connect(ClientMsg::Create);
                } else if render::button(
                    tr("Rejoindre un salon", "Join a room"),
                    c + vec2(0.0, 152.0),
                    320.0,
                ) {
                    self.error = None;
                    // Vide les touches tapées avant d'arriver ici.
                    while get_char_pressed().is_some() {}
                    self.stage = Stage::Typing {
                        code: String::new(),
                    };
                } else if render::button(tr("Retour", "Back"), c + vec2(0.0, 228.0), 320.0) {
                    return LobbyOutcome::Back;
                }
                hint(mobile::pick(
                    tr(
                        "Touche le champ pour changer de pseudo",
                        "Tap the field to change your name",
                    ),
                    tr(
                        "Tape ton pseudo au clavier    Echap : retour",
                        "Type your name    Esc: back",
                    ),
                ));
            }
            Stage::Typing { code } => {
                render::centered_text(
                    tr("Tape le code du salon :", "Type the room code:"),
                    c.y - 40.0,
                    28.0,
                    render::QUIET,
                );
                let shown: String = (0..CODE_LEN)
                    .map(|i| code.chars().nth(i).unwrap_or('_'))
                    .flat_map(|ch| [ch, ' '])
                    .collect();
                render::centered_text(shown.trim_end(), c.y + 30.0, 72.0, render::INK);
                if code.len() == CODE_LEN {
                    let code = code.clone();
                    if render::button(tr("Rejoindre", "Join"), c + vec2(0.0, 120.0), 320.0) {
                        self.connect(ClientMsg::Join { code });
                    }
                }
                hint(mobile::pick(
                    tr(
                        "Touche le code pour ouvrir le clavier",
                        "Tap the code to open the keyboard",
                    ),
                    tr(
                        "Entree : rejoindre    Echap : retour",
                        "Enter: join    Esc: back",
                    ),
                ));
                mobile::draw_back(tr("Retour", "Back"));
            }
            Stage::Connecting { .. } => {
                render::centered_text(
                    tr("Connexion au serveur...", "Connecting to the server..."),
                    c.y,
                    28.0,
                    render::QUIET,
                );
            }
            Stage::Waiting {
                net,
                code,
                room: Some(room),
            } => {
                let notice = self
                    .notice
                    .as_ref()
                    .filter(|(_, until)| get_time() < *until)
                    .map(|(n, _)| n.as_str());
                draw_room(net, code.as_deref(), room, &mut self.picker, notice);
            }
            Stage::Waiting { room: None, .. } => {
                render::centered_text(
                    tr("Connexion au salon...", "Joining the room..."),
                    c.y,
                    28.0,
                    render::QUIET,
                );
            }
        }
        LobbyOutcome::Continue
    }
}

/// Le salon : code à partager, joueurs, les sélecteurs (carte, mode,
/// personnage) et le bouton « prêt ».
///
/// Les choix partent au serveur, qui renvoie le nouvel état à tous les
/// joueurs : l'affichage suit toujours ce que le serveur a retenu.
fn draw_room(
    net: &Net,
    code: Option<&str>,
    room: &RoomState,
    picker: &mut Picker,
    notice: Option<&str>,
) {
    let h = screen_height();
    let alone = room.players < 2;
    let top = h * 0.07;
    let who = format!(
        "{} / {} {}",
        room.players,
        MAX_PLAYERS,
        tr("joueurs", "players")
    );
    match code {
        Some(code) => {
            let spaced: String = code.chars().flat_map(|ch| [ch, ' ']).collect();
            render::centered_text(
                &format!(
                    "{} {}    ({who})",
                    tr("Code du salon :", "Room code:"),
                    spaced.trim_end()
                ),
                top,
                34.0,
                render::ACCENT,
            );
        }
        None => render::centered_text(
            &format!("{} ({who})", tr("Dans le salon", "In the room")),
            top,
            28.0,
            render::QUIET,
        ),
    }
    draw_players(room, top + 36.0);

    let mine = room.ready.get(room.you).copied().unwrap_or(false);
    let buttons: &[&str] = match (alone, mine) {
        (true, _) => &[],
        (false, true) => &[tr("Annuler", "Cancel")],
        (false, false) => &[tr("Pret !", "Ready!")],
    };
    let me = room.characters.get(room.you).copied().unwrap_or_default();
    let (action, bottom) = picker.draw(
        &room.settings,
        me,
        render::player_color(room.you),
        top + 62.0,
        buttons,
    );
    match action {
        Some(Action::Map(map)) => net.send(&ClientMsg::SetMap {
            id: map.id().to_string(),
        }),
        Some(Action::NewMap) => net.send(&ClientMsg::NewMap),
        Some(Action::Mode(mode)) => net.send(&ClientMsg::SetMode {
            id: mode.id().to_string(),
        }),
        Some(Action::Modifier(m, on)) => net.send(&ClientMsg::SetMechanic {
            id: m.id().to_string(),
            on,
        }),
        Some(Action::Character(c)) => net.send(&ClientMsg::SetCharacter {
            id: c.id().to_string(),
        }),
        Some(Action::Button(_)) => net.send(&ClientMsg::Ready { ready: !mine }),
        None => {}
    }

    let mut y = bottom + 30.0;
    if let Some(notice) = notice {
        render::centered_text(notice, y, 24.0, render::ACCENT);
        y += 30.0;
    }
    if alone {
        render::centered_text(
            tr(
                "En attente d'autres joueurs (2 a 4)...",
                "Waiting for other players (2 to 4)...",
            ),
            y,
            24.0,
            render::QUIET,
        );
    } else {
        let n = room.ready.len();
        let others_ready = room
            .ready
            .iter()
            .enumerate()
            .filter(|&(i, &r)| r && i != room.you)
            .count();
        let status = if mine && others_ready + 1 == n {
            tr("C'est parti !", "Here we go!").to_string()
        } else if n == 2 {
            match (mine, others_ready == 1) {
                (true, _) => tr(
                    "En attente de ton adversaire...",
                    "Waiting for your opponent...",
                )
                .to_string(),
                (false, true) => {
                    tr("Ton adversaire est pret", "Your opponent is ready").to_string()
                }
                (false, false) => tr(
                    "Le match commence quand les deux sont prets",
                    "The match starts when both are ready",
                )
                .to_string(),
            }
        } else {
            let ready = others_ready + usize::from(mine);
            if crate::i18n::english() {
                format!("Ready: {ready} / {n}. The match starts when everyone is ready")
            } else {
                format!("Prets : {ready} / {n}. Le match commence quand tout le monde est pret")
            }
        };
        render::centered_text(&status, y, 22.0, render::QUIET);
    }
    hint(mobile::pick(
        tr("Changer carte ou mode annule les \"pret\"", "Changing map or mode cancels \"ready\""),
        tr("Fleches : se deplacer    Entree : choisir    Changer carte ou mode annule les \"pret\"    Echap : quitter", "Arrow keys: move    Enter: select    Changing map or mode cancels \"ready\"    Esc: leave"),
    ));
    mobile::draw_back(tr("Quitter", "Leave"));
}

/// Le clavier virtuel cache-t-il une partie de l'écran ?
fn keyboard_up() -> bool {
    mobile::visible_height() < screen_height() * 0.9
}

/// Cadre du champ du pseudo, pour le centre de la colonne `c`.
fn name_rect(c: Vec2) -> Rect {
    let (w, h) = (320.0, 52.0);
    Rect::new(c.x - w / 2.0, c.y - 10.0 - h / 2.0, w, h)
}

/// Zone du code du salon tapé, pour le centre de la colonne `c`.
fn code_rect(c: Vec2) -> Rect {
    Rect::new(c.x - 200.0, c.y - 30.0, 400.0, 80.0)
}

/// Champ du pseudo : cadre avec le texte tapé et un curseur qui clignote.
fn name_field(name: &str, center: Vec2) {
    let (w, h) = (320.0, 52.0);
    render::centered_text(
        tr("Ton pseudo :", "Your name:"),
        center.y - h / 2.0 - 12.0,
        22.0,
        render::QUIET,
    );
    let rect = Rect::new(center.x - w / 2.0, center.y - h / 2.0, w, h);
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, WHITE);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, render::ACCENT);
    let size = 30.0;
    let shown = if name.is_empty() {
        tr("Joueur", "Player")
    } else {
        name
    };
    let color = if name.is_empty() {
        render::QUIET
    } else {
        render::INK
    };
    let m = render::measure(shown, size);
    let baseline = center.y + render::measure("Jg", size).offset_y / 2.0 - 4.0;
    let x = center.x - m.width / 2.0;
    render::text(shown, x, baseline, size, color);
    if (get_time() * 2.0) as i64 % 2 == 0 {
        let cx = if name.is_empty() {
            x
        } else {
            x + m.width + 3.0
        };
        draw_line(cx, center.y - 16.0, cx, center.y + 16.0, 2.0, render::INK);
    }
}

/// Les joueurs du salon, côte à côte, chacun dans sa couleur de jeu :
/// « (toi) » pour le nôtre, « (pret) » quand c'est le cas.
fn draw_players(room: &RoomState, y: f32) {
    let size = 24.0;
    let gap = 40.0;
    let entries: Vec<(String, Color)> = (0..room.ready.len())
        .map(|i| {
            let name = room
                .names
                .get(i)
                .map(|n| crate::i18n::tr_fr(n))
                .unwrap_or_else(|| format!("{} {}", tr("Joueur", "Player"), i + 1));
            let ready = room.ready.get(i).copied().unwrap_or(false);
            let you = if i == room.you {
                tr(" (toi)", " (you)")
            } else {
                ""
            };
            let label = if ready {
                format!("{name}{you} {}", tr("(pret)", "(ready)"))
            } else {
                format!("{name}{you}")
            };
            (label, render::player_color(i))
        })
        .collect();
    let widths: Vec<f32> = entries
        .iter()
        .map(|(s, _)| render::measure(s, size).width)
        .collect();
    let total = widths.iter().sum::<f32>() + gap * (entries.len().saturating_sub(1)) as f32;
    let mut x = (screen_width() - total) / 2.0;
    for ((label, color), w) in entries.iter().zip(&widths) {
        render::text(label, x, y, size, *color);
        x += w + gap;
    }
}

fn hint(text: &str) {
    render::text(text, 20.0, screen_height() - 18.0, 21.0, render::QUIET);
}
