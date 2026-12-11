//! Partie à deux archers, contre l'IA ou en ligne.
//!
//! L'affichage est le même dans les deux cas. Seul l'adversaire change :
//! - contre l'IA, le client fait tourner le `Match` lui-même ;
//! - en ligne, le serveur décide du chrono et envoie les tirs. Le client
//!   rejoue alors le tour sur son `Match`, la simulation étant déterministe.

use crate::aim::Aim;
use crate::flight::Flight;
use crate::net::{Net, NetState};
use crate::render;
use crate::view::View;
use ballistic_core::{
    Ai, ArrowState, Config, Event, Match, Phase as MatchPhase, Rules, Shot, Vec2 as V,
};
use ballistic_proto::{timing, ClientMsg, ServerMsg};
use macroquad::prelude::*;
use std::collections::VecDeque;

/// Durée du clignotement d'un archer touché (s).
const FLASH_DURATION: f32 = 0.6;
/// Durée de l'animation d'apparition d'un marqueur d'impact (s).
const IMPACT_GROW: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Vue d'ensemble au début d'une manche.
    Intro {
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
    /// En ligne : l'adversaire est parti ou la connexion est perdue.
    Gone {
        message: &'static str,
    },
}

/// Ce que la partie demande à l'application.
pub enum Outcome {
    Continue,
    BackToMenu,
    Restart,
}

/// L'adversaire : l'IA locale, ou un joueur derrière le serveur.
enum Opponent {
    Ai {
        ai: Ai,
        /// Tir de l'IA pour le tour en cours, choisi au début de la préparation.
        shot: Option<Shot>,
    },
    Online(Box<Online>),
}

struct Online {
    net: Net,
    /// Messages reçus pas encore traités, avec leur heure d'arrivée.
    inbox: VecDeque<(f64, ServerMsg)>,
    /// Temps restant au chrono du tour (s), d'après le serveur.
    prep_left: f32,
    /// L'adversaire a tiré ce tour-ci.
    opponent_ready: bool,
    /// Revanche demandée.
    rematch_sent: bool,
    /// Mécaniques du match, choisies dans le salon (gardées pour la revanche).
    rules: Rules,
}

pub struct Duel {
    cfg: Config,
    game: Match,
    /// Notre archer (0 = gauche, 1 = droite) et celui d'en face.
    me: usize,
    them: usize,
    opponent: Opponent,
    flight: Flight,
    phase: Phase,
    aim: Aim,
    pub view: View,
    /// Contre l'IA : temps réel pas encore converti en pas de chrono (s).
    prep_accumulator: f32,
    /// Clignotement restant (s) pour chaque archer touché.
    flash: [f32; 2],
    /// Impacts du tour : position, couleur, âge (s).
    impacts: Vec<(V, Color, f32)>,
    /// Ce qui s'est passé pendant le dernier tour.
    recap: Recap,
}

/// Résumé d'un tour, affiché pendant la pause qui suit.
#[derive(Debug, Clone, Copy, Default)]
struct Recap {
    me_fired: bool,
    collided: bool,
    /// `hit[i]` : l'archer `i` a été touché.
    hit: [bool; 2],
    /// Écart de notre flèche à l'adversaire le long du tir (m) : négatif =
    /// trop court, positif = trop long. `None` si elle n'est pas retombée au sol.
    miss: Option<f32>,
}

impl Duel {
    /// Partie contre l'IA : le joueur est à gauche.
    pub fn vs_ai(seed: u64, view: View) -> Self {
        let opponent = Opponent::Ai {
            ai: Ai::new(seed ^ 0x5EED),
            shot: None,
        };
        Self::new(seed, 0, opponent, Config::default(), view)
    }

    /// Partie en ligne, après le message `Start` du serveur. `inbox` contient
    /// les messages déjà reçus après `Start`.
    pub fn online(
        net: Net,
        seed: u64,
        you: usize,
        rules: Rules,
        inbox: Vec<ServerMsg>,
        view: View,
    ) -> Self {
        let now = get_time();
        let opponent = Opponent::Online(Box::new(Online {
            net,
            inbox: inbox.into_iter().map(|m| (now, m)).collect(),
            prep_left: 0.0,
            opponent_ready: false,
            rematch_sent: false,
            rules,
        }));
        Self::new(seed, you.min(1), opponent, rules.config(), view)
    }

    fn new(seed: u64, me: usize, opponent: Opponent, cfg: Config, view: View) -> Self {
        let game = Match::new(seed, &cfg);
        let flight = Flight::new(game.world.clone());
        Self {
            cfg,
            game,
            me,
            them: 1 - me,
            opponent,
            flight,
            phase: Phase::Intro {
                remaining: timing::INTRO,
            },
            aim: Aim::default(),
            view,
            prep_accumulator: 0.0,
            flash: [0.0; 2],
            impacts: Vec::new(),
            recap: Recap::default(),
        }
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

    fn them_name(&self) -> &'static str {
        if self.is_online() {
            "L'adversaire"
        } else {
            "L'IA"
        }
    }

    pub fn update(&mut self, frame_dt: f32) -> Outcome {
        if is_key_pressed(KeyCode::Escape) && !self.aim.dragging() {
            return Outcome::BackToMenu;
        }
        for f in &mut self.flash {
            *f = (*f - frame_dt).max(0.0);
        }
        for (_, _, age) in &mut self.impacts {
            *age += frame_dt;
        }
        self.receive();

        match self.phase {
            Phase::Intro { remaining } => {
                let remaining = remaining - frame_dt;
                self.phase = if remaining <= 0.0 || is_mouse_button_pressed(MouseButton::Left) {
                    self.next_turn()
                } else {
                    Phase::Intro { remaining }
                };
            }
            Phase::WaitServer => self.wait_server(),
            Phase::Aiming => self.update_aiming(frame_dt),
            Phase::WaitTurn => self.wait_turn(),
            Phase::Executing => self.update_flight(frame_dt),
            Phase::Recap { remaining } => {
                let remaining = remaining - frame_dt;
                self.phase = if remaining <= 0.0 || is_mouse_button_pressed(MouseButton::Left) {
                    self.next_turn()
                } else {
                    Phase::Recap { remaining }
                };
            }
            Phase::Banner { remaining } => {
                let remaining = remaining - frame_dt;
                if remaining <= 0.0 {
                    self.game.next_round(&self.cfg);
                    if let Opponent::Ai { ai, .. } = &mut self.opponent {
                        ai.new_round();
                    }
                    self.flight.reset(self.game.world.clone());
                    self.impacts.clear();
                    self.phase = Phase::Intro {
                        remaining: timing::INTRO,
                    };
                } else {
                    self.phase = Phase::Banner { remaining };
                }
            }
            Phase::Over => self.wait_rematch(),
            Phase::Gone { .. } => {}
        }

        let goal = match self.phase {
            Phase::Aiming | Phase::WaitTurn => View::aiming(&self.flight.world, self.me, &self.cfg),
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
        let mut gone = None;
        for msg in online.net.poll() {
            match msg {
                ServerMsg::OpponentLeft => gone = Some("Ton adversaire est parti"),
                ServerMsg::OpponentReady => online.opponent_ready = true,
                other => online.inbox.push_back((now, other)),
            }
        }
        if gone.is_none() && online.net.state() == NetState::Lost {
            gone = Some("Connexion au serveur perdue");
        }
        if let Some(message) = gone {
            if !matches!(self.phase, Phase::Gone { .. }) {
                self.phase = Phase::Gone { message };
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
        let Some((at, ServerMsg::Prepare { ms, .. })) = online.inbox.front().cloned() else {
            // Autre message en tête (ne devrait pas arriver) : on le jette.
            if online.inbox.front().is_some() {
                online.inbox.pop_front();
            }
            return;
        };
        online.inbox.pop_front();
        // Le chrono a déjà tourné depuis la réception du message.
        online.prep_left = ms as f32 / 1000.0 - (now - at) as f32;
        online.opponent_ready = false;
        self.start_preparation();
        self.phase = Phase::Aiming;
    }

    /// Début d'un tour : l'IA choisit son tir tout de suite, sans voir celui du joueur.
    fn start_preparation(&mut self) {
        self.prep_accumulator = 0.0;
        self.aim = Aim::default();
        self.impacts.clear();
        self.recap = Recap::default();
        let (world, me, them, cfg) = (&self.game.world, self.me, self.them, &self.cfg);
        if let Opponent::Ai { ai, shot } = &mut self.opponent {
            *shot = Some(ai.choose(world, them, me, cfg));
        }
    }

    fn update_aiming(&mut self, frame_dt: f32) {
        let released = self.aim.update();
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
                    online.net.send(&ClientMsg::Shot { shot: shot.into() });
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

        self.flight.reset(before);
        for (owner, shot) in shots.iter().enumerate() {
            if let Some(shot) = shot {
                if self.flight.world.archers[owner].is_alive() {
                    self.flight.fire(owner, *shot, &self.cfg);
                }
            }
        }
        self.recap.me_fired = shots.get(self.me).copied().flatten().is_some();
        self.phase = Phase::Executing;
    }

    fn update_flight(&mut self, frame_dt: f32) {
        for event in self.flight.update(frame_dt, &self.cfg) {
            match event {
                Event::HitArcher { archer, at, .. } => {
                    self.flash[archer] = FLASH_DURATION;
                    self.recap.hit[archer] = true;
                    self.impacts.push((at, render::ACCENT, 0.0));
                }
                Event::ArrowsCollided { at, .. } => {
                    self.recap.collided = true;
                    self.impacts.push((at, render::INK, 0.0));
                }
                _ => {}
            }
        }
        if self.flight.is_idle() {
            self.flight.world.end_turn();
            self.recap.miss = self.miss();
            self.phase = match self.game.phase {
                MatchPhase::Preparing => Phase::Recap {
                    remaining: timing::RECAP,
                },
                MatchPhase::RoundOver { .. } => Phase::Banner {
                    remaining: timing::BANNER,
                },
                MatchPhase::MatchOver { .. } => Phase::Over,
            };
        }
    }

    /// En ligne, match fini : un nouveau `Start` lance la revanche.
    fn wait_rematch(&mut self) {
        let Some(online) = self.online_mut() else {
            return;
        };
        let Some((
            _,
            ServerMsg::Start {
                seed,
                you,
                mechanics,
            },
        )) = online.inbox.pop_front()
        else {
            return;
        };
        let Opponent::Online(online) = std::mem::replace(
            &mut self.opponent,
            Opponent::Ai {
                ai: Ai::new(0),
                shot: None,
            },
        ) else {
            return;
        };
        let rest: Vec<ServerMsg> = online.inbox.into_iter().map(|(_, m)| m).collect();
        let rules = Rules::from_ids(&mechanics);
        *self = Self::online(online.net, seed, you, rules, rest, self.view);
    }

    /// Où est retombée notre flèche par rapport à l'adversaire, le long du tir.
    fn miss(&self) -> Option<f32> {
        let world = &self.flight.world;
        let arrow = world.arrows.iter().rev().find(|a| a.owner == self.me)?;
        if arrow.state != ArrowState::Stuck {
            return None;
        }
        let (me, them) = (world.archers[self.me].pos, world.archers[self.them].pos);
        let toward = (them.x - me.x).signum();
        Some((arrow.pos.x - them.x) * toward)
    }

    pub fn draw(&mut self) -> Outcome {
        let world = &self.flight.world;
        set_camera(&self.view.camera());
        let px = self.view.width / screen_width().max(1.0);
        render::terrain(world);
        for (_, trail) in &self.flight.trails {
            render::trail(trail, px);
        }
        render::arrows(&self.flight.displayed_arrows(&self.cfg), &self.cfg, px);
        for &(at, color, age) in &self.impacts {
            render::impact(at, color, age / IMPACT_GROW, px);
        }
        if self.cfg.aim_preview && self.phase == Phase::Aiming {
            if let Some(shot) = self.aim.current().filter(|s| s.power > 0.0) {
                render::preview(&world.predict(self.me, shot, &self.cfg), px);
            }
        }
        for (i, archer) in world.archers.iter().enumerate() {
            let shot = match self.phase {
                Phase::Aiming if i == self.me => self.aim.current(),
                Phase::WaitTurn if i == self.me => self.game.shots[i],
                _ => None,
            };
            let color = if !archer.is_alive() {
                render::QUIET
            } else if self.flash[i] > 0.0 && (self.flash[i] * 10.0) as i32 % 2 == 0 {
                render::ACCENT
            } else {
                render::INK
            };
            render::archer(archer, &self.cfg, shot, color, px);
            render::hp_pips(archer, &self.cfg, px);
        }

        set_default_camera();
        self.draw_hud()
    }

    fn draw_hud(&mut self) -> Outcome {
        let scores = &self.game.scores;
        let them_short = if self.is_online() { "Adversaire" } else { "IA" };
        render::centered_text(
            &format!(
                "Toi  {}  -  {}  {}",
                scores[self.me], scores[self.them], them_short
            ),
            40.0,
            34.0,
            render::INK,
        );
        render::centered_text(
            &format!(
                "Manche {}   (premier a {} manches)",
                self.game.round + 1,
                self.cfg.rounds_to_win
            ),
            68.0,
            20.0,
            render::QUIET,
        );

        if matches!(self.phase, Phase::Aiming | Phase::WaitTurn) {
            self.draw_timer();
        }
        self.draw_mechanics();
        if self.phase == Phase::Aiming {
            hint("Clic + glisser vers l'arriere pour viser, relacher pour tirer.   Echap : menu");
        }
        if self.phase == Phase::WaitTurn {
            render::centered_text(
                "En attente de l'adversaire...",
                screen_height() * 0.2,
                28.0,
                render::QUIET,
            );
        }
        if self.phase == Phase::WaitServer {
            hint("En attente de l'adversaire...");
        }

        // Le résumé du dernier tour, et en ligne pendant l'attente du tour suivant
        // (sauf en début de manche, où il n'y a pas encore de tour).
        let waiting_after_turn = self.phase == Phase::WaitServer && self.game.turn > 0;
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
            hint("Clic : continuer");
        }

        match (self.phase, self.game.phase) {
            (Phase::Banner { .. }, MatchPhase::RoundOver { winner }) => {
                let text = match winner {
                    Some(w) if w == self.me => "Manche gagnee !",
                    Some(_) => "Manche perdue",
                    None => "Manche nulle",
                };
                render::centered_text(text, screen_height() * 0.3, 56.0, render::ACCENT);
            }
            (Phase::Over, MatchPhase::MatchOver { winner }) => {
                let text = if winner == self.me {
                    "Victoire !"
                } else {
                    "Defaite"
                };
                render::centered_text(text, screen_height() * 0.28, 64.0, render::ACCENT);
                let c = screen_width() / 2.0;
                let y = screen_height() * 0.42;
                let me_waiting = matches!(self.online_mut(), Some(o) if o.rematch_sent);
                if me_waiting {
                    render::centered_text(
                        "Revanche demandee, en attente de l'adversaire...",
                        y - 40.0,
                        24.0,
                        render::QUIET,
                    );
                }
                if !me_waiting && render::button("Revanche", vec2(c - 130.0, y), 220.0) {
                    match self.online_mut() {
                        Some(online) => {
                            online.net.send(&ClientMsg::Rematch);
                            online.rematch_sent = true;
                        }
                        None => return Outcome::Restart,
                    }
                }
                if render::button("Menu", vec2(c + 130.0, y), 220.0) {
                    return Outcome::BackToMenu;
                }
            }
            (Phase::Gone { message }, _) => {
                render::centered_text(message, screen_height() * 0.3, 44.0, render::ACCENT);
                let c = screen_width() / 2.0;
                if render::button("Menu", vec2(c, screen_height() * 0.42), 220.0) {
                    return Outcome::BackToMenu;
                }
            }
            _ => {}
        }
        Outcome::Continue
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
            if o.opponent_ready {
                render::centered_text("Adversaire pret", 112.0, 20.0, render::QUIET);
            }
        }
    }

    /// Mécaniques actives (en haut à gauche) et vent de la manche (en haut à droite).
    fn draw_mechanics(&self) {
        if let Opponent::Online(o) = &self.opponent {
            for (i, m) in o.rules.enabled().enumerate() {
                draw_text(m.name(), 20.0, 30.0 + i as f32 * 22.0, 20.0, render::QUIET);
            }
        }
        if self.cfg.wind_max > 0.0 {
            render::wind(
                self.flight.world.wind,
                self.cfg.wind_max,
                vec2(screen_width() - 110.0, 34.0),
            );
        }
    }

    fn headline(&self) -> String {
        let r = &self.recap;
        match (r.collided, r.hit[self.them], r.hit[self.me]) {
            (true, false, false) => "Les fleches se sont percutees !".into(),
            (_, true, true) => "Touches tous les deux !".into(),
            (_, true, false) => format!("Touche ! {} perd 1 PV", self.them_name()),
            (_, false, true) => "Tu es touche : -1 PV".into(),
            (false, false, false) => "Rate des deux cotes".into(),
        }
    }

    fn detail(&self) -> Option<String> {
        let r = &self.recap;
        if r.collided || r.hit[self.them] {
            return None;
        }
        if !r.me_fired {
            return Some("Tu n'as pas tire a temps".to_string());
        }
        Some(match r.miss {
            Some(d) if d < 0.0 => format!("Ta fleche : trop courte de {:.0} m", -d),
            Some(d) => format!("Ta fleche : trop longue de {:.0} m", d),
            None => "Ta fleche est sortie de la carte".to_string(),
        })
    }
}

/// Aide en bas de l'écran.
fn hint(text: &str) {
    draw_text(text, 20.0, screen_height() - 18.0, 20.0, render::QUIET);
}
