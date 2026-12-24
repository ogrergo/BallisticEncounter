//! Les animaux de la carte Collines : touchés, ils arrêtent la flèche et
//! tombent avec elle.

use ballistic_core::{
    Animal, AnimalKind, AnimalState, ArrowKind, ArrowState, Config, Event, MapKind, Shot, World,
};

/// Une manche et un tir du joueur 0 qui touche un animal de ce genre.
fn shot_at(kind: AnimalKind, arrow: Option<ArrowKind>, cfg: &Config) -> (World, Shot, usize) {
    for seed in 0..40 {
        let mut world = World::duel(seed, cfg);
        world.arrow_kind = arrow;
        for a in 0..70 {
            for p in 0..12 {
                let shot = Shot {
                    angle: -0.2 + a as f32 * 0.025,
                    power: 0.12 + p as f32 * 0.08,
                };
                let mut w = world.clone();
                let result = w.play_turn(&[Some(shot), None], cfg);
                for (_, e) in result.events {
                    if let Event::HitAnimal { animal, .. } = e {
                        if world.animals[animal].kind == kind {
                            return (world, shot, animal);
                        }
                    }
                }
            }
        }
    }
    panic!("aucun tir ne touche {kind:?}");
}

fn floor(w: &World, a: &Animal) -> f32 {
    a.pos.y - w.terrain.height_at(a.pos.x)
}

#[test]
fn animals_live_only_on_the_hills() {
    for map in MapKind::PLAYABLE {
        let cfg = Config {
            map,
            ..Config::default()
        };
        for seed in 0..20 {
            let w = World::duel(seed, &cfg);
            if map != MapKind::Hills {
                assert!(w.animals.is_empty(), "{map:?}");
                continue;
            }
            let birds = w.animals.iter().filter(|a| a.kind == AnimalKind::Bird);
            assert_eq!(birds.count(), cfg.birds as usize);
            assert!(w.animals.len() >= cfg.birds as usize + 2);
            for a in &w.animals {
                assert!(a.is_alive());
                assert!(a.pos.x > 0.0 && a.pos.x < cfg.map_width);
                match a.kind {
                    AnimalKind::Rabbit => assert!(floor(&w, a) < 1.0),
                    AnimalKind::Bird => assert!(floor(&w, a) > 7.0),
                }
            }
        }
    }
}

#[test]
fn a_hit_animal_stops_the_arrow_and_falls_with_it() {
    let cfg = Config::default();
    for kind in [AnimalKind::Rabbit, AnimalKind::Bird] {
        let (mut w, shot, k) = shot_at(kind, None, &cfg);
        w.play_turn(&[Some(shot), None], &cfg);
        let (animal, arrow) = (w.animals[k], w.arrows[0]);
        assert_eq!(animal.state, AnimalState::Down);
        assert_eq!(arrow.state, ArrowState::Stuck);
        assert_eq!(arrow.in_animal, Some(k));
        assert!((arrow.pos - animal.pos).length() < 1.0, "{kind:?}");
        // Par terre, ou posé sur un obstacle.
        assert!(floor(&w, &animal) < 7.0);
        assert_eq!(w.archers[1].hp, cfg.archer_hp);
        // Mort, il n'arrête plus les flèches du tour suivant.
        let again = w.play_turn(&[Some(shot), None], &cfg);
        assert!(!again
            .events
            .iter()
            .any(|(_, e)| matches!(e, Event::HitAnimal { animal, .. } if *animal == k)));
    }
}

#[test]
fn an_animal_cancels_a_teleport_but_not_an_explosion() {
    let cfg = Config::default();
    let (mut w, shot, _) = shot_at(AnimalKind::Bird, Some(ArrowKind::Teleport), &cfg);
    let home = w.archers[0].pos;
    w.play_turn(&[Some(shot), None], &cfg);
    assert_eq!(w.archers[0].pos, home);

    let (mut w, shot, k) = shot_at(AnimalKind::Bird, Some(ArrowKind::Explosive), &cfg);
    let result = w.play_turn(&[Some(shot), None], &cfg);
    assert!(result
        .events
        .iter()
        .any(|(_, e)| matches!(e, Event::Explosion { .. })));
    assert_eq!(w.animals[k].state, AnimalState::Down);
}

#[test]
fn rabbits_flee_what_lands_near_them() {
    let cfg = Config::default();
    let mut fled = 0;
    for seed in 0..30 {
        let world = World::duel(seed, &cfg);
        for p in 0..20 {
            let shot = Shot {
                angle: 0.7,
                power: p as f32 * 0.05,
            };
            let mut w = world.clone();
            // Une seconde flèche, tirée très haut, laisse le temps de fuir.
            let high = Shot {
                angle: 1.6,
                power: 1.0,
            };
            w.play_turn(&[Some(shot), Some(high)], &cfg);
            let at = w.arrows[0].pos;
            for (a, b) in world.animals.iter().zip(&w.animals) {
                if a.kind == AnimalKind::Rabbit && b.is_alive() {
                    // Toujours posé à la fin du tour.
                    assert!((floor(&w, a) - floor(&w, b)).abs() < 1e-3);
                    let away = (b.pos.x - at.x).abs() - (a.pos.x - at.x).abs();
                    if (a.pos.x - at.x).abs() < 3.0 && away > 3.0 {
                        fled += 1;
                    }
                }
            }
        }
    }
    assert!(fled > 10, "{fled} lapins ont fui");
}

#[test]
fn birds_fly_smoothly_and_the_turn_replays_the_same() {
    let cfg = Config::default();
    let w = World::duel(4, &cfg);
    for a in w.animals.iter().filter(|a| a.kind == AnimalKind::Bird) {
        for tick in 0..600 {
            let step = a.center(tick + 1, 0.0) - a.center(tick, 0.0);
            assert!(step.length() < 0.15);
            assert!((a.center(tick, 1.0) - a.center(tick + 1, 0.0)).length() < 1e-3);
        }
    }
    let shot = Shot {
        angle: 0.8,
        power: 0.6,
    };
    let (mut a, mut b) = (w.clone(), w);
    for _ in 0..3 {
        a.play_turn(&[Some(shot), None], &cfg);
        b.launch(0, shot, &cfg);
        while !b.is_idle() {
            b.step(&cfg);
        }
        b.end_turn(&cfg);
        assert_eq!(a, b);
    }
}
