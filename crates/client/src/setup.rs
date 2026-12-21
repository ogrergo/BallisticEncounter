//! Salon local avant une partie contre l'IA : on choisit son chapeau, la carte
//! le mode de jeu et les options, sans serveur. Mêmes sélecteurs que le salon en
//! ligne.

use crate::i18n::tr;
use crate::picker::{remembered_character, Action, Picker};
use crate::render;
use ballistic_core::Settings;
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

/// Dessine le salon local et modifie `settings` selon les choix (le
/// personnage est retenu par le sélecteur).
pub fn draw(settings: &mut Settings, picker: &mut Picker) -> SetupOutcome {
    if is_key_pressed(KeyCode::Escape) {
        return SetupOutcome::Back;
    }
    let h = screen_height();
    let top = h * 0.07;
    render::centered_text(tr("Contre l'IA", "Against the AI"), top, 34.0, render::INK);
    let (action, _) = picker.draw(
        settings,
        remembered_character(),
        render::player_color(0),
        top + 30.0,
        &[tr("Jouer", "Play"), tr("Retour", "Back")],
    );
    match action {
        Some(Action::Map(map)) => settings.set_map(map),
        Some(Action::NewMap) => settings.map_seed = Some(new_map_seed()),
        Some(Action::Mode(mode)) => settings.set_mode(mode),
        Some(Action::Modifier(m, on)) => {
            settings.set_modifier(m, on);
        }
        // Déjà retenu par le sélecteur.
        Some(Action::Character(_)) => {}
        Some(Action::Button(0)) => return SetupOutcome::Play(*settings),
        Some(Action::Button(_)) => return SetupOutcome::Back,
        None => {}
    }
    render::text(
        crate::mobile::pick(
            "",
            tr(
                "Fleches : se deplacer    Entree : choisir    Echap : retour",
                "Arrow keys: move    Enter: select    Esc: back",
            ),
        ),
        20.0,
        h - 18.0,
        21.0,
        render::QUIET,
    );
    SetupOutcome::Continue
}
