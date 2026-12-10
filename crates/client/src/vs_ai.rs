//! Partie contre l'IA : le joueur est l'archer de gauche, l'IA celui de droite.

use crate::aim::Aim;
use crate::flight::Flight;
use crate::render;
use crate::view::View;
use ballistic_core::{Ai, ArrowState, Config, Event, Match, Phase as MatchPhase, Shot, Vec2 as V};
use macroquad::prelude::*;

const PLAYER: usize = 0;
const AI: usize = 1;
/// Durée de la vue d'ensemble au début d'une manche (s).
const INTRO_DURATION: f32 = 1.5;
/// Durée du bandeau de fin de manche (s).
const BANNER_DURATION: f32 = 2.2;
/// Durée du clignotement d'un archer touché (s).
const FLASH_DURATION: f32 = 0.6;
/// Pause après un tour pour voir ce qui s'est passé (s), passable au clic.
const RECAP_DURATION: f32 = 2.0;
/// Durée de l'animation d'apparition d'un marqueur d'impact (s).
const IMPACT_GROW: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Intro { remaining: f32 },
    Aiming,
    Executing,
    Recap { remaining: f32 },
    Banner { remaining: f32 },
    Over,
}

/// Ce que la partie demande à l'application.
pub enum Outcome {
    Continue,
    BackToMenu,
    Restart,
}

pub struct VsAi {
    cfg: Config,
    game: Match,
    ai: Ai,
    /// Tir de l'IA pour le tour en cours, choisi au début de la préparation.
    ai_shot: Option<Shot>,
    flight: Flight,
    phase: Phase,
    aim: Aim,
    pub view: View,
    /// Temps réel pas encore converti en pas de chrono (s).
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
    player_fired: bool,
    collided: bool,
    /// `hit[i]` : l'archer `i` a été touché.
    hit: [bool; 2],
    /// Écart de la flèche du joueur à l'IA le long du tir (m) : négatif =
    /// trop court, positif = trop long. `None` si elle n'est pas retombée au sol.
    player_miss: Option<f32>,
}

impl Recap {
    fn headline(&self) -> &'static str {
        match (self.collided, self.hit[AI], self.hit[PLAYER]) {
            (true, false, false) => "Les fleches se sont percutees !",
            (_, true, true) => "Touches tous les deux !",
            (_, true, false) => "Touche ! L'IA perd 1 PV",
            (_, false, true) => "Tu es touche : -1 PV",
            (false, false, false) => "Rate des deux cotes",
        }
    }

    fn detail(&self) -> Option<String> {
        if self.collided || self.hit[AI] {
            return None;
        }
        if !self.player_fired {
            return Some("Tu n'as pas tire a temps".to_string());
        }
        Some(match self.player_miss {
            Some(d) if d < 0.0 => format!("Ta fleche : trop courte de {:.0} m", -d),
            Some(d) => format!("Ta fleche : trop longue de {:.0} m", d),
            None => "Ta fleche est sortie de la carte".to_string(),
        })
    }
}

impl VsAi {
    pub fn new(seed: u64, view: View) -> Self {
        let cfg = Config::default();
        let game = Match::new(seed, &cfg);
        let flight = Flight::new(game.world.clone());
        Self {
            cfg,
            ai: Ai::new(seed ^ 0x5EED),
            ai_shot: None,
            flight,
            game,
            phase: Phase::Intro {
                remaining: INTRO_DURATION,
            },
            aim: Aim::default(),
            view,
            prep_accumulator: 0.0,
            flash: [0.0; 2],
            impacts: Vec::new(),
            recap: Recap::default(),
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

        match self.phase {
            Phase::Intro { remaining } => {
                let remaining = remaining - frame_dt;
                self.phase = if remaining <= 0.0 || is_mouse_button_pressed(MouseButton::Left) {
                    self.start_preparation();
                    Phase::Aiming
                } else {
                    Phase::Intro { remaining }
                };
            }
            Phase::Aiming => self.update_aiming(frame_dt),
            Phase::Executing => {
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
                    self.recap.player_miss = self.player_miss();
                    self.phase = match self.game.phase {
                        MatchPhase::Preparing => Phase::Recap {
                            remaining: RECAP_DURATION,
                        },
                        MatchPhase::RoundOver { .. } => Phase::Banner {
                            remaining: BANNER_DURATION,
                        },
                        MatchPhase::MatchOver { .. } => Phase::Over,
                    };
                }
            }
            Phase::Recap { remaining } => {
                let remaining = remaining - frame_dt;
                self.phase = if remaining <= 0.0 || is_mouse_button_pressed(MouseButton::Left) {
                    self.start_preparation();
                    Phase::Aiming
                } else {
                    Phase::Recap { remaining }
                };
            }
            Phase::Banner { remaining } => {
                let remaining = remaining - frame_dt;
                if remaining <= 0.0 {
                    self.game.next_round(&self.cfg);
                    self.ai.new_round();
                    self.flight.reset(self.game.world.clone());
                    self.impacts.clear();
                    self.phase = Phase::Intro {
                        remaining: INTRO_DURATION,
                    };
                } else {
                    self.phase = Phase::Banner { remaining };
                }
            }
            Phase::Over => {}
        }

        let goal = match self.phase {
            Phase::Aiming => View::aiming(&self.flight.world, PLAYER, &self.cfg),
            _ => View::whole_map(&self.flight.world, &self.cfg),
        };
        self.view.approach(goal, frame_dt);
        Outcome::Continue
    }

    /// Début d'un tour : l'IA choisit son tir tout de suite, sans voir celui du joueur.
    fn start_preparation(&mut self) {
        self.prep_accumulator = 0.0;
        self.aim = Aim::default();
        self.impacts.clear();
        self.recap = Recap::default();
        self.ai_shot = Some(self.ai.choose(&self.game.world, AI, PLAYER, &self.cfg));
    }

    fn update_aiming(&mut self, frame_dt: f32) {
        if let Some(shot) = self.aim.update() {
            self.game.submit(PLAYER, shot);
        }
        if let Some(shot) = self.ai_shot {
            self.game.submit(AI, shot);
        }

        // Chrono : compté en pas de simulation, comme le fera le serveur.
        self.prep_accumulator += frame_dt;
        while self.prep_accumulator >= self.cfg.dt {
            self.prep_accumulator -= self.cfg.dt;
            self.game.tick();
        }

        if self.game.is_ready(&self.cfg) {
            // Chrono fini avant le relâcher : le dernier réglage part.
            if self.game.shots[PLAYER].is_none() {
                if let Some(shot) = self.aim.last().filter(|s| s.power > 0.0) {
                    self.game.submit(PLAYER, shot);
                }
            }
            self.execute_turn();
        }
    }

    /// Résout le tour dans le `Match`, puis rejoue l'animation sur une copie du
    /// monde d'avant le tour : la simulation est déterministe, le résultat est le même.
    fn execute_turn(&mut self) {
        let before = self.game.world.clone();
        let shots = self.game.shots.clone();
        self.game.resolve_turn(&self.cfg);

        self.flight.reset(before);
        for (owner, shot) in shots.iter().enumerate() {
            if let Some(shot) = shot {
                if self.flight.world.archers[owner].is_alive() {
                    self.flight.fire(owner, *shot, &self.cfg);
                }
            }
        }
        self.recap.player_fired = shots[PLAYER].is_some();
        self.phase = Phase::Executing;
    }

    /// Où est retombée la flèche du joueur par rapport à l'IA, le long du tir.
    fn player_miss(&self) -> Option<f32> {
        let world = &self.flight.world;
        let arrow = world.arrows.iter().rev().find(|a| a.owner == PLAYER)?;
        if arrow.state != ArrowState::Stuck {
            return None;
        }
        let (me, them) = (world.archers[PLAYER].pos, world.archers[AI].pos);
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
        for (i, archer) in world.archers.iter().enumerate() {
            let shot = match (self.phase, i) {
                (Phase::Aiming, PLAYER) => self.aim.current(),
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

    fn draw_hud(&self) -> Outcome {
        let scores = &self.game.scores;
        render::centered_text(
            &format!("Toi  {}  -  {}  IA", scores[PLAYER], scores[AI]),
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

        if self.phase == Phase::Aiming {
            // Barre de chrono qui se vide.
            let frac = self.game.prep_remaining(&self.cfg) / self.cfg.prep_time;
            let (w, h) = (screen_width() * 0.4, 8.0);
            let x = (screen_width() - w) / 2.0;
            draw_rectangle(x, 84.0, w, h, Color::new(0.0, 0.0, 0.0, 0.1));
            draw_rectangle(x, 84.0, w * frac.clamp(0.0, 1.0), h, render::ACCENT);
            draw_text(
                "Clic + glisser vers l'arriere pour viser, relacher pour tirer.   Echap : menu",
                20.0,
                screen_height() - 18.0,
                20.0,
                render::QUIET,
            );
        }

        if matches!(
            self.phase,
            Phase::Recap { .. } | Phase::Banner { .. } | Phase::Over
        ) {
            let y = screen_height() * 0.18;
            render::centered_text(self.recap.headline(), y, 40.0, render::INK);
            if let Some(detail) = self.recap.detail() {
                render::centered_text(&detail, y + 34.0, 24.0, render::QUIET);
            }
        }
        if let Phase::Recap { .. } = self.phase {
            draw_text(
                "Clic : continuer",
                20.0,
                screen_height() - 18.0,
                20.0,
                render::QUIET,
            );
        }

        match (self.phase, self.game.phase) {
            (Phase::Banner { .. }, MatchPhase::RoundOver { winner }) => {
                let text = match winner {
                    Some(PLAYER) => "Manche gagnee !",
                    Some(_) => "Manche perdue",
                    None => "Manche nulle",
                };
                render::centered_text(text, screen_height() * 0.3, 56.0, render::ACCENT);
            }
            (Phase::Over, MatchPhase::MatchOver { winner }) => {
                let text = if winner == PLAYER {
                    "Victoire !"
                } else {
                    "Defaite"
                };
                render::centered_text(text, screen_height() * 0.28, 64.0, render::ACCENT);
                let c = screen_width() / 2.0;
                let y = screen_height() * 0.42;
                if render::button("Rejouer", vec2(c - 130.0, y), 220.0) {
                    return Outcome::Restart;
                }
                if render::button("Menu", vec2(c + 130.0, y), 220.0) {
                    return Outcome::BackToMenu;
                }
            }
            _ => {}
        }
        Outcome::Continue
    }
}
