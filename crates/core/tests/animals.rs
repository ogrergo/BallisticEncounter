//! Les animaux de la carte Collines : touchés, ils arrêtent la flèche et
//! tombent avec elle.

use ballistic_core::{
    Animal, AnimalKind, AnimalState, ArrowKind, ArrowState, Config, Event, MapKind, Shot, Vec2,
    World,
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
fn each_map_has_its_own_animals() {
    for map in MapKind::PLAYABLE {
        let cfg = Config {
            map,
            ..Config::default()
        };
        for seed in 0..20 {
            let w = World::duel(seed, &cfg);
            if map == MapKind::Mountain {
                // Des marmottes seulement, voir `ice.rs`.
                assert!(w.animals.iter().all(|a| a.kind == AnimalKind::Marmot));
                continue;
            }
            if map == MapKind::Cave {
                // Des chauves-souris seulement, voir `cave.rs`.
                assert!(w.animals.iter().all(|a| a.kind == AnimalKind::Bat));
                continue;
            }
            if map == MapKind::Planets {
                // Des moutons seulement, voir `planets.rs`.
                assert!(w.animals.iter().all(|a| a.kind == AnimalKind::Sheep));
                continue;
            }
            if map == MapKind::Cube {
                // Des souris mécaniques seulement.
                assert!(w.animals.iter().all(|a| a.kind == AnimalKind::Mouse));
                assert!(w.animals.len() >= 2);
                continue;
            }
            if map == MapKind::Loop {
                // Un banc de poissons volants, voir `loop_map.rs`.
                assert!(w.animals.iter().all(|a| a.kind == AnimalKind::Fish));
                assert_eq!(w.animals.len(), 5);
                continue;
            }
            if map == MapKind::Islands {
                // Des mouettes seulement, voir `islands.rs`.
                assert!(w.animals.iter().all(|a| a.kind == AnimalKind::Gull));
                continue;
            }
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
                    _ => panic!("pas sur Collines"),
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

fn high(angle: f32) -> Option<Shot> {
    Some(Shot { angle, power: 1.0 })
}

#[test]
fn a_scared_rabbit_hides_and_nothing_touches_it() {
    let cfg = Config::default();
    let (mut hid, mut came_out) = (0, 0);
    for seed in 0..60 {
        let mut w = World::duel(seed, &cfg);
        assert!(w.burrows.len() <= cfg.burrows as usize);
        // Des tirs de plus en plus longs, jusqu'à faire peur à un lapin.
        for p in 2..10 {
            let shot = Shot {
                angle: 0.9,
                power: p as f32 * 0.1,
            };
            if !w.animals.iter().any(Animal::is_hidden) {
                w.play_turn(&[Some(shot), None], &cfg);
            }
        }
        let Some(k) = w.animals.iter().position(Animal::is_hidden) else {
            continue;
        };
        hid += 1;
        let at = w.animals[k].pos;
        assert!(w.burrows.iter().any(|b| (b.x - at.x).abs() < 1e-3));
        assert!(w.animals[k].is_alive());
        // Jamais deux dans le même.
        let inside = w.animals.iter().filter(|a| a.is_hidden());
        assert!(inside.filter(|a| (a.pos.x - at.x).abs() < 1.0).count() == 1);
        // Une explosion juste sur le terrier ne lui fait rien.
        let mut quiet = w.clone();
        w.arrows.clear();
        w.arrow_kind = Some(ArrowKind::Explosive);
        w.launch(0, high(1.57).unwrap(), &cfg);
        w.arrows[0].pos = at + Vec2::new(0.0, 3.0);
        w.arrows[0].vel = Vec2::new(0.0, -10.0);
        let mut blown = false;
        while !w.is_idle() {
            let events = w.step(&cfg);
            blown |= (events.iter()).any(|e| matches!(e, Event::Explosion { .. }));
        }
        assert!(blown && w.animals[k].is_alive());
        // Quand rien ne tombe près de lui, il ressort.
        for _ in 0..3 {
            quiet.play_turn(&[high(1.57), None], &cfg);
        }
        came_out += usize::from(!quiet.animals[k].is_hidden());
    }
    assert!(hid > 15, "{hid} lapins cachés");
    assert!(came_out > hid / 2, "{came_out} sortis sur {hid}");
}

#[test]
fn birds_perch_on_what_stands_and_leave_when_disturbed() {
    let cfg = Config {
        obstacles: 3,
        ..Config::default()
    };
    let (mut perched, mut left, mut landed) = (0, 0, 0);
    for seed in 0..60 {
        let mut w = World::duel(seed, &cfg);
        for turn in 0..6 {
            let before = w.animals.clone();
            let end = w.tick;
            w.play_turn(&[high(0.6 + 0.1 * turn as f32), high(2.4)], &cfg);
            for (a, b) in before.iter().zip(&w.animals) {
                if a.kind != AnimalKind::Bird || !b.is_alive() {
                    continue;
                }
                match (a.perched_at(), b.perched_at()) {
                    (Some(_), None) => left += 1,
                    (None, Some(_)) => landed += 1,
                    _ => {}
                }
                if let Some(at) = b.perched_at() {
                    perched += 1;
                    // À la fin du tour, il y est, posé sur du solide.
                    assert_eq!(b.center(w.tick, 0.0), at);
                    let on =
                        |o: &ballistic_core::Obstacle| o.is_solid() && o.aabb.distance(at) < 0.8;
                    assert!(w.obstacles.iter().any(on));
                }
                // En chemin, il ne traverse pas une colline.
                for tick in end..w.tick {
                    let at = b.center(tick, 0.0);
                    assert!(at.y > w.terrain.height_at(at.x) + 1.0);
                }
            }
        }
    }
    assert!(perched > 60, "{perched} fois posé");
    assert!(
        left > 15 && landed > 15,
        "{left} départs, {landed} arrivées"
    );
}

#[test]
fn clockwork_mice_run_between_the_walls_and_stop_arrows() {
    let cfg = Config {
        map: MapKind::Cube,
        ..Config::default()
    };
    let mut ran = 0.0;
    for seed in 0..10 {
        let mut w = World::duel(seed, &cfg);
        for _ in 0..1500 {
            let before = w.animals.clone();
            w.step(&cfg);
            for (a, b) in before.iter().zip(&w.animals) {
                let step = (b.pos.x - a.pos.x).abs();
                assert!(step < 0.11);
                ran += step;
                assert!(b.pos.x > 0.5 && b.pos.x < cfg.map_width - 0.5);
                assert!((floor(&w, b) - ballistic_core::MOUSE_BODY).abs() < 1e-3);
                for archer in &w.archers {
                    assert!((archer.pos.x - b.pos.x).abs() > 1.0);
                }
            }
        }
    }
    assert!(ran > 200.0, "{ran} m");
    let (mut w, shot, k) = shot_at(AnimalKind::Mouse, None, &cfg);
    w.play_turn(&[Some(shot), None], &cfg);
    assert_eq!(w.animals[k].state, AnimalState::Down);
    assert_eq!(w.arrows[0].in_animal, Some(k));
    assert!(floor(&w, &w.animals[k]) < 0.5);
}
