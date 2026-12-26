//! Écrans avant un duel en ligne. Au poteau : choisir son pseudo, créer un
//! salon ou en rejoindre un avec son code. Puis au feu de camp : choisir
//! ensemble la carte et le mode de jeu, et chacun son personnage.

use crate::i18n::tr;
use crate::mobile;
use crate::net::{Net, NetState};
use crate::picker::{remembered_character, Action, Picker, Shown};
use crate::preview::Preview;
use crate::render;
use crate::scene::paint::{Align, TEXT};
use crate::scene::shapes::{CREAM, PINK};
use crate::scene::{sign_rect, Camp, Guest, Scene};
use crate::style::{mix, rgb};
use ballistic_core::{Character, Settings, MAX_PLAYERS};
use ballistic_proto::{
    clean_name, name_char_ok, Claim, ClientMsg, OpenTurn, PlayedTurn, ServerMsg, NAME_MAX,
};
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
    /// Page rechargée : on reprend la place qu'on avait dans un salon.
    Resuming { net: Net },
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
    /// Joueurs déconnectés, dans le même ordre.
    away: Vec<bool>,
}

/// Se présente à une nouvelle place : pseudo et personnage.
pub fn introduce(net: &Net) {
    net.send(&ClientMsg::SetName {
        name: clean_name(&Net::load_name()),
    });
    net.send(&ClientMsg::SetCharacter {
        id: remembered_character().id().to_string(),
    });
}

/// Ce qu'on a manqué d'un match en cours, avec l'heure où on l'a appris.
pub struct Missed {
    pub at: f64,
    pub turns: Vec<PlayedTurn>,
    pub open: Option<OpenTurn>,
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
        /// Match déjà commencé, qu'on rejoint : ce qui s'y est passé.
        missed: Option<Missed>,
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
    /// Reçu juste avant le `Start` d'un match déjà commencé.
    missed: Option<Missed>,
}

/// Notre place est prise par une autre page (français, anglais).
pub const REPLACED: (&str, &str) = (
    "Tu joues maintenant dans un autre onglet",
    "You are now playing in another tab",
);
/// Notre connexion est coupée, elle va peut-être revenir (français, anglais).
pub const RECONNECTING: (&str, &str) = (
    "Connexion perdue, on te reconnecte...",
    "Connection lost, reconnecting you...",
);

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
            missed: None,
        }
    }

    /// Au chargement de la page : si on était dans un salon ou un match juste
    /// avant, y retourne.
    pub fn reopen() -> Option<Self> {
        let url = ballistic_proto::versioned_url(&Net::server_url()?);
        let net = Net::resume(&url)?;
        Some(Self {
            stage: Stage::Resuming { net },
            ..Self::new()
        })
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
            missed: None,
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
                        "Le serveur en ligne n'est pas encore configuré",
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
        if is_key_pressed(KeyCode::Escape) && !self.picker.close() {
            return match self.stage {
                Stage::Choose => LobbyOutcome::Back,
                _ => {
                    self.stage = Stage::Choose;
                    LobbyOutcome::Continue
                }
            };
        }
        match &mut self.stage {
            Stage::Choose => {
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
                while let Some(c) = get_char_pressed() {
                    if c.is_ascii_alphabetic() && code.len() < CODE_LEN {
                        code.push(c.to_ascii_uppercase());
                    }
                }
                if is_key_pressed(KeyCode::Backspace) {
                    code.pop();
                }
            }
            Stage::Connecting { net, first } => match net.state() {
                NetState::Connecting => {}
                NetState::Open => {
                    net.send(first);
                    let code = match first {
                        ClientMsg::Join { code, .. } => Some(code.clone()),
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
                NetState::Lost | NetState::Reconnecting => self.fail(
                    tr(
                        "Impossible de joindre le serveur",
                        "Cannot reach the server",
                    )
                    .into(),
                ),
            },
            Stage::Resuming { net } => match net.state() {
                NetState::Open => {
                    let Stage::Resuming { net } = std::mem::replace(&mut self.stage, Stage::Choose)
                    else {
                        unreachable!()
                    };
                    self.stage = Stage::Waiting {
                        net,
                        code: None,
                        room: None,
                    };
                }
                NetState::Connecting | NetState::Reconnecting => {}
                // Trop tard, la place n'est plus gardée : le menu, comme si
                // de rien n'était.
                NetState::Lost => return LobbyOutcome::Back,
            },
            Stage::Waiting {
                net, code, room, ..
            } => {
                let lost = net.state() == NetState::Lost;
                let mut received = std::mem::take(&mut self.pending);
                received.extend(net.poll());
                let mut messages = received.into_iter();
                while let Some(msg) = messages.next() {
                    match msg {
                        ServerMsg::Seat {
                            code: c, resumed, ..
                        } => {
                            *code = Some(c);
                            if !resumed {
                                introduce(net);
                            }
                        }
                        ServerMsg::Resume { turns, open } => {
                            self.missed = Some(Missed {
                                at: get_time(),
                                turns,
                                open,
                            });
                        }
                        ServerMsg::Replaced => {
                            self.fail(tr(REPLACED.0, REPLACED.1).into());
                            return LobbyOutcome::Continue;
                        }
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
                            away,
                        } => {
                            *room = Some(RoomState {
                                away,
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
                                missed: self.missed.take(),
                            };
                        }
                        ServerMsg::Error { message } => {
                            self.fail(crate::i18n::tr_fr(&message));
                            return LobbyOutcome::Continue;
                        }
                        _ => {}
                    }
                }
                if lost {
                    self.fail(
                        tr(
                            "Connexion au serveur perdue",
                            "Lost connection to the server",
                        )
                        .into(),
                    );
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

    /// La caméra doit-elle être au feu de camp ?
    pub fn at_camp(&self) -> bool {
        matches!(
            self.stage,
            Stage::Connecting { .. } | Stage::Resuming { .. } | Stage::Waiting { .. }
        )
    }

    /// Zone à garder visible quand le clavier du téléphone est ouvert.
    pub fn typing_area(&self) -> Option<Rect> {
        match self.stage {
            Stage::Choose => Some(NAME_FIELD),
            Stage::Typing { .. } => Some(sign_rect(0)),
            _ => None,
        }
    }

    /// Ce qu'on voit au camp ; `None` tant qu'on est au poteau.
    pub fn camp(&self) -> Option<Camp> {
        let (code, room) = match &self.stage {
            Stage::Waiting { code, room, .. } => (code.as_deref(), room.as_ref()),
            Stage::Connecting { .. } | Stage::Resuming { .. } => (None, None),
            _ => return None,
        };
        let cut =
            matches!(&self.stage, Stage::Waiting { net, .. } if net.state() != NetState::Open);
        let Some(room) = room else {
            // En route : la place est prête, les autres arrivent.
            return Some(Camp {
                caption: String::new(),
                title: tr("Connexion...", "Connecting...").to_string(),
                settings: Settings::default(),
                me: self.guest(),
                others: vec![None, None, None],
                bot: None,
            });
        };
        let guest = |i: usize| Guest {
            name: room
                .names
                .get(i)
                .map(|n| crate::i18n::tr_fr(n))
                .unwrap_or_else(|| format!("{} {}", tr("Joueur", "Player"), i + 1)),
            color: render::player_color(i),
            character: room.characters.get(i).copied().unwrap_or_default(),
            ready: room.ready.get(i).copied().unwrap_or(false),
            away: room.away.get(i).copied().unwrap_or(false) || (cut && i == room.you),
        };
        // Les autres joueurs dans l'ordre, puis les places libres.
        let mut others: Vec<Option<Guest>> = (0..room.ready.len())
            .filter(|&i| i != room.you)
            .map(|i| Some(guest(i)))
            .collect();
        others.resize_with(MAX_PLAYERS - 1, || None);
        let (caption, title) = match code {
            Some(code) => (
                tr("Code du salon", "Room code").to_string(),
                code.chars().map(String::from).collect::<Vec<_>>().join(" "),
            ),
            None => (String::new(), tr("Salon", "Room").to_string()),
        };
        Some(Camp {
            caption,
            title,
            settings: room.settings,
            me: guest(room.you),
            others,
            bot: None,
        })
    }

    /// Notre archer, tant que le salon ne nous a pas donné de couleur.
    fn guest(&self) -> Guest {
        let name = if self.name.is_empty() {
            tr("Joueur", "Player").to_string()
        } else {
            self.name.clone()
        };
        Guest {
            name,
            color: render::player_color(0),
            character: remembered_character(),
            ready: false,
            away: false,
        }
    }

    /// Dessine l'interface par-dessus la scène, et réagit aux choix.
    pub fn draw(&mut self, scene: &mut Scene, preview: &mut Preview) -> LobbyOutcome {
        match &mut self.stage {
            Stage::Choose => {
                let labels = [
                    tr("Créer un salon", "Create a room"),
                    tr("Rejoindre un salon", "Join a room"),
                    tr("Retour", "Back"),
                ];
                let choice = scene.signs(labels, [true; 3], [false, false, true]);
                if scene.at_post() {
                    name_field(scene, &self.name);
                    help(
                        scene,
                        self.error.as_deref(),
                        mobile::pick(
                            tr(
                                "Touche ton pseudo pour le changer",
                                "Tap your name to change it",
                            ),
                            tr(
                                "Tape ton pseudo au clavier    Échap : retour",
                                "Type your name    Esc: back",
                            ),
                        ),
                    );
                }
                match choice {
                    Some(0) => self.connect(ClientMsg::Create),
                    Some(1) => {
                        self.error = None;
                        // Vide les touches tapées avant d'arriver ici.
                        while get_char_pressed().is_some() {}
                        self.stage = Stage::Typing {
                            code: String::new(),
                        };
                    }
                    Some(_) => return LobbyOutcome::Back,
                    None => {}
                }
            }
            Stage::Typing { code } => {
                let shown: String = (0..CODE_LEN)
                    .map(|i| code.chars().nth(i).unwrap_or('_').to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                let full = code.len() == CODE_LEN;
                let labels = [
                    shown.as_str(),
                    tr("Rejoindre", "Join"),
                    tr("Retour", "Back"),
                ];
                let choice = scene.signs(labels, [false, true, true], [true, !full, true]);
                mobile::text_field(scene.paint.frame.get().to_screen(sign_rect(0)));
                let code = code.clone();
                if scene.at_post() {
                    help(
                        scene,
                        self.error.as_deref(),
                        mobile::pick(
                            tr(
                                "Touche les tirets pour écrire le code du salon",
                                "Tap the dashes to type the room code",
                            ),
                            tr(
                                "Tape le code du salon    Entrée : rejoindre    Échap : retour",
                                "Type the room code    Enter: join    Esc: back",
                            ),
                        ),
                    );
                }
                match choice {
                    Some(1) if full => {
                        // Le salon nous connaît peut-être déjà : on y reprend
                        // notre place au lieu d'y être en double.
                        let first = ClientMsg::Join {
                            token: Net::saved_token(&code),
                            claim: Claim::New,
                            name: clean_name(&self.name),
                            code,
                        };
                        self.connect(first);
                    }
                    Some(2) => self.stage = Stage::Choose,
                    _ => {}
                }
            }
            Stage::Connecting { .. }
            | Stage::Resuming { .. }
            | Stage::Waiting { room: None, .. } => {
                // Le serveur tarde : de quoi repartir.
                if scene.at_camp() {
                    let r = Rect::new(20.0, 20.0, 128.0, 48.0);
                    if scene.pill(tr("Quitter", "Leave"), r, CREAM, 21.0) {
                        self.stage = Stage::Choose;
                    }
                }
            }
            Stage::Waiting {
                net,
                room: Some(room),
                ..
            } => {
                let notice = self
                    .notice
                    .as_ref()
                    .filter(|(_, until)| get_time() < *until)
                    .map(|(n, _)| n.as_str());
                if draw_room(net, room, &mut self.picker, notice, scene, preview) {
                    self.stage = Stage::Choose;
                }
            }
        }
        LobbyOutcome::Continue
    }
}

/// L'interface du salon. Renvoie vrai si on le quitte.
///
/// Les choix partent au serveur, qui renvoie le nouvel état à tous les
/// joueurs : l'affichage suit toujours ce que le serveur a retenu.
fn draw_room(
    net: &Net,
    room: &RoomState,
    picker: &mut Picker,
    notice: Option<&str>,
    scene: &mut Scene,
    preview: &mut Preview,
) -> bool {
    let alone = room.players < 2;
    let mine = room.ready.get(room.you).copied().unwrap_or(false);
    if scene.at_camp() {
        let status = status(room, alone, mine);
        scene.say(&status, vec2(640.0, 204.0), 20.0, CREAM);
        // Notre propre coupure passe avant tout le reste.
        let cut = tr(RECONNECTING.0, RECONNECTING.1);
        let notice = if net.state() == NetState::Open {
            notice
        } else {
            Some(cut)
        };
        if let Some(notice) = notice {
            scene.say(notice, vec2(640.0, 254.0), 20.0, PINK);
        }
    }
    let shown = Shown {
        settings: &room.settings,
        me: room.characters.get(room.you).copied().unwrap_or_default(),
        color: render::player_color(room.you),
        main: (!alone).then_some(if mine {
            (tr("Prêt !", "Ready!"), true)
        } else {
            (tr("Prêt ?", "Ready?"), false)
        }),
        back: tr("Quitter", "Leave"),
        online: true,
    };
    match picker.draw(scene, preview, &shown) {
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
        Some(Action::Main) => net.send(&ClientMsg::Ready { ready: !mine }),
        Some(Action::Back) => return true,
        None => {}
    }
    false
}

/// Ce qu'on attend, en une ligne.
fn status(room: &RoomState, alone: bool, mine: bool) -> String {
    if alone {
        return tr(
            "En attente d'autres joueurs (2 à 4)",
            "Waiting for other players (2 to 4)",
        )
        .to_string();
    }
    // Le match ne part pas sans un joueur coupé, tant que sa place est gardée.
    if let Some(i) = (0..room.away.len()).find(|&i| room.away[i]) {
        let name = room.names.get(i).map(|n| crate::i18n::tr_fr(n));
        return format!(
            "{} {}",
            name.unwrap_or_default(),
            tr(
                "a perdu la connexion, on garde sa place",
                "lost connection, their spot is saved",
            )
        );
    }
    let n = room.ready.len();
    let ready = room.ready.iter().filter(|&&r| r).count();
    if ready == n {
        tr("C'est parti !", "Here we go!").to_string()
    } else if n == 2 {
        match (mine, ready == 1) {
            (true, _) => tr("En attente de ton adversaire", "Waiting for your opponent"),
            (false, true) => tr("Ton adversaire est prêt", "Your opponent is ready"),
            (false, false) => tr(
                "Le match commence quand les deux sont prêts",
                "The match starts when both are ready",
            ),
        }
        .to_string()
    } else if crate::i18n::english() {
        format!("Ready: {ready} / {n}. The match starts when everyone is ready")
    } else {
        format!("Prêts : {ready} / {n}. Le match commence quand tout le monde est prêt")
    }
}

/// Le pseudo, au-dessus de la tête de l'archer.
const NAME_FIELD: Rect = Rect::new(112.0, 304.0, 276.0, 48.0);

/// Champ du pseudo : une étiquette avec le texte tapé et un curseur qui
/// clignote. Au doigt, le toucher fait sortir le clavier.
fn name_field(scene: &Scene, name: &str) {
    let paint = &scene.paint;
    mobile::text_field(paint.frame.get().to_screen(NAME_FIELD));
    paint.slab(NAME_FIELD, 16.0, CREAM);
    let c = NAME_FIELD.center() - vec2(0.0, 1.0);
    let (shown, color) = if name.is_empty() {
        (tr("Ton pseudo", "Your name"), mix(TEXT, CREAM, 0.45))
    } else {
        (name, TEXT)
    };
    let size = paint.fit(shown, 27.0, NAME_FIELD.w - 36.0);
    paint.text(shown, c, size, color, Align::Center);
    if (get_time() * 2.0) as i64 % 2 == 0 {
        let half = paint.width(shown, size) / 2.0 + 4.0;
        let x = c.x + if name.is_empty() { -half } else { half };
        draw_line(x, c.y - 14.0, x, c.y + 14.0, 2.4, rgb(0x5b8fd0));
    }
}

/// L'aide du bas ; une erreur prend sa place.
fn help(scene: &Scene, error: Option<&str>, text: &str) {
    let at = vec2(640.0, 682.0);
    match error {
        Some(error) => scene.say(error, at, 22.0, PINK),
        None => scene.say(text, at, 19.0, CREAM),
    }
}
