//! Réglages du salon sur une seule page : d'abord son chapeau (petite grille
//! à gauche), puis la carte (avec « Autre tirage » pour la régénérer) et
//! ses options (vent…), le mode de jeu et ses modificateurs. Les modes sont
//! des lots de modificateurs : cocher ou décocher un modificateur passe en
//! mode « Perso ». Les options se cochent en plus, quel que soit le mode.
//!
//! On s'y déplace à la souris ou aux flèches du clavier (vers la case la
//! plus proche dans la direction) ; Entrée ou Espace choisit la case en
//! surbrillance.
//!
//! Partagé par le salon en ligne et le salon local contre l'IA : l'écran
//! reçoit une [`Action`] et l'applique à sa façon (message au serveur, ou
//! réglage local).

use crate::i18n::{tr, tr_fr};
use crate::render;
use crate::style::{self, mix, Pen};
use ballistic_core::{Character, GameMode, MapKind, Mechanic, Settings};
use macroquad::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Ce que le joueur vient de choisir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Passer à ce type de carte.
    Map(MapKind),
    /// Tirer une nouvelle carte du même type (nouvelle graine).
    NewMap,
    /// Passer à ce mode de jeu (ses modificateurs).
    Mode(GameMode),
    /// Cocher (`true`) ou décocher un modificateur ou une option.
    Modifier(Mechanic, bool),
    /// Prendre ce chapeau.
    Character(Character),
    /// Un des boutons du bas (« Prêt », « Jouer »…), par son rang.
    Button(usize),
}

/// Chapeau choisi en dernier (salon en ligne ou contre l'IA), repris
/// d'office dans le salon suivant.
static CHARACTER: AtomicUsize = AtomicUsize::new(0);

/// Le chapeau choisi en dernier.
pub fn remembered_character() -> Character {
    Character::ALL[CHARACTER.load(Ordering::Relaxed) % Character::ALL.len()]
}

pub fn remember_character(c: Character) {
    CHARACTER.store(c.index(), Ordering::Relaxed);
}

/// Une case qu'on peut viser au clavier ou cliquer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    Character(Character),
    Map(MapKind),
    NewMap,
    Mode(GameMode),
    Modifier(Mechanic),
    /// Une option (vent…), cochée en plus du mode.
    Option(Mechanic),
    Button(usize),
}

/// Une case et sa place à l'écran.
#[derive(Clone, Copy)]
struct Placed {
    item: Item,
    rect: Rect,
}

/// Un titre de partie (« Mode de jeu »…), centré sur `x`, à hauteur `y`.
struct Title {
    text: &'static str,
    x: f32,
    y: f32,
}

/// Écart entre deux cases (px).
const GAP: f32 = 10.0;
/// Hauteur réservée à un titre de partie (px).
const TITLE_H: f32 = 24.0;
/// Cases de chapeau (carrées), sur deux colonnes à gauche.
const HAT: f32 = 62.0;
const HAT_COLS: usize = 2;
/// Marge à gauche de la grille des chapeaux.
const HAT_LEFT: f32 = 24.0;
/// Cases de carte : dessin au-dessus, nom dessous.
const MAP_W: f32 = 96.0;
const MAP_H: f32 = 72.0;
/// Bouton « Autre tirage ».
const REROLL_W: f32 = 150.0;
const REROLL_H: f32 = 30.0;
/// Cases de mode de jeu.
const MODE_W: f32 = 210.0;
const MODE_H: f32 = 40.0;
/// Cases à cocher des règles (mort subite…) et des options, sur une ligne.
const MOD_W: f32 = 200.0;
const MOD_H: f32 = 32.0;
/// Cases des flèches spéciales et des ballons : dessin, nom, case à cocher.
const ICON_W: f32 = 140.0;
const ICON_H: f32 = 66.0;
/// Boutons du bas.
const BUTTON_W: f32 = 300.0;
const BUTTON_H: f32 = 56.0;

/// Les réglages du salon, avec la case en surbrillance.
pub struct Picker {
    /// Case en surbrillance (le premier chapeau au départ).
    focus: Option<Item>,
}

/// Les cases placées, les titres, et où écrire les lignes d'explication.
struct Layout {
    items: Vec<Placed>,
    titles: Vec<Title>,
    /// Centre de la colonne principale (cartes, modes…).
    cx: f32,
    /// Ligne sous les cartes (description) : centre, hauteur, largeur max.
    map_line_x: f32,
    map_line_y: f32,
    map_line_w: f32,
    /// Ligne sous les modificateurs (explication de la case visée).
    mod_line_y: f32,
    /// Bas des boutons (ou des modificateurs sans bouton).
    bottom: f32,
}

impl Picker {
    pub fn new() -> Self {
        Self { focus: None }
    }

    /// Dessine les réglages communs `settings` et notre chapeau `me` (dans
    /// notre couleur `color`) à partir de `top`, puis les `buttons` côte à
    /// côte en dessous. Renvoie ce qui a été choisi, et le bas des boutons.
    pub fn draw(
        &mut self,
        settings: &Settings,
        me: Character,
        color: Color,
        top: f32,
        buttons: &[&str],
    ) -> (Option<Action>, f32) {
        let mut action = None;
        let lay = layout(settings, top, buttons);
        let items = &lay.items;
        let mut focus = self.focused(items);

        // Clavier : flèches pour aller à la case voisine, Entrée ou Espace
        // pour choisir.
        let dir = if is_key_pressed(KeyCode::Left) {
            Some(vec2(-1.0, 0.0))
        } else if is_key_pressed(KeyCode::Right) {
            Some(vec2(1.0, 0.0))
        } else if is_key_pressed(KeyCode::Up) {
            Some(vec2(0.0, -1.0))
        } else if is_key_pressed(KeyCode::Down) {
            Some(vec2(0.0, 1.0))
        } else {
            None
        };
        if let (Some(d), Some(i)) = (dir, focus) {
            focus = Some(neighbour(items, i, d).unwrap_or(i));
        }
        let activate = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::KpEnter)
            || is_key_pressed(KeyCode::Space);
        if activate {
            if let Some(i) = focus {
                action = Some(items[i].item.action(settings));
            }
        }

        // Souris : un clic choisit la case et la met en surbrillance.
        let mouse = Vec2::from(mouse_position());
        let hovered = items.iter().position(|p| p.rect.contains(mouse));
        if is_mouse_button_pressed(MouseButton::Left) {
            if let Some(i) = hovered {
                focus = Some(i);
                action = Some(items[i].item.action(settings));
            }
        }
        self.focus = focus.map(|i| items[i].item);
        if let Some(Action::Character(c)) = action {
            remember_character(c);
        }

        for t in &lay.titles {
            let m = render::measure(t.text, 20.0);
            render::text(t.text, t.x - m.width / 2.0, t.y, 20.0, render::QUIET);
        }
        // Fond sous les modificateurs et les options, pour les lire
        // par-dessus la carte.
        let backed = |keep: fn(&Item) -> bool| {
            items
                .iter()
                .filter(|p| keep(&p.item))
                .map(|p| p.rect)
                .reduce(|a, b| a.combine_with(b))
        };
        let mods = backed(|i| matches!(i, Item::Modifier(_)));
        let opts = backed(|i| matches!(i, Item::Option(_)));
        for r in [mods, opts].into_iter().flatten() {
            draw_rectangle(
                r.x - 8.0,
                r.y - 4.0,
                r.w + 16.0,
                r.h + 8.0,
                card_fill(false),
            );
        }
        for (i, p) in items.iter().enumerate() {
            draw_item(p, settings, me, color, buttons, hovered == Some(i));
            if Some(i) == focus {
                let r = p.rect;
                draw_rectangle_lines(
                    r.x - 4.0,
                    r.y - 4.0,
                    r.w + 8.0,
                    r.h + 8.0,
                    3.0,
                    render::ACCENT,
                );
            }
        }
        // Sous les cartes : ce que fait la carte choisie, ce qu'elle apporte.
        let line = map_line(settings);
        let size = fit(&line, 18.0, lay.map_line_w);
        let lw = render::measure(&line, size).width;
        draw_rectangle(
            lay.map_line_x - lw / 2.0 - 6.0,
            lay.map_line_y - 17.0,
            lw + 12.0,
            24.0,
            Color::new(0.92, 0.92, 0.89, 0.85),
        );
        centered_at(&line, lay.map_line_x, lay.map_line_y, size, render::QUIET);
        // Sous les modificateurs : l'explication de la case visée.
        let pointed = hovered.or(focus).map(|i| items[i].item);
        if let Some(Item::Modifier(m) | Item::Option(m)) = pointed {
            let text = format!(
                "{}{} {}",
                tr_fr(m.name()),
                tr(" :", ":"),
                tr_fr(m.description())
            );
            centered_at(&text, lay.cx, lay.mod_line_y, 18.0, render::QUIET);
        }
        (action, lay.bottom)
    }

    /// Rang de la case en surbrillance (le premier chapeau par défaut).
    fn focused(&self, items: &[Placed]) -> Option<usize> {
        let wanted = self.focus.unwrap_or(Item::Character(Character::ALL[0]));
        items
            .iter()
            .position(|p| p.item == wanted)
            .or((!items.is_empty()).then_some(0))
    }
}

/// La case la plus proche de la case `from` dans la direction `dir`.
fn neighbour(items: &[Placed], from: usize, dir: Vec2) -> Option<usize> {
    let a = items[from].rect;
    let start = a.center();
    items
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != from)
        .filter_map(|(i, p)| {
            let d = p.rect.center() - start;
            let along = d.dot(dir);
            if along <= 1.0 {
                return None;
            }
            // Écart de côté : nul si les cases se recouvrent dans ce sens.
            let r = p.rect;
            let side = if dir.x != 0.0 {
                gap_1d(a.y, a.bottom(), r.y, r.bottom())
            } else {
                gap_1d(a.x, a.right(), r.x, r.right())
            };
            let cross = d.perp_dot(dir).abs();
            Some((i, along + side * 3.0 + cross * 0.1))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Écart entre les intervalles [a0, a1] et [b0, b1] (0 s'ils se recouvrent).
fn gap_1d(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (b0 - a1).max(a0 - b1).max(0.0)
}

/// La ligne sous les cartes : description, et laquelle sert à la 1re
/// manche en carte aléatoire.
fn map_line(settings: &Settings) -> String {
    let mut parts = vec![tr_fr(settings.map.description())];
    // Ce que la carte a toujours (obstacles, roche).
    let features: Vec<String> = settings.map.features().map(|m| tr_fr(m.name())).collect();
    if !features.is_empty() {
        parts.push(features.join(", "));
    }
    parts.push(match (settings.map, settings.map_seed) {
        // Le fond du salon est la 1re manche : on dit laquelle.
        (MapKind::Random, Some(seed)) => format!(
            "{} {}",
            tr("1re manche :", "round 1:"),
            tr_fr(MapKind::Random.pick(seed, None).name())
        ),
        _ => tr("nouvelle carte a chaque manche", "new map every round").to_string(),
    });
    parts.join("  -  ")
}

impl Item {
    fn action(self, settings: &Settings) -> Action {
        match self {
            Item::Character(c) => Action::Character(c),
            Item::Map(m) => Action::Map(m),
            Item::NewMap => Action::NewMap,
            Item::Mode(m) => Action::Mode(m),
            Item::Modifier(m) | Item::Option(m) => Action::Modifier(m, !settings.mods.is_on(m)),
            Item::Button(i) => Action::Button(i),
        }
    }
}

/// Place les cases : les chapeaux en grille à gauche, puis au centre de ce
/// qui reste les cartes, « Autre tirage », les modes, les modificateurs et
/// les boutons.
fn layout(settings: &Settings, top: f32, buttons: &[&str]) -> Layout {
    let sw = screen_width();
    let mut items = Vec::new();
    let mut titles = Vec::new();

    // Chapeaux : petite grille à gauche, sans nom.
    let hats_w = HAT_COLS as f32 * (HAT + GAP) - GAP;
    titles.push(Title {
        text: tr("Chapeau", "Hat"),
        x: HAT_LEFT + hats_w / 2.0,
        y: top + 16.0,
    });
    for (i, c) in Character::ALL.into_iter().enumerate() {
        let (col, row) = (i % HAT_COLS, i / HAT_COLS);
        items.push(Placed {
            item: Item::Character(c),
            rect: Rect::new(
                HAT_LEFT + col as f32 * (HAT + GAP),
                top + TITLE_H + row as f32 * (HAT + GAP),
                HAT,
                HAT,
            ),
        });
    }

    // Colonne principale, à droite des chapeaux.
    let left = HAT_LEFT + hats_w + 2.0 * GAP;
    let right = sw - 16.0;
    let cx = (left + right) / 2.0;
    let width = right - left;
    let mut y = top;
    let title = |titles: &mut Vec<Title>, text, y: &mut f32| {
        titles.push(Title {
            text,
            x: cx,
            y: *y + 16.0,
        });
        *y += TITLE_H;
    };

    // Cartes : un dessin et un nom par type.
    title(&mut titles, tr("Carte", "Map"), &mut y);
    let maps: Vec<Item> = MapKind::ALL.into_iter().map(Item::Map).collect();
    let w = MAP_W.min(width / maps.len() as f32 - GAP);
    items.extend(row(maps, cx, w, MAP_H, y));
    y += MAP_H + 8.0;

    // Sous les cartes : la description, puis « Autre tirage » au bout.
    let line = map_line(settings);
    let lw = render::measure(&line, 18.0)
        .width
        .min(width - REROLL_W - 40.0);
    let total = lw + 16.0 + REROLL_W;
    let map_line_x = cx - total / 2.0 + lw / 2.0;
    items.push(Placed {
        item: Item::NewMap,
        rect: Rect::new(cx + total / 2.0 - REROLL_W, y, REROLL_W, REROLL_H),
    });
    let map_line_y = y + REROLL_H / 2.0 + 6.0;
    y += REROLL_H + GAP;

    // Options, cochées en plus du mode : « Options » puis les cases.
    let label = tr("Options :", "Options:");
    let label_w = render::measure(label, 20.0).width + GAP;
    let n = Mechanic::OPTIONS.len() as f32;
    let w = MOD_W.min((width - label_w) / n - GAP);
    let opts_w = label_w + n * (w + GAP) - GAP;
    titles.push(Title {
        text: label,
        x: cx - opts_w / 2.0 + (label_w - GAP) / 2.0,
        y: y + MOD_H / 2.0 + 6.0,
    });
    items.extend(row(
        Mechanic::OPTIONS.into_iter().map(Item::Option).collect(),
        cx + label_w / 2.0,
        w,
        MOD_H,
        y,
    ));
    y += MOD_H + GAP;

    // Mode de jeu, puis ses modificateurs.
    title(&mut titles, tr("Mode de jeu", "Game mode"), &mut y);
    let modes: Vec<Item> = GameMode::ALL.into_iter().map(Item::Mode).collect();
    let w = MODE_W.min(width / modes.len() as f32 - GAP);
    items.extend(row(modes, cx, w, MODE_H, y));
    y += MODE_H + GAP;
    // Règles en cases à cocher sur une ligne, puis les flèches spéciales et
    // les ballons en petites cases avec leur dessin.
    let (icons, plain): (Vec<Mechanic>, Vec<Mechanic>) =
        Mechanic::MODIFIERS.into_iter().partition(|&m| has_icon(m));
    let w = MOD_W.min(width / plain.len().max(1) as f32 - GAP);
    items.extend(row(
        plain.into_iter().map(Item::Modifier).collect(),
        cx,
        w,
        MOD_H,
        y,
    ));
    y += MOD_H + GAP;
    let w = ICON_W.min(width / icons.len().max(1) as f32 - GAP);
    items.extend(row(
        icons.into_iter().map(Item::Modifier).collect(),
        cx,
        w,
        ICON_H,
        y,
    ));
    y += ICON_H;
    let mod_line_y = y + 14.0;
    y += 26.0;

    let mut bottom = y;
    if !buttons.is_empty() {
        let buttons: Vec<Item> = (0..buttons.len()).map(Item::Button).collect();
        items.extend(row(buttons, cx, BUTTON_W, BUTTON_H, y));
        bottom = y + BUTTON_H;
    }
    Layout {
        items,
        titles,
        cx,
        map_line_x,
        map_line_y,
        map_line_w: lw,
        mod_line_y,
        bottom,
    }
}

fn draw_item(
    p: &Placed,
    settings: &Settings,
    me: Character,
    color: Color,
    buttons: &[&str],
    hover: bool,
) {
    let r = p.rect;
    let ink = |on: bool| if on { render::ACCENT } else { render::INK };
    match p.item {
        Item::Character(c) => {
            let on = me == c;
            card(r, on, hover);
            // Le buste : la tunique dépasse sous la tête.
            let pen = Pen::screen(2.0);
            let head_r = r.h * 0.21;
            let head = vec2(r.center().x - r.w * 0.02, r.y + r.h * 0.58);
            let shown = if on { color } else { render::GHOST };
            let cloth = mix(shown, WHITE, 0.24);
            let base = r.bottom() - 6.0;
            let bust: Vec<Vec2> = [(-1.05, 0.0), (-0.75, 0.75), (0.75, 0.75), (1.05, 0.0)]
                .map(|(x, y)| {
                    vec2(
                        head.x + x * head_r,
                        base - y * (base - head.y - head_r * 0.5),
                    )
                })
                .to_vec();
            pen.shape(&bust, cloth, 4.0);
            let (up, front) = (vec2(0.0, -1.0), vec2(1.0, 0.0));
            style::head(pen, head, up, front, head_r, style::SKIN, cloth, c);
        }
        Item::Map(m) => {
            let on = settings.map == m;
            card(r, on, hover);
            let icon = Rect::new(r.x + 10.0, r.y + 6.0, r.w - 20.0, r.h - 30.0);
            map_icon(m, icon, ink(on));
            let name = tr_fr(m.name());
            let size = fit(&name, 16.0, r.w - 8.0);
            centered_at(&name, r.center().x, r.bottom() - 8.0, size, ink(on));
        }
        Item::NewMap => {
            card(r, false, hover);
            let d = r.h - 10.0;
            dice(vec2(r.x + 8.0 + d / 2.0, r.center().y), d, render::INK);
            let label = tr("Autre tirage", "Reroll map");
            let size = fit(label, 17.0, r.w - d - 20.0);
            let m = render::measure(label, size);
            render::text(
                label,
                r.x + 14.0 + d + (r.w - d - 18.0 - m.width) / 2.0,
                r.center().y + m.offset_y / 2.0 - 2.0,
                size,
                render::INK,
            );
        }
        Item::Mode(m) => {
            let on = settings.mode() == m;
            card(r, on, hover);
            centered_label(&tr_fr(m.name()), r, 22.0, ink(on));
        }
        Item::Modifier(m) if has_icon(m) => {
            let on = settings.mods.is_on(m);
            card(r, on, hover);
            let icon = (r.h - 28.0).min(r.w * 0.45);
            let ic = vec2(r.center().x, r.y + 5.0 + icon / 2.0);
            match m.arrow_kind() {
                Some(kind) => render::arrow_icon(kind, ic, icon),
                None => render::balloon_icon(ic, icon),
            }
            checkbox(vec2(r.right() - 20.0, r.y + 4.0), 16.0, on);
            let name = tr_fr(m.name());
            let size = fit(&name, 16.0, r.w - 8.0);
            centered_at(&name, r.center().x, r.bottom() - 7.0, size, ink(on));
        }
        Item::Modifier(m) | Item::Option(m) => {
            let on = settings.mods.is_on(m);
            if hover {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.06));
            }
            let b = 20.0;
            let bx = r.x + 6.0;
            checkbox(vec2(bx, r.center().y - b / 2.0), b, on);
            let name = tr_fr(m.name());
            let size = fit(&name, 18.0, r.w - b - 18.0);
            let mm = render::measure(&name, size);
            render::text(
                &name,
                bx + b + 8.0,
                r.center().y + mm.offset_y / 2.0 - 2.0,
                size,
                ink(on),
            );
        }
        Item::Button(i) => {
            card(r, false, hover);
            centered_label(buttons.get(i).copied().unwrap_or(""), r, 30.0, render::INK);
        }
    }
}

/// Le modificateur a-t-il un dessin (flèche spéciale ou ballons) ?
fn has_icon(m: Mechanic) -> bool {
    m.arrow_kind().is_some() || m == Mechanic::Balloons
}

/// Case à cocher de côté `b`, coin haut-gauche en `at`.
fn checkbox(at: Vec2, b: f32, on: bool) {
    let color = if on { render::ACCENT } else { render::INK };
    draw_rectangle(at.x, at.y, b, b, WHITE);
    draw_rectangle_lines(at.x, at.y, b, b, 2.0, color);
    if on {
        let p = |u: f32, v: f32| vec2(at.x + b * u, at.y + b * v);
        let (a, c, e) = (p(0.2, 0.55), p(0.42, 0.78), p(0.82, 0.22));
        draw_line(a.x, a.y, c.x, c.y, 3.0, render::ACCENT);
        draw_line(c.x, c.y, e.x, e.y, 3.0, render::ACCENT);
    }
}

/// Petit dessin d'un type de carte dans `r`.
fn map_icon(m: MapKind, r: Rect, color: Color) {
    let c = r.center();
    let line = 2.0;
    let at = |u: f32, v: f32| vec2(r.x + r.w * u, r.y + r.h * v);
    // Sol ondulé de `v0` (hauteur moyenne) et d'amplitude `amp`, rempli.
    let ground = |v0: f32, amp: f32, waves: f32| {
        let n = 16;
        for i in 0..n {
            let u0 = i as f32 / n as f32;
            let u1 = (i + 1) as f32 / n as f32;
            let h = |u: f32| v0 + amp * (u * waves * std::f32::consts::TAU).sin();
            let (a, b) = (at(u0, h(u0)), at(u1, h(u1)));
            draw_triangle(a, b, at(u0, 1.0), color);
            draw_triangle(b, at(u1, 1.0), at(u0, 1.0), color);
        }
    };
    match m {
        MapKind::Hills => ground(0.65, 0.12, 1.2),
        MapKind::Mountain => {
            ground(0.85, 0.03, 1.0);
            draw_triangle(at(0.2, 0.9), at(0.8, 0.9), at(0.5, 0.05), color);
        }
        MapKind::Cube => {
            draw_rectangle_lines(r.x + r.w * 0.15, r.y, r.w * 0.7, r.h, line * 1.5, color);
            draw_circle(at(0.3, 0.85).x, at(0.3, 0.85).y, 2.5, color);
            draw_circle(at(0.7, 0.85).x, at(0.7, 0.85).y, 2.5, color);
        }
        MapKind::Planets => {
            for (u, v, k) in [(0.22, 0.6, 0.28), (0.62, 0.35, 0.4), (0.85, 0.82, 0.18)] {
                let p = at(u, v);
                draw_circle(p.x, p.y, r.h * k * 0.5 + 2.0, color);
            }
        }
        MapKind::Islands => {
            for (u, v, w) in [(0.05, 0.75, 0.35), (0.38, 0.35, 0.28), (0.66, 0.65, 0.3)] {
                let p = at(u, v);
                draw_rectangle(p.x, p.y, r.w * w, r.h * 0.14, color);
                draw_triangle(
                    p + vec2(0.0, r.h * 0.14),
                    p + vec2(r.w * w, r.h * 0.14),
                    p + vec2(r.w * w * 0.5, r.h * 0.34),
                    color,
                );
            }
        }
        MapKind::Loop => {
            ground(0.85, 0.03, 1.0);
            // Une flèche qui sort à droite et revient par la gauche.
            let n = 14;
            let pt = |i: usize| {
                let t = std::f32::consts::PI * i as f32 / n as f32;
                vec2(
                    c.x + r.w * 0.42 * t.cos(),
                    r.y + r.h * 0.7 - r.h * 0.55 * t.sin(),
                )
            };
            for i in 0..n {
                let (a, b) = (pt(i), pt(i + 1));
                draw_line(a.x, a.y, b.x, b.y, line, color);
            }
            let end = pt(0);
            draw_triangle(
                end + vec2(-6.0, -2.0),
                end + vec2(6.0, -2.0),
                end + vec2(0.0, 6.0),
                color,
            );
        }
        MapKind::Cave => {
            draw_rectangle(r.x, r.y, r.w, r.h * 0.18, color);
            for k in 0..5 {
                let u = 0.1 + k as f32 * 0.2;
                let depth = if k % 2 == 0 { 0.5 } else { 0.35 };
                draw_triangle(at(u - 0.07, 0.17), at(u + 0.07, 0.17), at(u, depth), color);
            }
            ground(0.85, 0.04, 1.5);
        }
        MapKind::Random => {
            let m = render::measure("?", r.h * 1.1);
            render::text(
                "?",
                c.x - m.width / 2.0,
                c.y + m.offset_y / 2.0,
                r.h * 1.1,
                color,
            );
        }
    }
}

/// Un dé (« autre tirage ») de côté `d`, centré sur `c`.
fn dice(c: Vec2, d: f32, color: Color) {
    let s = d * 0.8;
    draw_rectangle(c.x - s / 2.0, c.y - s / 2.0, s, s, WHITE);
    draw_rectangle_lines(c.x - s / 2.0, c.y - s / 2.0, s, s, 2.0, color);
    let dot = s * 0.1;
    for (u, v) in [
        (-0.25, -0.25),
        (0.0, 0.0),
        (0.25, 0.25),
        (0.25, -0.25),
        (-0.25, 0.25),
    ] {
        draw_circle(c.x + s * u, c.y + s * v, dot, color);
    }
}

/// Une ligne de cases de même taille, centrée sur `cx`, en haut à `y`.
fn row(items: Vec<Item>, cx: f32, w: f32, h: f32, y: f32) -> Vec<Placed> {
    let n = items.len();
    let total = n as f32 * (w + GAP) - GAP;
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| Placed {
            item,
            rect: Rect::new(cx - total / 2.0 + i as f32 * (w + GAP), y, w, h),
        })
        .collect()
}

fn card_fill(hover: bool) -> Color {
    Color::new(1.0, 1.0, 1.0, if hover { 1.0 } else { 0.8 })
}

/// Fond d'une case : blanc, bord rouge quand elle est choisie.
fn card(r: Rect, on: bool, hover: bool) {
    draw_rectangle(r.x, r.y, r.w, r.h, card_fill(hover));
    let (w, c) = if on {
        (3.0, render::ACCENT)
    } else {
        (2.0, render::INK)
    };
    draw_rectangle_lines(r.x, r.y, r.w, r.h, w, c);
}

/// Texte centré sur l'abscisse `x`, ligne de base à `y`.
fn centered_at(label: &str, x: f32, y: f32, size: f32, color: Color) {
    let m = render::measure(label, size);
    render::text(label, x - m.width / 2.0, y, size, color);
}

/// Texte centré dans la case, en plus petit s'il ne tient pas en largeur.
fn centered_label(label: &str, r: Rect, size: f32, color: Color) {
    let size = fit(label, size, r.w - 12.0);
    let m = render::measure(label, size);
    render::text(
        label,
        r.center().x - m.width / 2.0,
        r.center().y + m.offset_y / 2.0 - 2.0,
        size,
        color,
    );
}

/// Taille de texte, à partir de `size`, pour que `label` tienne dans
/// `width` (pas moins de 13).
fn fit(label: &str, mut size: f32, width: f32) -> f32 {
    while size > 13.0 && render::measure(label, size).width > width {
        size -= 1.0;
    }
    size
}
