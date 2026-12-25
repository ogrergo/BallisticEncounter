//! Les arbres : un squelette de branches qui plie au vent, et un feuillage en
//! boules fondues en une seule forme. Leur forme et ce qu'ils arrêtent
//! viennent du cœur (`ballistic_core::Tree`) : ce qui a un contour est solide.
//! Valable pour toutes les cartes.

use crate::effects::Effects;
use crate::fire::{self, embers, flame, smoke};
use crate::hills::{self, hash};
use crate::render::breeze;
use crate::style::{self, mix, rgb, Pen};
use ballistic_core::{ArrowState, Tree, TreeKind, World};
use macroquad::prelude::*;

const PINE: Color = rgb(0x6f9a92);
const SNOW: Color = rgb(0xffffff);
const SNOW_SHADE: Color = rgb(0xd6e2f0);
/// Feuillage qui roussit en brûlant.
const EMBER: Color = rgb(0xd08a55);
/// De combien plie chaque rang de branche, du tronc aux pointes.
const FLEX: [f32; 4] = [0.018, 0.05, 0.1, 0.17];
/// Durée du frémissement après un coup, et portée (s, m).
pub const SHAKE_TIME: f32 = 3.5;
const SHAKE_REACH: f32 = 4.0;
/// Vitesse de chute d'une feuille (m/s).
const LEAF_FALL: f32 = 0.95;
/// Feuilles que le vent détache d'un arbre, et temps entre deux (s).
const LOOSE_LEAVES: i32 = 3;
const LOOSE_EVERY: f32 = 11.0;

/// Une branche à l'instant présent.
struct Limb {
    from: Vec2,
    to: Vec2,
    level: usize,
    width: f32,
    leaves: f32,
}

/// Le vent en `x` : des rafales qui traversent la carte.
pub fn gust(wind: f32, x: f32, t: f32) -> f32 {
    let d = wind.signum();
    wind * (0.62
        + 0.3 * (x * 0.13 * d - t * 1.25).sin()
        + 0.16 * (x * 0.37 * d - t * 2.3 + 1.0).sin()
        + 0.1 * (t * 0.4).sin())
}

/// À quel point une flèche vient de secouer ce qui est en `at` (0 à 1).
fn shaken(effects: &Effects, at: Vec2) -> f32 {
    let one = |&(hit, age): &(Vec2, f32)| {
        let near = (1.0 - hit.distance(at) / SHAKE_REACH).max(0.0);
        near * (-2.2 * age).exp()
    };
    effects.shakes().iter().map(one).fold(0.0, f32::max)
}

/// Les branches de `tree`, pliées par le vent et les coups.
fn limbs(world: &World, effects: &Effects, tree: &Tree) -> Vec<Limb> {
    let (t, wind) = (get_time() as f32, breeze(world));
    let burnt = effects.tree_burnt(world, tree.trunk + 1);
    let salt = tree.seed as i32;
    let mut all: Vec<Limb> = Vec::new();
    let mut angles: Vec<f32> = Vec::new();
    for (i, b) in tree.skeleton().iter().enumerate() {
        let (from, turn) = match b.parent {
            Some(p) => (all[p].to, angles[p]),
            None => (vec2(tree.foot.x, tree.foot.y), 0.0),
        };
        let own = hash(salt ^ i as i32, 121) * 9.0;
        // Brûlé, il ne bouge presque plus.
        let flex = FLEX[b.level] * (1.0 - 0.93 * burnt);
        let push = gust(wind, from.x + from.y * 0.4, t) * 1.5;
        let idle = (0.12 + 0.34 * wind.abs()) * (t * (1.5 + b.level as f32 * 0.8) + own).sin();
        let jolt = shaken(effects, from) * 0.9 * (t * 17.0 + own).sin();
        let angle = turn + b.angle + flex * (push + idle + jolt);
        all.push(Limb {
            from,
            to: from + vec2(angle.sin(), angle.cos()) * b.length,
            level: b.level,
            width: b.width,
            leaves: b.leaves,
        });
        angles.push(angle);
    }
    all
}

/// Les deux couleurs possibles du feuillage.
fn leaf_color(tree: &Tree) -> Color {
    match tree.kind {
        TreeKind::Round => style::LEAVES[(tree.seed % 2) as usize],
        TreeKind::Pine => PINE,
    }
}

/// Tous les arbres, à dessiner avant le sol, qui cache leur pied.
pub fn draw(world: &World, effects: &Effects, px: f32) {
    for tree in &world.trees {
        draw_tree(world, effects, tree, Pen::world(px));
    }
}

fn draw_tree(world: &World, effects: &Effects, tree: &Tree, pen: Pen) {
    let t = get_time() as f32;
    let burnt = effects.tree_burnt(world, tree.trunk + 1);
    let limbs = limbs(world, effects, tree);
    let wood = hills::tint(world, mix(style::WOOD, style::CHAR, burnt));

    // Le pied s'évase dans la terre.
    let half = limbs[0].width / 2.0;
    let (x, y) = (tree.foot.x, tree.foot.y);
    let ground = |dx: f32| vec2(x + dx, world.terrain.height_at(x + dx) - 0.15);
    let foot = [
        ground(-half * 2.0),
        vec2(x - half * 1.25, y + 0.22),
        vec2(x - half, y + 0.8 * tree.size),
        vec2(x + half, y + 0.8 * tree.size),
        vec2(x + half * 1.25, y + 0.22),
        ground(half * 2.0),
    ];
    // Les petites branches sont dans le feuillage : on ne les voit que nues.
    let shown = |l: &&Limb| l.level < 3 || burnt > 0.3;
    pen.shape(&foot, wood, 0.0);
    for l in limbs.iter().filter(shown) {
        pen.stroke(&[l.from, l.to], l.width + pen.line * 2.0, pen.ink);
    }
    pen.fill(&foot, wood);
    for l in limbs.iter().filter(shown) {
        pen.stroke(&[l.from, l.to], l.width, wood);
    }

    if burnt < 0.95 && tree.kind == TreeKind::Pine {
        pine_tiers(world, effects, tree, &limbs, burnt, pen);
    } else if burnt < 0.95 {
        let color = mix(leaf_color(tree), EMBER, (burnt * 1.8).min(0.85));
        let salt = tree.seed as i32;
        let balls: Vec<(Vec2, f32)> = (limbs.iter().enumerate())
            .filter(|(_, l)| l.leaves > 0.0)
            .map(|(i, l)| {
                let own = hash(salt ^ i as i32, 122) * 9.0;
                let rustle = 0.025 + 0.1 * shaken(effects, l.to);
                let off = vec2((t * 6.0 + own).sin(), (t * 7.3 + own).cos()) * rustle;
                let r = l.leaves * (1.0 + 0.02 * (t * 2.1 + own).sin()) * (1.0 - burnt).sqrt();
                (l.to + off, r)
            })
            .collect();
        pen.blob(
            &balls,
            hills::tint(world, color),
            0.32 * tree.size * (1.0 - burnt),
        );
    }
}

/// Part de sa neige que porte encore un sapin : elle tombe quand une flèche
/// le secoue, et ne revient pas tant qu'une flèche y est plantée.
fn snow_left(world: &World, effects: &Effects, tree: &Tree) -> f32 {
    let crown = tree.crown();
    let inside =
        |p: Vec2| (crown.iter()).any(|&(c, r)| vec2(c.x, c.y).distance(p) < r + 0.5 * tree.size);
    let stuck = (world.arrows.iter())
        .any(|a| a.state == ArrowState::Stuck && inside(vec2(a.pos.x, a.pos.y)));
    let shake = (crown.iter())
        .map(|&(c, _)| shaken(effects, vec2(c.x, c.y)))
        .fold(0.0, f32::max);
    let hit = if stuck { 1.0 } else { (shake * 1.6).min(1.0) };
    1.0 - 0.75 * hit
}

/// Les trois étages d'un sapin, du bas vers la pointe, et leur neige.
fn pine_tiers(world: &World, effects: &Effects, tree: &Tree, limbs: &[Limb], burnt: f32, pen: Pen) {
    let t = get_time() as f32;
    let color = hills::tint(world, mix(PINE, EMBER, (burnt * 1.8).min(0.85)));
    let size = (1.0 - burnt).sqrt();
    let snow = snow_left(world, effects, tree) * (1.0 - burnt * 4.0).max(0.0);
    let foot = vec2(tree.foot.x, tree.foot.y);
    // Le tronc plié : chaque étage suit le morceau qui le traverse.
    let trunk: Vec<&Limb> = (limbs.iter())
        .filter(|l| l.leaves == 0.0 && (l.from == foot || l.level > 0))
        .collect();
    let bend = |y: f32| {
        let part = (trunk.iter())
            .filter(|l| (l.to.x - l.from.x).abs() < (l.to.y - l.from.y).abs() * 0.8)
            .find(|l| y <= l.to.y - foot.y);
        part.map_or(0.0, |l| {
            let k = (y - (l.from.y - foot.y)) / (l.to.y - l.from.y).max(0.01);
            l.from.x + (l.to.x - l.from.x) * k - foot.x
        })
    };
    for (i, tier) in tree.tiers().iter().enumerate() {
        let y = tier.base.y - tree.foot.y;
        let base = foot + vec2(bend(y), y);
        let top = foot + vec2(bend(y + tier.height * 0.8) * 1.05, y + tier.height * size);
        let jolt = 0.1 * shaken(effects, base) * (t * 19.0 + i as f32 * 2.0).sin();
        let half = tier.half * size;
        // `u` de -1 à 1 en travers, `k` de 0 à 1 vers la pointe.
        let at = |u: f32, k: f32| {
            let c = base.lerp(top, k);
            c + vec2(u * half * (1.0 - k) + jolt * (1.0 - k), 0.0)
        };
        // Une base qui ondule, des coins ronds et une pointe douce.
        let hem = |u: f32| at(u, 0.045 - 0.045 * (u * 7.8).cos().abs());
        let mut shape: Vec<Vec2> = (-8..=8).map(|n| hem(n as f32 / 8.0 * 0.96)).collect();
        shape.extend([at(1.0, 0.05), at(0.97, 0.4), at(0.97, 0.75), at(0.0, 0.99)]);
        shape.extend([at(-0.97, 0.75), at(-0.97, 0.4), at(-1.0, 0.05)]);
        pen.shape(&shape, color, 0.2 * tree.size * size);
        if snow < 0.05 {
            continue;
        }
        // La neige descend de la pointe, en festons.
        let low = 1.0 - 0.62 * snow;
        let cap = |lift: f32| -> Vec<Vec2> {
            let scallop = |u: f32| low + lift + 0.09 * (u * 5.5 + i as f32).sin().abs();
            let mut points: Vec<Vec2> = (-6..=6)
                .map(|n| n as f32 / 6.0)
                .map(|u| at(u * 0.96, scallop(u).min(0.97)))
                .collect();
            points.push(at(0.0, 0.99));
            points
        };
        pen.fill(&cap(0.0), SNOW_SHADE);
        pen.fill(&cap(0.07), SNOW);
    }
}

/// Les feuilles qui tombent : quelques-unes avec le vent, beaucoup quand une
/// flèche touche l'arbre. À dessiner après le sol.
pub fn leaves(world: &World, effects: &Effects, px: f32) {
    let (t, wind) = (get_time() as f32, breeze(world));
    let pen = Pen::world(px);
    for tree in &world.trees {
        if effects.tree_burnt(world, tree.trunk + 1) > 0.05 {
            continue;
        }
        // Certaines à la lumière, d'autres à l'ombre.
        // D'un sapin, c'est de la neige.
        let snowy = tree.kind == TreeKind::Pine;
        let green = if snowy {
            SNOW
        } else {
            hills::tint(world, leaf_color(tree))
        };
        let color = |salt: i32| {
            if salt % 2 == 0 {
                green
            } else {
                style::shade(green)
            }
        };
        let salt = tree.seed as i32;
        let crown = tree.crown();
        for i in 0..if snowy { 0 } else { LOOSE_LEAVES } {
            let own = t / LOOSE_EVERY + hash(salt + i, 123);
            let n = own.floor() as i32 * 13 + i;
            let ball = crown[(hash(salt ^ n, 124) * crown.len() as f32) as usize % crown.len()];
            let from = vec2(ball.0.x, ball.0.y - ball.1 * 0.5);
            leaf(
                world,
                pen,
                from,
                wind,
                own.fract() * LOOSE_EVERY,
                salt ^ n,
                color(n),
            );
        }
        for &(hit, age) in effects.shakes() {
            let reach = 4.5 * tree.size;
            if (hit.x - tree.foot.x).abs() > reach || hit.y < tree.foot.y {
                continue;
            }
            // Elles partent de la boule touchée, ou de tout le feuillage si
            // c'est le tronc qui a pris le coup.
            for i in 0..8 {
                let s = salt ^ (hit.x * 31.0) as i32 ^ (i * 101);
                let ball = crown[(hash(s, 125) * crown.len() as f32) as usize % crown.len()];
                let c = vec2(ball.0.x, ball.0.y);
                let from = if c.y - hit.y > 2.5 {
                    c
                } else {
                    hit.lerp(c, 0.3)
                };
                let from = from + vec2(hash(s, 126) - 0.5, hash(s, 127) - 0.5) * 1.2;
                let late = hash(s, 128) * 0.5;
                if age > late {
                    leaf(world, pen, from, wind, age - late, s, color(i));
                }
            }
        }
    }
}

/// Une feuille partie de `from` depuis `age` secondes, en se balançant ;
/// arrivée au sol, elle y reste un instant puis disparaît.
fn leaf(world: &World, pen: Pen, from: Vec2, wind: f32, age: f32, salt: i32, color: Color) {
    let own = hash(salt, 129) * 9.0;
    let fall = LEAF_FALL * (0.8 + 0.4 * hash(salt, 130));
    let swing = 0.35 * ((age * 2.4 + own).sin() - own.sin());
    let mut at = from + vec2(wind * 1.6 * age + swing, -fall * age);
    let floor = world.terrain.height_at(at.x) + 0.06;
    let mut turn = age * 3.0 + own;
    if at.y < floor {
        if floor - at.y > fall {
            return;
        }
        // Posée : elle ne glisse plus.
        let landed = age - (floor - at.y) / fall;
        at = vec2(from.x + wind * 1.6 * landed + swing, floor);
        turn = 0.0;
    }
    let half = vec2(turn.cos() * 0.15, turn.sin() * 0.09);
    pen.stroke(&[at - half, at + half], 0.11_f32.max(pen.px * 1.5), color);
}

/// Les flammes de l'arbre `tree`, en feu depuis `age` secondes : elles
/// courent le long des branches, du tronc vers les pointes.
pub fn blaze(world: &World, effects: &Effects, tree: &Tree, age: f32, pen: Pen) {
    let k = age / fire::BRANCH_TIME;
    if !(0.0..2.0).contains(&k) {
        return;
    }
    let lean = breeze(world) * 0.7;
    let salt = tree.seed as i32;
    for (i, l) in limbs(world, effects, tree).iter().enumerate() {
        let n = salt ^ i as i32;
        if l.level > 0 && hash(n, 131) < 0.55 {
            continue;
        }
        let at = l.from.lerp(l.to, 0.6);
        let rise = fire::rise(k * 1.15 - 0.05 * l.level as f32 - 0.05 * hash(n, 132));
        if hash(n, 133) < 0.35 {
            smoke(world, pen, at + vec2(0.0, 0.8), (2.0 - k).min(1.0) * 1.5, n);
        }
        flame(pen, at, 1.7 * tree.size * rise, lean, (n & 0xff) as f32);
        if k < 0.9 && hash(n, 134) < 0.4 {
            embers(world, pen, at, 0.8, n & 0xffff);
        }
    }
}

/// Où pend la ruche : sous une branche du premier arbre, s'il est vert.
pub fn hive(world: &World, effects: &Effects) -> Option<Vec2> {
    let tree = world.trees.first()?;
    if effects.tree_burnt(world, tree.trunk + 1) > 0.05 {
        return None;
    }
    let limbs = limbs(world, effects, tree);
    // La grosse branche de gauche.
    let branch = limbs.iter().find(|l| l.level == 1)?;
    Some(branch.from.lerp(branch.to, 0.8) - vec2(0.12, 0.62))
}
