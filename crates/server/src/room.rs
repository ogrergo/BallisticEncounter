//! Salons : un `Match` de 2 à 4 joueurs, piloté par une tâche tokio.

use ballistic_core::{
    Character, Config, GameMode, MapKind, Match, Mechanic, Phase, Settings, MAX_PLAYERS,
};
use ballistic_proto::{timing, ClientMsg, ServerMsg};
use rand::Rng;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{sleep_until, Instant};

/// Lettres des codes de salon : pas de voyelles (pas de mots gênants), ni de
/// lettres faciles à confondre.
const CODE_LETTERS: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";
const CODE_LEN: usize = 4;

/// Durées du serveur. Les tests les raccourcissent.
#[derive(Debug, Clone)]
pub struct Timing {
    /// Durée de la préparation d'un tour.
    pub prep: Duration,
    /// Marge après la fin du chrono pour les tirs en retard (latence).
    pub grace: Duration,
    /// Facteur appliqué au temps d'affichage d'un tour par les clients (1 en vrai).
    pub display_scale: f32,
    /// Un salon sans second joueur est fermé après ce délai.
    pub waiting_timeout: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        let cfg = Config::default();
        Self {
            prep: Duration::from_secs_f32(cfg.prep_time),
            grace: Duration::from_secs_f32(timing::GRACE),
            display_scale: 1.0,
            waiting_timeout: Duration::from_secs(600),
        }
    }
}

pub type Out = mpsc::UnboundedSender<ServerMsg>;

/// Ce que les connexions envoient à un salon.
pub enum RoomEvent {
    Join {
        out: Out,
        /// Numéro du joueur, ou message d'erreur.
        reply: oneshot::Sender<Result<usize, String>>,
    },
    Msg {
        player: usize,
        msg: ClientMsg,
    },
    Left {
        player: usize,
    },
}

/// Les salons ouverts, par code.
#[derive(Clone, Default)]
pub struct Lobby {
    rooms: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<RoomEvent>>>>,
}

impl Lobby {
    /// Crée un salon dont `out` est le premier joueur, et lui envoie le code.
    pub fn create(&self, out: Out, timing: Arc<Timing>) -> mpsc::UnboundedSender<RoomEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let code = {
            let mut rooms = self.rooms.lock().unwrap();
            let mut rng = rand::rng();
            let code = loop {
                let code: String = (0..CODE_LEN)
                    .map(|_| CODE_LETTERS[rng.random_range(0..CODE_LETTERS.len())] as char)
                    .collect();
                if !rooms.contains_key(&code) {
                    break code;
                }
            };
            rooms.insert(code.clone(), tx.clone());
            code
        };
        let _ = out.send(ServerMsg::Created { code: code.clone() });
        let room = Room::new(out, timing);
        room.send_room();
        let lobby = self.clone();
        tokio::spawn(async move {
            room.run(rx).await;
            lobby.rooms.lock().unwrap().remove(&code);
        });
        tx
    }

    pub fn get(&self, code: &str) -> Option<mpsc::UnboundedSender<RoomEvent>> {
        self.rooms.lock().unwrap().get(code).cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    /// Salon avant le match : les joueurs arrivent (2 à 4), choisissent la
    /// carte, le mode et leur personnage, puis chacun se dit prêt.
    Waiting,
    /// Les joueurs règlent leur tir.
    Preparing,
    /// Les clients affichent le tour joué. Après le dernier tour du match,
    /// tout le monde repasse au salon.
    Displaying,
}

struct Room {
    cfg: Config,
    timing: Arc<Timing>,
    /// Places du salon. Une connexion garde sa place tant qu'elle est là.
    slots: [Option<Out>; MAX_PLAYERS],
    /// Places des joueurs du match en cours, dans l'ordre des archers.
    order: Vec<usize>,
    game: Option<Match>,
    stage: Stage,
    /// Carte et mode choisis dans le salon.
    settings: Settings,
    /// Personnage choisi à chaque place.
    characters: [Character; MAX_PLAYERS],
    /// Pseudo choisi à chaque place (vide = « Joueur N »).
    names: [String; MAX_PLAYERS],
    /// Places prêtes à lancer le match (salon seulement).
    ready: [bool; MAX_PLAYERS],
    /// Prochaine échéance (fin du chrono, fin de l'affichage, attente trop longue).
    deadline: Option<Instant>,
}

impl Room {
    fn new(first: Out, timing: Arc<Timing>) -> Self {
        let deadline = Some(Instant::now() + timing.waiting_timeout);
        let mut slots: [Option<Out>; MAX_PLAYERS] = Default::default();
        slots[0] = Some(first);
        Self {
            cfg: Config::default(),
            timing,
            slots,
            order: Vec::new(),
            game: None,
            stage: Stage::Waiting,
            settings: Settings {
                map_seed: Some(new_map_seed()),
                ..Settings::default()
            },
            characters: std::array::from_fn(Character::for_slot),
            names: Default::default(),
            ready: [false; MAX_PLAYERS],
            deadline,
        }
    }

    /// Boucle du salon ; se termine quand le salon ferme.
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<RoomEvent>) {
        loop {
            let event = match self.deadline {
                Some(at) => tokio::select! {
                    ev = rx.recv() => ev,
                    _ = sleep_until(at) => {
                        self.deadline = None;
                        if !self.on_deadline() {
                            return;
                        }
                        continue;
                    }
                },
                None => rx.recv().await,
            };
            let Some(event) = event else { return };
            if !self.on_event(event) {
                return;
            }
        }
    }

    /// Places occupées, dans l'ordre.
    fn present(&self) -> Vec<usize> {
        (0..MAX_PLAYERS)
            .filter(|&s| self.slots[s].is_some())
            .collect()
    }

    fn send_slot(&self, slot: usize, msg: ServerMsg) {
        if let Some(out) = &self.slots[slot] {
            let _ = out.send(msg);
        }
    }

    /// Envoie au joueur `player` du match.
    fn send(&self, player: usize, msg: ServerMsg) {
        if let Some(&slot) = self.order.get(player) {
            self.send_slot(slot, msg);
        }
    }

    fn broadcast(&self, msg: ServerMsg) {
        for slot in 0..MAX_PLAYERS {
            self.send_slot(slot, msg.clone());
        }
    }

    /// Pseudo affiché pour la place `slot`.
    fn name(&self, slot: usize) -> String {
        if self.names[slot].is_empty() {
            format!("Joueur {}", slot + 1)
        } else {
            self.names[slot].clone()
        }
    }

    /// Envoie l'état du salon aux joueurs présents.
    fn send_room(&self) {
        let present = self.present();
        let ready: Vec<bool> = present.iter().map(|&s| self.ready[s]).collect();
        let names: Vec<String> = present.iter().map(|&s| self.name(s)).collect();
        let characters = self.character_ids(&present);
        for (you, &slot) in present.iter().enumerate() {
            self.send_slot(
                slot,
                ServerMsg::Room {
                    mode: self.settings.mode().id().to_string(),
                    mechanics: self.settings.mods.ids(),
                    players: present.len() as u8,
                    ready: ready.clone(),
                    you,
                    map: self.settings.map.id().to_string(),
                    names: names.clone(),
                    map_seed: self.settings.map_seed,
                    characters: characters.clone(),
                },
            );
        }
    }

    /// Identifiants des personnages des places `slots`.
    fn character_ids(&self, slots: &[usize]) -> Vec<String> {
        slots
            .iter()
            .map(|&s| self.characters[s].id().to_string())
            .collect()
    }

    /// Joueur du match assis à la place `slot`.
    fn player_of(&self, slot: usize) -> Option<usize> {
        self.order.iter().position(|&s| s == slot)
    }

    /// Traite un évènement ; renvoie `false` quand le salon doit fermer.
    fn on_event(&mut self, event: RoomEvent) -> bool {
        match event {
            RoomEvent::Join { out, reply } => {
                let free = (0..MAX_PLAYERS).find(|&s| self.slots[s].is_none());
                let Some(slot) = free.filter(|_| self.stage == Stage::Waiting) else {
                    let _ = reply.send(Err("Salon plein".into()));
                    return true;
                };
                self.slots[slot] = Some(out);
                self.names[slot].clear();
                self.characters[slot] = Character::for_slot(slot);
                let _ = reply.send(Ok(slot));
                // Plus d'expiration : les joueurs règlent le salon.
                self.deadline = None;
                self.ready = [false; MAX_PLAYERS];
                self.send_room();
            }
            RoomEvent::Msg { player: slot, msg } => match (self.stage, msg) {
                (Stage::Waiting, ClientMsg::SetMode { id }) => {
                    if let Some(mode) = GameMode::from_id(&id) {
                        let before = self.settings;
                        self.settings.set_mode(mode);
                        if self.settings != before {
                            // Les règles ont changé : chacun doit revalider.
                            self.ready = [false; MAX_PLAYERS];
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetMechanic { id, on }) => {
                    if let Some(m) = Mechanic::from_id(&id) {
                        let before = self.settings;
                        if self.settings.set_modifier(m, on) && self.settings != before {
                            self.ready = [false; MAX_PLAYERS];
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetCharacter { id }) => {
                    if let Some(c) = Character::from_id(&id) {
                        self.characters[slot] = c;
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetMap { id }) => {
                    if let Some(map) = MapKind::from_id(&id) {
                        let before = self.settings;
                        self.settings.set_map(map);
                        if self.settings != before {
                            self.ready = [false; MAX_PLAYERS];
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::NewMap) => {
                    self.settings.map_seed = Some(new_map_seed());
                    self.ready = [false; MAX_PLAYERS];
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetName { name }) => {
                    self.names[slot] = ballistic_proto::clean_name(&name);
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::Ready { ready }) if self.present().len() >= 2 => {
                    self.ready[slot] = ready;
                    self.send_room();
                    if self.present().iter().all(|&s| self.ready[s]) {
                        self.start_match();
                    }
                }
                (Stage::Preparing, ClientMsg::Shot { shot, round, turn }) => {
                    // Un client en retard peut viser un tour déjà joué : son
                    // tir ne doit pas partir au tour suivant.
                    let game = self.game.as_ref().expect("match en cours");
                    let stale = round.is_some_and(|r| r != game.round)
                        || turn.is_some_and(|t| t != game.turn);
                    if let Some(player) = self.player_of(slot).filter(|_| !stale) {
                        self.on_shot(player, shot);
                    }
                }
                // Accepté à tout moment du match (menu pause), même en plein
                // tour : tout le monde revient au salon, réglages gardés.
                (Stage::Preparing | Stage::Displaying, ClientMsg::BackToRoom) => {
                    self.back_to_room()
                }
                // Tir hors délai, réglage en plein match… : ignoré.
                _ => {}
            },
            RoomEvent::Left { player: slot } => {
                self.slots[slot] = None;
                if self.stage == Stage::Waiting {
                    // Avant le match, le salon reste ouvert aux autres.
                    let present = self.present();
                    if present.is_empty() {
                        return false;
                    }
                    self.ready = [false; MAX_PLAYERS];
                    if present.len() < 2 {
                        self.deadline = Some(Instant::now() + self.timing.waiting_timeout);
                    }
                    self.send_room();
                } else {
                    // Pendant ou après le match : les autres reviennent au
                    // salon, qui reste ouvert (en plein match, on les prévient).
                    if self.present().is_empty() {
                        return false;
                    }
                    if !self.match_over() {
                        self.broadcast(ServerMsg::OpponentLeft);
                    }
                    self.back_to_room();
                }
            }
        }
        true
    }

    fn on_deadline(&mut self) -> bool {
        match self.stage {
            // Personne n'est venu : on ferme.
            Stage::Waiting => {
                self.broadcast(ServerMsg::Error {
                    message: "Personne n'a rejoint le salon".into(),
                });
                return false;
            }
            Stage::Preparing => self.resolve(),
            Stage::Displaying => self.after_display(),
        }
        true
    }

    /// Retour au salon (match fini, menu pause ou départ d'un joueur) avec
    /// les mêmes réglages, à modifier avant de se redire prêt. D'autres
    /// joueurs peuvent rejoindre.
    fn back_to_room(&mut self) {
        self.stage = Stage::Waiting;
        self.game = None;
        self.order.clear();
        self.ready = [false; MAX_PLAYERS];
        self.deadline =
            (self.present().len() < 2).then(|| Instant::now() + self.timing.waiting_timeout);
        self.send_room();
    }

    fn match_over(&self) -> bool {
        matches!(
            self.game.as_ref().map(|g| g.phase),
            Some(Phase::MatchOver { .. })
        )
    }

    fn start_match(&mut self) {
        let seed: u64 = rand::rng().random();
        self.order = self.present();
        let n = self.order.len();
        self.cfg = self.settings.config_for(n);
        self.game = Some(Match::new(seed, &self.cfg));
        let names: Vec<String> = self.order.iter().map(|&s| self.name(s)).collect();
        let characters = self.character_ids(&self.order);
        for you in 0..n {
            self.send(
                you,
                ServerMsg::Start {
                    seed,
                    you,
                    mode: self.settings.mode().id().to_string(),
                    mechanics: self.settings.mods.ids(),
                    players: n,
                    map: self.settings.map.id().to_string(),
                    names: names.clone(),
                    map_seed: self.settings.map_seed,
                    characters: characters.clone(),
                },
            );
        }
        self.start_turn();
    }

    fn start_turn(&mut self) {
        let game = self.game.as_ref().expect("match en cours");
        self.stage = Stage::Preparing;
        self.deadline = Some(Instant::now() + self.timing.prep + self.timing.grace);
        self.broadcast(ServerMsg::Prepare {
            round: game.round,
            turn: game.turn,
            ms: self.timing.prep.as_millis() as u32,
        });
    }

    fn on_shot(&mut self, player: usize, shot: ballistic_proto::Shot) {
        let game = self.game.as_mut().expect("match en cours");
        if player >= game.players() || !shot.angle.is_finite() || !shot.power.is_finite() {
            return;
        }
        let first = game.shots[player].is_none();
        let clamped = ballistic_core::Shot {
            angle: shot.angle,
            power: shot.power.clamp(0.0, 1.0),
        };
        game.submit(player, clamped);
        if first && game.shots[player].is_some() {
            for other in (0..self.order.len()).filter(|&p| p != player) {
                self.send(other, ServerMsg::OpponentReady { player });
            }
        }
        let game = self.game.as_ref().expect("match en cours");
        let all_in = game
            .world
            .archers
            .iter()
            .zip(&game.shots)
            .all(|(a, s)| !a.is_alive() || s.is_some());
        if all_in {
            self.resolve();
        }
    }

    /// Joue le tour, envoie les tirs et les PV, puis laisse les clients l'afficher.
    fn resolve(&mut self) {
        let game = self.game.as_mut().expect("match en cours");
        let shots = game.shots.clone();
        let tick_before = game.world.tick;
        let Some(result) = game.resolve_turn(&self.cfg) else {
            return;
        };
        let ticks = game.world.tick.saturating_sub(tick_before);
        let round_over = game.phase != Phase::Preparing;
        self.broadcast(ServerMsg::Turn {
            shots: shots.iter().map(|s| s.map(Into::into)).collect(),
            hp: result.hp,
        });
        let balloons = self.cfg.balloons > 0;
        let wait = timing::turn_display(ticks as u32, self.cfg.dt, round_over, balloons)
            * self.timing.display_scale;
        self.stage = Stage::Displaying;
        self.deadline = Some(Instant::now() + Duration::from_secs_f32(wait));
    }

    fn after_display(&mut self) {
        let game = self.game.as_mut().expect("match en cours");
        match game.phase {
            Phase::Preparing => self.start_turn(),
            Phase::RoundOver { .. } => {
                game.next_round(&self.cfg);
                self.start_turn();
            }
            // Match fini : tout le monde repasse au salon. Chaque client
            // garde l'écran de fin jusqu'à un clic.
            Phase::MatchOver { .. } => self.back_to_room(),
        }
    }
}

/// Graine d'une nouvelle carte de salon. Gardée sous 2^32 pour rester un
/// entier exact en JSON, même lu par du JavaScript.
fn new_map_seed() -> u64 {
    u64::from(rand::rng().random::<u32>())
}
