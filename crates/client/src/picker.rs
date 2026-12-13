//! Réglages du salon, rangés par thème : un onglet par sélecteur (la carte,
//! les options de jeu, les flèches spéciales). On s'y déplace à la souris ou
//! aux flèches du clavier ; Entrée ou Espace choisit la case en surbrillance.
//!
//! Partagé par le salon en ligne et le salon local contre l'IA (mode
//! développeur) : l'écran reçoit une [`Action`] et l'applique à sa façon
//! (message au serveur, ou réglage local).

use crate::dev;
use crate::render;
use ballistic_core::{Category, Level, MapKind, Mechanic, Rules};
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

/// Les sélecteurs, dans l'ordre des onglets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Map,
    Options,
    Arrows,
}

const TABS: [Tab; 3] = [Tab::Map, Tab::Options, Tab::Arrows];

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Map => "Carte",
            Tab::Options => "Options de jeu",
            Tab::Arrows => "Fleches speciales",
        }
    }

    fn category(self) -> Option<Category> {
        match self {
            Tab::Map => None,
            Tab::Options => Some(Category::Options),
            Tab::Arrows => Some(Category::Arrows),
        }
    }
}

/// Une case qu'on peut viser au clavier ou cliquer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    Tab(Tab),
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

/// Largeur d'un onglet (px).
const TAB_W: f32 = 270.0;
const TAB_H: f32 = 46.0;
/// Écart entre deux cases (px).
const GAP: f32 = 12.0;
/// Largeur d'une case d'option ou de flèche (px).
const CARD_W: f32 = 400.0;
/// Hauteur d'une case d'option.
const OPTION_H: f32 = 58.0;
/// Hauteur d'une case de flèche (avec son dessin).
const ARROW_H: f32 = 96.0;
/// Hauteur réservée au contenu des onglets, pour que les boutons du bas ne
/// sautent pas d'un onglet à l'autre (px).
const CONTENT_H: f32 = 216.0;
/// Taille d'une puce de carte.
const CHIP_W: f32 = 190.0;
const CHIP_H: f32 = 52.0;
/// Largeur des boutons du bas.
const BUTTON_W: f32 = 300.0;

/// Les sélecteurs du salon, avec la case en surbrillance.
pub struct Picker {
    tab: Tab,
    /// Case en surbrillance : rang de la ligne, puis de la case dans la ligne.
    row: usize,
    col: usize,
}

impl Picker {
    pub fn new() -> Self {
        Self {
            tab: Tab::Map,
            row: 0,
            col: 0,
        }
    }

    /// Dessine les onglets à partir de `top` (centre des onglets), le
    /// sélecteur ouvert, puis les `buttons` côte à côte en dessous. Renvoie
    /// ce qui a été choisi, et l'ordonnée sous les boutons.
    pub fn draw(&mut self, rules: &Rules, top: f32, buttons: &[&str]) -> (Option<Action>, f32) {
        let mut action = None;
        let mut rows = self.layout(rules, top, buttons);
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
        // Sur la ligne des onglets, se déplacer ouvre l'onglet.
        if let Some(Placed {
            item: Item::Tab(t), ..
        }) = self.focused(&rows)
        {
            if t != self.tab {
                self.tab = t;
                rows = self.layout(rules, top, buttons);
            }
        }
        let activate = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::KpEnter)
            || is_key_pressed(KeyCode::Space);
        if activate {
            if let Some(p) = self.focused(&rows) {
                action = self.activate(p.item);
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
                        action = self.activate(p.item);
                    }
                }
            }
            // Un onglet cliqué change les cases : on les replace.
            rows = self.layout(rules, top, buttons);
            self.clamp(&rows);
        }

        let focus = self.focused(&rows).map(|p| p.item);
        for p in rows.iter().flatten() {
            let hover = p.rect.contains(mouse);
            self.draw_item(p, rules, buttons, hover);
            if Some(p.item) == focus {
                let r = p.rect;
                draw_rectangle_lines(
                    r.x - 5.0,
                    r.y - 5.0,
                    r.w + 10.0,
                    r.h + 10.0,
                    3.0,
                    render::ACCENT,
                );
            }
        }
        if self.tab == Tab::Map {
            self.draw_map_text(rules, &rows);
        } else if !rows
            .iter()
            .flatten()
            .any(|p| matches!(p.item, Item::Mechanic(_)))
        {
            let y = top + TAB_H / 2.0 + GAP + 50.0;
            render::centered_text(
                "Rien a choisir ici pour l'instant (en essai : mode developpeur)",
                y,
                22.0,
                render::QUIET,
            );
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

    fn activate(&mut self, item: Item) -> Option<Action> {
        match item {
            Item::Tab(t) => {
                self.tab = t;
                None
            }
            Item::Map(m) => Some(Action::Map(m)),
            Item::NewMap => Some(Action::NewMap),
            Item::Mechanic(m) => Some(Action::Toggle(m)),
            Item::Button(i) => Some(Action::Button(i)),
        }
    }

    /// Les cases ligne par ligne : onglets, contenu de l'onglet ouvert, boutons.
    fn layout(&self, rules: &Rules, top: f32, buttons: &[&str]) -> Vec<Vec<Placed>> {
        let sw = screen_width();
        let dev = dev::enabled();
        let mut rows = Vec::new();
        let tab_w = TAB_W.min((sw - 40.0) / 3.0 - GAP);
        rows.push(centered_row(
            TABS.iter().map(|&t| Item::Tab(t)).collect(),
            tab_w,
            TAB_H,
            top,
        ));
        let first = top + TAB_H / 2.0 + GAP + 14.0;
        match self.tab.category() {
            None => {
                let maps: Vec<Item> = MapKind::ALL
                    .into_iter()
                    .filter(|m| m.shown(dev, rules.map))
                    .map(Item::Map)
                    .collect();
                let chip_w = CHIP_W.min((sw - 40.0) / maps.len().max(1) as f32 - GAP);
                rows.push(centered_row(maps, chip_w, CHIP_H, first + CHIP_H / 2.0));
                // La description de la carte passe entre les deux lignes.
                rows.push(centered_row(
                    vec![Item::NewMap],
                    BUTTON_W,
                    CHIP_H,
                    first + CHIP_H * 1.5 + 84.0,
                ));
            }
            Some(category) => {
                let shown: Vec<Item> = Mechanic::ALL
                    .into_iter()
                    .filter(|m| m.category() == category && m.shown(dev, rules))
                    .map(Item::Mechanic)
                    .collect();
                let h = if category == Category::Arrows {
                    ARROW_H
                } else {
                    OPTION_H
                };
                let cols = (((sw - 40.0 + GAP) / (CARD_W + GAP)) as usize).clamp(1, 3);
                let w = CARD_W.min((sw - 40.0) / cols as f32 - GAP);
                for (r, chunk) in shown.chunks(cols).enumerate() {
                    let y = first + h / 2.0 + r as f32 * (h + GAP);
                    // Les lignes incomplètes restent alignées à gauche des colonnes.
                    let left = sw / 2.0 - (cols as f32 * (w + GAP) - GAP) / 2.0;
                    rows.push(
                        chunk
                            .iter()
                            .enumerate()
                            .map(|(c, &item)| Placed {
                                item,
                                rect: Rect::new(left + c as f32 * (w + GAP), y - h / 2.0, w, h),
                            })
                            .collect(),
                    );
                }
            }
        }
        if !buttons.is_empty() {
            let content_bottom = rows
                .iter()
                .flatten()
                .map(|p| p.rect.bottom())
                .fold(first, f32::max);
            let y = content_bottom.max(first + CONTENT_H) + 24.0 + 28.0;
            rows.push(centered_row(
                (0..buttons.len()).map(Item::Button).collect(),
                BUTTON_W,
                56.0,
                y,
            ));
        }
        rows.retain(|r| !r.is_empty());
        rows
    }

    fn draw_item(&self, p: &Placed, rules: &Rules, buttons: &[&str], hover: bool) {
        let r = p.rect;
        let dev = dev::enabled();
        match p.item {
            Item::Tab(t) => {
                let open = t == self.tab;
                let count = t
                    .category()
                    .map_or(0, |c| rules.enabled().filter(|m| m.category() == c).count());
                let label = if count > 0 {
                    format!("{} ({count})", t.title())
                } else {
                    t.title().to_string()
                };
                draw_rectangle(r.x, r.y, r.w, r.h, card_fill(hover || open));
                if open {
                    // Onglet ouvert : bord épais et un soulignement rouge.
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, render::INK);
                    draw_rectangle(r.x + 3.0, r.bottom() - 9.0, r.w - 6.0, 6.0, render::ACCENT);
                    centered_label(&label, r, 26.0, render::INK);
                } else {
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, render::QUIET);
                    centered_label(&label, r, 24.0, render::QUIET);
                }
            }
            Item::Map(m) => {
                let on = rules.map == m;
                card(r, on, hover);
                let name = match m.level() {
                    Level::Dev if dev => format!("{} *", m.name()),
                    _ => m.name().to_string(),
                };
                centered_label(
                    &name,
                    r,
                    24.0,
                    if on { render::ACCENT } else { render::INK },
                );
            }
            Item::NewMap => {
                card(r, false, hover);
                centered_label("Nouvelle carte", r, 26.0, render::INK);
            }
            Item::Mechanic(m) => {
                // Dans l'onglet des flèches, « Fleche » est sous-entendu.
                let short = capitalized(m.name().strip_prefix("Fleche ").unwrap_or(m.name()));
                let name = match m.level() {
                    Level::Dev if dev => format!("{short} *"),
                    _ => short,
                };
                let on = rules.is_on(m);
                if m.category() == Category::Arrows {
                    arrow_card(m, &name, on, r, hover);
                } else {
                    render::toggle(&name, m.description(), on, r.center(), r.w);
                }
            }
            Item::Button(i) => {
                card(p.rect, false, hover);
                centered_label(buttons.get(i).copied().unwrap_or(""), r, 30.0, render::INK);
            }
        }
    }

    /// Onglet Carte : la description de la carte et son numéro.
    fn draw_map_text(&self, rules: &Rules, rows: &[Vec<Placed>]) {
        let Some(chips) = rows.get(1) else {
            return;
        };
        let y = chips[0].rect.bottom() + 30.0;
        render::centered_text(rules.map.description(), y, 22.0, render::QUIET);
        let line = match rules.map_seed {
            Some(seed) => format!("Carte {seed}, la meme a chaque manche"),
            None => "Une nouvelle carte a chaque manche".to_string(),
        };
        render::centered_text(&line, y + 28.0, 20.0, render::QUIET);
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

fn centered_label(label: &str, r: Rect, size: f32, color: Color) {
    let m = render::measure(label, size);
    render::text(
        label,
        r.center().x - m.width / 2.0,
        r.center().y + m.offset_y / 2.0 - 2.0,
        size,
        color,
    );
}

/// Case d'une flèche spéciale : son dessin à gauche, nom, explication et
/// OUI / NON à droite.
fn arrow_card(m: Mechanic, name: &str, on: bool, r: Rect, hover: bool) {
    card(r, on, hover);
    let icon = r.h - 16.0;
    let ic = vec2(r.x + 12.0 + icon / 2.0 + 8.0, r.center().y);
    match m.arrow_kind() {
        Some(kind) => render::arrow_icon(kind, ic, icon),
        None => render::balloon_icon(ic, icon),
    }
    let tx = r.x + icon + 40.0;
    render::text(name, tx, r.center().y - 8.0, 26.0, render::INK);
    render::text(
        m.description(),
        tx,
        r.center().y + 18.0,
        17.0,
        render::QUIET,
    );
    // Case à cocher dans le coin, comme les options.
    let size = 24.0;
    let (bx, by) = (r.x + r.w - size - 14.0, r.y + 14.0);
    draw_rectangle_lines(bx, by, size, size, 2.0, render::INK);
    if on {
        draw_rectangle(bx + 5.0, by + 5.0, size - 10.0, size - 10.0, render::ACCENT);
    }
}
