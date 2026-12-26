//! Salon local avant une partie contre l'IA : le feu de camp, avec un
//! épouvantail pour adversaire. On choisit son chapeau, la carte, le mode de
//! jeu et les options, sans serveur. Même interface que le salon en ligne.

use crate::i18n::tr;
use crate::picker::{remembered_character, Action, Picker, Shown};
use crate::preview::Preview;
use crate::render;
use crate::scene::{Camp, Guest, Scene};
use ballistic_core::{Character, Settings};
use macroquad::prelude::*;

/// Ce que l'écran demande à l'application.
pub enum SetupOutcome {
    Continue,
    Back,
    /// Lancer la partie avec ces réglages.
    Play(Settings),
}

/// Graine d'une nouvelle carte (sous 2^32, comme celles du serveur).
pub fn new_map_seed() -> u64 {
    let t = (get_time() * 1e6) as u64;
    u64::from(macroquad::rand::rand()) ^ (t & 0xFFFF_FFFF)
}

/// Personnages d'une partie contre l'IA : le nôtre, puis celui de l'IA
/// (le suivant dans la liste).
pub fn characters() -> [Character; 2] {
    let me = remembered_character();
    let all = Character::ALL;
    [me, all[(me.index() + 1) % all.len()]]
}

/// Le camp contre l'IA.
pub fn camp(settings: &Settings, name: &str) -> Camp {
    let [me, bot] = characters();
    let guest = |i: usize, name: &str, character| Guest {
        name: name.to_string(),
        color: render::player_color(i),
        character,
        ready: false,
        away: false,
    };
    let name = if name.is_empty() {
        tr("Toi", "You")
    } else {
        name
    };
    Camp {
        caption: String::new(),
        title: tr("Contre l'IA", "Against the AI").to_string(),
        settings: *settings,
        me: guest(0, name, me),
        others: Vec::new(),
        bot: Some(guest(1, tr("L'IA", "The AI"), bot)),
    }
}

/// Dessine l'interface du salon local et modifie `settings` selon les choix
/// (le personnage est retenu par le sélecteur).
pub fn draw(
    settings: &mut Settings,
    picker: &mut Picker,
    scene: &mut Scene,
    preview: &mut Preview,
) -> SetupOutcome {
    if is_key_pressed(KeyCode::Escape) && !picker.close() {
        return SetupOutcome::Back;
    }
    let shown = Shown {
        settings: &settings.clone(),
        me: remembered_character(),
        color: render::player_color(0),
        main: Some((tr("Jouer", "Play"), false)),
        back: tr("Retour", "Back"),
        online: false,
    };
    match picker.draw(scene, preview, &shown) {
        Some(Action::Map(map)) => settings.set_map(map),
        Some(Action::NewMap) => settings.map_seed = Some(new_map_seed()),
        Some(Action::Mode(mode)) => settings.set_mode(mode),
        Some(Action::Modifier(m, on)) => {
            settings.set_modifier(m, on);
        }
        // Déjà retenu par le sélecteur.
        Some(Action::Character(_)) | None => {}
        Some(Action::Main) => return SetupOutcome::Play(*settings),
        Some(Action::Back) => return SetupOutcome::Back,
    }
    SetupOutcome::Continue
}
