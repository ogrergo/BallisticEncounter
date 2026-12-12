//! Salon local avant une partie contre l'IA, en mode développeur : on coche
//! les mécaniques à essayer, sans serveur.

use crate::lobby::mechanic_toggles;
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

/// Dessine le salon local et modifie `rules` selon les clics.
pub fn draw(rules: &mut Rules) -> SetupOutcome {
    if is_key_pressed(KeyCode::Escape) {
        return SetupOutcome::Back;
    }
    let h = screen_height();
    render::centered_text("Contre l'IA", h * 0.09, 56.0, render::INK);
    render::centered_text(
        "Mecaniques de la partie - mode developpeur, * = en essai :",
        h * 0.15 + 34.0,
        22.0,
        render::QUIET,
    );
    let (clicked, y) = mechanic_toggles(rules, h * 0.15 + 78.0);
    if let Some(m) = clicked {
        rules.set(m, !rules.is_on(m));
    }
    let cx = screen_width() / 2.0;
    if render::button("Jouer", vec2(cx - 170.0, y + 10.0), 320.0) {
        return SetupOutcome::Play(*rules);
    }
    if render::button("Retour", vec2(cx + 170.0, y + 10.0), 320.0) {
        return SetupOutcome::Back;
    }
    if is_key_pressed(KeyCode::Enter) {
        return SetupOutcome::Play(*rules);
    }
    render::text(
        "Entree : jouer    Echap : retour",
        20.0,
        h - 18.0,
        21.0,
        render::QUIET,
    );
    SetupOutcome::Continue
}
