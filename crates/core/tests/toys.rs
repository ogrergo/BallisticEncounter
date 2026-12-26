//! Tests des boules et des cubes de la carte Cube.

use ballistic_core::{
    best_shot, Archer, Arrow, ArrowKind, ArrowState, Config, Event, MapKind, Rules, Shot, Toy,
    ToyKind, Vec2, World,
};

fn cfg_for(players: usize) -> Config {
    Rules::default().with_map(MapKind::Cube).config_for(players)
}

fn run(w: &mut World, cfg: &Config) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..60 * 40 {
        if w.is_idle() {
            return events;
        }
        events.extend(w.step(cfg));
    }
    panic!("la simulation ne s'arrête pas");
}

/// Le premier jouet de ce type, sur la première graine qui en a.
fn find(kind: ToyKind, cfg: &Config) -> (World, usize) {
    (0..50)
        .map(|seed| World::duel(seed, cfg))
        .find_map(|w| {
            let k = w.toys.iter().position(|t| t.kind == kind)?;
            Some((w, k))
        })
        .expect("un jouet")
}

fn straight(from: &Archer, to: &Toy) -> Shot {
    let d = to.pos - (from.pos + Vec2::new(0.0, 1.35));
    Shot {
        angle: d.angle() + 0.04,
        power: 1.0,
    }
}

/// Le jouet `k`, seul, à `away` mètres devant l'archer 0.
fn alone(w: &mut World, k: usize, away: f32) {
    let mut toy = w.toys[k];
    toy.pos.x = w.archers[0].pos.x + away;
    w.toys = vec![toy];
}

fn moved(a: &World, b: &World) -> f32 {
    (a.toys.iter().zip(&b.toys))
        .map(|(p, q)| (p.pos - q.pos).length())
        .fold(0.0, f32::max)
}

#[test]
fn every_pair_of_neighbours_has_toys_between_them() {
    for players in 2..=4 {
        let cfg = cfg_for(players);
        for seed in 0..80 {
            let w = World::duel(seed, &cfg);
            let mut xs: Vec<f32> = w.archers.iter().map(|a| a.pos.x).collect();
            xs.sort_by(f32::total_cmp);
            for pair in xs.windows(2) {
                let between: Vec<&Toy> = (w.toys.iter())
                    .filter(|t| t.pos.x > pair[0] && t.pos.x < pair[1])
                    .collect();
                assert!(!between.is_empty(), "{players} joueurs, graine {seed}");
                // Personne n'est avantagé : les jouets sont symétriques.
                let sum: f32 = between.iter().map(|t| t.pos.x).sum();
                let middle = sum / between.len() as f32;
                assert!((middle - (pair[0] + pair[1]) / 2.0).abs() < 0.01);
            }
            for t in &w.toys {
                assert!(t.pos.y + t.half < cfg.ground_base + 6.8, "sous les ballons");
                for a in &w.archers {
                    assert!((a.pos.x - t.pos.x).abs() - t.half > 4.0);
                }
            }
        }
    }
    let hills = Rules::default().config();
    assert!(World::duel(1, &hills).toys.is_empty());
}

#[test]
fn most_flat_shots_are_stopped() {
    let hits = |toys: bool| {
        let cfg = Config { toys, ..cfg_for(2) };
        let mut hits = 0;
        for seed in 0..40 {
            let w = World::duel(seed, &cfg);
            for half_deg in 6..30 {
                let shot = Shot {
                    angle: (half_deg as f32 * 0.5).to_radians(),
                    power: 1.0,
                };
                let hp = w.clone().play_turn(&[Some(shot), None], &cfg).hp[1];
                hits += u32::from(hp < cfg.archer_hp);
            }
        }
        hits
    };
    let (without, with) = (hits(false), hits(true));
    assert!(with * 3 < without, "{with} touches au lieu de {without}");
}

#[test]
fn arrows_bounce_off_balls_and_stick_in_blocks_and_push_both() {
    let cfg = cfg_for(2);
    let (mut start, k) = find(ToyKind::Ball, &cfg);
    alone(&mut start, k, 12.0);
    let mut w = start.clone();
    w.fire(0, straight(&w.archers[0], &w.toys[0]), &cfg);
    let events = run(&mut w, &cfg);
    assert!(events.iter().any(|e| matches!(e, Event::Bounce { .. })));
    assert!(moved(&start, &w) > 2.0, "{} m", moved(&start, &w));

    let (mut start, k) = find(ToyKind::Block, &cfg);
    alone(&mut start, k, 12.0);
    let mut w = start.clone();
    w.fire(0, straight(&w.archers[0], &w.toys[0]), &cfg);
    run(&mut w, &cfg);
    assert!(moved(&start, &w) > 0.3);
    let a = w.arrows[0];
    assert_eq!(a.state, ArrowState::Stuck);
    // Elle a suivi son cube, ou s'est couchée s'il a roulé dessus.
    let near = w.toys.iter().any(|t| t.distance(a.pos) < 0.1);
    assert!(near || a.pos.y < cfg.ground_base + 0.1, "{a:?}");
}

#[test]
fn a_fast_ball_crushes_an_archer_once_and_a_slow_one_does_not() {
    let cfg = cfg_for(2);
    for (speed, lost) in [(6.0, 1), (0.6, 0)] {
        let (mut w, k) = find(ToyKind::Ball, &cfg);
        let mut ball = w.toys[k];
        ball.pos.x = w.archers[1].pos.x - ball.half - 0.5;
        ball.vel = Vec2::new(speed, 0.0);
        w.toys = vec![ball];
        w.nudge_toys();
        let from = w.archers[1].pos;
        let events = run(&mut w, &cfg);
        let crushed = events
            .iter()
            .filter(|e| matches!(e, Event::Crushed { archer: 1, .. }))
            .count();
        assert_eq!(crushed, lost, "à {speed} m/s");
        w.end_turn(&cfg);
        assert_eq!(w.archers[1].hp, cfg.archer_hp - lost as u8);
        // Percuté, il est projeté ; il ne finit jamais dans la boule.
        assert_eq!((w.archers[1].pos - from).length() > 1.0, lost == 1);
        assert!(w.toys[0].distance(w.archers[1].pos) > 0.0);
    }
}

#[test]
fn a_black_hole_and_an_explosion_move_the_toys() {
    let cfg = cfg_for(2);
    let (mut start, k) = find(ToyKind::Ball, &cfg);
    alone(&mut start, k, 12.0);
    for kind in [ArrowKind::BlackHole, ArrowKind::Explosive] {
        let mut w = start.clone();
        w.arrow_kind = Some(kind);
        // Droit au sol, quelques mètres devant la boule.
        let x = w.toys[0].pos.x - w.toys[0].half - 3.0;
        let from = w.archers[0].shoulder(&cfg);
        let down = Vec2::new(x, cfg.ground_base) - from;
        w.fire(
            0,
            Shot {
                angle: down.angle() + 0.01,
                power: 1.0,
            },
            &cfg,
        );
        run(&mut w, &cfg);
        let dx = w.toys[0].pos.x - start.toys[0].pos.x;
        if kind == ArrowKind::BlackHole {
            assert!(dx < -1.0, "attirée de {dx} m");
        } else {
            assert!(dx > 1.0, "soufflée de {dx} m");
        }
    }
}

#[test]
fn toys_stay_in_the_room_and_every_turn_ends() {
    let cfg = cfg_for(2);
    for kind in [
        ArrowKind::Normal,
        ArrowKind::Explosive,
        ArrowKind::BlackHole,
        ArrowKind::Shotgun,
        ArrowKind::Bouncy,
        ArrowKind::Teleport,
    ] {
        for seed in 0..12 {
            let mut w = World::duel(seed, &cfg);
            w.arrow_kind = Some(kind);
            // Les archers ne meurent pas : les jouets s'entassent.
            for turn in 0..10 {
                for a in &mut w.archers {
                    a.hp = 3;
                }
                let angle = 0.05 + 0.09 * turn as f32;
                let shots = [angle, std::f32::consts::PI - angle];
                for (i, angle) in shots.into_iter().enumerate() {
                    w.launch(i, Shot { angle, power: 0.95 }, &cfg);
                }
                run(&mut w, &cfg);
                w.end_turn(&cfg);
                for t in &w.toys {
                    let r = t.reach() - 0.15;
                    assert!(t.pos.x > r && t.pos.x < cfg.map_width - r, "{t:?}");
                    assert!(t.pos.y > cfg.ground_base + r, "{t:?}");
                    for a in &w.archers {
                        assert!(t.distance(a.pos + Vec2::new(0.0, 0.9)) > 0.0, "{kind:?}");
                    }
                }
                let stuck = |a: &&Arrow| a.state == ArrowState::Stuck && a.in_animal.is_none();
                for a in w.arrows.iter().filter(stuck) {
                    assert!(a.pos.y > cfg.ground_base - 0.1, "{a:?}");
                }
            }
        }
    }
}

#[test]
fn a_pile_that_is_disturbed_without_a_blow_stays_up() {
    let cfg = cfg_for(2);
    for seed in 0..40 {
        let start = World::duel(seed, &cfg);
        let mut w = start.clone();
        w.nudge_toys();
        run(&mut w, &cfg);
        assert!(moved(&start, &w) < 0.03, "graine {seed}");
    }
}

#[test]
fn the_computer_still_finds_a_shot() {
    let cfg = cfg_for(2);
    let hits = (0..20).filter(|&seed| {
        let mut w = World::duel(seed, &cfg);
        let shot = best_shot(&w, 1, 0, &cfg);
        w.play_turn(&[None, Some(shot)], &cfg).hp[0] < cfg.archer_hp
    });
    let hits = hits.count();
    assert!(hits >= 18, "{hits} touches sur 20");
}
