//! Les arbres : un tronc, des branches tirées au hasard, et des boules de
//! feuillage au bout. La même logique sur toutes les cartes : ce qui a un
//! contour arrête les flèches, puis brûle, et il reste un tronc nu.
//!
//! Pour les flèches, un arbre est un obstacle [`ObstacleLook::Trunk`] suivi de
//! rangs de [`ObstacleLook::Foliage`] empilés, qui épousent ce qu'on voit.
//! Une nouvelle espèce n'a qu'à donner son squelette ([`Tree::skeleton`]).

use crate::world::ObstacleLook;
use crate::{Aabb, Archer, Config, MapKind, Obstacle, Rng, Side, Vec2, World};

/// Nombre de rangs de feuillage.
const ROWS: usize = 6;
/// Demi-largeur du tronc d'un arbre de taille 1 (m).
const TRUNK: f32 = 0.18;
/// Taille des arbres tirés au sort.
const SIZE: (f32, f32) = (0.78, 1.0);

/// Forme d'un arbre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKind {
    /// Large feuillage étalé, sur quelques grosses branches.
    Round,
    /// Sapin en trois étages (carte Montagne).
    Pine,
}

/// Un étage de sapin : un triangle, pointe en haut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    /// Milieu de sa base.
    pub base: Vec2,
    pub half: f32,
    pub height: f32,
}

/// Étages d'un sapin de taille 1 : hauteur de la base, demi-largeur, hauteur (m).
const TIERS: [(f32, f32, f32); 3] = [(0.95, 1.7, 2.2), (2.3, 1.35, 2.0), (3.6, 0.98, 1.8)];
/// Taille des sapins tirés au sort.
const PINE_SIZE: (f32, f32) = (0.75, 1.1);
/// Sapins de la carte Montagne, à deux joueurs, et un de plus par joueur en plus.
const PINES: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tree {
    pub kind: TreeKind,
    /// Pied du tronc, au niveau du sol.
    pub foot: Vec2,
    /// 1 = environ 8 m de large et 7 m de haut (sapin : 3,4 m et 5,4 m).
    pub size: f32,
    pub seed: u64,
    /// Son tronc, dans `World::obstacles` ; les rangs de feuillage suivent.
    pub trunk: usize,
}

/// Une branche, au repos. Le client les fait plier au vent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Branch {
    /// La branche qui la porte, plus haut dans la liste ; rien pour le tronc.
    pub parent: Option<usize>,
    /// Rang : 0 pour le tronc, puis 1, 2, 3 vers les pointes.
    pub level: usize,
    /// Angle avec sa mère (rad), positif vers la droite ; 0 = tout droit.
    pub angle: f32,
    pub length: f32,
    pub width: f32,
    /// Rayon de la boule de feuillage à son bout (0 = aucune).
    pub leaves: f32,
}

impl Tree {
    /// Ses branches, chacune après celle qui la porte. Toujours les mêmes
    /// pour le même arbre.
    pub fn skeleton(&self) -> Vec<Branch> {
        match self.kind {
            TreeKind::Round => self.round_skeleton(),
            TreeKind::Pine => self.pine_skeleton(),
        }
    }

    /// Un tronc droit en quatre morceaux, et deux branches à chaque nœud,
    /// qu'on ne voit que nues.
    fn pine_skeleton(&self) -> Vec<Branch> {
        // Longueur et largeur de chaque morceau, longueur de ses branches.
        const PARTS: [(f32, f32, f32); 4] = [
            (1.5, 0.36, 0.85),
            (1.25, 0.27, 0.72),
            (1.2, 0.19, 0.5),
            (0.75, 0.11, 0.0),
        ];
        let mut rng = Rng::new(self.seed ^ 0x51A9_1777_0B0E_55ED);
        let mut all: Vec<Branch> = Vec::new();
        let mut below = None;
        for (level, (length, width, side)) in PARTS.into_iter().enumerate() {
            let trunk = all.len();
            all.push(Branch {
                parent: below,
                level,
                angle: 0.0,
                length: length * self.size,
                width: width * self.size,
                leaves: 0.0,
            });
            below = Some(trunk);
            for turn in [-1.0, 1.0] {
                if side > 0.0 {
                    all.push(Branch {
                        parent: below,
                        level: level + 1,
                        angle: turn * rng.range(0.95, 1.2),
                        length: side * self.size * rng.range(0.85, 1.1),
                        width: 0.12 * self.size,
                        leaves: 0.0,
                    });
                }
            }
        }
        all
    }

    /// Les étages d'un sapin, de bas en haut ; vide pour les autres arbres.
    pub fn tiers(&self) -> Vec<Tier> {
        if self.kind != TreeKind::Pine {
            return Vec::new();
        }
        let tier = |(y, half, height): (f32, f32, f32)| Tier {
            base: self.foot + Vec2::new(0.0, y * self.size),
            half: half * self.size,
            height: height * self.size,
        };
        TIERS.into_iter().map(tier).collect()
    }

    fn round_skeleton(&self) -> Vec<Branch> {
        const WIDTH: [f32; 4] = [0.36, 0.23, 0.14, 0.085];
        let mut rng = Rng::new(self.seed ^ 0x7EE5_0F1E_A7E5_B0A7);
        let mut all = vec![Branch {
            parent: None,
            level: 0,
            angle: 0.0,
            length: 2.3 * self.size,
            width: WIDTH[0] * self.size,
            leaves: 0.0,
        }];
        let mut next = 0;
        while next < all.len() {
            let from = all[next];
            let level = from.level + 1;
            // Trois grosses branches, qui se divisent deux fois.
            let count = match level {
                1 => 3,
                2 if rng.next_f32() < 0.35 => 3,
                2 | 3 => 2,
                _ => 0,
            };
            for k in 0..count {
                let side = k as f32 / (count - 1) as f32 * 2.0 - 1.0;
                // Celle du milieu continue le tronc, presque droite.
                let middle = level == 1 && k == 1;
                let spread = if level == 1 { 0.62 } else { 0.5 };
                let loose = if middle { 0.05 } else { 0.14 };
                let grow = if middle { 1.1 } else { 1.0 };
                all.push(Branch {
                    parent: Some(next),
                    level,
                    angle: side * spread + rng.range(-loose, loose),
                    length: from.length * rng.range(0.66, 0.82) * grow,
                    width: WIDTH[level] * self.size,
                    leaves: match level {
                        1 => 0.0,
                        _ => self.size * rng.range(0.8, 1.02),
                    },
                });
            }
            next += 1;
        }
        all
    }

    /// Ses boules de feuillage au repos : centre et rayon.
    pub fn crown(&self) -> Vec<(Vec2, f32)> {
        if self.kind == TreeKind::Pine {
            // Trois boules dans chaque étage.
            let balls = |t: Tier| {
                let r = t.half * 0.36;
                let side = Vec2::new(t.half * 0.5, r);
                [
                    (t.base + Vec2::new(-side.x, side.y), r),
                    (t.base + side, r),
                    (t.base + Vec2::new(0.0, t.height * 0.42), r),
                ]
            };
            return self.tiers().into_iter().flat_map(balls).collect();
        }
        // Bout et angle de chaque branche.
        let mut tips: Vec<(Vec2, f32)> = Vec::new();
        let mut balls = Vec::new();
        for b in self.skeleton() {
            let (from, turn) = b.parent.map_or((self.foot, 0.0), |p| tips[p]);
            let angle = turn + b.angle;
            let tip = from + Vec2::new(libm::sinf(angle), libm::cosf(angle)) * b.length;
            tips.push((tip, angle));
            if b.leaves > 0.0 {
                balls.push((tip, b.leaves));
            }
        }
        balls
    }

    /// Hauteurs du bas et du haut du feuillage en `x`, s'il y en a.
    pub fn crown_at(&self, x: f32) -> Option<(f32, f32)> {
        if self.kind == TreeKind::Pine {
            let over = |t: &Tier| {
                let k = 1.0 - (x - t.base.x).abs() / t.half;
                (k > 0.0).then_some((t.base.y, t.base.y + t.height * k))
            };
            let all = self.tiers().iter().filter_map(over).collect::<Vec<_>>();
            return Some((all.first()?.0, all.last()?.1));
        }
        extent(self.crown().iter().map(|&(c, r)| (x - c.x, c.y, r)))
    }

    /// Bords gauche et droit du feuillage à la hauteur `y`, s'il y en a.
    fn span(&self, y: f32) -> Option<(f32, f32)> {
        if self.kind == TreeKind::Pine {
            let wide = |t: &Tier| {
                let k = (y - t.base.y) / t.height;
                (0.0..1.0).contains(&k).then_some(t.half * (1.0 - k))
            };
            let half = self.tiers().iter().filter_map(wide).reduce(f32::max)?;
            return Some((self.foot.x - half, self.foot.x + half));
        }
        extent(self.crown().iter().map(|&(c, r)| (y - c.y, c.x, r)))
    }

    /// Hauteurs du bas et du haut du feuillage.
    fn heights(&self) -> (f32, f32) {
        if let (Some(low), Some(high)) = (self.tiers().first(), self.tiers().last()) {
            return (low.base.y, high.base.y + high.height);
        }
        self.crown()
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), (c, r)| {
                (lo.min(c.y - r), hi.max(c.y + r))
            })
    }
}

/// Étendue, le long d'un axe, de ce qu'une droite coupe d'un groupe de
/// boules, données par leur distance à la droite, leur place sur l'axe et
/// leur rayon.
fn extent(balls: impl Iterator<Item = (f32, f32, f32)>) -> Option<(f32, f32)> {
    balls
        .filter(|(off, _, r)| off.abs() < *r)
        .map(|(off, at, r)| (at, libm::sqrtf(r * r - off * off)))
        .fold(None, |all, (at, half)| {
            let (lo, hi) = all.unwrap_or((at, at));
            Some((lo.min(at - half), hi.max(at + half)))
        })
}

impl World {
    /// Un arbre de cette carte, de taille et de forme tirées au sort, pas
    /// encore planté.
    pub(crate) fn draw_tree(&self, rng: &mut Rng) -> Tree {
        let (kind, size) = match self.map {
            MapKind::Mountain => (TreeKind::Pine, PINE_SIZE),
            _ => (TreeKind::Round, SIZE),
        };
        Tree {
            kind,
            foot: Vec2::ZERO,
            size: rng.range(size.0, size.1),
            seed: rng.next_u64(),
            trunk: 0,
        }
    }

    /// Les sapins de la carte Montagne : en bas des pentes, loin des archers
    /// et de la glace. Ils ont leur propre graine.
    pub(crate) fn place_pines(&mut self, seed: u64, cfg: &Config) {
        /// Écart avec un archer, plus grand du côté où il tire (m).
        const BEHIND: f32 = 4.5;
        const AHEAD: f32 = 9.0;
        let mut rng = Rng::new(seed ^ 0x9132_5A91_0C0F_FEE5);
        for _ in 0..PINES + self.archers.len().saturating_sub(2) {
            let tree = self.draw_tree(&mut rng);
            for _ in 0..40 {
                let x = rng.range(3.0, cfg.map_width - 3.0);
                let ground = |x: f32| self.terrain.height_at(x);
                let gentle = (ground(x + 1.0) - ground(x - 1.0)).abs() < 1.1;
                let low = ground(x) < cfg.ground_base + 6.0;
                let clear = |a: &Archer| {
                    let ahead = match a.side {
                        Side::Left => x - a.pos.x,
                        Side::Right => a.pos.x - x,
                    };
                    // Au milieu, un archer tire des deux côtés.
                    let behind = if self.archers.len() > 2 {
                        AHEAD
                    } else {
                        BEHIND
                    };
                    ahead > AHEAD || ahead < -behind
                };
                let half = TIERS[0].1 * tree.size;
                let icy = self.ice.iter().any(|&(a, b)| x > a - half && x < b + half);
                let crowded = (self.trees.iter()).any(|t| (t.foot.x - x).abs() < 3.0);
                if gentle && low && !icy && !crowded && self.archers.iter().all(clear) {
                    self.plant(tree, x);
                    break;
                }
            }
        }
    }

    /// Plante `tree` en `x` : son tronc, puis les rangs de son feuillage de
    /// bas en haut.
    pub fn plant(&mut self, mut tree: Tree, x: f32) {
        tree.foot = Vec2::new(x, self.terrain.height_at(x));
        tree.trunk = self.obstacles.len();
        let (low, high) = tree.heights();
        // Le tronc et la branche du milieu montent jusque dans le feuillage.
        let half = TRUNK * tree.size;
        let under = tree.crown_at(x).map_or(low, |(bottom, _)| bottom);
        self.obstacles.push(Obstacle {
            aabb: Aabb {
                min: Vec2::new(x - half, self.lowest_ground(x - half, x + half) - 0.3),
                max: Vec2::new(x + half, under + 0.2),
            },
            look: ObstacleLook::Trunk,
        });
        let row = (high - low) / ROWS as f32;
        for i in 0..ROWS {
            let y = low + i as f32 * row;
            let middle = y + row / 2.0;
            let Some((x0, x1)) = tree.span(middle) else {
                continue;
            };
            self.obstacles.push(Obstacle {
                aabb: Aabb {
                    min: Vec2::new(x0, y),
                    max: Vec2::new(x1, y + row),
                },
                look: ObstacleLook::Foliage,
            });
        }
        self.trees.push(tree);
    }
}
