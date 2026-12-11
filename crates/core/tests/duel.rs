//! Tests du duel : deux archers, collisions entre flèches, dégâts.

use ballistic_core::{ArrowState, Config, Event, Shot, Terrain, World};
use core::f32::consts::PI;

fn flat_duel(cfg: &Config, left_x: f32, right_x: f32) -> World {
    World::duel_on(0, Terrain::flat(cfg, 0.0), left_x, right_x, cfg)
}

/// Cherche, à puissance max, un angle (en degrés) dans `degrees` qui touche
/// l'archer `victim` quand `shooter` tire seul.
fn find_hit(
    world: &World,
    shooter: usize,
    victim: usize,
    degrees: impl Iterator<Item = f32>,
    cfg: &Config,
) -> Option<Shot> {
    degrees
        .map(|d| Shot {
            angle: d.to_radians(),
            power: 1.0,
        })
        .find(|&shot| {
            let mut w = world.clone();
            let mut shots = vec![None; w.archers.len()];
            shots[shooter] = Some(shot);
            let result = w.play_turn(&shots, cfg);
            result.hp[victim] < world.archers[victim].hp
        })
}

fn tenths(from: f32, to: f32) -> impl Iterator<Item = f32> {
    let n = ((to - from) * 10.0).abs() as i32;
    let step = if to >= from { 0.1 } else { -0.1 };
    (0..=n).map(move |i| from + step * i as f32)
}

/// Deux flèches qui se frôlent sans se croiser se percutent grâce à leur
/// épaisseur, mais pas si elles passent loin l'une de l'autre.
#[test]
fn arrows_collide_when_they_pass_close() {
    let cfg = Config::default();
    let shoot = |offset: f32| {
        let mut w = flat_duel(&cfg, 20.0, 40.0);
        w.archers[1].pos.y += offset;
        let shots = [
            Some(Shot {
                angle: 0.0,
                power: 1.0,
            }),
            Some(Shot {
                angle: PI,
                power: 1.0,
            }),
        ];
        let result = w.play_turn(&shots, &cfg);
        result
            .events
            .iter()
            .any(|(_, e)| matches!(e, Event::ArrowsCollided { .. }))
    };
    assert!(
        shoot(0.1),
        "écart de 0,1 m : les flèches doivent se percuter"
    );
    assert!(
        !shoot(0.3),
        "écart de 0,3 m : les flèches doivent se croiser"
    );
}

#[test]
fn head_on_arrows_collide_and_fall_harmlessly() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 20.0, 40.0);
    // Tirs tendus à vitesse max l'un vers l'autre : environ 1,2 m de
    // rapprochement par pas, plus que la longueur d'une flèche.
    let shots = [
        Some(Shot {
            angle: 0.0,
            power: 1.0,
        }),
        Some(Shot {
            angle: PI,
            power: 1.0,
        }),
    ];
    let result = w.play_turn(&shots, &cfg);

    let collided = result
        .events
        .iter()
        .any(|(_, e)| matches!(e, Event::ArrowsCollided { .. }));
    assert!(collided, "{:?}", result.events);
    assert_eq!(result.hp, vec![3, 3]);
    assert!(w.arrows.iter().all(|a| a.state == ArrowState::Stuck));
    // Elles tombent à peu près là où elles se sont croisées, entre les deux archers.
    for a in &w.arrows {
        assert!(a.pos.x > 25.0 && a.pos.x < 35.0, "{:?}", a.pos);
    }
}

#[test]
fn a_hit_removes_exactly_one_hp() {
    let cfg = Config::default();
    let w = World::duel(5, &cfg);
    let shot = find_hit(&w, 0, 1, tenths(5.0, 80.0), &cfg).expect("aucun tir ne touche");

    let mut w = w.clone();
    let result = w.play_turn(&[Some(shot), None], &cfg);
    assert_eq!(result.hp, vec![3, 2]);
    let hit = result.events.iter().any(|(_, e)| {
        matches!(
            e,
            Event::HitArcher {
                archer: 1,
                arrow: 0,
                ..
            }
        )
    });
    assert!(hit);
}

#[test]
fn damage_is_applied_at_end_of_turn() {
    let cfg = Config::default();
    let w = World::duel(5, &cfg);
    let shot = find_hit(&w, 0, 1, tenths(5.0, 80.0), &cfg).unwrap();
    let mut w = w.clone();
    w.fire(0, shot, &cfg);
    while !w.is_idle() {
        w.step(&cfg);
    }
    // Touché, mais les PV ne bougent qu'à la fin du tour.
    assert_eq!(w.archers[1].hp, 3);
    assert_eq!(w.pending_damage, vec![0, 1]);
    w.end_turn(&cfg);
    assert_eq!(w.archers[1].hp, 2);
}

#[test]
fn both_archers_can_fall_on_the_same_turn() {
    let cfg = Config::default();
    let mut base = flat_duel(&cfg, 20.0, 70.0);
    for a in &mut base.archers {
        a.hp = 1;
    }
    // Le gauche tire en cloche, le droit en tir tendu : les flèches ne se croisent pas.
    let left = find_hit(&base, 0, 1, tenths(60.0, 85.0), &cfg).expect("tir gauche");
    let right = find_hit(&base, 1, 0, tenths(180.0, 160.0), &cfg).expect("tir droit");

    let mut w = base.clone();
    let result = w.play_turn(&[Some(left), Some(right)], &cfg);
    assert_eq!(result.hp, vec![0, 0], "{:?}", result.events);
}

#[test]
fn an_arrow_does_not_hit_its_shooter_when_leaving_the_bow() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 20.0, 70.0);
    // Tir presque à plat vers le sol : la flèche traverse la boîte du tireur en partant.
    let result = w.play_turn(
        &[
            Some(Shot {
                angle: -0.3,
                power: 0.2,
            }),
            None,
        ],
        &cfg,
    );
    assert_eq!(result.hp, vec![3, 3], "{:?}", result.events);
}

#[test]
fn a_vertical_shot_falls_back_on_its_shooter() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 20.0, 70.0);
    let result = w.play_turn(
        &[
            Some(Shot {
                angle: PI / 2.0,
                power: 0.3,
            }),
            None,
        ],
        &cfg,
    );
    assert_eq!(result.hp, vec![2, 3], "{:?}", result.events);
}

#[test]
fn a_dead_archer_does_not_shoot() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 20.0, 70.0);
    w.archers[1].hp = 0;
    let shots = [
        None,
        Some(Shot {
            angle: PI,
            power: 1.0,
        }),
    ];
    let result = w.play_turn(&shots, &cfg);
    assert!(result.events.is_empty());
    assert!(w.arrows.is_empty());
}

#[test]
fn a_turn_is_deterministic() {
    let cfg = Config::default();
    let shots = [
        Some(Shot {
            angle: 0.8,
            power: 0.9,
        }),
        Some(Shot {
            angle: 2.4,
            power: 0.85,
        }),
    ];
    let play = || {
        let mut w = World::duel(77, &cfg);
        let r = w.play_turn(&shots, &cfg);
        (w, r)
    };
    let (a, b) = (play(), play());
    assert_eq!(a, b);
}

#[test]
fn duel_placement_is_valid_for_many_seeds() {
    let cfg = Config::default();
    for seed in 0..500 {
        let w = World::duel(seed, &cfg);
        let (l, r) = (w.archers[0].pos, w.archers[1].pos);
        let d = r.x - l.x;
        assert!(d >= cfg.target_distance_min - 1e-3 && d <= cfg.target_distance_max + 1e-3);
        assert!(w.target.is_none());
        assert!(w.archers.iter().all(|a| a.hp == cfg.archer_hp));
    }
}

/// Une flèche plantée dans un archer ne l'empêche pas de tirer : elle ne doit
/// pas arrêter les flèches qui partent de son arc (bug #12).
#[test]
fn an_arrow_stuck_in_an_archer_does_not_block_its_shots() {
    let cfg = Config::default();
    let base = flat_duel(&cfg, 20.0, 60.0);
    for range in [tenths(5.0, 30.0), tenths(60.0, 85.0)] {
        let hit = find_hit(&base, 0, 1, range, &cfg).expect("aucun tir ne touche");
        let mut w = base.clone();
        w.play_turn(&[Some(hit), None], &cfg);
        let stuck = w.arrows.len() - 1;
        assert_eq!(w.arrows[stuck].in_archer, Some(1));
        for degrees in (0..360).step_by(5) {
            let shot = Shot {
                angle: (degrees as f32).to_radians(),
                power: 1.0,
            };
            let mut t = w.clone();
            let result = t.play_turn(&[None, Some(shot)], &cfg);
            let blocked = result
                .events
                .iter()
                .any(|(_, e)| matches!(e, Event::HitArrow { other, .. } if *other == stuck));
            assert!(!blocked, "tir à {degrees}° bloqué par la flèche plantée");
        }
    }
}
