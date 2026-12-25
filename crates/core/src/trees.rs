//! Les arbres : un tronc, des branches tirées au hasard, et des boules de
//! feuillage au bout. La même logique sur toutes les cartes : ce qui a un
//! contour arrête les flèches, puis brûle, et il reste un tronc nu.
//!
//! Pour les flèches, un arbre est un obstacle [`ObstacleLook::Trunk`] suivi de
//! rangs de [`ObstacleLook::Foliage`] empilés, qui épousent ce qu'on voit.
//! Une nouvelle espèce n'a qu'à donner son squelette ([`Tree::skeleton`]).

use crate::world::ObstacleLook;
use crate::{Aabb, Obstacle, Rng, Vec2, World};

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
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tree {
    pub kind: TreeKind,
    /// Pied du tronc, au niveau du sol.
    pub foot: Vec2,
    /// 1 = environ 8 m de large et 7 m de haut.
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
        }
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
        extent(self.crown().iter().map(|&(c, r)| (x - c.x, c.y, r)))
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
    /// Un arbre de taille et de forme tirées au sort, pas encore planté.
    pub(crate) fn draw_tree(rng: &mut Rng) -> Tree {
        Tree {
            kind: TreeKind::Round,
            foot: Vec2::ZERO,
            size: rng.range(SIZE.0, SIZE.1),
            seed: rng.next_u64(),
            trunk: 0,
        }
    }

    /// Plante `tree` en `x` : son tronc, puis les rangs de son feuillage de
    /// bas en haut.
    pub fn plant(&mut self, mut tree: Tree, x: f32) {
        tree.foot = Vec2::new(x, self.terrain.height_at(x));
        tree.trunk = self.obstacles.len();
        let crown = tree.crown();
        let low = (crown.iter().map(|(c, r)| c.y - r)).fold(f32::INFINITY, f32::min);
        let high = (crown.iter().map(|(c, r)| c.y + r)).fold(f32::NEG_INFINITY, f32::max);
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
            let balls = crown.iter().map(|&(c, r)| (middle - c.y, c.x, r));
            let Some((x0, x1)) = extent(balls) else {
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
