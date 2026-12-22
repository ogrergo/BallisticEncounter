//! Tests des types de carte choisis dans le salon.

use ballistic_core::{
    ArrowState, Config, MapKind, Match, ObstacleLook, Phase, Rules, Shot, World, CUBE_HEIGHT,
};

fn cfg_for(map: MapKind, players: usize) -> Config {
    Rules::default().with_map(map).config_for(players)
}

fn run(world: &mut World, cfg: &Config) {
    for _ in 0..60 * 70 {
        if world.is_idle() {
            return;
        }
        world.step(cfg);
    }
    panic!("la simulation ne s'arrête pas");
}

#[test]
fn every_map_places_archers_on_the_ground() {
    for map in MapKind::ALL {
        for players in 2..=4 {
            let cfg = cfg_for(map, players);
            for seed in 0..50 {
                let w = World::duel(seed, &cfg);
                assert_eq!(w.archers.len(), players);
                for a in &w.archers {
                    if w.bodies.is_empty() {
                        assert!((a.pos.y - w.terrain.height_at(a.pos.x)).abs() < 1e-4);
                        assert!(a.pos.x > 0.0 && a.pos.x < cfg.map_width);
                    } else {
                        // Debout sur un corps solide (planète, carré, île).
                        let on = w
                            .bodies
                            .iter()
                            .any(|b| (b.surface(a.pos).0 - a.pos).length() < 1e-3);
                        assert!(on, "{map:?} graine {seed}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_mountain_rises_between_neighbours() {
    let cfg = cfg_for(MapKind::Mountain, 2);
    for seed in 0..50 {
        let w = World::duel(seed, &cfg);
        let (a, b) = (w.archers[0].pos, w.archers[1].pos);
        let top = (0..=100)
            .map(|i| a.x + (b.x - a.x) * i as f32 / 100.0)
            .map(|x| w.terrain.height_at(x))
            .fold(f32::MIN, f32::max);
        assert!(top > a.y.max(b.y) + 8.0, "graine {seed} : sommet {top}");
    }
}

#[test]
fn the_cube_has_walls_and_a_ceiling() {
    let cfg = cfg_for(MapKind::Cube, 2);
    let w = World::duel(1, &cfg);
    let walls: Vec<_> = w
        .obstacles
        .iter()
        .filter(|o| o.look == ObstacleLook::CubeWall)
        .collect();
    assert_eq!(walls.len(), 3);
    assert!(w.terrain.points.iter().all(|p| p.y == cfg.ground_base));
    // Les autres cartes n'en ont pas.
    assert!(World::duel(1, &cfg_for(MapKind::Hills, 2))
        .obstacles
        .is_empty());
}

#[test]
fn arrows_bounce_inside_the_cube() {
    let cfg = cfg_for(MapKind::Cube, 2);
    let start = World::duel(7, &cfg);
    // Droit vers le haut à pleine puissance : touche le plafond et retombe.
    let mut w = start.clone();
    w.fire(
        0,
        Shot {
            angle: 1.4,
            power: 1.0,
        },
        &cfg,
    );
    let mut top = f32::MIN;
    while !w.is_idle() {
        w.step(&cfg);
        top = top.max(w.arrows[0].pos.y);
    }
    assert!(top <= cfg.ground_base + CUBE_HEIGHT + 0.1, "sommet {top}");
    assert!(w.arrows[0].bounces >= 1);
    // Vers le mur de gauche : la flèche reste dans le cube.
    let mut w = start.clone();
    w.fire(
        0,
        Shot {
            angle: 3.0,
            power: 1.0,
        },
        &cfg,
    );
    run(&mut w, &cfg);
    let a = w.arrows[0];
    assert_ne!(a.state, ArrowState::Gone);
    assert!(a.pos.x > -0.5 && a.pos.x < cfg.map_width + 0.5);
    assert!(a.bounces >= 1);
}

#[test]
fn a_match_can_be_played_on_every_map() {
    for map in MapKind::ALL {
        let cfg = cfg_for(map, 2);
        let mut game = Match::new(3, &cfg);
        for _ in 0..40 {
            match game.phase {
                Phase::MatchOver { .. } => break,
                Phase::RoundOver { .. } => game.next_round(&cfg),
                Phase::Preparing => {
                    for p in 0..2 {
                        if game.world.archers[p].is_alive() {
                            let angle = if p == 0 { 0.7 } else { 2.44 };
                            let power = 0.5 + 0.1 * (game.turn % 5) as f32;
                            game.submit(p, Shot { angle, power });
                        }
                    }
                    game.resolve_turn(&cfg);
                }
            }
        }
        // Deux replays de la même partie donnent la même carte.
        assert_eq!(
            World::duel(9, &cfg).terrain,
            World::duel(9, &cfg).terrain,
            "{map:?}"
        );
    }
}

/// Cartes de corps solides (sans sol continu).
const NEW_MAPS: [MapKind; 4] = [
    MapKind::Planets,
    MapKind::BigPlanet,
    MapKind::Islands,
    MapKind::Loop,
];

#[test]
fn the_ai_can_hit_on_the_new_maps() {
    use ballistic_core::best_shot;
    for map in NEW_MAPS.into_iter().chain([MapKind::Cave]) {
        let cfg = cfg_for(map, 2);
        let n = 20u64;
        let hits = (0..n)
            .filter(|&seed| {
                let mut w = World::duel(seed, &cfg);
                let shot = best_shot(&w, 0, 1, &cfg);
                w.play_turn(&[Some(shot), None], &cfg).hp[1] < cfg.archer_hp
            })
            .count();
        eprintln!("{map:?} : {hits}/{n}");
        assert!(
            hits as u64 * 10 >= n * 7,
            "{map:?} : {hits} touches sur {n}"
        );
    }
}

#[test]
fn arrows_orbit_as_long_as_they_stay_in_view() {
    let cfg = cfg_for(MapKind::Planets, 2);
    let mut longest = 0;
    for seed in 0..10 {
        let w = World::duel(seed, &cfg);
        let (view, max) = (w.view.expect("vue"), w.max_flight.expect("garde-fou"));
        for a in 0..36 {
            for p in 0..=10 {
                let mut w = w.clone();
                let shot = Shot {
                    angle: (a as f32 * 10.0).to_radians(),
                    power: p as f32 * 0.1,
                };
                w.fire(0, shot, &cfg);
                run(&mut w, &cfg);
                let arrow = &w.arrows[0];
                longest = longest.max(arrow.age);
                // Une flèche perdue avant le garde-fou était hors de la vue.
                if arrow.state == ArrowState::Gone && arrow.age < max {
                    assert!(arrow.age >= w.old_flight || !w.bounds.unwrap().contains(arrow.pos));
                    assert!(!view.contains(arrow.pos), "seed {seed} tir {a} {p}");
                }
            }
        }
    }
    // Certaines flèches restent en vue plus longtemps que l'ancienne limite
    // de 12 s.
    assert!(longest as f32 * cfg.dt > 12.0, "{longest}");
}

#[test]
fn islands_have_nothing_below() {
    let cfg = cfg_for(MapKind::Islands, 2);
    let mut w = World::duel(4, &cfg);
    // Tir à l'opposé de l'adversaire, à plat : la flèche tombe dans le vide.
    let away = if w.archers[0].pos.x < w.archers[1].pos.x {
        3.1
    } else {
        0.05
    };
    w.fire(
        0,
        Shot {
            angle: away,
            power: 0.6,
        },
        &cfg,
    );
    run(&mut w, &cfg);
    assert_eq!(w.arrows[0].state, ArrowState::Gone);
}

#[test]
fn big_planet_arrows_go_around_to_hit() {
    let cfg = cfg_for(MapKind::BigPlanet, 2);
    for seed in 0..10 {
        let w = World::duel(seed, &cfg);
        let (a, b) = (w.archers[0], w.archers[1]);
        // La planète cache l'adversaire : la ligne droite traverse le sol.
        assert!(w.bodies[0]
            .hit(a.pos + a.up * 1.5, b.pos + b.up * 1.5)
            .is_some());
        let shot = ballistic_core::best_shot(&w, 0, 1, &cfg);
        let mut sim = w.clone();
        if sim.play_turn(&[Some(shot), None], &cfg).hp[1] < cfg.archer_hp {
            return;
        }
    }
    panic!("aucun tir ne fait le tour de la planète");
}

#[test]
fn big_planet_mountains_stop_the_flat_orbit() {
    // Sans montagnes, un tir presque à l'horizontale se mettait en orbite et
    // touchait l'adversaire sur toutes les cartes : il doit se planter. Seule
    // une force très précise, différente sur chaque carte, peut encore passer.
    let cfg = cfg_for(MapKind::BigPlanet, 2);
    let (mut shots, mut hits) = (0, 0);
    for seed in 0..10 {
        let w = World::duel(seed, &cfg);
        let up = w.archers[0].up;
        for side in [1.0f32, -1.0] {
            for tilt in [0.0f32, 3.0] {
                let angle = up.angle() + side * (90.0 - tilt).to_radians();
                for k in 0..=70 {
                    let power = 0.3 + 0.01 * k as f32;
                    let mut sim = w.clone();
                    let hp = sim.play_turn(&[Some(Shot { angle, power }), None], &cfg).hp[1];
                    shots += 1;
                    hits += u32::from(hp < cfg.archer_hp);
                }
            }
        }
    }
    assert!(hits * 100 < shots, "{hits} touches sur {shots} tirs");
}

#[test]
fn teleport_lands_standing_on_a_body() {
    use ballistic_core::{ArrowKind, Mechanic};
    for map in NEW_MAPS {
        let mut rules = Rules::default().with_map(map);
        rules.set(Mechanic::TeleportArrow, true);
        let cfg = rules.config_for(2);
        let mut moved = 0;
        for seed in 0..20 {
            let start = World::duel(seed, &cfg);
            assert_eq!(start.arrow_kind, Some(ArrowKind::Teleport));
            let up = start.archers[0].up;
            // Quelques tirs en cloche, jusqu'à ce que l'un téléporte l'archer.
            'shots: for k in 0..144 {
                let mut w = start.clone();
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let angle = up.angle() + side * (0.15 + 0.05 * (k / 2 % 12) as f32);
                let power = 0.1 * (1 + k / 24) as f32;
                w.play_turn(&[Some(Shot { angle, power }), None], &cfg);
                let a = w.archers[0];
                let on = w
                    .bodies
                    .iter()
                    .any(|b| (b.surface(a.pos).0 - a.pos).length() < 1e-3);
                assert!(on, "{map:?} graine {seed}");
                assert!(
                    (a.pos - w.archers[1].pos).length()
                        >= ballistic_core::min_archer_gap(&cfg) - 1e-3
                );
                if (a.pos - start.archers[0].pos).length() > 0.5 {
                    moved += 1;
                    break 'shots;
                }
            }
        }
        assert!(moved > 5, "{map:?} : {moved}");
    }
}

#[test]
fn a_blast_slides_archers_along_the_surface() {
    use ballistic_core::Mechanic;
    for map in NEW_MAPS {
        let mut rules = Rules::default().with_map(map);
        rules.set(Mechanic::ExplosiveArrow, true);
        let cfg = rules.config_for(2);
        let mut pushed = 0;
        for seed in 0..20 {
            let mut w = World::duel(seed, &cfg);
            let before = w.archers[0].pos;
            // Tir presque à ses pieds : le souffle repousse le tireur.
            let up = w.archers[0].up;
            let right = ballistic_core::Vec2::new(up.y, -up.x);
            let angle = (right * 1.0 - up * 0.6).angle();
            w.play_turn(&[Some(Shot { angle, power: 0.2 }), None], &cfg);
            let a = w.archers[0];
            let on = w
                .bodies
                .iter()
                .any(|b| (b.surface(a.pos).0 - a.pos).length() < 1e-3);
            assert!(on, "{map:?} graine {seed}");
            if (a.pos - before).length() > 0.5 {
                pushed += 1;
            }
        }
        assert!(pushed > 5, "{map:?} : {pushed}");
    }
}

#[test]
fn random_map_changes_kind_every_round_and_replays_the_same() {
    let cfg = Rules::default()
        .with_map(MapKind::Random)
        .with_map_seed(Some(77))
        .config_for(2);
    let maps = |seed: u64| -> Vec<MapKind> {
        let mut game = Match::new(seed, &cfg);
        let mut maps = vec![game.world.map];
        for _ in 0..12 {
            game.phase = Phase::RoundOver { winner: None };
            game.next_round(&cfg);
            maps.push(game.world.map);
        }
        maps
    };
    let a = maps(5);
    // La première manche est la carte montrée dans le salon.
    assert_eq!(a[0], World::duel(123, &cfg).map);
    assert!(a.iter().all(|&m| m != MapKind::Random));
    assert!(a.windows(2).all(|w| w[0] != w[1]), "{a:?}");
    let mut kinds = a.clone();
    kinds.sort_by_key(|m| m.index());
    kinds.dedup();
    assert!(kinds.len() >= 4, "{a:?}");
    // Même graine de match : mêmes cartes (serveur et clients d'accord).
    assert_eq!(a, maps(5));
    assert_ne!(a, maps(6));
}

#[test]
fn arrows_come_back_from_the_other_side_on_the_loop() {
    let cfg = cfg_for(MapKind::Loop, 2);
    for seed in 0..20 {
        let start = World::duel(seed, &cfg);
        let wrap = start.wrap.expect("la boucle a une boîte");
        // Les îlots restent loin des bords de la boîte.
        for b in &start.bodies {
            let bb = b.bounds();
            assert!(bb.min.x > wrap.min.x + 5.0 && bb.max.x < wrap.max.x - 5.0);
            assert!(bb.min.y > wrap.min.y + 3.0 && bb.max.y < wrap.max.y - 3.0);
        }
        // Tir à plat vers la gauche depuis l'archer de gauche : la flèche
        // sort à gauche et revient par la droite.
        let left = if start.archers[0].pos.x < start.archers[1].pos.x {
            0
        } else {
            1
        };
        let mut w = start.clone();
        w.fire(
            left,
            Shot {
                angle: 3.0,
                power: 1.0,
            },
            &cfg,
        );
        let (mut went_right, mut steps) = (false, 0);
        while !w.is_idle() && steps < 600 {
            let before = w.arrows[0].pos;
            w.step(&cfg);
            let after = w.arrows[0].pos;
            assert!(wrap.contains(after) || w.arrows[0].state == ArrowState::Gone);
            if after.x - before.x > (wrap.max.x - wrap.min.x) / 2.0 {
                went_right = true;
            }
            steps += 1;
        }
        assert!(went_right, "graine {seed}");
    }
}

#[test]
fn a_missed_arrow_falls_back_from_the_top_of_the_loop() {
    let cfg = cfg_for(MapKind::Loop, 2);
    let mut w = World::duel(4, &cfg);
    let wrap = w.wrap.unwrap();
    w.fire(
        0,
        Shot {
            angle: 1.55,
            power: 1.0,
        },
        &cfg,
    );
    let mut wrapped = false;
    let mut prev = w.arrows[0].pos;
    for _ in 0..(12.0 / cfg.dt) as usize {
        if w.is_idle() {
            break;
        }
        w.step(&cfg);
        let p = w.arrows[0].pos;
        if (p.y - prev.y).abs() > (wrap.max.y - wrap.min.y) / 2.0 {
            wrapped = true;
        }
        prev = p;
    }
    assert!(wrapped);
    // Le garde-fou de durée de vol finit toujours le tour.
    assert!(w.is_idle());
}

#[test]
fn the_cave_ceiling_hangs_above_everyone() {
    for players in 2..=4 {
        let cfg = cfg_for(MapKind::Cave, players);
        for seed in 0..50 {
            let w = World::duel(seed, &cfg);
            let c = w.ceiling.as_ref().expect("la grotte a un plafond");
            for p in &c.points {
                let clear = p.y - w.terrain.height_at(p.x);
                assert!(clear >= 9.9, "graine {seed} : {clear} m en {}", p.x);
            }
            for a in &w.archers {
                assert!(c.height_at(a.pos.x) - a.pos.y >= 13.9, "graine {seed}");
            }
            for b in &w.balloons {
                assert!(b.pos.y + b.radius < c.height_at(b.pos.x), "graine {seed}");
            }
            // Des stalactites : le plafond descend nettement par endroits.
            let top = c.points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            let low = c.points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            assert!(top - low > 3.0, "graine {seed}");
        }
    }
    assert!(World::duel(1, &cfg_for(MapKind::Hills, 2))
        .ceiling
        .is_none());
}

#[test]
fn arrows_stick_in_the_cave_ceiling() {
    let cfg = cfg_for(MapKind::Cave, 2);
    for seed in 0..20 {
        let mut w = World::duel(seed, &cfg);
        w.fire(
            0,
            Shot {
                angle: 1.45,
                power: 1.0,
            },
            &cfg,
        );
        run(&mut w, &cfg);
        let a = w.arrows[0];
        let c = w.ceiling.as_ref().unwrap();
        assert_eq!(a.state, ArrowState::Stuck, "graine {seed}");
        assert!(
            (a.pos.y - c.height_at(a.pos.x)).abs() < 0.3,
            "graine {seed}"
        );
        assert!(a.angle.sin() > 0.5, "pointe vers le haut");
    }
}
