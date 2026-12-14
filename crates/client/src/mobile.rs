//! Téléphones et tablettes : jeu au doigt.
//!
//! Le toucher arrive déjà comme une souris (macroquad simule le bouton
//! gauche). Ce module ajoute ce qui manque sans clavier : savoir qu'on joue
//! au doigt (pour les aides et le bouton « Menu »), et faire sortir le
//! clavier virtuel quand le jeu attend du texte (plugin `web/mobile.js`).

use crate::render;
use macroquad::prelude::*;
use std::cell::Cell;

thread_local! {
    static TOUCH: Cell<bool> = const { Cell::new(false) };
    static WANT_TEXT: Cell<bool> = const { Cell::new(false) };
    static SENT_TEXT: Cell<Option<bool>> = const { Cell::new(None) };
}

/// À appeler au début de chaque image.
pub fn begin_frame() {
    if !touches().is_empty() {
        TOUCH.with(|t| t.set(true));
    } else if is_mouse_button_pressed(MouseButton::Right) {
        // Retour à la souris (PC à écran tactile).
        TOUCH.with(|t| t.set(false));
    }
    WANT_TEXT.with(|w| w.set(false));
}

/// À appeler à la fin de chaque image : dit au navigateur s'il faut le
/// clavier virtuel.
pub fn end_frame() {
    let want = WANT_TEXT.with(Cell::get);
    if SENT_TEXT.with(Cell::get) != Some(want) {
        SENT_TEXT.with(|s| s.set(Some(want)));
        imp::want_text(want);
    }
}

/// Vrai quand on joue au doigt.
pub fn touch() -> bool {
    TOUCH.with(Cell::get)
}

/// Le jeu attend du texte pendant cette image : au prochain toucher, le
/// clavier virtuel sort.
pub fn want_text() {
    WANT_TEXT.with(|w| w.set(true));
}

/// Bas de la partie de l'écran que le clavier virtuel ne cache pas.
pub fn visible_height() -> f32 {
    screen_height() * imp::visible()
}

/// Aide au doigt ou au clavier, selon comment on joue.
pub fn pick<'a>(touch_text: &'a str, keys: &'a str) -> &'a str {
    if touch() {
        touch_text
    } else {
        keys
    }
}

const BACK_W: f32 = 150.0;
const BACK_H: f32 = 56.0;

fn back_rect() -> Rect {
    Rect::new(
        screen_width() - BACK_W - 14.0,
        screen_height() - BACK_H - 36.0,
        BACK_W,
        BACK_H,
    )
}

/// Au doigt : un appui sur le bouton « Menu » (en bas à droite), qui
/// remplace la touche Échap.
pub fn back_pressed() -> bool {
    touch()
        && is_mouse_button_pressed(MouseButton::Left)
        && back_rect().contains(Vec2::from(mouse_position()))
}

/// Vrai si la position (écran) est sur le bouton « Menu » : un glisser qui
/// commence là n'est pas une visée.
pub fn on_back(p: Vec2) -> bool {
    touch() && back_rect().contains(p)
}

/// Dessine le bouton « Menu » au doigt.
pub fn draw_back(label: &str) {
    if touch() {
        render::button(label, back_rect().center(), BACK_W);
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn mobile_want_text(on: i32);
        fn mobile_visible() -> f32;
    }

    pub fn want_text(on: bool) {
        unsafe { mobile_want_text(i32::from(on)) }
    }

    pub fn visible() -> f32 {
        unsafe { mobile_visible() }
    }

    /// Version attendue par `web/mobile.js` (vérifiée au chargement par gl.js).
    #[no_mangle]
    pub extern "C" fn ballistic_mobile_crate_version() -> u32 {
        1
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    pub fn want_text(_on: bool) {}

    pub fn visible() -> f32 {
        1.0
    }
}
