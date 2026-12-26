//! Client du jeu : menu, modes de jeu, affichage.
//!
//! Le client ne fait aucun calcul de règles ni de physique : il pilote
//! `ballistic-core` et dessine l'état.

mod aim;
mod animals;
mod cave;
mod dream;
mod duel;
mod effects;
mod fire;
mod flight;
mod hills;
mod house;
mod i18n;
mod insects;
mod isles;
mod lobby;
mod mobile;
mod mountain;
mod net;
mod offscreen;
mod picker;
mod planets;
mod preview;
mod render;
mod scene;
mod setup;
mod sky;
mod sound;
mod style;
mod toybox;
mod training;
mod trees;
mod victory;
mod view;

use crate::i18n::tr;
use ballistic_core::Settings;
use duel::{Duel, Outcome};
use lobby::{Lobby, LobbyOutcome};
use macroquad::prelude::*;
use preview::Preview;
use scene::{Camp, Scene};
use setup::SetupOutcome;
use training::Training;

fn window_conf() -> Conf {
    Conf {
        window_title: "Ballistic Encounter".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        // Bords lissés, pour la version native (le navigateur lisse déjà).
        sample_count: 4,
        ..Default::default()
    }
}

enum Screen {
    /// Menu : le poteau et ses pancartes.
    Menu,
    /// Créer ou rejoindre un salon en ligne : au poteau, puis au feu de camp.
    Online(Box<Lobby>),
    /// Choix de la carte, du mode et du personnage avant une partie contre
    /// l'IA, au feu de camp.
    AiSetup(picker::Picker),
    Training(Box<Training>),
    Duel(Box<Duel>),
}

/// Voile entre la scène et une partie (s).
const VEIL_TIME: f32 = 0.45;
const VEIL: Color = style::rgb(0x35426c);

struct App {
    screen: Screen,
    /// La scène du menu et des salons, gardée d'un écran à l'autre.
    scene: Scene,
    /// Le camp tel qu'on l'a vu en dernier : on le voit s'éloigner en partant.
    camp: Camp,
    /// La carte de la première manche.
    preview: Preview,
    /// Ce qui reste du voile, de 1 (opaque) à 0.
    veil: f32,
    next_seed: u64,
    /// Carte et mode choisis pour jouer contre l'IA, gardés d'une partie à
    /// l'autre.
    ai_rules: Settings,
}

impl App {
    fn new(seed: u64) -> Self {
        let ai_rules = Settings::default();
        Self {
            // Page rechargée en pleine partie : on y retourne tout de suite.
            screen: match Lobby::reopen() {
                Some(lobby) => Screen::Online(Box::new(lobby)),
                None => Screen::Menu,
            },
            scene: Scene::new(),
            camp: setup::camp(&ai_rules, ""),
            preview: Preview::new(&ai_rules, 2, &setup::characters()),
            veil: 0.0,
            next_seed: seed,
            ai_rules,
        }
    }

    fn seed(&mut self) -> u64 {
        self.next_seed = self.next_seed.wrapping_add(0x9E37_79B9);
        self.next_seed
    }

    /// Passe de la scène à une partie, ou l'inverse, sous un voile.
    fn cut_to(&mut self, screen: Screen) {
        let camp = matches!(screen, Screen::Online(_) | Screen::AiSetup(_));
        self.scene.jump(camp);
        self.screen = screen;
        self.veil = 1.0;
    }

    fn frame(&mut self) {
        let dt = get_frame_time();
        clear_background(render::BACKGROUND);
        if matches!(self.screen, Screen::Training(_) | Screen::Duel(_)) {
            if is_key_pressed(KeyCode::M) {
                sound::set_muted(!sound::muted());
            }
        } else {
            sound::ambience(sound::Ambience::default());
        }
        match &mut self.screen {
            Screen::Menu => self.menu(dt),
            Screen::AiSetup(_) => self.ai_setup(dt),
            Screen::Online(_) => self.online(dt),
            Screen::Training(game) => {
                let back = game.update(dt);
                game.draw();
                if back {
                    self.cut_to(Screen::Menu);
                }
            }
            Screen::Duel(_) => self.duel(dt),
        }
        if self.veil > 0.0 {
            self.scene.paint.veil(VEIL, self.veil);
            self.veil -= dt.min(0.05) / VEIL_TIME;
        }
    }

    fn menu(&mut self, dt: f32) {
        self.scene.update(dt, false, None);
        self.camp.me.color = render::player_color(0);
        self.camp.me.ready = false;
        self.camp.me.character = picker::remembered_character();
        self.scene.draw(&self.camp);
        let labels = [
            tr("En ligne", "Online"),
            tr("Contre l'IA", "Against the AI"),
            tr("Entraînement", "Training"),
        ];
        let choice = self.scene.signs(labels, [true; 3], [false; 3]);
        if self.scene.at_post() {
            language_flags(&self.scene);
            sound_switch(&self.scene);
        }
        self.scene.paint.end();
        match choice {
            Some(0) => self.screen = Screen::Online(Box::new(Lobby::new())),
            Some(1) => {
                self.ai_rules
                    .map_seed
                    .get_or_insert_with(setup::new_map_seed);
                self.screen = Screen::AiSetup(picker::Picker::new());
            }
            Some(_) => {
                let seed = self.seed();
                let view = Preview::new(&Settings::default(), 2, &[]).view();
                self.cut_to(Screen::Training(Box::new(Training::new(seed, view))));
            }
            None => {}
        }
    }

    fn ai_setup(&mut self, dt: f32) {
        let Screen::AiSetup(picker) = &mut self.screen else {
            return;
        };
        self.camp = setup::camp(&self.ai_rules, &net::Net::load_name());
        self.scene.update(dt, true, None);
        self.preview.vs_ai = true;
        self.preview.show(&self.ai_rules, 2, &setup::characters());
        self.scene.draw(&self.camp);
        let outcome = setup::draw(
            &mut self.ai_rules,
            picker,
            &mut self.scene,
            &mut self.preview,
        );
        self.scene.paint.end();
        match outcome {
            SetupOutcome::Continue => {}
            SetupOutcome::Back => self.screen = Screen::Menu,
            SetupOutcome::Play(rules) => {
                let seed = self.seed();
                let me = picker::remembered_character();
                let duel = Duel::vs_ai(seed, rules, me, self.preview.view());
                self.cut_to(Screen::Duel(Box::new(duel)));
            }
        }
    }

    fn online(&mut self, dt: f32) {
        let Screen::Online(lobby) = &mut self.screen else {
            return;
        };
        let mut outcome = lobby.update();
        if let LobbyOutcome::Continue = outcome {
            if let Some(camp) = lobby.camp() {
                self.camp = camp;
            }
            if let Some((rules, players, characters)) = lobby.shown_map() {
                self.preview.vs_ai = false;
                self.preview.show(&rules, players, &characters);
            }
            self.scene.update(dt, lobby.at_camp(), lobby.typing_area());
            self.scene.draw(&self.camp);
            outcome = lobby.draw(&mut self.scene, &mut self.preview);
            self.scene.paint.end();
        }
        match outcome {
            LobbyOutcome::Continue => {}
            LobbyOutcome::Back => self.screen = Screen::Menu,
            LobbyOutcome::Start {
                net,
                seed,
                you,
                players,
                settings,
                names,
                characters,
                rest,
                code,
                missed,
            } => {
                self.preview.vs_ai = false;
                self.preview.show(&settings, players, &characters);
                let view = self.preview.view();
                let duel = Duel::online(
                    net, seed, you, players, settings, names, characters, rest, code, missed, view,
                );
                self.cut_to(Screen::Duel(Box::new(duel)));
            }
        }
    }

    fn duel(&mut self, dt: f32) {
        let Screen::Duel(game) = &mut self.screen else {
            return;
        };
        let mut outcome = game.update(dt);
        if let Outcome::Continue = outcome {
            outcome = game.draw();
        } else {
            game.draw();
        }
        let rules = game.rules();
        match outcome {
            Outcome::Continue => {}
            Outcome::BackToMenu => self.cut_to(Screen::Menu),
            Outcome::BackToRoom {
                net,
                code,
                rest,
                notice,
            } => {
                let lobby = Lobby::resume(net, code, rest, notice);
                self.cut_to(Screen::Online(Box::new(lobby)));
            }
            Outcome::Settings => {
                self.ai_rules = rules;
                self.cut_to(Screen::AiSetup(picker::Picker::new()));
            }
        }
    }
}

/// Le haut-parleur, à gauche des drapeaux : un clic coupe ou remet le son.
fn sound_switch(scene: &Scene) {
    let r = Rect::new(1046.0, 26.0, 54.0, 36.0);
    let hover = r.contains(scene.mouse());
    render::speaker(r, sound::muted());
    if hover {
        scene.paint.ring(r, 2.0, WHITE);
        if is_mouse_button_pressed(MouseButton::Left) {
            sound::set_muted(!sound::muted());
        }
    }
}

/// Les deux drapeaux de langue, en haut à droite du menu : un clic choisit
/// la langue. On ne la change qu'ici, avant de lancer une partie.
fn language_flags(scene: &Scene) {
    for (i, english) in [false, true].into_iter().enumerate() {
        let r = Rect::new(1120.0 + i as f32 * 74.0, 26.0, 54.0, 36.0);
        let on = i18n::english() == english;
        let hover = r.contains(scene.mouse());
        render::flag(english, r);
        if on || hover {
            let color = if on { style::OUTLINE } else { WHITE };
            scene.paint.ring(r, 2.0, color);
        }
        if hover && is_mouse_button_pressed(MouseButton::Left) && !on {
            i18n::set_english(english);
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Graine de départ variable d'une session à l'autre.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
    render::load_font();
    i18n::load();
    let mut app = App::new(seed);
    loop {
        mobile::begin_frame();
        app.frame();
        mobile::end_frame();
        set_default_camera();
        render::version();
        next_frame().await;
    }
}
