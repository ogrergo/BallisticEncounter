//! Partie à deux archers contre l'IA, ou de 2 à 4 archers en ligne.
//!
//! L'affichage est le même dans les deux cas. Seul l'adversaire change :
//! - contre l'IA, le client fait tourner le `Match` lui-même ;
//! - en ligne, le serveur décide du chrono et envoie les tirs. Le client
//!   rejoue alors le tour sur son `Match`, la simulation étant déterministe.

use crate::aim::Aim;
use crate::animals;
use crate::cave;
use crate::dream;
use crate::effects;
use crate::fire;
use crate::flight::Flight;
use crate::hills;
use crate::i18n::{tr, tr_fr};
use crate::insects;
use crate::isles;
use crate::lobby::{introduce, Missed, RECONNECTING, REPLACED};
use crate::mobile;
use crate::mountain;
use crate::net::{Net, NetState};
use crate::offscreen;
use crate::planets;
use crate::render;
use crate::sound::{self, Sound};
use crate::toybox;
use crate::victory;
use crate::view::View;
use ballistic_core::{
    Ai, AnimalKind, Archer, Arrow, ArrowKind, ArrowState, Character, Config, Event, MapKind, Match,
    Phase as MatchPhase, Settings, Shot, Vec2 as V, EXPLOSION_RADIUS, FIRE_RADIUS,
};
use ballistic_proto::{timing, ClientMsg, Link, OpenTurn, PlayedTurn, ServerMsg};
use macroquad::prelude::*;
use std::collections::VecDeque;

/// Durée du clignotement d'un archer touché (s).
const FLASH_DURATION: f32 = 0.6;
/// Durée de l'animation d'apparition d'un marqueur d'impact (s).
const IMPACT_GROW: f32 = 0.25;
/// Durée de l'animation d'une explosion (s).
const EXPLOSION_TIME: f32 = 0.9;
/// Durée de la glissade d'un archer soufflé (s).
const SLIDE_TIME: f32 = 0.35;
/// En ligne : un tour ouvert par le serveur depuis plus longtemps que ça (s)
/// sans qu'on l'ait montré, on est en retard (voir `Duel::catch_up_speed`).
const CATCH_UP_AFTER: f64 = 2.0;
/// Vitesse de lecture pour rattraper ce retard.
const CATCH_UP_SPEED: u32 = 8;
/// Après une coupure : jusqu'à ce nombre de tours manqués, on les montre en
/// accéléré ; au-delà, on reprend le match directement où il en est.
const REPLAY_MAX: usize = 2;
/// En ligne : en dessous de ce temps restant (s), plus le temps de viser.
const STALE_PREP: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Vue d'ensemble au début d'une manche.
    Intro {
        remaining: f32,
    },
    /// Avant la visée, s'il y a des ballons : vue d'ensemble qui montre où ils
    /// sont, pendant qu'ils glissent vers leur nouvelle place.
    Balloons {
        remaining: f32,
    },
    /// En ligne : prêt pour le tour suivant, on attend le serveur.
    WaitServer,
    Aiming,
    /// En ligne : tir envoyé (ou chrono fini), on attend le résultat du tour.
    WaitTurn,
    Executing,
    /// Pause de résumé après un tour.
    Recap {
        remaining: f32,
    },
    /// Bandeau de fin de manche.
    Banner {
        remaining: f32,
    },
    Over,
    /// Écran de victoire, après le clic sur la fin de match : tout le monde
    /// fête le gagnant. `age` : temps depuis l'ouverture (s).
    Victory {
        age: f32,
    },
    /// En ligne : l'adversaire est parti ou la connexion est perdue.
    Gone,
}

/// Ce que la partie demande à l'application.
pub enum Outcome {
    Continue,
    BackToMenu,
    /// En ligne : retour au salon pour changer les réglages (match fini,
    /// menu pause ou départ d'un joueur). `rest` : messages déjà reçus, à
    /// commencer par l'état du salon ; `notice` : à afficher dans le salon.
    BackToRoom {
        net: Net,
        code: Option<String>,
        rest: Vec<ServerMsg>,
        notice: Option<String>,
    },
    /// Contre l'IA : retour au salon local (choix des réglages).
    Settings,
}

/// L'adversaire : l'IA locale, ou un joueur derrière le serveur.
enum Opponent {
    Ai {
        ai: Ai,
        /// Tir de l'IA pour le tour en cours, choisi au début de la préparation.
        shot: Option<Shot>,
        /// Réglages de la partie (salon local).
        rules: Settings,
    },
    Online(Box<Online>),
}

struct Online {
    net: Net,
    /// Messages reçus pas encore traités, avec leur heure d'arrivée.
    inbox: VecDeque<(f64, ServerMsg)>,
    /// Temps restant au chrono du tour (s), d'après le serveur.
    prep_left: f32,
    /// Les adversaires qui ont tiré ce tour-ci.
    opponent_ready: Vec<bool>,
    /// Qui est connecté, dans l'ordre des archers.
    links: Vec<Link>,
    /// Tours ouverts (`Prepare`) et résultats (`Turn`) reçus depuis le début
    /// du match : ce qui manque après une coupure.
    opened: usize,
    played: usize,
    /// Reçu en revenant, en attendant le `Start` qui dit de quel match.
    missed: Option<Missed>,
    /// Réglages du match, choisis dans le salon.
    rules: Settings,
    /// Pseudos des archers, de gauche à droite (vide avec un vieux serveur).
    names: Vec<String>,
    /// Code du salon, pour y revenir entre deux matchs.
    code: Option<String>,
}

pub struct Duel {
    cfg: Config,
    game: Match,
    /// Notre archer et l'adversaire principal (le plus proche à plus de deux).
    me: usize,
    them: usize,
    opponent: Opponent,
    flight: Flight,
    phase: Phase,
    aim: Aim,
    pub view: View,
    /// Contre l'IA : temps réel pas encore converti en pas de chrono (s).
    prep_accumulator: f32,
    /// Place des ballons à la fin du tour d'avant (voir `Phase::Balloons`).
    balloons_from: Vec<V>,
    /// Clignotement restant (s) pour chaque archer touché.
    flash: Vec<f32>,
    /// Impacts du tour : position, couleur, âge (s).
    impacts: Vec<(V, Color, f32)>,
    /// Explosions du tour : position, âge (s).
    explosions: Vec<(V, f32)>,
    /// Glissade d'un archer soufflé par une explosion : écart restant entre
    /// sa position d'avant et sa vraie position (m), et temps restant (s).
    /// La simulation le déplace d'un coup ; seul le dessin glisse.
    slides: Vec<(V, f32)>,
    /// Manches gagnées à afficher en haut de l'écran. Le `Match` compte le
    /// point dès le départ des flèches ; ici il n'arrive qu'à la fin du vol,
    /// pour ne pas annoncer le gagnant avant l'impact.
    shown_scores: Vec<u32>,
    /// Ce qui s'est passé pendant le dernier tour.
    recap: Recap,
    /// Force de notre dernier tir parti dans la manche (0 à 1), marquée sur la
    /// jauge de force. Remise à zéro à chaque manche.
    prev_power: Option<f32>,
    /// Menu pause ouvert (Échap). Contre l'IA la partie s'arrête ; en ligne
    /// elle continue (chrono du serveur), seuls les clics sont coupés.
    menu: bool,
    /// En ligne : retour au salon demandé depuis le menu, en attente du serveur.
    room_asked: bool,
    /// Personnage de chaque archer.
    characters: Vec<Character>,
    /// Match fini : on a cliqué pour revenir au salon (en ligne, on attend
    /// que le serveur y soit repassé).
    leaving: bool,
    /// Pourquoi la partie s'est arrêtée (`Phase::Gone`).
    gone: String,
}

/// Résumé d'un tour, affiché pendant la pause qui suit.
#[derive(Debug, Clone, Default)]
struct Recap {
    me_fired: bool,
    collided: bool,
    /// PV de chaque archer avant le tour.
    hp_before: Vec<u8>,
    /// PV perdus par chaque archer pendant le tour.
    damage: Vec<u8>,
    /// Flèche spéciale gagnée en perçant un ballon.
    won: Option<ArrowKind>,
    /// Écart de notre flèche à l'adversaire le long du tir (m) : négatif =
    /// trop court, positif = trop long. `None` si elle n'est pas retombée au sol.
    miss: Option<f32>,
    /// Animal touché par notre flèche.
    prey: Option<AnimalKind>,
    /// Notre flèche est tombée dans la mare.
    drowned: bool,
    /// Sur une carte de corps solides (planètes…), « court » et « long »
    /// n'ont pas de sens : distance (m) entre notre flèche et l'adversaire le
    /// plus proche.
    away: Option<f32>,
    /// Carte de corps solides : une flèche perdue s'est perdue dans le vide.
    space: bool,
}

impl Duel {
    /// Partie contre l'IA avec ces réglages : le joueur est à gauche, avec
    /// son personnage `me` ; l'IA en prend un autre.
    pub fn vs_ai(seed: u64, rules: Settings, me: Character, view: View) -> Self {
        let opponent = Opponent::Ai {
            ai: Ai::new(seed ^ 0x5EED),
            shot: None,
            rules,
        };
        let ai = Character::ALL[(me.index() + 1) % Character::ALL.len()];
        Self::new(seed, 0, opponent, rules.config_for(2), vec![me, ai], view)
    }

    /// Réglages de la partie, pour revenir au salon local avec les mêmes.
    pub fn rules(&self) -> Settings {
        match &self.opponent {
            Opponent::Ai { rules, .. } => *rules,
            Opponent::Online(o) => o.rules,
        }
    }

    /// L'archer `i` est joué par l'IA : on le dessine en épouvantail.
    fn is_scarecrow(&self, i: usize) -> bool {
        i != self.me && !self.is_online()
    }

    /// Nombre d'archers du match.
    fn players(&self) -> usize {
        self.game.players()
    }

    /// Pseudo d'un archer choisi dans le salon (en ligne seulement).
    fn pseudo(&self, i: usize) -> Option<String> {
        match &self.opponent {
            Opponent::Online(o) => o.names.get(i).map(|n| tr_fr(n)),
            Opponent::Ai { .. } => None,
        }
    }

    /// Nom court d'un archer à l'écran.
    fn name(&self, i: usize) -> String {
        if let Some(name) = self.pseudo(i) {
            name.to_string()
        } else if i == self.me {
            tr("Toi", "You").into()
        } else if self.players() == 2 {
            self.them_name()
        } else {
            format!("{}{}", tr("J", "P"), i + 1)
        }
    }

    /// Écart entre l'endroit où l'archer `i` est dessiné et sa vraie position,
    /// pendant la glissade qui suit un souffle.
    fn slide_offset(&self, i: usize) -> V {
        let (offset, left) = self.slides[i];
        // Départ rapide, arrivée en douceur.
        let k = left / SLIDE_TIME;
        offset * (k * k)
    }

    /// À plus de deux, un archer mort disparaît de la carte jusqu'à la fin de la manche.
    fn hidden(&self, i: usize) -> bool {
        self.players() > 2 && !self.flight.world.archers[i].is_alive()
    }

    /// À plus de deux, un joueur mort regarde la fin de la manche en vue globale.
    fn spectating(&self) -> bool {
        self.hidden(self.me)
    }

    /// Adversaire principal : l'autre archer en duel, sinon le plus proche encore vivant.
    fn nearest_opponent(&self) -> usize {
        let world = &self.game.world;
        let me = world.archers[self.me].pos;
        (0..world.archers.len())
            .filter(|&i| i != self.me)
            .min_by(|&a, &b| {
                let key = |i: usize| {
                    let arch = &world.archers[i];
                    (!arch.is_alive(), (arch.pos - me).length())
                };
                key(a)
                    .partial_cmp(&key(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(self.them)
    }

    /// Partie en ligne, après le message `Start` du serveur. `inbox` contient
    /// les messages déjà reçus après `Start` ; `missed`, ce qui s'est déjà
    /// joué si on rejoint le match en route.
    #[allow(clippy::too_many_arguments)]
    pub fn online(
        net: Net,
        seed: u64,
        you: usize,
        players: usize,
        rules: Settings,
        names: Vec<String>,
        characters: Vec<Character>,
        inbox: Vec<ServerMsg>,
        code: Option<String>,
        missed: Option<Missed>,
        view: View,
    ) -> Self {
        let now = get_time();
        let cfg = rules.config_for(players);
        let opponent = Opponent::Online(Box::new(Online {
            net,
            inbox: VecDeque::new(),
            prep_left: 0.0,
            opponent_ready: vec![false; cfg.players],
            links: vec![Link::Online; cfg.players],
            opened: 0,
            played: 0,
            missed: None,
            rules,
            names,
            code,
        }));
        let me = you.min(cfg.players - 1);
        let mut duel = Self::new(seed, me, opponent, cfg, characters, view);
        if let Some(missed) = missed {
            duel.join_midway(missed);
        }
        for msg in inbox {
            duel.on_message(now, msg);
        }
        duel
    }

    /// Rejoint un match en route : rejoue d'un coup, sans les montrer, les
    /// tours `missed` (la simulation est déterministe), puis attend la suite.
    fn join_midway(&mut self, missed: Missed) {
        let count = missed.turns.len();
        for played in missed.turns {
            if let MatchPhase::RoundOver { .. } = self.game.phase {
                self.game.next_round(&self.cfg);
            }
            for (slot, shot) in self.game.shots.iter_mut().zip(&played.shots) {
                *slot = shot.map(Into::into);
            }
            self.game.resolve_turn(&self.cfg);
            for (archer, &hp) in self.game.world.archers.iter_mut().zip(&played.hp) {
                archer.hp = hp;
            }
        }
        if let MatchPhase::RoundOver { .. } = self.game.phase {
            self.game.next_round(&self.cfg);
        }
        self.shown_scores = self.game.scores.clone();
        self.flight.reset(self.game.world.clone());
        self.them = self.nearest_opponent();
        if count > 0 {
            self.phase = match self.game.phase {
                MatchPhase::MatchOver { .. } => Phase::Over,
                _ => Phase::WaitServer,
            };
        }
        let Some(online) = self.online_mut() else {
            return;
        };
        online.played = count;
        online.opened = count;
        if let Some(open) = missed.open {
            online.opened += 1;
            online.inbox.push_back((missed.at, prepare(open)));
        }
    }

    /// De retour après une coupure, sur le même match : complète ce qu'on a
    /// déjà reçu avec ce qu'on a manqué, sans interrompre l'affichage.
    fn catch_up(&mut self, missed: Missed) {
        let (round, turn) = (self.game.round, self.game.turn);
        let (phase, shot) = (self.phase, self.game.shots[self.me]);
        let Some(online) = self.online_mut() else {
            return;
        };
        let count = missed.turns.len();
        // Les autres en sont plus loin : on montre ces tours en accéléré.
        let late = missed.at - CATCH_UP_AFTER - 0.1;
        for (i, played) in missed.turns.into_iter().enumerate().skip(online.played) {
            if online.opened <= i {
                let open = OpenTurn {
                    round: played.round,
                    turn: played.turn,
                    ms: 0,
                };
                online.inbox.push_back((late, prepare(open)));
                online.opened = i + 1;
            }
            let PlayedTurn { shots, hp, .. } = played;
            online
                .inbox
                .push_back((late, ServerMsg::Turn { shots, hp }));
            online.played = i + 1;
        }
        let Some(open) = missed.open else {
            return;
        };
        if online.opened <= count {
            online.opened = count + 1;
            online.inbox.push_back((missed.at, prepare(open)));
            return;
        }
        // Ce tour, on l'avait déjà : son chrono a pu changer.
        let waiting = online
            .inbox
            .iter_mut()
            .rev()
            .find(|(_, m)| matches!(m, ServerMsg::Prepare { .. }));
        if let Some(entry) = waiting {
            *entry = (missed.at, prepare(open));
            return;
        }
        online.prep_left = open.ms as f32 / 1000.0 - (get_time() - missed.at) as f32;
        if phase != Phase::WaitTurn {
            return;
        }
        if let Some(shot) = shot {
            // Tiré pendant la coupure : le serveur ne l'a peut-être pas reçu.
            online.net.send(&ClientMsg::Shot {
                shot: shot.into(),
                round: Some(round),
                turn: Some(turn),
            });
        } else if online.prep_left > STALE_PREP {
            // Il reste du temps : on peut encore viser.
            self.aim = Aim::default();
            self.phase = Phase::Aiming;
        }
    }

    fn new(
        seed: u64,
        me: usize,
        opponent: Opponent,
        cfg: Config,
        characters: Vec<Character>,
        view: View,
    ) -> Self {
        sound::play(Sound::Round, 0.0);
        let game = Match::new(seed, &cfg);
        let flight = Flight::new(game.world.clone());
        let n = game.players();
        let mut duel = Self {
            cfg,
            game,
            me,
            them: if me == 0 { 1 } else { 0 },
            opponent,
            flight,
            phase: Phase::Intro {
                remaining: timing::INTRO,
            },
            aim: Aim::default(),
            view,
            prep_accumulator: 0.0,
            balloons_from: Vec::new(),
            flash: vec![0.0; n],
            impacts: Vec::new(),
            explosions: Vec::new(),
            slides: vec![(V::ZERO, 0.0); n],
            shown_scores: vec![0; n],
            recap: Recap::default(),
            prev_power: None,
            menu: false,
            room_asked: false,
            characters,
            leaving: false,
            gone: String::new(),
        };
        duel.them = duel.nearest_opponent();
        duel
    }

    fn online_mut(&mut self) -> Option<&mut Online> {
        match &mut self.opponent {
            Opponent::Online(o) => Some(o),
            Opponent::Ai { .. } => None,
        }
    }

    fn is_online(&self) -> bool {
        matches!(self.opponent, Opponent::Online(_))
    }

    fn them_name(&self) -> String {
        if let Some(name) = self.pseudo(self.them) {
            name.to_string()
        } else if self.is_online() {
            tr("L'adversaire", "The opponent").to_string()
        } else {
            tr("L'IA", "The AI").to_string()
        }
    }

    pub fn update(&mut self, frame_dt: f32) -> Outcome {
        self.flight.animate(frame_dt);
        self.flight.stir(frame_dt, self.view);
        // Échap (ou le bouton « Menu » au doigt) ; Échap pendant un glisser
        // annule seulement la visée.
        let back = is_key_pressed(KeyCode::Escape) || (self.shows_back() && mobile::back_pressed());
        if back && !self.aim.dragging() {
            if matches!(self.phase, Phase::Gone) {
                return Outcome::BackToMenu;
            }
            self.menu = !self.menu;
        }
        // Contre l'IA, le menu met vraiment la partie en pause.
        if self.menu && !self.is_online() {
            return Outcome::Continue;
        }
        // Menu ouvert : les clics sont pour ses boutons, pas pour la partie.
        let input = !self.menu;
        for f in &mut self.flash {
            *f = (*f - frame_dt).max(0.0);
        }
        for (_, _, age) in &mut self.impacts {
            *age += frame_dt;
        }
        for (_, age) in &mut self.explosions {
            *age += frame_dt;
        }
        self.explosions.retain(|&(_, age)| age < EXPLOSION_TIME);
        for (_, left) in &mut self.slides {
            *left = (*left - frame_dt).max(0.0);
        }
        self.receive();
        if let Some(outcome) = self.room_returned() {
            return outcome;
        }
        let click = input && is_mouse_button_pressed(MouseButton::Left);
        // En retard sur le serveur (onglet en arrière-plan, téléphone mis en
        // veille, images trop lentes) : on rattrape en accéléré.
        let speed = self.catch_up_speed();
        let shown_dt = frame_dt * speed as f32;

        match self.phase {
            Phase::Intro { remaining } => {
                let remaining = remaining - shown_dt;
                self.phase = if remaining <= 0.0 || click {
                    self.next_turn()
                } else {
                    Phase::Intro { remaining }
                };
            }
            Phase::WaitServer => self.wait_server(),
            Phase::Aiming => self.update_aiming(frame_dt, input),
            Phase::WaitTurn => self.wait_turn(),
            Phase::Executing => {
                for _ in 0..speed {
                    self.update_flight(frame_dt);
                    if !matches!(self.phase, Phase::Executing) {
                        break;
                    }
                }
            }
            Phase::Recap { remaining } => {
                let remaining = remaining - shown_dt;
                self.phase = if remaining > 0.0 && !click {
                    Phase::Recap { remaining }
                } else if self.cfg.balloons > 0 {
                    self.show_balloons()
                } else {
                    self.next_turn()
                };
            }
            Phase::Balloons { remaining } => {
                let remaining = remaining - shown_dt;
                let done = remaining <= 0.0 || click;
                let t = if done {
                    1.0
                } else {
                    1.0 - remaining / timing::BALLOONS
                };
                self.move_balloons(t);
                self.phase = if done {
                    self.next_turn()
                } else {
                    Phase::Balloons { remaining }
                };
            }
            Phase::Banner { remaining } => {
                let remaining = remaining - shown_dt;
                if remaining <= 0.0 {
                    self.game.next_round(&self.cfg);
                    if let Opponent::Ai { ai, .. } = &mut self.opponent {
                        ai.new_round();
                    }
                    self.flight.reset(self.game.world.clone());
                    self.impacts.clear();
                    // Nouvelle manche, nouvelle carte : la force du tir
                    // précédent ne veut plus rien dire.
                    self.prev_power = None;
                    sound::play(Sound::Round, 0.0);
                    self.phase = Phase::Intro {
                        remaining: timing::INTRO,
                    };
                } else {
                    self.phase = Phase::Banner { remaining };
                }
            }
            // Match fini : un clic ouvre l'écran de victoire.
            Phase::Over => {
                if click {
                    self.phase = Phase::Victory { age: 0.0 };
                }
            }
            // Écran de victoire : un clic ramène au salon (en ligne, dès que
            // le serveur y est repassé, voir `room_returned`).
            Phase::Victory { age } => {
                self.phase = Phase::Victory {
                    age: age + frame_dt,
                };
                if click {
                    if !self.is_online() {
                        return Outcome::Settings;
                    }
                    self.leaving = true;
                }
            }
            Phase::Gone => {}
        }

        let goal = match self.phase {
            Phase::Aiming | Phase::WaitTurn if !self.spectating() => {
                View::aiming(&self.flight.world, self.me, &self.cfg)
            }
            _ => View::whole_map(&self.flight.world, &self.cfg),
        };
        self.view.approach(goal, frame_dt);
        Outcome::Continue
    }

    /// En ligne : relève les messages du serveur et repère une déconnexion.
    fn receive(&mut self) {
        let Some(online) = self.online_mut() else {
            return;
        };
        let now = get_time();
        let lost = online.net.state() == NetState::Lost;
        for (age, msg) in online.net.poll_aged() {
            self.on_message(now - age, msg);
        }
        if lost {
            self.stop(
                tr(
                    "Connexion au serveur perdue",
                    "Lost connection to the server",
                )
                .into(),
            );
        }
    }

    /// La partie s'arrête ici, pour cette raison (la première donnée compte).
    fn stop(&mut self, reason: String) {
        if self.phase != Phase::Gone {
            self.phase = Phase::Gone;
            self.gone = reason;
            self.menu = false;
        }
    }

    /// En ligne : range un message du serveur, arrivé à l'heure `at`.
    fn on_message(&mut self, at: f64, msg: ServerMsg) {
        let seed = self.game.seed;
        let room_asked = self.room_asked;
        let Some(online) = self.online_mut() else {
            return;
        };
        match msg {
            ServerMsg::OpponentLeft => {
                let left = if online.links.len() > 2 {
                    tr("Les autres joueurs sont partis", "The other players left")
                } else {
                    tr("Ton adversaire est parti", "Your opponent left")
                };
                self.stop(left.into());
            }
            ServerMsg::OpponentReady { player } => {
                if let Some(r) = online.opponent_ready.get_mut(player) {
                    *r = true;
                }
            }
            ServerMsg::Links { links } => online.links = links,
            // De retour après une coupure.
            ServerMsg::Seat { resumed, .. } => {
                if !resumed {
                    introduce(&online.net);
                }
                if room_asked {
                    online.net.send(&ClientMsg::BackToRoom);
                }
            }
            ServerMsg::Resume { turns, open } => online.missed = Some(Missed { at, turns, open }),
            ServerMsg::Start { seed: s, .. } if online.missed.is_some() => {
                let Some(missed) = online.missed.take() else {
                    return;
                };
                let behind = missed.turns.len().saturating_sub(online.played);
                if s == seed && behind <= REPLAY_MAX {
                    self.catch_up(missed);
                } else {
                    // Trop de retard : on reprend du début, comme une page
                    // rechargée (voir `room_returned`).
                    let Missed { turns, open, .. } = missed;
                    online
                        .inbox
                        .push_back((at, ServerMsg::Resume { turns, open }));
                    online.inbox.push_back((at, msg));
                }
            }
            ServerMsg::Replaced => self.stop(tr(REPLACED.0, REPLACED.1).into()),
            // Seule erreur possible ici : le retour après une coupure est
            // refusé (salon fermé, absence trop longue, nouvelle version).
            ServerMsg::Error { message } => {
                let reason = if message == ballistic_proto::VERSION_MISMATCH {
                    tr_fr(&message)
                } else {
                    tr(
                        "Connexion perdue trop longtemps, la partie est finie",
                        "Disconnected for too long, the game is over",
                    )
                    .into()
                };
                self.stop(reason);
            }
            other => {
                match other {
                    ServerMsg::Prepare { .. } => online.opened += 1,
                    ServerMsg::Turn { .. } => online.played += 1,
                    _ => {}
                }
                online.inbox.push_back((at, other));
            }
        }
    }

    /// Lien de l'archer `i` avec le serveur.
    fn link(&self, i: usize) -> Link {
        match &self.opponent {
            Opponent::Online(o) if i == self.me => match o.net.state() {
                NetState::Open => Link::Online,
                _ => Link::Away,
            },
            Opponent::Online(o) => o.links.get(i).copied().unwrap_or_default(),
            Opponent::Ai { .. } => Link::Online,
        }
    }

    /// En ligne : 1 quand on suit le serveur, `CATCH_UP_SPEED` quand il a
    /// déjà ouvert un tour qu'on n'a pas encore montré depuis plus de
    /// `CATCH_UP_AFTER` secondes. Sans ça, un joueur revenu d'un autre onglet
    /// rejouait le retard à vitesse normale : il visait des tours déjà joués,
    /// l'autre le voyait ne pas tirer, et les deux écrans ne montraient plus
    /// la même manche ni le même score.
    fn catch_up_speed(&self) -> u32 {
        let Opponent::Online(online) = &self.opponent else {
            return 1;
        };
        if !matches!(
            self.phase,
            Phase::Intro { .. }
                | Phase::Executing
                | Phase::Recap { .. }
                | Phase::Balloons { .. }
                | Phase::Banner { .. }
        ) {
            return 1;
        }
        let now = get_time();
        let late = online.inbox.iter().any(|(at, m)| {
            matches!(m, ServerMsg::Prepare { .. } | ServerMsg::Turn { .. })
                && now - at > CATCH_UP_AFTER
        });
        if late {
            CATCH_UP_SPEED
        } else {
            1
        }
    }

    /// En ligne : un `Room` du serveur ramène tout le monde au salon, à tout
    /// moment du match (fin de match, menu pause d'un joueur, départ d'un
    /// joueur). Les messages d'avant (tour en cours) ne servent plus. Un
    /// `Resume` aussi : le salon relance aussitôt le match là où il en est.
    fn room_returned(&mut self) -> Option<Outcome> {
        let over = matches!(self.game.phase, MatchPhase::MatchOver { .. });
        // Match fini : le serveur est déjà au salon, mais on garde l'écran de
        // fin jusqu'au clic (les états du salon s'empilent en attendant).
        if over && !self.leaving && !matches!(self.phase, Phase::Gone) {
            return None;
        }
        let notice = match self.phase {
            Phase::Gone => Some(self.gone.clone()),
            // Un autre joueur a choisi « Retour au salon » dans son menu.
            _ if !over && !self.room_asked => Some(
                tr(
                    "Un joueur a ramene tout le monde au salon",
                    "A player brought everyone back to the room",
                )
                .to_string(),
            ),
            _ => None,
        };
        let online = self.online_mut()?;
        let at = online
            .inbox
            .iter()
            .position(|(_, m)| matches!(m, ServerMsg::Room { .. } | ServerMsg::Resume { .. }))?;
        let mut online = self.take_online()?;
        online.inbox.drain(..at);
        Some(Outcome::BackToRoom {
            net: online.net,
            code: online.code,
            rest: online.inbox.into_iter().map(|(_, m)| m).collect(),
            notice,
        })
    }

    /// Fin du résumé, avec des ballons : montre le monde du tour suivant, les
    /// ballons partant de leur place d'avant.
    fn show_balloons(&mut self) -> Phase {
        self.impacts.clear();
        self.balloons_from = self.flight.world.balloons.iter().map(|b| b.pos).collect();
        self.flight.sync(self.game.world.clone());
        self.move_balloons(0.0);
        Phase::Balloons {
            remaining: timing::BALLOONS,
        }
    }

    /// Place affichée des ballons, `t` de 0 (fin du tour d'avant) à 1 (tour
    /// suivant). Un ballon qui vient de repousser gonfle sur place.
    fn move_balloons(&mut self, t: f32) {
        let ease = t * t * (3.0 - 2.0 * t);
        let shown = &mut self.flight.world.balloons;
        for (i, (b, goal)) in shown.iter_mut().zip(&self.game.world.balloons).enumerate() {
            match self.balloons_from.get(i) {
                Some(from) => b.pos = from.lerp(goal.pos, ease),
                None => b.radius = goal.radius * (t * 3.0).min(1.0),
            }
        }
    }

    /// Fin de l'intro ou du résumé : contre l'IA le tour commence tout de
    /// suite, en ligne on attend le `Prepare` du serveur.
    fn next_turn(&mut self) -> Phase {
        if self.is_online() {
            self.impacts.clear();
            Phase::WaitServer
        } else {
            self.start_preparation();
            Phase::Aiming
        }
    }

    fn wait_server(&mut self) {
        let now = get_time();
        let Some(online) = self.online_mut() else {
            return;
        };
        let Some((at, ServerMsg::Prepare { ms, round, turn })) = online.inbox.front().cloned()
        else {
            // Autre message en tête (ne devrait pas arriver) : on le jette.
            if online.inbox.front().is_some() {
                online.inbox.pop_front();
            }
            return;
        };
        online.inbox.pop_front();
        // Le chrono a déjà tourné depuis la réception du message.
        online.prep_left = ms as f32 / 1000.0 - (now - at) as f32;
        online.opponent_ready.fill(false);
        // Tour déjà joué sans nous (on était en retard) : pas la peine de
        // viser, on passe directement à son résultat.
        let stale = online.prep_left <= STALE_PREP
            || online
                .inbox
                .iter()
                .any(|(_, m)| matches!(m, ServerMsg::Turn { .. }));
        if (round, turn) != (self.game.round, self.game.turn) {
            warn!(
                "désynchronisé : serveur manche {} tour {}, ici manche {} tour {}",
                round, turn, self.game.round, self.game.turn
            );
        }
        self.start_preparation();
        self.phase = if stale {
            Phase::WaitTurn
        } else {
            Phase::Aiming
        };
    }

    /// Début d'un tour : l'IA choisit son tir tout de suite, sans voir celui du joueur.
    fn start_preparation(&mut self) {
        self.prep_accumulator = 0.0;
        self.aim = Aim::default();
        self.impacts.clear();
        self.recap = Recap::default();
        // Le monde du match fait foi : vent du tour, ballons repoussés, téléportations.
        self.flight.sync(self.game.world.clone());
        self.them = self.nearest_opponent();
        let (world, me, them, cfg) = (&self.game.world, self.me, self.them, &self.cfg);
        if let Opponent::Ai { ai, shot, .. } = &mut self.opponent {
            *shot = Some(ai.choose(world, them, me, cfg));
        }
    }

    fn update_aiming(&mut self, frame_dt: f32, input: bool) {
        let released = if input { self.aim.update() } else { None };
        let me = self.me;
        match &mut self.opponent {
            Opponent::Ai { shot, .. } => {
                if let Some(shot) = released {
                    self.game.submit(me, shot);
                }
                if let Some(shot) = *shot {
                    self.game.submit(self.them, shot);
                }
                // Chrono : compté en pas de simulation, comme sur le serveur.
                self.prep_accumulator += frame_dt;
                while self.prep_accumulator >= self.cfg.dt {
                    self.prep_accumulator -= self.cfg.dt;
                    self.game.tick();
                }
                if self.game.is_ready(&self.cfg) {
                    // Chrono fini avant le relâcher : le dernier réglage part.
                    if self.game.shots[me].is_none() {
                        if let Some(shot) = self.aim.last().filter(|s| s.power > 0.0) {
                            self.game.submit(me, shot);
                        }
                    }
                    let shots = self.game.shots.clone();
                    self.execute_turn(&shots);
                }
            }
            Opponent::Online(online) => {
                online.prep_left -= frame_dt;
                // Chrono presque fini : on envoie le dernier réglage, s'il y en a un.
                let shot = released.or_else(|| {
                    (online.prep_left <= 0.1)
                        .then(|| self.aim.last().filter(|s| s.power > 0.0))
                        .flatten()
                });
                if let Some(shot) = shot {
                    online.net.send(&ClientMsg::Shot {
                        shot: shot.into(),
                        round: Some(self.game.round),
                        turn: Some(self.game.turn),
                    });
                    self.game.submit(me, shot);
                    self.phase = Phase::WaitTurn;
                } else if online.prep_left <= 0.0 || !self.game.world.archers[me].is_alive() {
                    self.phase = Phase::WaitTurn;
                }
                // Le tour a pu partir sans nous (chrono du serveur).
                self.wait_turn();
            }
        }
    }

    /// En ligne : applique le résultat du tour dès qu'il arrive.
    fn wait_turn(&mut self) {
        let Some(online) = self.online_mut() else {
            return;
        };
        if !matches!(online.inbox.front(), Some((_, ServerMsg::Turn { .. }))) {
            return;
        }
        let Some((_, ServerMsg::Turn { shots, hp })) = online.inbox.pop_front() else {
            return;
        };
        let shots: Vec<Option<Shot>> = shots.into_iter().map(|s| s.map(Into::into)).collect();
        // On rejoue exactement les tirs retenus par le serveur.
        for (player, shot) in shots.iter().enumerate().take(self.game.players()) {
            self.game.shots[player] = *shot;
        }
        self.execute_turn(&shots);
        // Filet de sécurité : les PV du serveur font foi.
        for (archer, &hp) in self.game.world.archers.iter_mut().zip(&hp) {
            archer.hp = hp;
        }
    }

    /// Résout le tour dans le `Match`, puis rejoue l'animation sur une copie du
    /// monde d'avant le tour : la simulation est déterministe, le résultat est le même.
    fn execute_turn(&mut self, shots: &[Option<Shot>]) {
        let before = self.game.world.clone();
        self.game.resolve_turn(&self.cfg);
        self.recap.hp_before = before.archers.iter().map(|a| a.hp).collect();

        self.flight.reset(before);
        for (owner, shot) in shots.iter().enumerate() {
            if let Some(shot) = shot {
                if self.flight.world.archers[owner].is_alive() {
                    self.flight.fire(owner, *shot, &self.cfg);
                }
            }
        }
        let mine = shots.get(self.me).copied().flatten();
        self.recap.me_fired = mine.is_some();
        if let Some(shot) = mine {
            self.prev_power = Some(shot.power);
        }
        self.phase = Phase::Executing;
    }

    fn update_flight(&mut self, frame_dt: f32) {
        for event in self.flight.update(frame_dt, &self.cfg) {
            match event {
                Event::HitArcher { archer, at, .. } => {
                    self.flash[archer] = FLASH_DURATION;
                    self.impacts.push((at, render::ACCENT, 0.0));
                }
                // Brûlé par le feu : il clignote comme un archer touché.
                Event::Burned { archer, .. } => self.flash[archer] = FLASH_DURATION,
                // Une stalactite lui tombe dessus.
                Event::Crushed { archer, at } => {
                    self.flash[archer] = FLASH_DURATION;
                    self.impacts.push((at, render::ACCENT, 0.0));
                }
                // Aspiré au bord d'un trou noir : il clignote aussi.
                Event::Sucked { archer, .. } => self.flash[archer] = FLASH_DURATION,
                Event::Pushed { archer, from } => {
                    self.flash[archer] = FLASH_DURATION;
                    // Part d'où il est dessiné, même s'il glissait déjà.
                    let start = from + self.slide_offset(archer);
                    let to = self.flight.world.archers[archer].pos;
                    self.slides[archer] = (start - to, SLIDE_TIME);
                }
                Event::Explosion { at, .. } => self.explosions.push((at, 0.0)),
                // Avalée par un trou noir : un rond violet au centre.
                Event::Swallowed { at, .. } => {
                    self.impacts
                        .push((at, render::kind_color(ArrowKind::BlackHole), 0.0));
                }
                Event::ArrowsCollided { at, .. } => {
                    self.recap.collided = true;
                    self.impacts.push((at, render::INK, 0.0));
                }
                Event::HitAnimal { arrow, animal, .. } => {
                    let world = &self.flight.world;
                    if world.arrows[arrow].owner == self.me {
                        self.recap.prey = Some(world.animals[animal].kind);
                    }
                }
                Event::Knock { at, .. } => self.impacts.push((at, render::INK, 0.0)),
                Event::BalloonPopped { arrow, at, kind } => {
                    if self.flight.world.arrows[arrow].owner == self.me {
                        self.recap.won = Some(kind);
                    }
                    self.impacts.push((at, render::kind_color(kind), 0.0));
                }
                _ => {}
            }
        }
        if self.flight.is_idle() {
            self.flight.end_turn(&self.cfg);
            self.shown_scores.clone_from(&self.game.scores);
            self.recap.damage = self
                .flight
                .world
                .archers
                .iter()
                .zip(&self.recap.hp_before)
                .map(|(a, &before)| before.saturating_sub(a.hp))
                .collect();
            self.recap.miss = self.miss();
            self.recap.away = self.away();
            let mine = |a: &&Arrow| a.owner == self.me;
            let last = self.flight.world.arrows.iter().rev().find(mine);
            self.recap.drowned = last.is_some_and(|a| a.wet);
            self.recap.space = !self.flight.world.bodies.is_empty();
            self.phase = match self.game.phase {
                MatchPhase::Preparing => Phase::Recap {
                    remaining: timing::RECAP,
                },
                MatchPhase::RoundOver { .. } => Phase::Banner {
                    remaining: timing::BANNER,
                },
                MatchPhase::MatchOver { .. } => {
                    sound::play(Sound::Victory, 0.0);
                    Phase::Over
                }
            };
        }
    }

    /// Retire la connexion en ligne de la partie (qui ne sert plus ensuite).
    fn take_online(&mut self) -> Option<Box<Online>> {
        let dummy = Opponent::Ai {
            ai: Ai::new(0),
            shot: None,
            rules: Settings::default(),
        };
        match std::mem::replace(&mut self.opponent, dummy) {
            Opponent::Online(online) => Some(online),
            other => {
                self.opponent = other;
                None
            }
        }
    }

    /// Distance entre notre flèche plantée et l'adversaire vivant le plus
    /// proche, sur une carte de corps solides.
    fn away(&self) -> Option<f32> {
        let world = &self.flight.world;
        if world.bodies.is_empty() {
            return None;
        }
        let arrow = world.arrows.iter().rev().find(|a| a.owner == self.me)?;
        if arrow.state != ArrowState::Stuck {
            return None;
        }
        (0..world.archers.len())
            .filter(|&i| i != self.me && world.archers[i].is_alive())
            .map(|i| (world.archers[i].hitbox(&self.cfg).center() - arrow.pos).length())
            .reduce(f32::min)
    }

    /// Où est retombée notre flèche par rapport à l'adversaire visé, le long du tir.
    /// À plus de deux, l'adversaire visé est le plus proche du côté du tir.
    fn miss(&self) -> Option<f32> {
        let world = &self.flight.world;
        let arrow = world.arrows.iter().rev().find(|a| a.owner == self.me)?;
        if arrow.state != ArrowState::Stuck {
            return None;
        }
        let me = world.archers[self.me].pos;
        let side = (arrow.pos.x - me.x).signum();
        let target = (0..world.archers.len())
            .filter(|&i| i != self.me && world.archers[i].is_alive())
            .filter(|&i| self.players() == 2 || (world.archers[i].pos.x - me.x) * side > 0.0)
            .min_by(|&a, &b| {
                let d = |i: usize| (world.archers[i].pos.x - me.x).abs();
                d(a).total_cmp(&d(b))
            })?;
        let them = world.archers[target].pos;
        let toward = (them.x - me.x).signum();
        Some((arrow.pos.x - them.x) * toward)
    }

    /// L'archer `i` à l'écran : sa place, qui peut glisser, et son allure.
    fn portrait(&self, i: usize) -> (Archer, render::Look) {
        let world = &self.flight.world;
        let mut archer = world.archers[i];
        let color = if !archer.is_alive() {
            render::QUIET
        } else if self.flash[i] > 0.0 && (self.flash[i] * 10.0) as i32 % 2 == 0 {
            render::INK
        } else {
            render::player_color(i)
        };
        let kind = archer
            .special
            .or(world.arrow_kind)
            .unwrap_or(ArrowKind::Normal);
        archer.pos += self.slide_offset(i);
        archer.pos += self.flight.effects.sinking.at(world, archer.pos);
        let character = self.characters.get(i).copied().unwrap_or_default();
        let look = render::Look {
            kind,
            scarecrow: self.is_scarecrow(i),
            ..render::Look::new(color, character, world)
        };
        (archer, look)
    }

    pub fn draw(&mut self) -> Outcome {
        if let Phase::Victory { age } = self.phase {
            return self.draw_victory(age);
        }
        let world = &self.flight.world;
        hills::background(world, &self.flight.effects, self.view);
        mountain::background(world, &self.flight.effects, self.view);
        cave::background(world, self.view);
        planets::background(world, self.view);
        isles::background(world, &self.flight.effects, self.view);
        set_camera(&self.view.camera());
        let px = self.view.px();
        render::ground(world, &self.flight.effects, self.view);
        effects::pond(world, &self.flight.effects, self.view);
        self.flight.effects.snow.draw(world, self.view);
        animals::burrows(world, px);
        insects::draw(world, &self.flight.effects, self.view);
        toybox::solid(&self.flight.displayed_toys(), px);
        render::extras(world, px);
        self.flight.effects.draw_stones(px);
        if matches!(self.phase, Phase::Intro { .. } | Phase::Balloons { .. }) {
            render::balloon_halos(world, px);
        }
        for (i, trail) in &self.flight.trails {
            render::trail(world, *i, trail, px);
        }
        let arrows = self.flight.displayed_arrows(&self.cfg);
        render::arrows(world, &arrows, &self.cfg, px);
        let shown = self.flight.displayed_animals();
        animals::draw(world, &shown, px);
        render::arrows_in_animals(world, &arrows, &self.cfg, px);
        fire::arrows(world, &self.flight.arrow_flames(&arrows), px);
        hills::foreground(world, &self.flight.effects, self.view);
        isles::front(world, &self.flight.effects.depths, self.view);
        if dream::is_here(world) {
            let archers = (0..world.archers.len()).filter(|&i| !self.hidden(i));
            let cast = dream::Cast {
                animals: &shown,
                arrows: &arrows,
                archers: archers.map(|i| self.portrait(i)).collect(),
            };
            let passages = &self.flight.effects.passages;
            dream::around(world, passages, &cast, &self.cfg, self.view);
        }
        for &(at, color, age) in &self.impacts {
            render::impact(at, color, age / IMPACT_GROW, px);
        }
        for &(at, age) in &self.explosions {
            render::explosion(at, FIRE_RADIUS, EXPLOSION_RADIUS, age / EXPLOSION_TIME, px);
        }
        if self.cfg.short_preview > 0.0 && self.phase == Phase::Aiming {
            if let Some(shot) = self.aim.current().filter(|s| s.power > 0.0) {
                // Aperçu court : le début de la courbe seulement.
                let steps = (self.cfg.short_preview / self.cfg.dt) as usize;
                let path = world.predict_steps(self.me, shot, &self.cfg, steps);
                render::preview(&path, px);
            }
        }
        for i in 0..world.archers.len() {
            if self.hidden(i) {
                continue;
            }
            let shot = match self.phase {
                Phase::Aiming if i == self.me => self.aim.current(),
                Phase::WaitTurn if i == self.me => self.game.shots[i],
                _ => None,
            };
            let (mut archer, look) = self.portrait(i);
            render::archer(&archer, &self.cfg, shot, look, px);
            // Un PV perdu disparaît au moment du coup, sans attendre la fin du tour.
            archer.hp = self.flight.displayed_hp(i);
            render::hp_pips(&archer, &self.cfg, px);
        }

        // Un nom dans la couleur du joueur au-dessus de chaque archer, pour
        // savoir qui est qui même après une téléportation.
        let labels: Vec<(Vec2, String, Color, Link)> = {
            let camera = self.view.camera();
            world
                .archers
                .iter()
                .enumerate()
                .filter(|&(i, _)| !self.hidden(i))
                .map(|(i, a)| {
                    // Au-dessus des pastilles de PV (environ 0,6 m au-dessus de la tête).
                    let p = a.pos + self.slide_offset(i) + a.up * (self.cfg.archer_height + 0.6);
                    let head = vec2(p.x, p.y);
                    let at = camera.world_to_screen(head);
                    (
                        vec2(at.x, at.y - 14.0),
                        self.name(i),
                        render::player_color(i),
                        self.link(i),
                    )
                })
                .collect()
        };
        // Jauge de force sous nos pieds, pendant la visée.
        let gauge =
            (self.phase == Phase::Aiming && !self.hidden(self.me) && !self.menu).then(|| {
                let a = &world.archers[self.me];
                let feet = a.pos + self.slide_offset(self.me);
                let at = self.view.camera().world_to_screen(vec2(feet.x, feet.y));
                let power = self.aim.current().map_or(0.0, |s| s.power);
                (vec2(at.x, at.y + 34.0), power)
            });
        set_default_camera();
        if let Some((at, power)) = gauge {
            render::power_gauge(at, power, self.prev_power, render::player_color(self.me));
        }
        if self.flight.world.wind_max > 0.0 {
            render::wind_streaks(self.flight.world.wind, self.flight.world.wind_max);
        }
        for (at, name, color, link) in labels {
            let m = render::measure(&name, 22.0);
            render::text(&name, at.x - m.width / 2.0, at.y, 22.0, color);
            if link != Link::Online {
                // Maillon cassé juste à gauche du nom.
                let icon = vec2(at.x - m.width / 2.0 - 20.0, at.y - 8.0);
                render::broken_link(icon, 24.0, render::ACCENT);
            }
        }
        offscreen::draw(
            &self.flight.displayed_arrows(&self.cfg),
            self.view,
            View::whole_map(&self.flight.world, &self.cfg),
            &self.cfg,
        );
        self.draw_hud()
    }

    /// Pouvoir de notre prochaine flèche.
    fn next_kind(&self) -> ArrowKind {
        let world = &self.flight.world;
        world.archers[self.me]
            .special
            .or(world.arrow_kind)
            .unwrap_or(ArrowKind::Normal)
    }

    fn draw_hud(&mut self) -> Outcome {
        let scores = &self.shown_scores;
        let (me, them) = (self.me, self.them);
        let spans: Vec<(String, Color)> = if self.players() == 2 {
            // Les pseudos s'il y en a, sinon « Toi » contre « Adversaire » ou « IA ».
            let (me_name, them_name) = match (self.pseudo(me), self.pseudo(them)) {
                (Some(a), Some(b)) => (a.to_string(), b.to_string()),
                _ if self.is_online() => (
                    tr("Toi", "You").to_string(),
                    tr("Adversaire", "Opponent").to_string(),
                ),
                _ => (tr("Toi", "You").to_string(), tr("IA", "AI").to_string()),
            };
            vec![
                (me_name, render::player_color(me)),
                (
                    format!("  {}  -  {}  ", scores[me], scores[them]),
                    render::INK,
                ),
                (them_name, render::player_color(them)),
            ]
        } else {
            (0..self.players())
                .flat_map(|i| {
                    let gap = if i == 0 { "" } else { "    " };
                    [
                        (format!("{gap}{}", self.name(i)), render::player_color(i)),
                        (format!(" {}", scores[i]), render::INK),
                    ]
                })
                .collect()
        };
        render::centered_spans(&spans, 40.0, 34.0);
        render::centered_text(
            &if crate::i18n::english() {
                format!(
                    "Round {}   (first to {} rounds)",
                    self.game.round + 1,
                    self.cfg.rounds_to_win
                )
            } else {
                format!(
                    "Manche {}   (premier a {} manches)",
                    self.game.round + 1,
                    self.cfg.rounds_to_win
                )
            },
            68.0,
            20.0,
            render::QUIET,
        );

        let spectating = self.spectating();
        if spectating && matches!(self.phase, Phase::Aiming | Phase::WaitTurn) {
            render::centered_text(
                tr(
                    "Elimine : tu regardes la fin de la manche",
                    "Eliminated: you are watching the end of the round",
                ),
                112.0,
                24.0,
                render::ACCENT,
            );
        } else if matches!(self.phase, Phase::Aiming | Phase::WaitTurn) {
            self.draw_timer();
            let kind = self.next_kind();
            if kind != ArrowKind::Normal {
                render::centered_text(
                    &format!(
                        "{} {}",
                        tr("Ta fleche :", "Your arrow:"),
                        tr_fr(kind.name())
                    ),
                    140.0,
                    24.0,
                    render::kind_color(kind),
                );
            }
        }
        self.draw_mechanics();
        self.draw_links();
        if self.phase == Phase::Aiming && !spectating {
            hint(mobile::pick(
                tr("Pose le doigt et glisse vers l'arriere pour viser, leve-le pour tirer.", "Put your finger down and drag back to aim, lift it to shoot."),
                tr("Clic + glisser vers l'arriere pour viser, relacher pour tirer.   M : son   Echap : pause", "Click and drag back to aim, release to shoot.   M: sound   Esc: pause"),
            ));
        }
        if self.phase == Phase::WaitTurn && !spectating {
            render::centered_text(
                if self.players() > 2 {
                    tr(
                        "En attente des autres joueurs...",
                        "Waiting for the other players...",
                    )
                } else {
                    tr(
                        "En attente de l'adversaire...",
                        "Waiting for the opponent...",
                    )
                },
                screen_height() * 0.2,
                28.0,
                render::QUIET,
            );
        }
        if self.phase == Phase::WaitServer {
            hint(tr(
                "En attente de l'adversaire...",
                "Waiting for the opponent...",
            ));
        }

        // Le résumé du dernier tour, et en ligne pendant l'attente du tour suivant
        // (sauf en début de manche, où il n'y a pas encore de tour, et après
        // le passage qui montre les ballons).
        let waiting_after_turn =
            self.phase == Phase::WaitServer && self.game.turn > 0 && self.cfg.balloons == 0;
        if waiting_after_turn
            || matches!(
                self.phase,
                Phase::Recap { .. } | Phase::Banner { .. } | Phase::Over
            )
        {
            let y = screen_height() * 0.18;
            render::centered_text(&self.headline(), y, 40.0, render::INK);
            if let Some(detail) = self.detail() {
                render::centered_text(&detail, y + 34.0, 24.0, render::QUIET);
            }
        }
        if let Phase::Recap { .. } = self.phase {
            hint(mobile::pick(
                tr(
                    "Touche l'ecran pour continuer",
                    "Tap the screen to continue",
                ),
                tr("Clic : continuer", "Click: continue"),
            ));
        }

        if self.shows_back() {
            mobile::draw_back(tr("Menu", "Menu"));
        }

        if self.menu {
            return self.draw_menu();
        }

        match (self.phase, self.game.phase) {
            (Phase::Banner { .. }, MatchPhase::RoundOver { winner }) => {
                let text = match winner {
                    Some(w) if w == self.me => tr("Manche gagnee !", "Round won!").to_string(),
                    Some(_) if self.players() == 2 => tr("Manche perdue", "Round lost").to_string(),
                    Some(w) => format!(
                        "{} {}",
                        self.name(w),
                        tr("gagne la manche", "wins the round")
                    ),
                    None => tr("Manche nulle", "Round drawn").to_string(),
                };
                let color = winner.map_or(render::ACCENT, render::player_color);
                render::centered_text(&text, screen_height() * 0.3, 56.0, color);
            }
            (Phase::Over, MatchPhase::MatchOver { winner }) => {
                let text = if winner == self.me {
                    tr("Victoire !", "Victory!").to_string()
                } else if self.players() == 2 {
                    tr("Defaite", "Defeat").to_string()
                } else {
                    format!(
                        "{} {}",
                        self.name(winner),
                        tr("gagne le match", "wins the match")
                    )
                };
                // Sous le résumé du dernier tour.
                let color = render::player_color(winner);
                render::centered_text(&text, screen_height() * 0.36, 64.0, color);
                // Un clic, et place à la fête du gagnant.
                let line = mobile::pick(
                    tr(
                        "Touche l'ecran pour continuer",
                        "Tap the screen to continue",
                    ),
                    tr("Clique pour continuer", "Click to continue"),
                );
                render::centered_text(line, screen_height() * 0.36 + 56.0, 26.0, render::QUIET);
            }
            (Phase::Gone, _) => {
                render::centered_text(&self.gone, screen_height() * 0.3, 44.0, render::ACCENT);
                let c = screen_width() / 2.0;
                if render::button(tr("Menu", "Menu"), vec2(c, screen_height() * 0.42), 220.0) {
                    return Outcome::BackToMenu;
                }
            }
            _ => {}
        }
        Outcome::Continue
    }

    /// Écran de victoire : le gagnant sur le podium, les autres archers du
    /// match et une foule de petits archers qui le fêtent.
    fn draw_victory(&mut self, age: f32) -> Outcome {
        set_default_camera();
        let MatchPhase::MatchOver { winner } = self.game.phase else {
            return Outcome::Continue;
        };
        let guest = |i: usize| victory::Guest {
            color: render::player_color(i),
            character: self.characters.get(i).copied().unwrap_or_default(),
            name: self.name(i),
            scarecrow: self.is_scarecrow(i),
        };
        let others: Vec<_> = (0..self.players())
            .filter(|&i| i != winner)
            .map(guest)
            .collect();
        victory::draw(&guest(winner), &others, age);

        let title = if winner == self.me {
            tr("Victoire !", "Victory!").to_string()
        } else {
            format!("{} {}", self.name(winner), tr("gagne !", "wins!"))
        };
        let h = screen_height();
        render::centered_text(&title, h * 0.16, 72.0, render::player_color(winner));
        // Score final, chaque nom dans sa couleur.
        let scores = &self.game.scores;
        let spans: Vec<(String, Color)> = (0..self.players())
            .flat_map(|i| {
                let gap = if i == 0 { "" } else { "    " };
                [
                    (format!("{gap}{}", self.name(i)), render::player_color(i)),
                    (format!(" {}", scores[i]), render::INK),
                ]
            })
            .collect();
        render::centered_spans(&spans, h * 0.16 + 48.0, 30.0);
        // Pas de revanche : un clic, et tout le monde se retrouve au salon.
        let line = if self.leaving {
            tr("Retour au salon...", "Back to the room...")
        } else {
            mobile::pick(
                tr(
                    "Touche l'ecran pour revenir au salon",
                    "Tap the screen to go back to the room",
                ),
                tr(
                    "Clique pour revenir au salon",
                    "Click to go back to the room",
                ),
            )
        };
        render::centered_text(line, h * 0.16 + 86.0, 24.0, render::QUIET);
        if self.menu {
            return self.draw_menu();
        }
        Outcome::Continue
    }

    /// Menu pause : reprendre, revenir au salon (tout le monde, en ligne),
    /// ou quitter vers le menu principal.
    fn draw_menu(&mut self) -> Outcome {
        let online = self.is_online();
        let c = vec2(screen_width() / 2.0, screen_height() * 0.5);
        let rows = 4.0;
        // En ligne, une ligne de plus pour expliquer le retour au salon.
        let extra = if online { 34.0 } else { 0.0 };
        let (w, h) = (720.0, 150.0 + rows * 76.0 + extra);
        let top = c.y - h / 2.0;
        // Opaque : une couleur transparente laisserait voir la page blanche.
        draw_rectangle(c.x - w / 2.0, top, w, h, render::BACKGROUND);
        draw_rectangle_lines(c.x - w / 2.0, top, w, h, 3.0, render::INK);
        render::centered_text(tr("Pause", "Pause"), top + 56.0, 44.0, render::INK);
        let note = if online {
            tr(
                "La partie continue pendant ce temps",
                "The game goes on meanwhile",
            )
        } else {
            mobile::pick("", tr("Echap : reprendre", "Esc: resume"))
        };
        render::centered_text(note, top + 90.0, 20.0, render::QUIET);
        let mut y = top + 140.0;
        if render::button(tr("Reprendre", "Resume"), vec2(c.x, y), 360.0) {
            self.menu = false;
        }
        y += 76.0;
        let sound = if sound::muted() {
            tr("Son : coupe", "Sound: off")
        } else {
            tr("Son : actif", "Sound: on")
        };
        if render::button(sound, vec2(c.x, y), 360.0) {
            sound::set_muted(!sound::muted());
        }
        y += 76.0;
        let label = if self.room_asked {
            tr("Retour au salon...", "Back to the room...")
        } else if online {
            tr("Retour au salon", "Back to the room")
        } else {
            tr("Reglages", "Settings")
        };
        if render::button(label, vec2(c.x, y), 360.0) {
            match self.online_mut() {
                // Le serveur arrête le match et renvoie le salon à tous.
                Some(online) => {
                    online.net.send(&ClientMsg::BackToRoom);
                    self.room_asked = true;
                }
                None => return Outcome::Settings,
            }
        }
        y += 76.0;
        if render::button(tr("Quitter", "Quit"), vec2(c.x, y), 360.0) {
            return Outcome::BackToMenu;
        }
        if online {
            render::centered_text(
                tr(
                    "Retour au salon : tout le monde y revient, pour changer les reglages",
                    "Back to the room: everyone goes back there to change the settings",
                ),
                top + h - 26.0,
                20.0,
                render::QUIET,
            );
        }
        Outcome::Continue
    }

    /// Au doigt, le bouton « Menu » du coin, qui ouvre le menu pause (la
    /// fin de match et la déconnexion ont déjà leurs boutons, le menu ouvert
    /// a « Reprendre »).
    fn shows_back(&self) -> bool {
        !self.menu
            && !matches!(
                self.phase,
                Phase::Over | Phase::Victory { .. } | Phase::Gone
            )
    }

    /// Barre de chrono qui se vide.
    fn draw_timer(&self) {
        let left = match &self.opponent {
            Opponent::Ai { .. } => self.game.prep_remaining(&self.cfg),
            Opponent::Online(o) => o.prep_left.max(0.0),
        };
        let frac = left / self.cfg.prep_time;
        let (w, h) = (screen_width() * 0.4, 8.0);
        let x = (screen_width() - w) / 2.0;
        draw_rectangle(x, 84.0, w, h, Color::new(0.0, 0.0, 0.0, 0.1));
        draw_rectangle(x, 84.0, w * frac.clamp(0.0, 1.0), h, render::ACCENT);
        if let Opponent::Online(o) = &self.opponent {
            let ready = o.opponent_ready.iter().filter(|&&r| r).count();
            if self.players() == 2 && ready > 0 {
                render::centered_text(
                    tr("Adversaire pret", "Opponent ready"),
                    112.0,
                    20.0,
                    render::QUIET,
                );
            } else if self.players() > 2 {
                let others = (0..self.players())
                    .filter(|&i| i != self.me && self.game.world.archers[i].is_alive())
                    .count();
                render::centered_text(
                    &format!(
                        "{} {ready} / {others}",
                        tr("Adversaires prets :", "Opponents ready:")
                    ),
                    112.0,
                    20.0,
                    render::QUIET,
                );
            }
        }
    }

    /// Les joueurs coupés ou partis, sous la carte et le mode ; et notre
    /// propre coupure, en grand.
    fn draw_links(&self) {
        if self.phase == Phase::Gone {
            return;
        }
        let mut y = 150.0;
        for i in (0..self.players()).filter(|&i| i != self.me) {
            let what = match self.link(i) {
                Link::Online => continue,
                Link::Away => tr("a perdu la connexion", "lost connection"),
                Link::Left => tr("a quitté la partie", "left the game"),
            };
            render::broken_link(vec2(33.0, y - 7.0), 24.0, render::ACCENT);
            let line = format!("{} {what}", self.name(i));
            render::text(&line, 54.0, y, 21.0, render::ACCENT);
            y += 30.0;
        }
        if self.link(self.me) == Link::Away {
            let text = tr(RECONNECTING.0, RECONNECTING.1);
            let at = screen_height() * 0.84;
            render::centered_text(text, at, 30.0, render::ACCENT);
            let half = render::measure(text, 30.0).width / 2.0;
            let icon = vec2(screen_width() / 2.0 - half - 28.0, at - 10.0);
            render::broken_link(icon, 34.0, render::ACCENT);
        }
    }

    /// Carte et mode de jeu (en haut à gauche) et vent de la manche (en haut à droite).
    fn draw_mechanics(&self) {
        // La carte jouée : en aléatoire, celle tirée pour cette manche.
        let map = self.flight.world.map;
        let map_line = if self.cfg.map == MapKind::Random {
            format!(
                "{} {} {}",
                tr("Carte :", "Map:"),
                tr_fr(map.name()),
                tr("(aleatoire)", "(random)")
            )
        } else {
            format!("{} {}", tr("Carte :", "Map:"), tr_fr(map.name()))
        };
        let mode_line = format!(
            "{} {}",
            tr("Mode :", "Mode:"),
            tr_fr(self.rules().mode().name())
        );
        for (i, line) in [map_line, mode_line].iter().enumerate() {
            render::text(line, 20.0, 32.0 + i as f32 * 26.0, 21.0, render::QUIET);
        }
        let world = &self.flight.world;
        if self.cfg.crescendo_every > 0 {
            // Crescendo : autant de petites flèches que de flèches par tir,
            // et dans combien de tirs on en aura une de plus.
            let spread = world.spread.max(1);
            let w = render::arrow_count(spread, self.next_kind(), vec2(20.0, 70.0), 44.0);
            // Pendant la visée seulement : en vol, le tour est déjà compté.
            let aiming = matches!(self.phase, Phase::Aiming | Phase::WaitTurn);
            if aiming && spread < self.cfg.crescendo_max {
                let every = self.cfg.crescendo_every;
                let left = every - self.game.turn % every;
                let label = if crate::i18n::english() {
                    format!("+1 in {left} shot{}", if left > 1 { "s" } else { "" })
                } else {
                    format!("+1 dans {left} tir{}", if left > 1 { "s" } else { "" })
                };
                render::text(&label, 20.0 + w + 14.0, 100.0, 20.0, render::QUIET);
            }
        }
        if world.wind_max > 0.0 {
            render::wind(
                world.wind,
                world.wind_max,
                vec2(screen_width() - 16.0, 16.0),
            );
        }
    }

    fn headline(&self) -> String {
        let r = &self.recap;
        let dmg = |i: usize| r.damage.get(i).copied().unwrap_or(0);
        let hurt: Vec<usize> = (0..self.players()).filter(|&i| dmg(i) > 0).collect();
        if hurt.is_empty() {
            return if r.collided {
                tr("Les fleches se sont percutees !", "The arrows collided!").into()
            } else if self.players() == 2 {
                tr("Rate des deux cotes", "Both missed").into()
            } else {
                tr("Personne n'est touche", "Nobody was hit").into()
            };
        }
        if self.players() == 2 {
            return match (dmg(self.them) > 0, dmg(self.me) > 0) {
                (true, true) => tr("Touches tous les deux !", "Both hit!").into(),
                (true, false) => {
                    if crate::i18n::english() {
                        format!("Hit! {} loses {} HP", self.them_name(), dmg(self.them))
                    } else {
                        format!("Touche ! {} perd {} PV", self.them_name(), dmg(self.them))
                    }
                }
                _ => format!(
                    "{} -{} {}",
                    tr("Tu es touche :", "You are hit:"),
                    dmg(self.me),
                    tr("PV", "HP")
                ),
            };
        }
        let list: Vec<String> = hurt
            .iter()
            .map(|&i| format!("{} -{}", self.name(i), dmg(i)))
            .collect();
        format!("{} {}", tr("Touches :", "Hit:"), list.join(", "))
    }

    fn detail(&self) -> Option<String> {
        let r = &self.recap;
        // Déjà mort au début du tour : il ne pouvait pas tirer, rien à dire de sa flèche.
        if r.hp_before.get(self.me) == Some(&0) {
            return None;
        }
        if let Some(kind) = r.won {
            return Some(format!(
                "{} {}",
                tr(
                    "Ballon perce : ta prochaine fleche est",
                    "Balloon popped: your next arrow is"
                ),
                tr_fr(kind.name())
            ));
        }
        if r.collided || r.damage.get(self.them).copied().unwrap_or(0) > 0 {
            return None;
        }
        if let Some(prey) = r.prey {
            let text = match prey {
                AnimalKind::Rabbit => tr("Ta fleche a touche un lapin", "Your arrow hit a rabbit"),
                AnimalKind::Bird => tr("Ta fleche a touche un oiseau", "Your arrow hit a bird"),
                AnimalKind::Bat => tr(
                    "Ta fleche a touche une chauve-souris",
                    "Your arrow hit a bat",
                ),
                AnimalKind::Gull => {
                    tr("Ta fleche a touche une mouette", "Your arrow hit a seagull")
                }
                AnimalKind::Fish => tr(
                    "Ta fleche a touche un poisson volant",
                    "Your arrow hit a flying fish",
                ),
                AnimalKind::Mouse => tr(
                    "Ta fleche a touche une souris mecanique",
                    "Your arrow hit a clockwork mouse",
                ),
                AnimalKind::Sheep => tr("Ta fleche a touche un mouton", "Your arrow hit a sheep"),
                AnimalKind::Marmot => {
                    tr("Ta fleche a touche une marmotte", "Your arrow hit a marmot")
                }
            };
            return Some(text.to_string());
        }
        if r.me_fired && r.drowned {
            let text = tr(
                "Plouf ! Ta fleche est tombee dans la mare",
                "Splash! Your arrow fell into the pond",
            );
            return Some(text.to_string());
        }
        if !r.me_fired {
            return Some(tr("Tu n'as pas tire a temps", "You did not shoot in time").to_string());
        }
        if r.space {
            return Some(match r.away {
                Some(d) if crate::i18n::english() => {
                    format!("Your arrow landed {:.0} m from the target", d)
                }
                Some(d) => format!("Ta fleche est tombee a {:.0} m de la cible", d),
                None => tr(
                    "Ta fleche s'est perdue dans le vide",
                    "Your arrow was lost in the void",
                )
                .to_string(),
            });
        }
        Some(match r.miss {
            Some(d) if d < 0.0 => format!(
                "{} {:.0} m",
                tr("Ta fleche : trop courte de", "Your arrow: short by"),
                -d
            ),
            Some(d) => format!(
                "{} {:.0} m",
                tr("Ta fleche : trop longue de", "Your arrow: long by"),
                d
            ),
            None => tr(
                "Ta fleche est sortie de la carte",
                "Your arrow left the map",
            )
            .to_string(),
        })
    }
}

/// Le message qui ouvre ce tour.
fn prepare(open: OpenTurn) -> ServerMsg {
    let OpenTurn { round, turn, ms } = open;
    ServerMsg::Prepare { round, turn, ms }
}

/// Aide en bas de l'écran.
fn hint(text: &str) {
    render::text(text, 20.0, screen_height() - 18.0, 21.0, render::QUIET);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ballistic_core::best_shot;

    #[test]
    fn score_waits_for_the_arrows_to_land() {
        let view = View {
            center: Vec2::ZERO,
            width: 40.0,
        };
        let mut duel = Duel::vs_ai(5, Settings::default(), Character::ALL[0], view);
        duel.game.world.archers[1].hp = 1;
        let shot = best_shot(&duel.game.world, 0, 1, &duel.cfg);
        duel.game.submit(0, shot);
        duel.execute_turn(&[Some(shot), None]);
        // Le match connaît déjà le gagnant, l'écran pas encore.
        assert_eq!(duel.game.scores, vec![1, 0]);

        let mut frames = 0;
        while duel.phase == Phase::Executing {
            assert_eq!(duel.shown_scores, vec![0, 0]);
            duel.update_flight(1.0 / 60.0);
            frames += 1;
        }
        assert!(frames > 10, "le vol n'a pas été montré");
        assert_eq!(duel.shown_scores, vec![1, 0]);
    }

    /// Trois joueurs, le premier (nous) ne tire pas.
    fn turn_without_my_shot(my_hp: u8) -> Duel {
        let view = View {
            center: Vec2::ZERO,
            width: 40.0,
        };
        let mut duel = Duel::vs_ai(5, Settings::default(), Character::ALL[0], view);
        duel.cfg.players = 3;
        duel.game = Match::new(5, &duel.cfg);
        duel.game.world.archers[0].hp = my_hp;
        duel.execute_turn(&[None, None, None]);
        duel
    }

    #[test]
    fn dead_player_is_not_told_he_shot_too_late() {
        assert_eq!(turn_without_my_shot(0).detail(), None);
    }

    #[test]
    fn living_player_is_told_he_shot_too_late() {
        assert!(turn_without_my_shot(1).detail().is_some());
    }
}
