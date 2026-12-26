//! Aperçu de la carte choisie dans un salon, avec ses archers, ses obstacles
//! et sa roche : celle de la première manche.

use crate::animals;
use crate::dream;
use crate::effects::{self, Effects};
use crate::insects;
use crate::isles;
use crate::render;
use crate::scene::paint::{Paint, TEXT};
use crate::scene::vignette;
use crate::style::{self, Pen};
use crate::toybox;
use crate::view::View;
use ballistic_core::{Archer, Character, Config, Settings, World, MAX_PLAYERS};
use macroquad::prelude::*;

pub struct Preview {
    world: World,
    cfg: Config,
    /// Archers présents, dans leur couleur : les places libres sont en gris clair.
    present: usize,
    rules: Settings,
    /// Personnages des archers présents.
    characters: Vec<Character>,
    /// Contre l'IA : le deuxième archer est un épouvantail.
    pub vs_ai: bool,
}

impl Preview {
    pub fn new(rules: &Settings, present: usize, characters: &[Character]) -> Self {
        let players = present.clamp(2, MAX_PLAYERS);
        let cfg = rules.config_for(players);
        // Même aperçu pour tout le monde : la graine de la carte choisie dans
        // le salon (la carte du match), sinon une graine propre au type.
        let world = World::duel(0x5A_1017 + rules.map.index() as u64, &cfg);
        Self {
            world,
            cfg,
            present,
            rules: *rules,
            characters: characters.to_vec(),
            vs_ai: false,
        }
    }

    /// Montre la carte de ces réglages, avec `present` archers coiffés de
    /// leurs `characters`.
    pub fn show(&mut self, rules: &Settings, present: usize, characters: &[Character]) {
        let players = present.clamp(2, MAX_PLAYERS);
        if self.rules != *rules || self.world.archers.len() != players {
            *self = Self {
                vs_ai: self.vs_ai,
                ..Self::new(rules, present, characters)
            };
        } else {
            self.present = present;
            self.characters = characters.to_vec();
        }
    }

    /// Vue d'ensemble de la carte, d'où part la caméra d'une partie.
    pub fn view(&self) -> View {
        View::whole_map(&self.world, &self.cfg)
    }

    /// L'archer `i`, gris si sa place est libre.
    fn portrait(&self, i: usize) -> (Archer, render::Look) {
        let color = if i < self.present {
            render::player_color(i)
        } else {
            render::GHOST
        };
        let character = self.characters.get(i).copied().unwrap_or_default();
        let look = render::Look {
            scarecrow: self.vs_ai && i == 1,
            ..render::Look::new(color, character, &self.world)
        };
        (self.world.archers[i], look)
    }

    /// Dessine la carte dans `r` (coordonnées de la scène).
    pub fn draw(&self, paint: &Paint, r: Rect) {
        let mut frame = style::round_rect(r.point(), r.point() + r.size(), 12.0);
        let pen = Pen::screen(2.4);
        pen.shape(&frame, vignette::sky(self.world.map), 0.0);

        paint.clip(Some(r));
        // La vue de tout l'écran dont le morceau `r` montre la carte.
        let on_screen = paint.frame.get().to_screen(r);
        let screen = vec2(screen_width(), screen_height());
        let whole = self.view();
        let height = whole.width * screen.y / screen.x;
        let px = (whole.width / on_screen.w).max(height / on_screen.h);
        let off = (on_screen.center() - screen / 2.0) * px;
        let view = View {
            center: whole.center + vec2(-off.x, off.y),
            width: px * screen.x,
        };
        set_camera(&view.camera());
        let still = Effects::default();
        render::ground(&self.world, &still, view);
        effects::pond(&self.world, &still, view);
        still.snow.draw(&self.world, view);
        animals::burrows(&self.world, px);
        insects::draw(&self.world, &still, view);
        toybox::solid(&self.world.toys, px);
        render::extras(&self.world, px);
        let shown = animals::resting(&self.world);
        animals::draw(&self.world, &shown, px);
        isles::front(&self.world, &still.depths, view);
        let archers: Vec<_> = (0..self.world.archers.len())
            .map(|i| self.portrait(i))
            .collect();
        for (archer, look) in &archers {
            render::archer(archer, &self.cfg, None, *look, px);
        }
        let cast = dream::Cast {
            animals: &shown,
            arrows: &[],
            archers,
        };
        dream::around(&self.world, &still.passages, &cast, &self.cfg, view);
        paint.stage_camera(0.0);
        paint.clip(None);
        frame.push(frame[0]);
        pen.stroke(&frame, 3.4, style::mix(style::OUTLINE, TEXT, 0.3));
    }
}
