//! L'interface du salon, par-dessus le feu de camp : le panneau de la carte
//! et celui du mode (accrochés aux arbres) s'ouvrent en grand, et notre
//! archer ouvre les chapeaux. Les modes sont des lots de modificateurs :
//! cocher ou décocher un modificateur passe en mode « Perso ». Les options
//! (vent) se cochent en plus, avec la carte.
//!
//! On s'y déplace à la souris ou aux flèches du clavier (vers la case la
//! plus proche dans la direction) ; Entrée ou Espace choisit la case en
//! surbrillance, Échap referme.
//!
//! Partagé par le salon en ligne et le salon local contre l'IA : l'écran
//! reçoit une [`Action`] et l'applique à sa façon (message au serveur, ou
//! réglage local).

use crate::i18n::{tr, tr_fr};
use crate::preview::Preview;
use crate::scene::paint::{Align, TEXT};
use crate::scene::shapes::{CREAM, PLANK, WALL, YELLOW};
use crate::scene::{self, has_icon, mechanic_icon, vignette, Scene};
use crate::style::{self, mix, Pen, OUTLINE};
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
    /// Le grand bouton (« Prêt », « Jouer »).
    Main,
    /// Quitter le salon.
    Back,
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

/// Un panneau ouvert en grand.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    Map,
    Mode,
    Hat,
}

/// Une case qu'on peut viser au clavier ou cliquer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    Open(Panel),
    Close,
    Character(Character),
    Map(MapKind),
    NewMap,
    Mode(GameMode),
    /// Un modificateur (mort subite, flèche spéciale…) ou une option (vent).
    Check(Mechanic),
    Main,
    Back,
}

/// Une case et sa place dans la scène.
#[derive(Clone, Copy)]
struct Placed {
    item: Item,
    rect: Rect,
}

/// Le grand panneau de la carte et du mode.
const SHEET: Rect = Rect::new(140.0, 74.0, 1000.0, 556.0);
/// Celui des chapeaux.
const HATS: Rect = Rect::new(210.0, 190.0, 860.0, 340.0);
/// L'aperçu de la carte de la première manche.
const PREVIEW: Rect = Rect::new(696.0, 150.0, 408.0, 230.0);

/// Ce que l'interface montre du salon.
pub struct Shown<'a> {
    pub settings: &'a Settings,
    pub me: Character,
    pub color: Color,
    /// Texte du grand bouton, et s'il est enfoncé ; `None` : pas de bouton.
    pub main: Option<(&'a str, bool)>,
    pub back: &'a str,
    /// Changer un réglage annule les « prêt » des autres.
    pub online: bool,
}

#[derive(Default)]
pub struct Picker {
    open: Option<Panel>,
    focus: Option<Item>,
    /// On joue au clavier : la case visée est entourée.
    keys: bool,
}

impl Picker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Referme le panneau ouvert. Faux s'il n'y en avait pas.
    pub fn close(&mut self) -> bool {
        self.focus = self.open.map(Item::Open);
        self.open.take().is_some()
    }

    /// Dessine l'interface par-dessus la scène et renvoie ce qui a été
    /// choisi. `preview` : la carte de la première manche.
    pub fn draw(
        &mut self,
        scene: &mut Scene,
        preview: &mut Preview,
        shown: &Shown,
    ) -> Option<Action> {
        if !scene.at_camp() {
            scene.hot = None;
            return None;
        }
        let items = self.items(shown);
        let mouse = scene.mouse();
        let hovered = items.iter().position(|p| p.rect.contains(mouse));
        if mouse_delta_position() != Vec2::ZERO || is_mouse_button_pressed(MouseButton::Left) {
            self.keys = false;
        }
        let mut chosen = None;
        let visible = self.keys;
        self.navigate(&items);
        let activate = [KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]
            .into_iter()
            .any(is_key_pressed);
        if activate && visible {
            chosen = self.focus;
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            let sheet = self.open.map(sheet_of);
            match hovered {
                Some(i) => {
                    self.focus = Some(items[i].item);
                    chosen = self.focus;
                }
                // Un clic à côté du panneau le referme.
                None if sheet.is_some_and(|s| !s.contains(mouse)) => chosen = Some(Item::Close),
                None => {}
            }
        }

        let pointed = if self.keys {
            items.iter().find(|p| Some(p.item) == self.focus)
        } else {
            hovered.map(|i| &items[i])
        };
        scene.hot = pointed.map(|p| p.rect);
        self.draw_items(scene, preview, shown, &items, pointed.map(|p| p.item));
        if let (true, Some(p)) = (self.keys, pointed) {
            scene.paint.ring(p.rect, 14.0, CREAM);
        }

        match chosen? {
            Item::Open(panel) => {
                self.open = Some(panel);
                self.focus = Some(match panel {
                    Panel::Map => Item::Map(shown.settings.map),
                    Panel::Mode => Item::Mode(shown.settings.mode()),
                    Panel::Hat => Item::Character(shown.me),
                });
                None
            }
            Item::Close => {
                self.close();
                None
            }
            Item::Character(c) => {
                remember_character(c);
                // On voit tout de suite son archer avec.
                self.close();
                Some(Action::Character(c))
            }
            Item::Map(m) => Some(Action::Map(m)),
            Item::NewMap => Some(Action::NewMap),
            Item::Mode(m) => Some(Action::Mode(m)),
            Item::Check(m) => Some(Action::Modifier(m, !shown.settings.mods.is_on(m))),
            Item::Main => Some(Action::Main),
            Item::Back => Some(Action::Back),
        }
    }

    /// Flèches du clavier : la case voisine dans la direction.
    fn navigate(&mut self, items: &[Placed]) {
        let dir = [
            (KeyCode::Left, vec2(-1.0, 0.0)),
            (KeyCode::Right, vec2(1.0, 0.0)),
            (KeyCode::Up, vec2(0.0, -1.0)),
            (KeyCode::Down, vec2(0.0, 1.0)),
        ]
        .into_iter()
        .find(|&(key, _)| is_key_pressed(key));
        let at = items.iter().position(|p| Some(p.item) == self.focus);
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        if !self.keys && (dir.is_some() || enter) {
            // Première touche : on montre d'abord où l'on est.
            self.keys = true;
            if at.is_none() {
                self.focus = items
                    .iter()
                    .find(|p| p.item == Item::Main)
                    .or(items.first())
                    .map(|p| p.item);
            }
        } else if let Some((_, d)) = dir {
            let i = at.unwrap_or(0);
            self.focus = Some(items[neighbour(items, i, d).unwrap_or(i)].item);
        }
    }

    /// Les cases actives, et leur place.
    fn items(&self, shown: &Shown) -> Vec<Placed> {
        let mut items = Vec::new();
        let mut put = |item, rect| items.push(Placed { item, rect });
        let done = |sheet: Rect| Rect::new(640.0 - 100.0, sheet.bottom() - 74.0, 200.0, 54.0);
        match self.open {
            None => {
                put(Item::Open(Panel::Map), scene::MAP_BOARD);
                put(Item::Open(Panel::Hat), scene::MY_SEAT);
                put(Item::Open(Panel::Hat), hat_button());
                put(Item::Open(Panel::Mode), scene::MODE_BOARD);
                if shown.main.is_some() {
                    put(Item::Main, Rect::new(1080.0, 20.0, 180.0, 66.0));
                }
                put(Item::Back, Rect::new(20.0, 20.0, 128.0, 48.0));
            }
            Some(Panel::Map) => {
                for (i, m) in MapKind::ALL.into_iter().enumerate() {
                    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
                    let rect = Rect::new(176.0 + col * 126.0, 146.0 + row * 122.0, 114.0, 110.0);
                    put(Item::Map(m), rect);
                }
                for m in Mechanic::OPTIONS {
                    put(Item::Check(m), Rect::new(176.0, 400.0, 492.0, 52.0));
                }
                put(Item::NewMap, Rect::new(PREVIEW.x, 400.0, PREVIEW.w, 52.0));
                put(Item::Close, done(SHEET));
            }
            Some(Panel::Mode) => {
                let (icons, plain): (Vec<Mechanic>, Vec<Mechanic>) =
                    Mechanic::MODIFIERS.into_iter().partition(|&m| has_icon(m));
                let row = |n: usize, i: usize| {
                    let w = (928.0 - 14.0 * (n - 1) as f32) / n as f32;
                    (176.0 + i as f32 * (w + 14.0), w)
                };
                for (i, m) in GameMode::ALL.into_iter().enumerate() {
                    let (x, w) = row(GameMode::ALL.len(), i);
                    put(Item::Mode(m), Rect::new(x, 146.0, w, 62.0));
                }
                for (i, &m) in plain.iter().enumerate() {
                    let (x, w) = row(plain.len(), i);
                    put(Item::Check(m), Rect::new(x, 232.0, w, 52.0));
                }
                for (i, &m) in icons.iter().enumerate() {
                    let (x, w) = row(icons.len(), i);
                    put(Item::Check(m), Rect::new(x, 298.0, w, 132.0));
                }
                put(Item::Close, done(SHEET));
            }
            Some(Panel::Hat) => {
                for (i, c) in Character::ALL.into_iter().enumerate() {
                    let rect = Rect::new(246.0 + i as f32 * 160.0, 272.0, 148.0, 160.0);
                    put(Item::Character(c), rect);
                }
                put(Item::Close, done(HATS));
            }
        }
        items
    }

    fn draw_items(
        &self,
        scene: &Scene,
        preview: &mut Preview,
        shown: &Shown,
        items: &[Placed],
        pointed: Option<Item>,
    ) {
        let paint = &scene.paint;
        paint.raw();
        if let Some(panel) = self.open {
            // La nuit tombe un peu plus autour du panneau.
            let all = paint.frame.get().visible();
            let dark = Color::new(0.09, 0.11, 0.2, 0.5);
            draw_rectangle(all.x, all.y, all.w, all.h, dark);
            let sheet = sheet_of(panel);
            paint.slab(sheet, 26.0, WALL);
            let title = match panel {
                Panel::Map => tr("Carte", "Map"),
                Panel::Mode => tr("Mode de jeu", "Game mode"),
                Panel::Hat => tr("Chapeau", "Hat"),
            };
            let at = vec2(640.0, sheet.y + 42.0);
            paint.write(title, at, 36.0, TEXT, Align::Center, true, 0.0);
        }
        let settings = shown.settings;
        for p in items {
            let (r, hot) = (p.rect, pointed == Some(p.item));
            let tile = |on: bool, base: Color| {
                let c = if on { YELLOW } else { base };
                paint.slab(r, 14.0, if hot && !on { mix(c, YELLOW, 0.35) } else { c });
            };
            let label = |text: &str, y: f32, size: f32| {
                let size = paint.fit(text, size, r.w - 14.0);
                paint.text(text, vec2(r.center().x, y), size, TEXT, Align::Center);
            };
            match p.item {
                Item::Open(Panel::Hat) if r == hat_button() => {
                    let text = tr("Chapeau", "Hat");
                    scene.pill_look(text, r, CREAM, 21.0, hot);
                }
                // Les panneaux et l'archer font partie de la scène.
                Item::Open(_) => {}
                Item::Close => scene.pill_look(tr("Fermer", "Close"), r, PLANK, 26.0, hot),
                Item::Back => scene.pill_look(shown.back, r, CREAM, 21.0, hot),
                Item::Main => {
                    let (text, on) = shown.main.unwrap_or_default();
                    let color = if on {
                        scene::READY_ON
                    } else {
                        scene::READY_OFF
                    };
                    scene.pill_look(text, r, color, 32.0, hot);
                }
                Item::Character(c) => {
                    tile(shown.me == c, CREAM);
                    let color = if shown.me == c || hot {
                        shown.color
                    } else {
                        mix(shown.color, WHITE, 0.45)
                    };
                    bust(vec2(r.center().x - 2.0, r.y + 76.0), 26.0, color, c);
                    label(&tr_fr(c.name()), r.bottom() - 20.0, 19.0);
                }
                Item::Map(m) => {
                    tile(settings.map == m, CREAM);
                    let picture = Rect::new(r.x + 8.0, r.y + 8.0, r.w - 16.0, 66.0);
                    vignette::draw(paint, m, picture, scene.time());
                    label(&tr_fr(m.name()), r.bottom() - 17.0, 18.0);
                }
                Item::NewMap => {
                    tile(false, CREAM);
                    let text = tr("Autre tirage", "Reroll map");
                    let w = paint.width(text, 23.0);
                    let x = r.center().x - (w + 44.0) / 2.0;
                    vignette::dice(vec2(x + 15.0, r.center().y), 14.0, OUTLINE);
                    let at = vec2(x + 44.0, r.center().y);
                    paint.text(text, at, 23.0, TEXT, Align::Left);
                }
                Item::Mode(m) => {
                    tile(settings.mode() == m, CREAM);
                    label(&tr_fr(m.name()), r.center().y - 1.0, 27.0);
                }
                Item::Check(m) if has_icon(m) => {
                    let on = settings.mods.is_on(m);
                    tile(on, CREAM);
                    mechanic_icon(m, vec2(r.center().x, r.y + 56.0), 70.0);
                    checkbox(vec2(r.right() - 34.0, r.y + 8.0), 26.0, on);
                    let name = tr_fr(m.name());
                    label(&name, r.bottom() - 20.0, 18.0);
                }
                Item::Check(m) => {
                    let on = settings.mods.is_on(m);
                    tile(on, CREAM);
                    checkbox(vec2(r.x + 13.0, r.center().y - 14.0), 28.0, on);
                    let mut text = tr_fr(m.name());
                    if Mechanic::OPTIONS.contains(&m) {
                        let more = tr_fr(m.description()).to_lowercase();
                        text = format!("{text}{} {more}", tr(" :", ":"));
                    }
                    let size = paint.fit(&text, 21.0, r.w - 66.0);
                    let at = vec2(r.x + 54.0, r.center().y);
                    paint.text(&text, at, size, TEXT, Align::Left);
                }
            }
        }
        match self.open {
            Some(Panel::Map) => {
                preview.draw(paint, PREVIEW);
                let line = map_line(settings);
                paint.paragraph(&line, vec2(640.0, 484.0), 20.0, 920.0, TEXT);
            }
            Some(Panel::Mode) => {
                let text = match pointed {
                    Some(Item::Check(m)) => format!(
                        "{}{} {}",
                        tr_fr(m.name()),
                        tr(" :", ":"),
                        tr_fr(m.description())
                    ),
                    _ => tr(
                        "Un mode coche ses règles et ses flèches. Change une case : tu passes en Perso.",
                        "A mode checks its rules and arrows. Change any box to switch to Custom.",
                    )
                    .to_string(),
                };
                paint.paragraph(&text, vec2(640.0, 466.0), 21.0, 900.0, TEXT);
            }
            _ => {}
        }
        if shown.online && matches!(self.open, Some(Panel::Map | Panel::Mode)) {
            let text = tr(
                "Changer la carte ou le mode annule les « prêt »",
                "Changing the map or mode cancels everyone's \"ready\"",
            );
            let soft = mix(TEXT, WALL, 0.25);
            paint.text(text, vec2(640.0, 526.0), 18.0, soft, Align::Center);
        }
    }
}

fn sheet_of(panel: Panel) -> Rect {
    match panel {
        Panel::Map | Panel::Mode => SHEET,
        Panel::Hat => HATS,
    }
}

fn hat_button() -> Rect {
    Rect::new(20.0, 652.0, 128.0, 48.0)
}

/// Tête et épaules d'un archer, le centre de la tête en `c`.
fn bust(c: Vec2, r: f32, color: Color, character: Character) {
    let pen = Pen::screen(2.4);
    let cloth = mix(color, WHITE, 0.24);
    let at = |x: f32, y: f32| c + vec2(x, y) * r;
    let body = [at(-0.95, 1.6), at(-0.6, 0.85), at(0.6, 0.85), at(0.95, 1.6)];
    pen.shape(&body, cloth, 4.0);
    let (up, front) = (vec2(0.0, -1.0), vec2(1.0, 0.0));
    style::head(pen, c, up, front, r, style::SKIN, cloth, character);
}

/// Case à cocher de côté `b`, coin haut-gauche en `at`.
fn checkbox(at: Vec2, b: f32, on: bool) {
    let points = style::round_rect(at, at + Vec2::splat(b), b * 0.28);
    let fill = if on { scene::READY_ON } else { WHITE };
    Pen::screen(2.0).shape(&points, fill, 0.0);
    if on {
        let check = [(0.22, 0.54), (0.42, 0.74), (0.8, 0.28)].map(|(x, y)| at + vec2(x, y) * b);
        Pen::screen(0.0).stroke(&check, b * 0.15, OUTLINE);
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
        _ => tr("nouvelle carte à chaque manche", "new map every round").to_string(),
    });
    parts.join("  -  ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toutes les cases de chaque panneau tiennent dedans, sans se toucher,
    /// et le clavier peut toutes les atteindre.
    #[test]
    fn every_box_fits_and_is_reachable() {
        let settings = Settings::default();
        let shown = Shown {
            settings: &settings,
            me: Character::Archer,
            color: WHITE,
            main: Some(("Prêt", false)),
            back: "Retour",
            online: true,
        };
        for open in [None, Some(Panel::Map), Some(Panel::Mode), Some(Panel::Hat)] {
            let picker = Picker {
                open,
                ..Picker::new()
            };
            let items = picker.items(&shown);
            for (i, a) in items.iter().enumerate() {
                if let Some(panel) = open {
                    let sheet = sheet_of(panel);
                    assert!(sheet.contains(a.rect.point()), "{:?}", a.item);
                    assert!(sheet.contains(a.rect.point() + a.rect.size()));
                }
                for b in &items[i + 1..] {
                    assert!(!a.rect.overlaps(&b.rect), "{:?} {:?}", a.item, b.item);
                }
            }
            let mut seen = vec![0];
            let mut next = 0;
            while next < seen.len() {
                for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                    if let Some(j) = neighbour(&items, seen[next], d) {
                        if !seen.contains(&j) {
                            seen.push(j);
                        }
                    }
                }
                next += 1;
            }
            assert_eq!(seen.len(), items.len(), "{open:?}");
        }
    }
}
