//! Salon local avant une partie contre l'IA : on choisit la carte et on coche les mécaniques à essayer, sans serveur. Mêmes
//! sélecteurs que le salon en ligne.

use crate::i18n::tr;
use crate::picker::{Action, Picker};
use crate::render;
use ballistic_core::Rules;
use macroquad::prelude::*;

/// Ce que l'écran demande à l'application.
pub enum SetupOutcome {
    Continue,
    Back,
    /// Lancer la partie avec ces mécaniques.
    Play(Rules),
}

/// Graine d'une nouvelle carte (sous 2^32, comme celles du serveur).
pub fn new_map_seed() -> u64 {
    let t = (get_time() * 1e6) as u64;
    u64::from(macroquad::rand::rand()) ^ (t & 0xFFFF_FFFF)
}

/// Dessine le salon local et modifie `rules` selon les choix.
pub fn draw(rules: &mut Rules, picker: &mut Picker) -> SetupOutcome {
    if is_key_pressed(KeyCode::Escape) {
        return SetupOutcome::Back;
    }
    let h = screen_height();
    let top = h * 0.07;
    render::centered_text(tr("Contre l'IA", "Against the AI"), top, 34.0, render::INK);
    let (action, _) = picker.draw(
        rules,
        top + 30.0,
        &[tr("Jouer", "Play"), tr("Retour", "Back")],
    );
    match action {
        Some(Action::Map(map)) => rules.map = map,
        Some(Action::NewMap) => rules.map_seed = Some(new_map_seed()),
        Some(Action::Toggle(m)) => rules.set(m, !rules.is_on(m)),
        Some(Action::Button(0)) => return SetupOutcome::Play(*rules),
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
