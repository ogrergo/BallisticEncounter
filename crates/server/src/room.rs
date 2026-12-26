//! Salons : un `Match` de 2 à 4 joueurs, piloté par une tâche tokio.

use ballistic_core::{
    Character, Config, GameMode, MapKind, Match, Mechanic, Phase, Settings, MAX_PLAYERS,
};
use ballistic_proto::{timing, Claim, ClientMsg, Link, OpenTurn, PlayedTurn, ServerMsg};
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
    /// Intervalle entre deux signes de vie envoyés aux clients.
    pub heartbeat: Duration,
    /// Sans rien recevoir d'un client pendant ce temps, il est déconnecté.
    pub silence: Duration,
    /// En plein tour, on attend un joueur coupé ce temps-là ; ensuite le tour
    /// part sans lui dès que les autres ont tiré.
    pub away_skip: Duration,
    /// Combien de temps la place d'un joueur coupé est gardée : pendant un
    /// match, au salon quand d'autres attendent, et quand plus personne n'est
    /// connecté (le créateur parti envoyer le code depuis son téléphone).
    pub hold_match: Duration,
    pub hold_room: Duration,
    pub hold_empty: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        let cfg = Config::default();
        Self {
            prep: Duration::from_secs_f32(cfg.prep_time),
            grace: Duration::from_secs_f32(timing::GRACE),
            display_scale: 1.0,
            waiting_timeout: Duration::from_secs(600),
            heartbeat: Duration::from_secs(2),
            silence: Duration::from_secs(8),
            away_skip: Duration::from_secs(6),
            hold_match: Duration::from_secs(120),
            hold_room: Duration::from_secs(45),
            hold_empty: Duration::from_secs(300),
        }
    }
}

pub type Out = mpsc::UnboundedSender<ServerMsg>;

/// Ce que les connexions envoient à un salon. `conn` : la connexion qui parle ;
/// si la place a été reprise par une autre, ses messages ne comptent plus.
pub enum RoomEvent {
    Join {
        out: Out,
        token: Option<String>,
        claim: Claim,
        name: String,
        /// Place et numéro de connexion, ou message d'erreur.
        reply: oneshot::Sender<Result<(usize, u64), String>>,
    },
    Msg {
        slot: usize,
        conn: u64,
        msg: ClientMsg,
    },
    /// Connexion perdue : la place est gardée un moment.
    Lost { slot: usize, conn: u64 },
}

/// La place d'une connexion dans un salon.
pub struct Entry {
    pub room: mpsc::UnboundedSender<RoomEvent>,
    pub slot: usize,
    pub conn: u64,
}

impl Entry {
    pub fn send(&self, msg: ClientMsg) {
        let (slot, conn) = (self.slot, self.conn);
        let _ = self.room.send(RoomEvent::Msg { slot, conn, msg });
    }

    pub fn lost(&self) {
        let (slot, conn) = (self.slot, self.conn);
        let _ = self.room.send(RoomEvent::Lost { slot, conn });
    }
}

/// Les salons ouverts, par code.
#[derive(Clone, Default)]
pub struct Lobby {
    rooms: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<RoomEvent>>>>,
}

impl Lobby {
    /// Crée un salon dont `out` est le premier joueur, et lui envoie le code.
    pub fn create(&self, out: Out, timing: Arc<Timing>) -> Entry {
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
        let mut room = Room::new(code.clone(), timing);
        let conn = room.sit(0, out);
        room.send_room();
        let lobby = self.clone();
        tokio::spawn(async move {
            room.run(rx).await;
            lobby.rooms.lock().unwrap().remove(&code);
        });
        Entry {
            room: tx,
            slot: 0,
            conn,
        }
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

/// Une place occupée, par un joueur connecté ou coupé.
struct Seat {
    /// `None` : connexion perdue, la place l'attend.
    out: Option<Out>,
    /// Numéro de la connexion assise ici.
    conn: u64,
    /// Secret du joueur, pour reprendre sa place.
    token: String,
    /// Depuis quand il est coupé.
    away: Option<Instant>,
    character: Character,
    /// Pseudo (vide = « Joueur N »).
    name: String,
    /// Prêt à lancer le match (salon seulement).
    ready: bool,
}

struct Room {
    code: String,
    cfg: Config,
    timing: Arc<Timing>,
    /// Places du salon. Une place est gardée un moment après une coupure.
    slots: [Option<Seat>; MAX_PLAYERS],
    /// Numéro de la dernière connexion.
    last_conn: u64,
    /// Les places déconnectées sont gardées au moins à partir d'ici : une
    /// arrivée ou un retour au salon redonne du temps à ceux qui manquent.
    hold_from: Instant,
    /// Places des joueurs du match en cours, dans l'ordre des archers. Un
    /// joueur parti y reste : personne ne prend sa place avant la fin.
    order: Vec<usize>,
    game: Option<Match>,
    /// Message `Start` du match en cours (`you` à compléter) et tours joués,
    /// pour un joueur qui revient.
    start: Option<ServerMsg>,
    played: Vec<PlayedTurn>,
    stage: Stage,
    /// Carte et mode choisis dans le salon.
    settings: Settings,
    /// Prochaine échéance (fin du chrono, fin de l'affichage, attente trop longue).
    deadline: Option<Instant>,
}

impl Room {
    fn new(code: String, timing: Arc<Timing>) -> Self {
        let now = Instant::now();
        Self {
            code,
            cfg: Config::default(),
            deadline: Some(now + timing.waiting_timeout),
            timing,
            slots: Default::default(),
            last_conn: 0,
            hold_from: now,
            order: Vec::new(),
            game: None,
            start: None,
            played: Vec::new(),
            stage: Stage::Waiting,
            settings: Settings {
                map_seed: Some(new_map_seed()),
                ..Settings::default()
            },
        }
    }

    /// Assied un nouveau joueur à la place `slot` ; renvoie le numéro de sa
    /// connexion.
    fn sit(&mut self, slot: usize, out: Out) -> u64 {
        self.last_conn += 1;
        let token = new_token();
        let _ = out.send(ServerMsg::Seat {
            code: self.code.clone(),
            token: token.clone(),
            resumed: false,
        });
        self.slots[slot] = Some(Seat {
            out: Some(out),
            conn: self.last_conn,
            token,
            away: None,
            character: Character::for_slot(slot),
            name: String::new(),
            ready: false,
        });
        self.last_conn
    }

    /// Boucle du salon ; se termine quand le salon ferme.
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<RoomEvent>) {
        loop {
            let event = match self.next_wake() {
                Some(at) => tokio::select! {
                    ev = rx.recv() => Some(ev),
                    _ = sleep_until(at) => None,
                },
                None => Some(rx.recv().await),
            };
            let open = match event {
                Some(Some(event)) => self.on_event(event),
                Some(None) => false,
                None => true,
            };
            if !open || !self.on_time() {
                return;
            }
        }
    }

    /// Quand se réveiller sans évènement : l'échéance de l'étape, la fin de
    /// la garde d'une place, ou la fin de l'attente d'un joueur coupé.
    fn next_wake(&self) -> Option<Instant> {
        let now = Instant::now();
        let skips = self
            .seats()
            .filter(|_| self.stage == Stage::Preparing)
            .filter_map(|(_, s)| Some(s.away? + self.timing.away_skip))
            .filter(|&at| at > now);
        let holds = (0..MAX_PLAYERS).filter_map(|s| self.hold_end(s));
        self.deadline.into_iter().chain(skips).chain(holds).min()
    }

    /// Fait ce qui est dû maintenant ; renvoie `false` quand le salon ferme.
    fn on_time(&mut self) -> bool {
        let now = Instant::now();
        for slot in 0..MAX_PLAYERS {
            if self.hold_end(slot).is_some_and(|at| at <= now) && !self.vacate(slot) {
                return false;
            }
        }
        if self.stage == Stage::Preparing && self.all_in() {
            self.resolve();
        }
        if self.deadline.is_some_and(|at| at <= now) {
            self.deadline = None;
            return self.on_deadline();
        }
        true
    }

    /// Jusqu'à quand la place d'un joueur coupé est gardée.
    fn hold_end(&self, slot: usize) -> Option<Instant> {
        let away = self.slots[slot].as_ref()?.away?;
        let hold = if self.connected() == 0 {
            self.timing.hold_empty
        } else if self.stage == Stage::Waiting {
            self.timing.hold_room
        } else {
            self.timing.hold_match
        };
        Some(away.max(self.hold_from) + hold)
    }

    /// Places occupées (joueurs coupés compris), dans l'ordre.
    fn seats(&self) -> impl Iterator<Item = (usize, &Seat)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, s.as_ref()?)))
    }

    /// Nombre de joueurs connectés.
    fn connected(&self) -> usize {
        self.seats().filter(|(_, s)| s.out.is_some()).count()
    }

    fn clear_ready(&mut self) {
        for seat in self.slots.iter_mut().flatten() {
            seat.ready = false;
        }
    }

    fn send_slot(&self, slot: usize, msg: ServerMsg) {
        if let Some(out) = self.slots[slot].as_ref().and_then(|s| s.out.as_ref()) {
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

    /// Envoie l'état du salon aux joueurs connectés.
    fn send_room(&self) {
        let seats: Vec<(usize, &Seat)> = self.seats().collect();
        let ready: Vec<bool> = seats.iter().map(|(_, s)| s.ready).collect();
        let away: Vec<bool> = seats.iter().map(|(_, s)| s.out.is_none()).collect();
        let (names, characters) = cast(&seats);
        for (you, &(slot, _)) in seats.iter().enumerate() {
            self.send_slot(
                slot,
                ServerMsg::Room {
                    mode: self.settings.mode().id().to_string(),
                    mechanics: self.settings.mods.ids(),
                    players: seats.len() as u8,
                    ready: ready.clone(),
                    you,
                    map: self.settings.map.id().to_string(),
                    names: names.clone(),
                    map_seed: self.settings.map_seed,
                    characters: characters.clone(),
                    away: away.clone(),
                },
            );
        }
    }

    /// Prévient les joueurs du match de qui est connecté.
    fn send_links(&self) {
        let link = |&slot: &usize| match &self.slots[slot] {
            Some(seat) if seat.out.is_some() => Link::Online,
            Some(_) => Link::Away,
            None => Link::Left,
        };
        self.broadcast(ServerMsg::Links {
            links: self.order.iter().map(link).collect(),
        });
    }

    /// Joueur du match assis à la place `slot`.
    fn player_of(&self, slot: usize) -> Option<usize> {
        self.order.iter().position(|&s| s == slot)
    }

    /// Quelqu'un arrive, ou revient : place et numéro de connexion.
    fn join(
        &mut self,
        out: Out,
        token: Option<String>,
        claim: Claim,
        name: &str,
    ) -> Result<(usize, u64), String> {
        let name = ballistic_proto::clean_name(name);
        // Même page : elle sait que l'ancienne connexion est morte, même si
        // on ne l'a pas encore vu.
        let same_page = matches!(claim, Claim::Back | Claim::Reload);
        let by_token = token.and_then(|t| {
            self.seats()
                .find(|(_, s)| s.token == t && (same_page || s.out.is_none()))
                .map(|(slot, _)| slot)
        });
        // Sans jeton (autre appareil, navigation privée) : le même pseudo
        // reprend la place du joueur coupé, au lieu de s'asseoir à côté.
        let by_name = || {
            self.seats()
                .find(|(_, s)| s.out.is_none() && !name.is_empty() && s.name == name)
                .filter(|_| claim == Claim::New)
                .map(|(slot, _)| slot)
        };
        if let Some(slot) = by_token {
            return Ok((slot, self.come_back(slot, out)));
        }
        if let Some(slot) = by_name() {
            if let Some(seat) = &mut self.slots[slot] {
                // Un autre appareil : l'ancien jeton ne vaut plus.
                seat.token = new_token();
            }
            return Ok((slot, self.come_back(slot, out)));
        }
        if matches!(claim, Claim::Reload | Claim::Reopen) {
            return Err("Place perdue".into());
        }
        if self.stage != Stage::Waiting {
            return Err("Partie en cours dans ce salon".into());
        }
        let Some(slot) = (0..MAX_PLAYERS).find(|&s| self.slots[s].is_none()) else {
            return Err("Salon plein".into());
        };
        let conn = self.sit(slot, out);
        // Plus d'expiration : les joueurs règlent le salon.
        self.deadline = None;
        self.hold_from = Instant::now();
        self.clear_ready();
        self.send_room();
        Ok((slot, conn))
    }

    /// Le joueur de la place `slot` revient par la connexion `out`.
    fn come_back(&mut self, slot: usize, out: Out) -> u64 {
        let deserted = self.connected() == 0;
        self.last_conn += 1;
        let conn = self.last_conn;
        let Some(seat) = &mut self.slots[slot] else {
            return conn;
        };
        let _ = out.send(ServerMsg::Seat {
            code: self.code.clone(),
            token: seat.token.clone(),
            resumed: true,
        });
        if let Some(old) = seat.out.replace(out) {
            let _ = old.send(ServerMsg::Replaced);
        }
        seat.conn = conn;
        seat.away = None;
        if self.stage == Stage::Waiting {
            self.send_room();
            return conn;
        }
        // Le match l'attendait, seul : il a tout son temps pour ce tour.
        if deserted && self.stage == Stage::Preparing {
            self.deadline = Some(Instant::now() + self.timing.prep + self.timing.grace);
        }
        self.send_match(slot);
        self.send_links();
        conn
    }

    /// Tout le match en cours, pour le joueur de la place `slot` qui revient.
    fn send_match(&self, slot: usize) {
        let (Some(game), Some(player), Some(mut start)) =
            (&self.game, self.player_of(slot), self.start.clone())
        else {
            return;
        };
        let open = self
            .deadline
            .filter(|_| self.stage == Stage::Preparing)
            .map(|end| {
                let left = end.saturating_duration_since(Instant::now());
                OpenTurn {
                    round: game.round,
                    turn: game.turn,
                    ms: left.saturating_sub(self.timing.grace).as_millis() as u32,
                }
            });
        self.send_slot(
            slot,
            ServerMsg::Resume {
                turns: self.played.clone(),
                open,
            },
        );
        if let ServerMsg::Start { you, .. } = &mut start {
            *you = player;
        }
        self.send_slot(slot, start);
        for (other, shot) in game.shots.iter().enumerate() {
            if other != player && shot.is_some() {
                self.send_slot(slot, ServerMsg::OpponentReady { player: other });
            }
        }
    }

    /// La connexion de la place `slot` est perdue : on lui garde sa place.
    fn on_lost(&mut self, slot: usize) {
        if let Some(seat) = &mut self.slots[slot] {
            seat.out = None;
            seat.away = Some(Instant::now());
            seat.ready = false;
        }
        if self.stage == Stage::Waiting {
            self.send_room();
        } else {
            self.send_links();
        }
    }

    /// Libère la place `slot` (départ, ou absence trop longue) ; renvoie
    /// `false` quand le salon doit fermer.
    fn vacate(&mut self, slot: usize) -> bool {
        self.slots[slot] = None;
        let left = self.seats().count();
        if left == 0 {
            return false;
        }
        if self.stage == Stage::Waiting {
            // Avant le match, le salon reste ouvert aux autres.
            self.clear_ready();
            if left < 2 {
                self.deadline = Some(Instant::now() + self.timing.waiting_timeout);
            }
            self.send_room();
        } else if left < 2 {
            // Plus d'adversaire : le dernier revient au salon, qui reste
            // ouvert (en plein match, on le prévient).
            if !self.match_over() {
                self.broadcast(ServerMsg::OpponentLeft);
            }
            self.back_to_room();
        } else {
            // Les autres continuent ; son archer ne tire plus.
            self.send_links();
        }
        true
    }

    /// La place `slot` appartient-elle toujours à cette connexion ?
    fn is_current(&self, slot: usize, conn: u64) -> bool {
        self.slots[slot].as_ref().is_some_and(|s| s.conn == conn)
    }

    /// Traite un évènement ; renvoie `false` quand le salon doit fermer.
    fn on_event(&mut self, event: RoomEvent) -> bool {
        match event {
            RoomEvent::Join {
                out,
                token,
                claim,
                name,
                reply,
            } => {
                let _ = reply.send(self.join(out, token, claim, &name));
            }
            // La place a été reprise par une connexion plus récente.
            RoomEvent::Msg { slot, conn, .. } | RoomEvent::Lost { slot, conn }
                if !self.is_current(slot, conn) => {}
            RoomEvent::Msg {
                slot,
                msg: ClientMsg::Leave,
                ..
            } => return self.vacate(slot),
            RoomEvent::Msg { slot, msg, .. } => match (self.stage, msg) {
                (Stage::Waiting, ClientMsg::SetMode { id }) => {
                    if let Some(mode) = GameMode::from_id(&id) {
                        let before = self.settings;
                        self.settings.set_mode(mode);
                        if self.settings != before {
                            // Les règles ont changé : chacun doit revalider.
                            self.clear_ready();
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetMechanic { id, on }) => {
                    if let Some(m) = Mechanic::from_id(&id) {
                        let before = self.settings;
                        if self.settings.set_modifier(m, on) && self.settings != before {
                            self.clear_ready();
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetCharacter { id }) => {
                    if let Some(c) = Character::from_id(&id) {
                        if let Some(seat) = &mut self.slots[slot] {
                            seat.character = c;
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetMap { id }) => {
                    if let Some(map) = MapKind::from_id(&id) {
                        let before = self.settings;
                        self.settings.set_map(map);
                        if self.settings != before {
                            self.clear_ready();
                        }
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::NewMap) => {
                    self.settings.map_seed = Some(new_map_seed());
                    self.clear_ready();
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::SetName { name }) => {
                    if let Some(seat) = &mut self.slots[slot] {
                        seat.name = ballistic_proto::clean_name(&name);
                    }
                    self.send_room();
                }
                (Stage::Waiting, ClientMsg::Ready { ready }) if self.seats().count() >= 2 => {
                    if let Some(seat) = &mut self.slots[slot] {
                        seat.ready = ready;
                    }
                    self.send_room();
                    // Un joueur coupé n'est pas prêt : on l'attend, le temps
                    // que sa place est gardée.
                    if self.seats().all(|(_, s)| s.ready) {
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
            RoomEvent::Lost { slot, .. } => self.on_lost(slot),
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
            // Plus personne n'est connecté : le match attend.
            Stage::Preparing if self.connected() == 0 => {
                self.deadline = Some(Instant::now() + self.timing.prep + self.timing.grace);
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
        self.start = None;
        self.played.clear();
        self.order.clear();
        self.hold_from = Instant::now();
        self.clear_ready();
        self.deadline =
            (self.seats().count() < 2).then(|| Instant::now() + self.timing.waiting_timeout);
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
        self.order = self.seats().map(|(slot, _)| slot).collect();
        let n = self.order.len();
        self.cfg = self.settings.config_for(n);
        self.game = Some(Match::new(seed, &self.cfg));
        self.played.clear();
        let (names, characters) = cast(&self.seats().collect::<Vec<_>>());
        for player in 0..n {
            let start = ServerMsg::Start {
                seed,
                you: player,
                mode: self.settings.mode().id().to_string(),
                mechanics: self.settings.mods.ids(),
                players: n,
                map: self.settings.map.id().to_string(),
                names: names.clone(),
                map_seed: self.settings.map_seed,
                characters: characters.clone(),
            };
            self.send(player, start.clone());
            self.start = Some(start);
        }
        self.start_turn();
    }

    fn start_turn(&mut self) {
        let game = self.game.as_ref().expect("match en cours");
        // Il ne reste debout que des archers dont le joueur est parti :
        // plus personne ne peut finir la manche.
        let playable = (0..game.players())
            .any(|p| game.world.archers[p].is_alive() && self.slots[self.order[p]].is_some());
        if !playable {
            self.broadcast(ServerMsg::OpponentLeft);
            self.back_to_room();
            return;
        }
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
    }

    /// Plus personne à attendre pour ce tour : les vivants ont tiré, sont
    /// partis, ou sont coupés depuis trop longtemps. Faux si plus personne
    /// n'est connecté : le match attend.
    fn all_in(&self) -> bool {
        let Some(game) = &self.game else {
            return false;
        };
        let gone = |player: usize| match &self.slots[self.order[player]] {
            Some(seat) => seat
                .away
                .is_some_and(|at| at.elapsed() >= self.timing.away_skip),
            None => true,
        };
        self.connected() > 0
            && (0..game.players())
                .all(|p| !game.world.archers[p].is_alive() || game.shots[p].is_some() || gone(p))
    }

    /// Joue le tour, envoie les tirs et les PV, puis laisse les clients l'afficher.
    fn resolve(&mut self) {
        let game = self.game.as_mut().expect("match en cours");
        let (round, turn) = (game.round, game.turn);
        let shots = game.shots.clone();
        let tick_before = game.world.tick;
        let Some(result) = game.resolve_turn(&self.cfg) else {
            return;
        };
        let ticks = game.world.tick.saturating_sub(tick_before);
        let round_over = game.phase != Phase::Preparing;
        let shots: Vec<_> = shots.iter().map(|s| s.map(Into::into)).collect();
        self.played.push(PlayedTurn {
            round,
            turn,
            shots: shots.clone(),
            hp: result.hp.clone(),
        });
        self.broadcast(ServerMsg::Turn {
            shots,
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

/// Jeton d'une place : assez long pour ne pas se deviner.
fn new_token() -> String {
    format!("{:032x}", rand::rng().random::<u128>())
}

/// Pseudos affichés et identifiants des personnages de ces places.
fn cast(seats: &[(usize, &Seat)]) -> (Vec<String>, Vec<String>) {
    seats
        .iter()
        .map(|&(slot, seat)| {
            let name = if seat.name.is_empty() {
                format!("Joueur {}", slot + 1)
            } else {
                seat.name.clone()
            };
            (name, seat.character.id().to_string())
        })
        .unzip()
}
