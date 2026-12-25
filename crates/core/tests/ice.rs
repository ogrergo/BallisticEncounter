//! Carte Montagne : plaques de glace où les flèches glissent, marmottes.

use ballistic_core::{
    best_shot, AnimalKind, AnimalState, ArrowKind, ArrowState, Config, Event, MapKind, Shot, World,
};

fn mountain() -> Config {
    Config {
        map: MapKind::Mountain,
        ..Config::default()
    }
}

/// Des tirs variés du joueur 0.
fn shots() -> impl Iterator<Item = Shot> {
    (0..28).flat_map(|a| {
        (0..12).map(move |p| Shot {
            angle: 0.1 + a as f32 * 0.05,
            power: 0.34 + p as f32 * 0.06,
        })
    })
}

/// Une manche et un tir du joueur 0 qui glisse.
fn sliding_shot(cfg: &Config) -> (World, Shot) {
    for seed in 0..10 {
        let mut world = World::duel(seed, cfg);
        // Sans les sapins, qui peuvent arrêter la glissade.
        world.trees.clear();
        world.obstacles.clear();
        for shot in shots() {
            let events = world.clone().play_turn(&[Some(shot), None], cfg).events;
            if events.iter().any(|(_, e)| matches!(e, Event::Slide { .. })) {
                return (world, shot);
            }
        }
    }
    panic!("aucun tir ne glisse");
}

#[test]
fn each_slope_has_its_ice() {
    let cfg = mountain();
    for seed in 0..60 {
        let w = World::duel(seed, &cfg);
        assert_eq!(w.ice.len(), 2, "manche {seed}");
        for &(a, b) in &w.ice {
            assert!((1.5..10.0).contains(&(b - a)), "{a} {b}");
            for k in &w.archers {
                assert!(!w.on_ice(k.pos.x));
            }
        }
    }
    for map in MapKind::PLAYABLE {
        if map != MapKind::Mountain {
            let cfg = Config {
                map,
                ..Config::default()
            };
            assert!(World::duel(1, &cfg).ice.is_empty(), "{map:?}");
        }
    }
}

#[test]
fn an_arrow_slides_along_the_ice_and_leaves_at_the_end() {
    let cfg = mountain();
    let (mut w, shot) = sliding_shot(&cfg);
    let i = w.fire(0, shot, &cfg);
    let mut slid = 0;
    let mut flew_off = false;
    while !w.is_idle() {
        let was = w.arrows[i].is_sliding();
        w.step(&cfg);
        let a = w.arrows[i];
        let above = a.pos.y - w.terrain.height_at(a.pos.x);
        if a.is_sliding() {
            slid += 1;
            assert!(w.on_ice(a.pos.x));
            assert!((0.0..0.1).contains(&above), "à {above} m du sol");
        } else if was && a.state == ArrowState::Flying {
            flew_off = true;
            assert!(!w.on_ice(a.pos.x));
        }
    }
    assert!(slid > 3, "{slid} pas de glisse");
    assert!(flew_off || w.on_ice(w.arrows[i].pos.x));
}

#[test]
fn explosive_and_bouncy_arrows_do_not_slide() {
    let cfg = mountain();
    let (world, shot) = sliding_shot(&cfg);
    for kind in [ArrowKind::Explosive, ArrowKind::Bouncy] {
        let mut w = world.clone();
        w.arrow_kind = Some(kind);
        let events = w.play_turn(&[Some(shot), None], &cfg).events;
        assert!(!events.iter().any(|(_, e)| matches!(e, Event::Slide { .. })));
        assert!(events
            .iter()
            .any(|(_, e)| matches!(e, Event::Bounce { .. } | Event::Explosion { .. })));
    }
}

#[test]
fn a_teleport_arrow_that_slides_still_teleports() {
    let cfg = mountain();
    let (mut w, shot) = sliding_shot(&cfg);
    let from = w.archers[0].pos.x;
    w.arrow_kind = Some(ArrowKind::Teleport);
    w.play_turn(&[Some(shot), None], &cfg);
    assert!((w.archers[0].pos.x - from).abs() > 3.0);
}

#[test]
fn an_arrow_that_slid_still_wounds() {
    let cfg = mountain();
    for seed in 0..12 {
        let world = World::duel(seed, &cfg);
        for shot in shots() {
            let mut slid = false;
            for (_, e) in world.clone().play_turn(&[Some(shot), None], &cfg).events {
                match e {
                    Event::Slide { .. } => slid = true,
                    Event::HitArcher { .. } if slid => return,
                    _ => {}
                }
            }
        }
    }
    panic!("aucune flèche ne touche après avoir glissé");
}

#[test]
fn the_ai_still_hits_over_the_mountain() {
    let cfg = mountain();
    let hits = (0..20)
        .filter(|&seed| {
            let mut w = World::duel(seed, &cfg);
            let shot = best_shot(&w, 1, 0, &cfg);
            w.play_turn(&[None, Some(shot)], &cfg).hp[0] < cfg.archer_hp
        })
        .count();
    assert!(hits >= 18, "{hits} touches sur 20");
}

#[test]
fn marmots_dive_under_the_snow_when_an_arrow_lands_nearby() {
    let cfg = mountain();
    let mut dives = 0;
    let mut kills = 0;
    for seed in 0..12 {
        let world = World::duel(seed, &cfg);
        assert!(world.animals.len() >= 2, "manche {seed}");
        for shot in shots().step_by(5) {
            let mut w = world.clone();
            w.play_turn(&[Some(shot), None], &cfg);
            for (a, was) in w.animals.iter().zip(&world.animals) {
                assert_eq!(a.kind, AnimalKind::Marmot);
                if a.is_alive() {
                    // Elle ne quitte jamais son trou.
                    assert_eq!(a.pos, was.pos);
                    dives += usize::from(a.is_hidden());
                } else {
                    assert_eq!(a.state, AnimalState::Down);
                    kills += 1;
                }
            }
        }
    }
    assert!(dives > 20, "{dives} plongeons");
    assert!(kills > 0, "aucune marmotte touchée");
}
