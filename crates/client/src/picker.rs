//! Réglages du salon sur une seule page : la carte (type et « Nouvelle
//! carte »), les options de jeu, puis les flèches spéciales, chacune avec son
//! dessin. On s'y déplace à la souris ou aux flèches du clavier ; Entrée ou
//! Espace choisit la case en surbrillance.
//!
//! Partagé par le salon en ligne et le salon local contre l'IA (mode
//! développeur) : l'écran reçoit une [`Action`] et l'applique à sa façon
//! (message au serveur, ou réglage local).

use crate::i18n::{tr, tr_fr};
use crate::render;
use ballistic_core::{Category, MapKind, Mechanic, Rules};
use macroquad::prelude::*;

/// Ce que le joueur vient de choisir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Passer à ce type de carte.
    Map(MapKind),
    /// Tirer une nouvelle carte du même type (nouvelle graine).
    NewMap,
    /// Cocher ou décocher une mécanique.
    Toggle(Mechanic),
    /// Un des boutons du bas (« Prêt », « Jouer »…), par son rang.
    Button(usize),
}

/// Une case qu'on peut viser au clavier ou cliquer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    Map(MapKind),
    NewMap,
    Mechanic(Mechanic),
    Button(usize),
}

/// Une case et sa place à l'écran.
#[derive(Clone, Copy)]
struct Placed {
    item: Item,
    rect: Rect,
}

/// Un titre de partie (« Options de jeu »…) et son ordonnée.
struct Title {
    text: &'static str,
    y: f32,
}

/// Écart entre deux cases (px).
const GAP: f32 = 10.0;
/// Hauteur réservée à un titre de partie (px).
const TITLE_H: f32 = 24.0;
/// Puces de carte.
const CHIP_W: f32 = 170.0;
const CHIP_H: f32 = 44.0;
/// Cases d'option (la hauteur est celle de `render::toggle`).
const OPTION_W: f32 = 400.0;
const OPTION_H: f32 = 58.0;
/// Cases de flèche : toutes sur une ligne.
const ARROW_W: f32 = 196.0;
const ARROW_H: f32 = 92.0;
/// Boutons du bas.
const BUTTON_W: f32 = 300.0;
const BUTTON_H: f32 = 56.0;

/// Les réglages du salon, avec la case en surbrillance.
pub struct Picker {
    /// Case en surbrillance : rang de la ligne, puis de la case dans la ligne.
    row: usize,
    col: usize,
}

impl Picker {
    pub fn new() -> Self {
        Self { row: 0, col: 0 }
    }

    /// Dessine les réglages à partir de `top`, puis les `buttons` côte à
    /// côte en dessous. Renvoie ce qui a été choisi, et le bas des boutons.
    pub fn draw(&mut self, rules: &Rules, top: f32, buttons: &[&str]) -> (Option<Action>, f32) {
        let mut action = None;
        let (rows, titles) = layout(top, buttons);
        self.clamp(&rows);

        // Clavier : flèches pour se déplacer, Entrée ou Espace pour choisir.
        let before = self.focused(&rows).map(|p| p.rect.center());
        if is_key_pressed(KeyCode::Left) && self.col > 0 {
            self.col -= 1;
        }
        if is_key_pressed(KeyCode::Right) {
            self.col += 1;
        }
        let vertical = if is_key_pressed(KeyCode::Up) {
            Some(-1)
        } else if is_key_pressed(KeyCode::Down) {
            Some(1)
        } else {
            None
        };
        if let Some(d) = vertical {
            let row = self.row as i32 + d;
            if row >= 0 && (row as usize) < rows.len() {
                self.row = row as usize;
                // Sur la ligne d'arrivée, la case la plus proche en largeur.
                if let Some(c) = before {
                    self.col = nearest(&rows[self.row], c.x);
                }
            }
        }
        self.clamp(&rows);
        let activate = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::KpEnter)
            || is_key_pressed(KeyCode::Space);
        if activate {
            if let Some(p) = self.focused(&rows) {
                action = Some(p.item.action());
            }
        }

        // Souris : un clic choisit la case et la met en surbrillance.
        let mouse = Vec2::from(mouse_position());
        if is_mouse_button_pressed(MouseButton::Left) {
            for (r, row) in rows.iter().enumerate() {
                for (c, p) in row.iter().enumerate() {
                    if p.rect.contains(mouse) {
                        self.row = r;
                        self.col = c;
                        action = Some(p.item.action());
                    }
                }
            }
        }

        for t in &titles {
            render::centered_text(t.text, t.y, 20.0, render::QUIET);
        }
        let focus = self.focused(&rows).map(|p| p.item);
        for p in rows.iter().flatten() {
            draw_item(p, rules, buttons, p.rect.contains(mouse));
            if Some(p.item) == focus {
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
        // Sous les cartes : ce que fait la carte choisie.
        if let Some(chips) = rows.first() {
            let y = chips[0].rect.bottom() + 20.0;
            let line = match (rules.map, rules.map_seed) {
                // Le fond du salon est la 1re manche : on dit laquelle.
                (MapKind::Random, Some(seed)) => format!(
                    "{}  -  {} {}",
                    tr_fr(rules.map.description()),
                    tr("1re manche :", "round 1:"),
                    tr_fr(MapKind::Random.pick(seed, None).name())
                ),
                _ => format!(
                    "{}  -  {}",
                    tr_fr(rules.map.description()),
                    tr("nouvelle carte a chaque manche", "new map every round")
                ),
            };
            render::centered_text(&line, y, 18.0, render::QUIET);
        }
        let bottom = rows
            .last()
            .and_then(|r| r.first())
            .map_or(top, |p| p.rect.bottom());
        (action, bottom)
    }

    fn focused(&self, rows: &[Vec<Placed>]) -> Option<Placed> {
        rows.get(self.row).and_then(|r| r.get(self.col)).copied()
    }

    fn clamp(&mut self, rows: &[Vec<Placed>]) {
        self.row = self.row.min(rows.len().saturating_sub(1));
        let n = rows.get(self.row).map_or(0, |r| r.len());
        self.col = self.col.min(n.saturating_sub(1));
    }
}

impl Item {
    fn action(self) -> Action {
        match self {
            Item::Map(m) => Action::Map(m),
            Item::NewMap => Action::NewMap,
            Item::Mechanic(m) => Action::Toggle(m),
            Item::Button(i) => Action::Button(i),
        }
    }
}

/// Les cases ligne par ligne (cartes, options, flèches, boutons) et les
/// titres des parties.
fn layout(top: f32, buttons: &[&str]) -> (Vec<Vec<Placed>>, Vec<Title>) {
    let sw = screen_width();
    let mut rows = Vec::new();
    let mut titles = Vec::new();

    // Carte : un bouton par type, puis « Nouvelle carte ».
    let mut chips: Vec<Item> = MapKind::ALL.into_iter().map(Item::Map).collect();
    chips.push(Item::NewMap);
    let chip_w = CHIP_W.min((sw - 40.0) / chips.len() as f32 - GAP);
    let mut y = top;
    rows.push(centered_row(chips, chip_w, CHIP_H, y + CHIP_H / 2.0));
    // La description de la carte passe dessous.
    y += CHIP_H + 36.0;

    let shown = |category| -> Vec<Item> {
        Mechanic::ALL
            .into_iter()
            .filter(|m| m.category() == category)
            .map(Item::Mechanic)
            .collect()
    };

    // Options de jeu : sur trois colonnes au plus.
    let options = shown(Category::Options);
    if !options.is_empty() {
        titles.push(Title {
            text: tr("Options de jeu", "Game options"),
            y: y + 16.0,
        });
        y += TITLE_H;
        let cols = (((sw - 40.0 + GAP) / (OPTION_W + GAP)) as usize).clamp(1, 3);
        let w = OPTION_W.min((sw - 40.0) / cols as f32 - GAP);
        let left = sw / 2.0 - (cols as f32 * (w + GAP) - GAP) / 2.0;
        for chunk in options.chunks(cols) {
            rows.push(
                chunk
                    .iter()
                    .enumerate()
                    .map(|(c, &item)| Placed {
                        item,
                        rect: Rect::new(left + c as f32 * (w + GAP), y, w, OPTION_H),
                    })
                    .collect(),
            );
            y += OPTION_H + GAP;
        }
        y += 6.0;
    }

    // Flèches spéciales : toutes sur une ligne, avec leur dessin.
    let arrows = shown(Category::Arrows);
    if !arrows.is_empty() {
        titles.push(Title {
            text: tr("Fleches speciales", "Special arrows"),
            y: y + 16.0,
        });
        y += TITLE_H;
        let w = ARROW_W.min((sw - 40.0) / arrows.len() as f32 - GAP);
        rows.push(centered_row(arrows, w, ARROW_H, y + ARROW_H / 2.0));
        y += ARROW_H + GAP;
    }

    if !buttons.is_empty() {
        let y = y + 14.0 + BUTTON_H / 2.0;
        rows.push(centered_row(
            (0..buttons.len()).map(Item::Button).collect(),
            BUTTON_W,
            BUTTON_H,
            y,
        ));
    }
    (rows, titles)
}

fn draw_item(p: &Placed, rules: &Rules, buttons: &[&str], hover: bool) {
    let r = p.rect;
    match p.item {
        Item::Map(m) => {
            let on = rules.map == m;
            card(r, on, hover);
            centered_label(
                &tr_fr(m.name()),
                r,
                21.0,
                if on { render::ACCENT } else { render::INK },
            );
        }
        Item::NewMap => {
            card(r, false, hover);
            centered_label(tr("Nouvelle carte", "New map"), r, 21.0, render::INK);
        }
        Item::Mechanic(m) => {
            let on = rules.is_on(m);
            if m.category() == Category::Arrows {
                // Sous le titre « Fleches speciales », « Fleche » est sous-entendu.
                let name = tr_fr(m.name());
                let short = name
                    .strip_prefix("Fleche ")
                    .or_else(|| name.strip_suffix(" arrow"))
                    .unwrap_or(&name);
                arrow_card(m, &capitalized(short), on, r, hover);
            } else {
                render::toggle(
                    &tr_fr(m.name()),
                    &tr_fr(m.description()),
                    on,
                    r.center(),
                    r.w,
                );
            }
        }
        Item::Button(i) => {
            card(r, false, hover);
            centered_label(buttons.get(i).copied().unwrap_or(""), r, 30.0, render::INK);
        }
    }
}

/// Une ligne de cases de même taille, centrée à l'écran, à hauteur `y`.
fn centered_row(items: Vec<Item>, w: f32, h: f32, y: f32) -> Vec<Placed> {
    let n = items.len();
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| Placed {
            item,
            rect: Rect::new(row_x(n, w, i) - w / 2.0, y - h / 2.0, w, h),
        })
        .collect()
}

/// Centre de la case `i` d'une ligne centrée de `n` cases de largeur `w`.
fn row_x(n: usize, w: f32, i: usize) -> f32 {
    let total = n as f32 * (w + GAP) - GAP;
    screen_width() / 2.0 - total / 2.0 + w / 2.0 + i as f32 * (w + GAP)
}

/// Case de la ligne la plus proche de l'abscisse `x`.
fn nearest(row: &[Placed], x: f32) -> usize {
    row.iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            (a.rect.center().x - x)
                .abs()
                .total_cmp(&(b.rect.center().x - x).abs())
        })
        .map_or(0, |(i, _)| i)
}

/// Le texte avec une majuscule au début.
fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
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

/// Case d'une flèche spéciale : son dessin en haut, le nom dessous, et
/// une case à cocher dans le coin.
fn arrow_card(m: Mechanic, name: &str, on: bool, r: Rect, hover: bool) {
    card(r, on, hover);
    let icon = (r.h - 34.0).min(r.w * 0.5);
    let ic = vec2(r.center().x - 6.0, r.y + 6.0 + icon / 2.0);
    match m.arrow_kind() {
        Some(kind) => render::arrow_icon(kind, ic, icon),
        None => render::balloon_icon(ic, icon),
    }
    let size = fit(name, 21.0, r.w - 12.0);
    let mw = render::measure(name, size);
    render::text(
        name,
        r.center().x - mw.width / 2.0,
        r.bottom() - 10.0,
        size,
        if on { render::ACCENT } else { render::INK },
    );
    let b = 20.0;
    let (bx, by) = (r.right() - b - 8.0, r.y + 8.0);
    draw_rectangle_lines(bx, by, b, b, 2.0, render::INK);
    if on {
        draw_rectangle(bx + 4.0, by + 4.0, b - 8.0, b - 8.0, render::ACCENT);
    }
}

/// Taille de texte, à partir de `size`, pour que `label` tienne dans
/// `width` (pas moins de 14).
fn fit(label: &str, mut size: f32, width: f32) -> f32 {
    while size > 14.0 && render::measure(label, size).width > width {
        size -= 1.0;
    }
    size
}
