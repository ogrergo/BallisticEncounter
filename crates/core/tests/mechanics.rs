//! Tests des mécaniques du salon : rafale, flèches spéciales, roche,
//! obstacles, ballons, vent par tour, matchs à plus de deux.

use ballistic_core::{
    best_shot, Aabb, ArrowKind, ArrowState, Balloon, Config, Event, Match, Mechanic, Obstacle,
    ObstacleLook, Phase, Rules, Shot, Terrain, Vec2, World,
};

fn flat_duel(cfg: &Config, left_x: f32, right_x: f32) -> World {
    World::duel_on(0, Terrain::flat(cfg, 0.0), left_x, right_x, cfg)
}

fn events_of(world: &mut World, shots: &[Option<Shot>], cfg: &Config) -> Vec<Event> {
    world
        .play_turn(shots, cfg)
        .events
        .into_iter()
        .map(|(_, e)| e)
        .collect()
}

/// Un tir de l'archer 0 dont la flèche se plante dans le sol entre `x0` et `x1`.
fn landing_between(world: &World, x0: f32, x1: f32, cfg: &Config) -> (Shot, f32) {
    for p in 0..=200 {
        let shot = Shot {
            angle: 0.6,
            power: p as f32 / 200.0,
        };
        let mut w = world.clone();
        w.arrow_kind = None;
        w.fire(0, shot, cfg);
        while !w.is_idle() {
            w.step(cfg);
        }
        let a = w.arrows[0];
        if a.state == ArrowState::Stuck && a.in_archer.is_none() && a.pos.x > x0 && a.pos.x < x1 {
            return (shot, a.pos.x);
        }
    }
    panic!("aucun tir ne tombe entre {x0} et {x1}");
}

#[test]
fn double_shot_fires_a_second_arrow_later() {
    let cfg = Config {
        arrows_per_turn: 2,
        ..Config::default()
    };
    let mut w = flat_duel(&cfg, 20.0, 70.0);
    let shot = Shot {
        angle: 0.5,
        power: 0.8,
    };
    w.play_turn(&[Some(shot), None], &cfg);
    assert_eq!(w.arrows.len(), 2);
    assert!(w.arrows.iter().all(|a| a.owner == 0));
    // Même réglage : la seconde tombe au même endroit (ou se plante dans la première).
    assert!(w.arrows.iter().all(|a| a.state == ArrowState::Stuck));
    assert!((w.arrows[0].pos.x - w.arrows[1].pos.x).abs() < 1.5);
}

#[test]
fn explosion_fire_burns_then_blast_pushes() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 40.0);
    // Impact juste devant l'archer de droite, côté gauche : il brûle et recule
    // vers la droite.
    let (shot, x) = landing_between(&w, 38.6, 39.4, &cfg);
    w.arrow_kind = Some(ArrowKind::Explosive);
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    assert!(
        events.iter().any(|e| matches!(e, Event::Explosion { .. })),
        "{events:?}"
    );
    let burned = events
        .iter()
        .position(|e| matches!(e, Event::Burned { archer: 1, .. }));
    let pushed = events
        .iter()
        .position(|e| matches!(e, Event::Pushed { archer: 1, .. }));
    assert!(burned.is_some() && pushed.is_some(), "{events:?}");
    assert!(burned < pushed, "le feu avant le souffle : {events:?}");
    assert!(
        w.archers[1].pos.x > 42.0,
        "impact à x = {x}, archer à {}",
        w.archers[1].pos.x
    );
    assert_eq!(w.archers[1].hp, cfg.archer_hp - 1, "brûlé par le feu");
    assert_eq!(w.archers[0].pos.x, 10.0);
    assert_eq!(w.archers[0].hp, cfg.archer_hp);
}

#[test]
fn explosion_blast_beyond_fire_only_pushes() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 40.0);
    // Impact entre le feu et le bord du souffle : poussé, pas brûlé.
    let (shot, x) = landing_between(&w, 36.0, 37.2, &cfg);
    w.arrow_kind = Some(ArrowKind::Explosive);
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Pushed { archer: 1, .. })),
        "impact à x = {x} : {events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(e, Event::Burned { .. })),
        "impact à x = {x} : {events:?}"
    );
    assert_eq!(w.archers[1].hp, cfg.archer_hp);
}

#[test]
fn direct_explosive_hit_costs_one_hp_only() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 40.0);
    w.arrow_kind = Some(ArrowKind::Explosive);
    let ai_shot = (0..200)
        .flat_map(|a| (0..100).map(move |p| (a, p)))
        .map(|(a, p)| Shot {
            angle: 0.05 + a as f32 * 0.005,
            power: 0.3 + p as f32 * 0.007,
        })
        .find(|&shot| {
            let mut t = w.clone();
            let events = events_of(&mut t, &[Some(shot), None], &cfg);
            events
                .iter()
                .any(|e| matches!(e, Event::HitArcher { archer: 1, .. }))
        })
        .expect("un tir qui touche");
    let events = events_of(&mut w, &[Some(ai_shot), None], &cfg);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::Burned { archer: 1, .. })));
    assert_eq!(w.archers[1].hp, cfg.archer_hp - 1);
}

#[test]
fn explosion_at_your_feet_moves_you() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 60.0);
    w.arrow_kind = Some(ArrowKind::Explosive);
    // Tir presque à la verticale, un peu vers l'avant : il retombe tout près.
    let shot = Shot {
        angle: 1.4,
        power: 0.0,
    };
    w.play_turn(&[Some(shot), None], &cfg);
    let landed = w.arrows[0].pos.x;
    // Impact devant lui : il recule vers la gauche.
    assert!(landed > 10.0 && landed < 15.0, "impact à x = {landed}");
    assert!(
        w.archers[0].pos.x < 9.0,
        "le tireur est soufflé aussi : {}",
        w.archers[0].pos.x
    );
}

#[test]
fn explosion_blows_away_planted_arrows() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 60.0);
    let (shot, x) = landing_between(&w, 30.0, 40.0, &cfg);
    // Première flèche plantée, puis une explosive au même endroit.
    w.play_turn(&[Some(shot), None], &cfg);
    let before = w.arrows[0].pos;
    w.arrow_kind = Some(ArrowKind::Explosive);
    w.play_turn(&[Some(shot), None], &cfg);
    assert!(
        (w.arrows[0].pos - before).length() > 0.5,
        "flèche plantée à x = {x} pas arrachée : {:?}",
        w.arrows[0]
    );
    assert_eq!(w.arrows[0].state, ArrowState::Stuck);
}

#[test]
fn shotgun_fires_a_cone_of_arrows() {
    let cfg = Config {
        arsenal: vec![ArrowKind::Shotgun],
        ..Config::default()
    };
    let mut w = flat_duel(&cfg, 20.0, 70.0);
    w.arrow_kind = Some(ArrowKind::Shotgun);
    let shot = Shot {
        angle: 0.5,
        power: 0.8,
    };
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    assert_eq!(w.arrows.len(), ballistic_core::SHOTGUN_PELLETS);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::ArrowsCollided { .. })),
        "les flèches d'une gerbe ne se percutent pas : {events:?}"
    );
    let mut xs: Vec<f32> = w.arrows.iter().map(|a| a.pos.x).collect();
    xs.sort_by(f32::total_cmp);
    assert!(xs[xs.len() - 1] - xs[0] > 5.0, "gerbe trop serrée : {xs:?}");
}

#[test]
fn crescendo_adds_an_arrow_every_five_shots() {
    let mut rules = Rules::default();
    rules.set(Mechanic::Crescendo, true);
    let cfg = rules.config();
    let spread = |turn| ballistic_core::crescendo_spread(turn, &cfg);
    assert_eq!(
        [spread(0), spread(4), spread(5), spread(9), spread(10)],
        [1, 1, 2, 2, 3]
    );
    assert_eq!(spread(35), 8);
    assert_eq!(spread(500), 8);
    assert_eq!(ballistic_core::crescendo_spread(50, &Config::default()), 1);

    // Dans un match : 1 flèche au début, 2 à partir du 6e tir.
    let mut game = Match::new(3, &cfg);
    let miss = Shot {
        angle: 1.5,
        power: 0.2,
    };
    for turn in 0..5 {
        assert_eq!(game.world.spread, 1, "tour {turn}");
        game.submit(0, miss);
        game.resolve_turn(&cfg);
    }
    assert_eq!(game.phase, Phase::Preparing);
    assert_eq!(game.world.spread, 2);
    let mut w = game.world.clone();
    let before = w.arrows.len();
    w.arrow_kind = None;
    let events = events_of(&mut w, &[Some(miss), Some(miss)], &cfg);
    assert_eq!(w.arrows.len() - before, 4);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::ArrowsCollided { .. })));
}

#[test]
fn crescendo_widens_the_shotgun() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 20.0, 70.0);
    w.arrow_kind = Some(ArrowKind::Shotgun);
    w.spread = 3;
    let shot = Shot {
        angle: 0.5,
        power: 0.8,
    };
    w.play_turn(&[Some(shot), None], &cfg);
    assert_eq!(w.arrows.len(), ballistic_core::SHOTGUN_PELLETS + 2);
}

#[test]
fn shotgun_can_hit_from_afar() {
    let cfg = Config::default();
    let mut w = World::duel(5, &cfg);
    let shot = best_shot(&w, 0, 1, &cfg);
    w.arrow_kind = Some(ArrowKind::Shotgun);
    let hp = w.play_turn(&[Some(shot), None], &cfg).hp;
    assert!(hp[1] < cfg.archer_hp);
}

#[test]
fn teleport_arrow_moves_its_archer() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 60.0);
    let (shot, x) = landing_between(&w, 30.0, 40.0, &cfg);
    w.arrow_kind = Some(ArrowKind::Teleport);
    w.play_turn(&[Some(shot), None], &cfg);
    assert!((w.archers[0].pos.x - x).abs() < 0.01);
    assert_eq!(w.archers[0].pos.y, 0.0);
}

#[test]
fn bouncy_arrows_and_rock_bounce() {
    let cfg = Config::default();
    let shot = Shot {
        angle: 0.3,
        power: 1.0,
    };
    let landing = |kind: Option<ArrowKind>, rock: bool| {
        let mut w = flat_duel(&cfg, 10.0, 95.0);
        w.archers[1].hp = 0;
        w.arrow_kind = kind;
        if rock {
            w.rock_zones.push((0.0, cfg.map_width));
        }
        let events = events_of(&mut w, &[Some(shot), None], &cfg);
        let bounced = events.iter().any(|e| matches!(e, Event::Bounce { .. }));
        (bounced, w.arrows[0].pos.x)
    };
    let (plain_bounced, plain) = landing(None, false);
    let (bouncy_bounced, bouncy) = landing(Some(ArrowKind::Bouncy), false);
    let (rock_bounced, rock) = landing(None, true);
    assert!(!plain_bounced);
    assert!(bouncy_bounced && bouncy > plain + 5.0, "{plain} {bouncy}");
    assert!(rock_bounced && rock > plain + 5.0, "{plain} {rock}");
}

#[test]
fn wooden_obstacles_stop_arrows() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 40.0);
    w.obstacles.push(Obstacle {
        aabb: Aabb {
            min: Vec2::new(25.0, -0.3),
            max: Vec2::new(25.8, 5.0),
        },
        look: ObstacleLook::Trunk,
    });
    let shot = Shot {
        angle: 0.05,
        power: 1.0,
    };
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    assert!(
        matches!(events.last(), Some(Event::HitObstacle { .. })),
        "{events:?}"
    );
    assert_eq!(w.archers[1].hp, cfg.archer_hp);
}

#[test]
fn generated_obstacles_stay_between_archers() {
    let cfg = Config {
        obstacles: 2,
        ..Config::default()
    };
    for seed in 0..100 {
        let w = World::duel(seed, &cfg);
        assert!(w.obstacles.len() >= 2);
        let (a, b) = (w.archers[0].pos.x, w.archers[1].pos.x);
        for o in &w.obstacles {
            assert!(
                o.aabb.min.x > a + 2.0 && o.aabb.max.x < b - 2.0,
                "graine {seed}"
            );
        }
        // Mêmes terrain et positions qu'un duel sans obstacles.
        let plain = World::duel(seed, &Config::default());
        assert_eq!(plain.archers, w.archers);
    }
}

#[test]
fn popped_balloon_gives_a_special_arrow() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 60.0);
    let shot = Shot {
        angle: 0.5,
        power: 0.9,
    };
    // Un ballon sur la trajectoire.
    let path = w.predict(0, shot, &cfg);
    w.balloons.push(Balloon {
        pos: path[path.len() / 3],
        radius: 0.7,
    });
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    let kind = events
        .iter()
        .find_map(|e| match e {
            Event::BalloonPopped { kind, .. } => Some(*kind),
            _ => None,
        })
        .expect("ballon percé");
    assert!(w.balloons.is_empty());
    assert_eq!(w.archers[0].special, Some(kind));
    // Le tir suivant part avec, puis on revient aux flèches normales.
    let i = w.fire(0, shot, &cfg);
    assert_eq!(w.arrows[i].kind, kind);
    assert_eq!(w.archers[0].special, None);
}

#[test]
fn wind_always_changes_every_turn() {
    let mut rules = Rules::default();
    rules.set(Mechanic::Wind, true);
    let cfg = rules.config();
    let mut m = Match::new(3, &cfg);
    let mut winds = vec![m.world.wind];
    for _ in 0..4 {
        while !m.is_ready(&cfg) {
            m.tick();
        }
        m.resolve_turn(&cfg);
        winds.push(m.world.wind);
    }
    winds.dedup();
    assert_eq!(winds.len(), 5, "{winds:?}");
}

#[test]
fn balloons_grow_back_each_turn() {
    let mut rules = Rules::default();
    rules.set(Mechanic::Balloons, true);
    let cfg = rules.config();
    let mut m = Match::new(8, &cfg);
    assert_eq!(m.world.balloons.len(), cfg.balloons as usize);
    m.world.balloons.clear();
    while !m.is_ready(&cfg) {
        m.tick();
    }
    m.resolve_turn(&cfg);
    assert_eq!(m.world.balloons.len(), cfg.balloons as usize);
}

#[test]
fn four_players_spread_over_a_wider_map() {
    let cfg = Rules::default().config_for(4);
    for seed in 0..50 {
        let w = World::duel(seed, &cfg);
        assert_eq!(w.archers.len(), 4);
        // L'ordre des joueurs est tiré au sort : on compare les places triées.
        let mut xs: Vec<f32> = w.archers.iter().map(|a| a.pos.x).collect();
        xs.sort_by(f32::total_cmp);
        for pair in xs.windows(2) {
            assert!(pair[1] - pair[0] > 20.0, "graine {seed}");
        }
        for a in &w.archers {
            assert!(a.pos.x > 0.0 && a.pos.x < cfg.map_width);
            assert!((a.pos.y - w.terrain.height_at(a.pos.x)).abs() < 1e-4);
        }
    }
}

#[test]
fn three_player_match_reaches_an_end() {
    let cfg = Rules::default().config_for(3);
    let mut m = Match::new(12, &cfg);
    assert_eq!(m.scores.len(), 3);
    for _ in 0..200 {
        if let Phase::MatchOver { .. } = m.phase {
            return;
        }
        if let Phase::RoundOver { .. } = m.phase {
            m.next_round(&cfg);
            continue;
        }
        // Un seul tireur par tour (des tirs croisés parfaits se percuteraient),
        // sur le vivant suivant.
        let alive: Vec<usize> = (0..3).filter(|&i| m.world.archers[i].is_alive()).collect();
        let shooter = alive[m.turn as usize % alive.len()];
        let victim = alive[(m.turn as usize + 1) % alive.len()];
        let shot = best_shot(&m.world, shooter, victim, &cfg);
        m.submit(shooter, shot);
        while !m.is_ready(&cfg) {
            m.tick();
        }
        m.resolve_turn(&cfg);
    }
    panic!("le match ne finit pas : {:?}", m.phase);
}

#[test]
fn every_mechanic_together_stays_deterministic() {
    let mut rules = Rules::default();
    for m in Mechanic::ALL {
        rules.set(m, true);
    }
    let cfg = rules.config_for(3);
    let play = || {
        let mut m = Match::new(99, &cfg);
        for turn in 0..6 {
            for i in 0..3 {
                m.submit(
                    i,
                    Shot {
                        angle: 0.3 + 0.4 * i as f32 + 0.1 * turn as f32,
                        power: 0.5 + 0.08 * turn as f32,
                    },
                );
            }
            if m.phase != Phase::Preparing {
                break;
            }
            m.resolve_turn(&cfg);
        }
        m
    };
    assert_eq!(play(), play());
}

#[test]
fn strongest_headwind_still_reaches_the_farthest_target() {
    let mut rules = Rules::default();
    rules.set(Mechanic::Wind, true);
    let cfg = Config {
        map_width: 200.0,
        ..rules.config()
    };
    // Plein vent de face, cible à la distance maximale.
    let reach = (20..70)
        .map(|deg| {
            let mut w = World::training_on(0, Terrain::flat(&cfg, 0.0), 5.0, 199.0, &cfg);
            w.wind = -cfg.wind_max;
            w.fire(
                0,
                Shot {
                    angle: (deg as f32).to_radians(),
                    power: 1.0,
                },
                &cfg,
            );
            for _ in 0..60 * 30 {
                w.step(&cfg);
                if w.is_idle() {
                    break;
                }
            }
            w.arrows[0].pos.x - 5.0
        })
        .fold(0.0, f32::max);
    assert!(reach > cfg.target_distance_max, "portée {reach}");
}

/// Portée maximale à pleine puissance, éventuellement plein vent de face.
fn max_reach(cfg: &Config, headwind: bool) -> f32 {
    let cfg = Config {
        map_width: 200.0,
        ..cfg.clone()
    };
    (15..70)
        .map(|deg| {
            let mut w = World::training_on(0, Terrain::flat(&cfg, 0.0), 5.0, 199.0, &cfg);
            w.wind = if headwind { -cfg.wind_max } else { 0.0 };
            w.fire(
                0,
                Shot {
                    angle: (deg as f32).to_radians(),
                    power: 1.0,
                },
                &cfg,
            );
            for _ in 0..60 * 30 {
                w.step(&cfg);
                if w.is_idle() {
                    break;
                }
            }
            w.arrows[0].pos.x - 5.0
        })
        .fold(0.0, f32::max)
}

#[test]
fn air_drag_slows_long_shots() {
    let mut rules = Rules::default();
    rules.set(Mechanic::AirDrag, true);
    let cfg = rules.config();
    // Tir à 45° : la flèche arrive nettement plus lente qu'elle n'est partie.
    let mut w = World::training_on(0, Terrain::flat(&cfg, 0.0), 5.0, 199.0, &cfg);
    let i = w.fire(
        0,
        Shot {
            angle: std::f32::consts::FRAC_PI_4,
            power: 1.0,
        },
        &cfg,
    );
    let start = w.arrows[i].vel.length();
    let mut end = start;
    while w.arrows[i].state == ArrowState::Flying {
        end = w.arrows[i].vel.length();
        w.step(&cfg);
    }
    assert!(
        end < 0.85 * start,
        "{start} m/s au départ, {end} m/s à l'arrivée"
    );
    // Portée un peu plus courte qu'avec l'arc normal sans frottement, mais
    // toute la carte reste à portée.
    let reach = max_reach(&cfg, false);
    assert!(reach < max_reach(&Config::default(), false));
    assert!(reach > cfg.map_width, "portée {reach}");
}

#[test]
fn air_drag_and_strongest_headwind_still_reach_the_farthest_target() {
    let mut rules = Rules::default();
    rules.set(Mechanic::AirDrag, true);
    rules.set(Mechanic::Wind, true);
    let cfg = rules.config();
    let reach = max_reach(&cfg, true);
    assert!(reach > cfg.target_distance_max, "portée {reach}");
}

#[test]
fn ai_still_hits_with_air_drag() {
    let mut rules = Rules::default();
    rules.set(Mechanic::AirDrag, true);
    let cfg = rules.config();
    let w = flat_duel(&cfg, 10.0, 90.0);
    let shot = best_shot(&w, 0, 1, &cfg);
    let mut w2 = w.clone();
    let events = events_of(&mut w2, &[Some(shot), None], &cfg);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::HitArcher { archer: 1, .. })),
        "{events:?}"
    );
}

#[test]
fn the_chosen_map_is_the_first_round_then_a_new_one_each_round() {
    let mut rules = Rules::default().with_map_seed(Some(1234));
    rules.set(Mechanic::Obstacles, true);
    rules.set(Mechanic::RockBounce, true);
    let cfg = rules.config();
    // L'aperçu du salon (n'importe quelle graine de manche) est la carte de
    // la première manche.
    let preview = World::duel(99, &cfg);
    assert!(!preview.obstacles.is_empty());
    let mut m = Match::new(7, &cfg);
    assert_eq!(m.world.terrain, preview.terrain);
    assert_eq!(m.world.obstacles, preview.obstacles);
    assert_eq!(m.world.rock_zones, preview.rock_zones);
    // Les manches suivantes : une nouvelle carte à chaque fois, avec ses obstacles.
    let mut terrains = vec![m.world.terrain.clone()];
    for _ in 0..3 {
        m.phase = Phase::RoundOver { winner: None };
        m.next_round(&cfg);
        assert!(!m.world.obstacles.is_empty());
        terrains.push(m.world.terrain.clone());
    }
    for (i, a) in terrains.iter().enumerate() {
        for b in &terrains[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // Une autre graine donne une autre carte.
    let other = World::duel(99, &rules.with_map_seed(Some(1235)).config());
    assert_ne!(other.terrain, preview.terrain);
}

/// Vol complet d'un boomerang tiré par l'archer 0 : abscisse la plus lointaine,
/// flèche finale et événements.
fn boomerang_flight(shot: Shot, cfg: &Config) -> (f32, ballistic_core::Arrow, Vec<Event>, World) {
    let mut w = flat_duel(cfg, 10.0, 95.0);
    w.archers[1].hp = 0;
    w.arrow_kind = Some(ArrowKind::Boomerang);
    w.fire(0, shot, cfg);
    let (mut far, mut events) = (f32::MIN, Vec::new());
    while !w.is_idle() {
        events.extend(w.step(cfg));
        far = far.max(w.arrows[0].pos.x);
    }
    (far, w.arrows[0], events, w)
}

#[test]
fn boomerang_turns_back() {
    let cfg = Config::default();
    // Bas : il touche au loin à l'aller, presque comme une flèche normale.
    let (far, a, _, _) = boomerang_flight(
        Shot {
            angle: 0.17,
            power: 1.0,
        },
        &cfg,
    );
    assert!(a.pos.x > 60.0 && (far - a.pos.x) < 1.0, "{far} {a:?}");
    // Plus haut : il va loin, puis revient en retombant.
    let (far, a, _, _) = boomerang_flight(
        Shot {
            angle: 0.52,
            power: 1.0,
        },
        &cfg,
    );
    assert!(far > 75.0, "pas assez loin : {far}");
    assert!(far - a.pos.x > 8.0, "pas revenu : {far} -> {}", a.pos.x);
    // Il revient pointe en avant, vers son tireur.
    assert_eq!(a.state, ArrowState::Stuck);
    assert!(Vec2::from_angle(a.angle).x < 0.0, "{a:?}");
}

#[test]
fn boomerang_is_caught_by_its_archer() {
    let cfg = Config::default();
    let caught = (0..=100).find_map(|k| {
        let shot = Shot {
            angle: 0.6 + k as f32 * 0.002,
            power: 1.0,
        };
        let (_, a, events, w) = boomerang_flight(shot, &cfg);
        events
            .iter()
            .any(|e| matches!(e, Event::Caught { archer: 0, .. }))
            .then_some((a, w))
    });
    let (a, w) = caught.expect("aucun tir ne revient dans la main du tireur");
    assert_eq!(a.state, ArrowState::Gone);
    assert_eq!(w.pending_damage[0], 0, "rattrapé sans dommage");
}

#[test]
fn boomerang_can_hit_on_the_way_back() {
    // L'adversaire est dépassé à l'aller puis touché au retour.
    let cfg = Config::default();
    let hit = (0..=200).any(|k| {
        let shot = Shot {
            angle: 0.45 + k as f32 * 0.002,
            power: 1.0,
        };
        let mut w = flat_duel(&cfg, 10.0, 60.0);
        w.arrow_kind = Some(ArrowKind::Boomerang);
        w.fire(0, shot, &cfg);
        let mut far = f32::MIN;
        while !w.is_idle() {
            for e in w.step(&cfg) {
                if matches!(e, Event::HitArcher { archer: 1, .. }) {
                    return far > 62.0;
                }
            }
            far = far.max(w.arrows[0].pos.x);
        }
        false
    });
    assert!(hit, "aucun boomerang ne touche au retour");
}

/// Duel à plat avec un trou noir planté vers x = 50 (flèche 0, tirée par
/// l'archer 0), sans fin de tour : son puits est encore actif.
fn planted_black_hole(cfg: &Config) -> World {
    let mut base = flat_duel(cfg, 10.0, 95.0);
    base.archers[1].hp = 0;
    base.arrow_kind = Some(ArrowKind::BlackHole);
    for p in 0..=200 {
        let mut w = base.clone();
        w.fire(
            0,
            Shot {
                angle: 0.6,
                power: p as f32 / 200.0,
            },
            cfg,
        );
        while !w.is_idle() {
            w.step(cfg);
        }
        if w.arrows[0].pos.x > 49.0 {
            assert_eq!(w.arrows[0].state, ArrowState::Stuck);
            assert!(w.arrows[0].well);
            w.arrow_kind = None;
            return w;
        }
    }
    panic!("aucun trou noir planté vers x = 50");
}

/// Point d'arrivée de la flèche `shot` de l'archer 0, et si elle a été avalée.
fn land(world: &World, shot: Shot, cfg: &Config) -> (Vec2, bool) {
    let mut w = world.clone();
    let i = w.fire(0, shot, cfg);
    let mut swallowed = false;
    while !w.is_idle() {
        for e in w.step(cfg) {
            swallowed |= matches!(e, Event::Swallowed { arrow, .. } if arrow == i);
        }
    }
    (w.arrows[i].pos, swallowed)
}

#[test]
fn black_hole_pulls_passing_arrows() {
    let cfg = Config::default();
    let hole = planted_black_hole(&cfg);
    let mut empty = hole.clone();
    empty.arrows.clear();
    // Une flèche qui passe au-dessus et tombe derrière est ramenée vers lui.
    let shot = Shot {
        angle: 0.3,
        power: 0.66,
    };
    let (free, _) = land(&empty, shot, &cfg);
    let (pulled, swallowed) = land(&hole, shot, &cfg);
    assert!(!swallowed);
    assert!(free.x - pulled.x > 1.0, "{free:?} -> {pulled:?}");
    // Loin du puits (la flèche tombe bien avant), rien ne change.
    let far = Shot {
        angle: 0.3,
        power: 0.25,
    };
    assert_eq!(land(&empty, far, &cfg).0, land(&hole, far, &cfg).0);
}

#[test]
fn black_hole_swallows_close_arrows() {
    let cfg = Config::default();
    let hole = planted_black_hole(&cfg);
    let swallowed = (0..=100).any(|k| {
        let shot = Shot {
            angle: 0.3,
            power: 0.5 + k as f32 * 0.002,
        };
        land(&hole, shot, &cfg).1
    });
    assert!(swallowed, "aucune flèche avalée");
}

#[test]
fn planted_black_hole_fades_at_end_of_turn() {
    let cfg = Config::default();
    let mut hole = planted_black_hole(&cfg);
    let mut empty = hole.clone();
    empty.arrows.clear();
    hole.end_turn(&cfg);
    assert!(!hole.arrows[0].well);
    let shot = Shot {
        angle: 0.3,
        power: 0.66,
    };
    assert_eq!(land(&empty, shot, &cfg).0.x, land(&hole, shot, &cfg).0.x);
}

#[test]
fn black_hole_in_flight_bends_the_other_arrow() {
    // Les deux archers tirent : la flèche de droite croise le trou noir de
    // gauche en vol et n'arrive pas au même endroit que sans lui.
    let cfg = Config::default();
    let world = flat_duel(&cfg, 10.0, 70.0);
    let right = Shot {
        angle: std::f32::consts::PI - 0.5,
        power: 0.8,
    };
    let left = Shot {
        angle: 0.5,
        power: 0.8,
    };
    let landing = |kind: Option<ArrowKind>| {
        let mut w = world.clone();
        w.archers[0].special = kind;
        w.fire(0, left, &cfg);
        let j = w.fire(1, right, &cfg);
        while !w.is_idle() {
            w.step(&cfg);
        }
        w.arrows[j]
    };
    let normal = landing(None);
    let bent = landing(Some(ArrowKind::BlackHole));
    assert!(
        (normal.pos - bent.pos).length() > 1.0 || bent.state == ArrowState::Gone,
        "{normal:?} / {bent:?}"
    );
}

#[test]
fn black_hole_mechanic_gives_the_arrow() {
    let mut rules = Rules::default();
    rules.set(Mechanic::BlackHoleArrow, true);
    assert_eq!(
        Mechanic::from_id("black_hole_arrow"),
        Some(Mechanic::BlackHoleArrow)
    );
    let cfg = rules.config();
    let w = World::duel(3, &cfg);
    assert_eq!(w.arrow_kind, Some(ArrowKind::BlackHole));
}

#[test]
fn planted_black_hole_pulls_nearby_archers() {
    // Un trou noir planté à côté de l'archer 1 le fait glisser vers lui ;
    // l'archer 0, loin, ne bouge pas.
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 55.0);
    w.archers[0].special = Some(ArrowKind::BlackHole);
    let shot = (0..=200)
        .map(|p| Shot {
            angle: 0.6,
            power: p as f32 / 200.0,
        })
        .find(|&shot| {
            let mut t = w.clone();
            let i = t.fire(0, shot, &cfg);
            while !t.is_idle() {
                t.step(&cfg);
            }
            let x = t.arrows[i].pos.x;
            t.arrows[i].state == ArrowState::Stuck && x > 48.0 && x < 51.0
        })
        .expect("aucun tir ne plante le trou noir vers x = 50");
    let before = w.archers[1].pos.x;
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    let hole = w.arrows[0].pos.x;
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Pushed { archer: 1, .. })),
        "{events:?}"
    );
    let after = w.archers[1].pos.x;
    assert!(after < before - 1.0, "{before} -> {after}");
    assert!(
        after > hole,
        "l'archer a traversé le trou : {after} <= {hole}"
    );
    assert_eq!(w.archers[0].pos.x, 10.0);
    // Aspiré jusqu'au bord (il partait à ~6 m du trou) :
    // il perd 1 PV ; l'archer 0, loin, rien.
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Sucked { archer: 1, .. })));
    assert_eq!(w.archers[1].hp, cfg.archer_hp - 1);
    assert_eq!(w.archers[0].hp, cfg.archer_hp);
}

#[test]
fn balloons_drift_into_black_holes() {
    let cfg = Config::default();
    let mut w = planted_black_hole(&cfg);
    let c = w.arrows[0].well_center(&cfg);
    w.balloons = vec![Balloon {
        pos: c + Vec2::new(4.0, 3.0),
        radius: 0.7,
    }];
    let start = w.balloons[0].pos;
    w.step(&cfg);
    assert!((w.balloons[0].pos - c).length() < (start - c).length());
    // Avalé, il compte comme percé par le tireur du trou noir (l'archer 0).
    w.archers[0].special = None;
    let mut won = None;
    for _ in 0..600 {
        for e in w.step(&cfg) {
            if let Event::BalloonPopped { arrow: 0, kind, .. } = e {
                won = Some(kind);
            }
        }
    }
    assert!(w.balloons.is_empty());
    let kind = won.expect("ballon avalé sans rien donner");
    assert_eq!(w.archers[0].special, Some(kind));
}

#[test]
fn black_hole_hitting_an_archer_hurts_and_closes() {
    // Touché de plein fouet par un trou noir : 1 PV, et le trou se referme
    // dans sa cible. Une seconde flèche du même tour (rafale) l'atteint
    // encore au lieu d'être avalée près de lui.
    let cfg = Config::default();
    let world = flat_duel(&cfg, 10.0, 40.0);
    let shot = (0..=400)
        .map(|p| Shot {
            angle: 0.4,
            power: p as f32 / 400.0,
        })
        .find(|&shot| {
            let mut w = world.clone();
            w.archers[0].special = Some(ArrowKind::BlackHole);
            let r = w.play_turn(&[Some(shot), None], &cfg);
            r.events
                .iter()
                .any(|(_, e)| matches!(e, Event::HitArcher { archer: 1, .. }))
        })
        .expect("aucun trou noir ne touche l'archer 1");
    let mut w = world.clone();
    w.archers[0].special = Some(ArrowKind::BlackHole);
    let mut events = Vec::new();
    w.fire(0, shot, &cfg);
    while !w.is_idle() {
        events.extend(w.step(&cfg));
        if w.arrows[0].in_archer == Some(1) {
            break;
        }
    }
    assert!(
        !w.arrows[0].well,
        "le trou noir attire encore depuis le corps"
    );
    // Une flèche normale tirée maintenant sur l'archer 1 le touche.
    let i = w.fire(0, shot, &cfg);
    while !w.is_idle() {
        events.extend(w.step(&cfg));
    }
    assert_eq!(w.arrows[i].in_archer, Some(1), "{events:?}");
    w.end_turn(&cfg);
    assert_eq!(w.archers[1].hp, cfg.archer_hp - 2);
    // Il n'a pas été déplacé par le trou noir qui l'a touché.
    assert_eq!(w.archers[1].pos.x, 40.0);
}

#[test]
fn black_hole_far_from_an_archer_pulls_without_hurting() {
    // Planté à ~10 m : l'archer glisse un peu sans atteindre le bord.
    let cfg = Config::default();
    let mut w = flat_duel(&cfg, 10.0, 60.0);
    w.archers[0].special = Some(ArrowKind::BlackHole);
    let shot = (0..=200)
        .map(|p| Shot {
            angle: 0.6,
            power: p as f32 / 200.0,
        })
        .find(|&shot| {
            let mut t = w.clone();
            let i = t.fire(0, shot, &cfg);
            while !t.is_idle() {
                t.step(&cfg);
            }
            let x = t.arrows[i].pos.x;
            t.arrows[i].state == ArrowState::Stuck && x > 49.0 && x < 51.0
        })
        .expect("aucun tir ne plante le trou noir vers x = 50");
    let events = events_of(&mut w, &[Some(shot), None], &cfg);
    assert!(w.archers[1].pos.x < 60.0);
    assert!(!events.iter().any(|e| matches!(e, Event::Sucked { .. })));
    assert_eq!(w.archers[1].hp, cfg.archer_hp);
}
