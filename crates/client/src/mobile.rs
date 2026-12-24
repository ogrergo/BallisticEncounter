//! Téléphones et tablettes : jeu au doigt.
//!
//! Le toucher arrive déjà comme une souris (macroquad simule le bouton
//! gauche). Ce module ajoute ce qui manque sans clavier : savoir qu'on joue
//! au doigt (pour les aides et le bouton « Menu »), et faire sortir le
//! clavier virtuel quand le jeu attend du texte (plugin `web/mobile.js`) :
//! un vrai champ de texte, invisible, est posé sur le champ dessiné par le
//! jeu, et le toucher l'ouvre directement.

use crate::render;
use macroquad::prelude::*;
use std::cell::Cell;

thread_local! {
    static TOUCH: Cell<bool> = const { Cell::new(false) };
    /// Champ de texte de l'image en cours (coordonnées écran).
    static FIELD: Cell<Option<Rect>> = const { Cell::new(None) };
    /// Dernier champ envoyé au navigateur (`None` au départ, rien envoyé).
    static SENT: Cell<Option<Option<Rect>>> = const { Cell::new(None) };
}

/// À appeler au début de chaque image.
pub fn begin_frame() {
    if !touches().is_empty() {
        TOUCH.with(|t| t.set(true));
    } else if is_mouse_button_pressed(MouseButton::Right) {
        // Retour à la souris (PC à écran tactile).
        TOUCH.with(|t| t.set(false));
    }
    FIELD.with(|f| f.set(None));
}

/// À appeler à la fin de chaque image : dit au navigateur où poser le
/// champ de texte (ou qu'il n'y en a plus).
pub fn end_frame() {
    let field = FIELD.with(Cell::get);
    if SENT.with(Cell::get) != Some(field) {
        SENT.with(|s| s.set(Some(field)));
        imp::text_field(field);
    }
}

/// Vrai quand on joue au doigt.
pub fn touch() -> bool {
    TOUCH.with(Cell::get)
}

/// Au doigt, le jeu attend du texte dans `rect` (coordonnées écran) pendant
/// cette image : toucher cette zone fait sortir le clavier virtuel.
pub fn text_field(rect: Rect) {
    if touch() {
        FIELD.with(|f| f.set(Some(rect)));
    }
}

/// Bas de la partie de l'écran que le clavier virtuel ne cache pas.
pub fn visible_height() -> f32 {
    screen_height() * imp::visible()
}

/// Le joueur a demandé à son système de réduire les animations.
pub fn reduced_motion() -> bool {
    imp::reduced_motion()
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
        fn mobile_text_field(x: f32, y: f32, w: f32, h: f32);
        fn mobile_visible() -> f32;
        fn mobile_reduced_motion() -> i32;
    }

    /// Largeur nulle : pas de champ.
    pub fn text_field(rect: Option<macroquad::math::Rect>) {
        let r = rect.unwrap_or_default();
        unsafe { mobile_text_field(r.x, r.y, r.w, r.h) }
    }

    pub fn visible() -> f32 {
        unsafe { mobile_visible() }
    }

    pub fn reduced_motion() -> bool {
        unsafe { mobile_reduced_motion() != 0 }
    }

    /// Version attendue par `web/mobile.js` (vérifiée au chargement par gl.js).
    #[no_mangle]
    pub extern "C" fn ballistic_mobile_crate_version() -> u32 {
        2
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    pub fn text_field(_rect: Option<macroquad::math::Rect>) {}

    pub fn visible() -> f32 {
        1.0
    }

    pub fn reduced_motion() -> bool {
        false
    }
}
