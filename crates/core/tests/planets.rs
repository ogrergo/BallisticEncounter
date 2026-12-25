//! La carte Planètes : orbites, atmosphères, climats et moutons.

use ballistic_core::{
    AnimalKind, AnimalState, ArrowState, Climate, Config, Event, MapKind, Shape, Shot, Vec2, World,
    ATMOSPHERE, SHEEP_BODY,
};
use std::f32::consts::TAU;

fn cfg() -> Config {
    Config {
        map: MapKind::Planets,
        ..Config::default()
    }
}

/// Centre et rayon de chaque planète.
fn discs(w: &World) -> Vec<(Vec2, f32)> {
    (w.bodies.iter())
        .map(|b| match b.shape {
            Shape::Disc { center, radius } => (center, radius),
            Shape::Poly(_) => panic!("une planète est ronde"),
        })
        .collect()
}

/// Hauteur de `p` au-dessus de la planète la plus proche.
fn height(w: &World, p: Vec2) -> f32 {
    let one = |&(c, r): &(Vec2, f32)| (p - c).length() - r;
    discs(w).iter().map(one).fold(f32::INFINITY, f32::min)
}

/// Le plus grand nombre de tours que fait la flèche 0 autour d'une planète.
fn laps(w: &mut World, cfg: &Config) -> f32 {
    let discs = discs(w);
    let mut turned = vec![0.0_f32; discs.len()];
    while !w.is_idle() {
        let from = w.arrows[0].pos;
        w.step(cfg);
        let to = w.arrows[0].pos;
        for (t, (c, _)) in turned.iter_mut().zip(&discs) {
            let (a, b) = (from - *c, to - *c);
            *t += a.cross(b).atan2(a.dot(b));
        }
    }
    turned.iter().fold(0.0_f32, |m, t| m.max(t.abs())) / TAU
}

#[test]
fn arrows_get_into_orbit_easily_and_come_back_down() {
    let cfg = cfg();
    let (mut shots, mut around, mut lost) = (0, 0, 0);
    for seed in 0..12 {
        let start = World::duel(seed, &cfg);
        let up = start.archers[0].up;
        let mut here = 0;
        // Des tirs le long du sol ou un peu au-dessus, pas trop forts.
        for side in [-1.0_f32, 1.0] {
            for lean in 0..4 {
                for p in 0..6 {
                    let angle = up.angle() + side * (TAU / 4.0 - lean as f32 * 0.12);
                    let power = p as f32 * 0.05;
                    let mut w = start.clone();
                    w.fire(0, Shot { angle, power }, &cfg);
                    shots += 1;
                    if laps(&mut w, &cfg) >= 1.5 {
                        around += 1;
                        here += 1;
                        lost += u32::from(w.arrows[0].state == ArrowState::Gone);
                    }
                }
            }
        }
        assert!(here >= 4, "graine {seed} : {here} orbites");
    }
    eprintln!("{around} orbites sur {shots} tirs, {lost} perdues");
    assert!(around * 2 > shots, "{around} orbites sur {shots} tirs");
    // Presque toutes retombent sur une planète avant la fin du vol.
    assert!(lost * 5 < around, "{lost} perdues sur {around}");
}

#[test]
fn only_the_atmosphere_slows_arrows_down() {
    let cfg = cfg();
    for seed in 0..10 {
        let mut w = World::duel(seed, &cfg);
        let angle = w.archers[0].up.angle();
        w.fire(0, Shot { angle, power: 1.0 }, &cfg);
        // Énergie de la flèche, que le frottement seul fait baisser.
        let energy = |w: &World| {
            let a = &w.arrows[0];
            let pull = |b: &ballistic_core::Body| match b.shape {
                Shape::Disc { center, .. } => b.mu / (a.pos - center).length(),
                Shape::Poly(_) => 0.0,
            };
            a.vel.dot(a.vel) / 2.0 - w.bodies.iter().map(pull).sum::<f32>()
        };
        let at_start = energy(&w);
        while height(&w, w.arrows[0].pos) < ATMOSPHERE {
            w.step(&cfg);
        }
        let in_space = energy(&w);
        assert!(at_start - in_space > 1.0, "graine {seed}");
        for _ in 0..40 {
            w.step(&cfg);
            if !w.arrows[0].is_moving() || height(&w, w.arrows[0].pos) < ATMOSPHERE {
                break;
            }
            let change = (energy(&w) - in_space).abs();
            assert!(change < in_space.abs() * 0.02 + 4.0, "{seed} : {change}");
        }
    }
}

#[test]
fn each_planet_has_its_climate_and_nothing_stands_on_it() {
    for seed in 0..60 {
        let w = World::duel(seed, &cfg());
        assert_eq!(w.climates.len(), w.bodies.len());
        assert!(w.climates[..3].contains(&Climate::Meadow));
        assert!(w.obstacles.is_empty() && w.trees.is_empty());
        assert!(w.animals.len() >= 2, "graine {seed}");
        for a in &w.animals {
            assert_eq!(a.kind, AnimalKind::Sheep);
            assert!((height(&w, a.pos) - SHEEP_BODY).abs() < 1e-3);
        }
    }
    let hills = World::duel(1, &Config::default());
    assert!(hills.climates.is_empty());
}

#[test]
fn sheep_walk_around_their_planet() {
    let cfg = cfg();
    let mut walked = 0.0;
    for seed in 0..10 {
        let mut w = World::duel(seed, &cfg);
        for _ in 0..1200 {
            let before = w.animals.clone();
            w.step(&cfg);
            for (a, b) in before.iter().zip(&w.animals) {
                let step = (b.pos - a.pos).length();
                assert!(step < 0.06);
                walked += step;
                assert!((height(&w, b.pos) - SHEEP_BODY).abs() < 1e-2);
                for archer in &w.archers {
                    assert!((archer.pos - b.pos).length() > 1.0);
                }
            }
        }
    }
    assert!(walked > 50.0, "{walked} m");
}

#[test]
fn a_hit_sheep_falls_back_on_its_planet_with_the_arrow() {
    let cfg = cfg();
    let mut hit = 0;
    for seed in 0..12 {
        let start = World::duel(seed, &cfg);
        for a in 0..60 {
            for p in 0..5 {
                let (angle, power) = (a as f32 * TAU / 60.0, p as f32 * 0.2);
                let mut w = start.clone();
                let result = w.play_turn(&[Some(Shot { angle, power }), None], &cfg);
                let sheep = result.events.iter().find_map(|(_, e)| match e {
                    Event::HitAnimal { animal, .. } => Some(*animal),
                    _ => None,
                });
                let Some(k) = sheep else { continue };
                hit += 1;
                let (animal, arrow) = (w.animals[k], w.arrows[0]);
                assert_eq!(animal.state, AnimalState::Down);
                assert_eq!(arrow.in_animal, Some(k));
                assert!((arrow.pos - animal.pos).length() < 1.2);
                assert!(height(&w, animal.pos) < 0.4, "graine {seed}");
            }
        }
    }
    assert!(hit > 5, "{hit} moutons");
}
