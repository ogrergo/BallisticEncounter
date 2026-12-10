//! Tests du déroulé d'un match.

use ballistic_core::{Config, Match, Phase, Shot, World};

/// Un tir de `shooter` qui touche `victim` sur ce monde (recherche à puissance max).
fn hitting_shot(world: &World, shooter: usize, victim: usize, cfg: &Config) -> Shot {
    let degrees: Box<dyn Iterator<Item = f32>> = if shooter == 0 {
        Box::new((50..800).map(|i| i as f32 / 10.0))
    } else {
        Box::new((1000..1750).rev().map(|i| i as f32 / 10.0))
    };
    for d in degrees {
        let shot = Shot {
            angle: d.to_radians(),
            power: 1.0,
        };
        let mut w = world.clone();
        let mut shots = vec![None; 2];
        shots[shooter] = Some(shot);
        if w.play_turn(&shots, cfg).hp[victim] < world.archers[victim].hp {
            return shot;
        }
    }
    panic!("aucun tir ne touche (graine {})", world.seed);
}

/// Joue une manche où seul `winner` tire, et toujours juste. Renvoie la phase finale.
fn win_round(m: &mut Match, winner: usize, cfg: &Config) -> Phase {
    let loser = 1 - winner;
    for _ in 0..cfg.archer_hp {
        let shot = hitting_shot(&m.world, winner, loser, cfg);
        m.submit(winner, shot);
        // Le perdant ne tire pas : le chrono doit faire partir le tour.
        while !m.is_ready(cfg) {
            m.tick();
        }
        m.resolve_turn(cfg).unwrap();
    }
    m.phase
}

#[test]
fn a_round_ends_when_an_archer_falls() {
    let cfg = Config::default();
    let mut m = Match::new(1, &cfg);
    assert_eq!(
        win_round(&mut m, 0, &cfg),
        Phase::RoundOver { winner: Some(0) }
    );
    assert_eq!(m.scores, vec![1, 0]);
    assert_eq!(m.turn, 3);
}

#[test]
fn next_round_resets_the_world() {
    let cfg = Config::default();
    let mut m = Match::new(2, &cfg);
    win_round(&mut m, 1, &cfg);
    let old_seed = m.world.seed;
    m.next_round(&cfg);
    assert_eq!(m.phase, Phase::Preparing);
    assert_eq!(m.round, 1);
    assert_ne!(m.world.seed, old_seed);
    assert!(m.world.arrows.is_empty());
    assert!(m.world.archers.iter().all(|a| a.hp == cfg.archer_hp));
}

#[test]
fn three_rounds_win_the_match() {
    let cfg = Config::default();
    let mut m = Match::new(3, &cfg);
    let winners = [0, 1, 0, 0];
    let mut last = Phase::Preparing;
    for (i, &w) in winners.iter().enumerate() {
        last = win_round(&mut m, w, &cfg);
        if i + 1 < winners.len() {
            assert!(matches!(last, Phase::RoundOver { .. }));
            m.next_round(&cfg);
        }
    }
    assert_eq!(last, Phase::MatchOver { winner: 0 });
    assert_eq!(m.scores, vec![3, 1]);
    // Plus rien ne bouge une fois le match fini.
    m.next_round(&cfg);
    assert_eq!(m.round, 3);
    assert!(m.resolve_turn(&cfg).is_none());
}

#[test]
fn double_ko_is_a_draw_round() {
    let cfg = Config::default();
    let mut m = Match::new(4, &cfg);
    for a in &mut m.world.archers {
        a.hp = 0;
    }
    // Les deux tombent au même tour : la vérification se fait après le tour.
    m.resolve_turn(&cfg).unwrap();
    assert_eq!(m.phase, Phase::RoundOver { winner: None });
    assert_eq!(m.scores, vec![0, 0]);
}

#[test]
fn turn_waits_for_both_shots_or_the_timer() {
    let cfg = Config::default();
    let mut m = Match::new(5, &cfg);
    assert!(!m.is_ready(&cfg));
    m.submit(
        0,
        Shot {
            angle: 0.5,
            power: 0.5,
        },
    );
    assert!(!m.is_ready(&cfg));
    m.submit(
        1,
        Shot {
            angle: 2.5,
            power: 0.5,
        },
    );
    assert!(m.is_ready(&cfg));

    let mut m = Match::new(5, &cfg);
    for _ in 0..Match::prep_ticks_max(&cfg) - 1 {
        m.tick();
    }
    assert!(!m.is_ready(&cfg));
    assert!(m.prep_remaining(&cfg) > 0.0);
    m.tick();
    assert!(m.is_ready(&cfg));
    // 15 s à 60 pas par seconde.
    assert_eq!(Match::prep_ticks_max(&cfg), 900);
}

#[test]
fn a_match_replays_identically_from_its_seed_and_shots() {
    let cfg = Config::default();
    let shots = [
        (
            Shot {
                angle: 0.7,
                power: 0.9,
            },
            Shot {
                angle: 2.3,
                power: 0.8,
            },
        ),
        (
            Shot {
                angle: 0.6,
                power: 1.0,
            },
            Shot {
                angle: 2.5,
                power: 1.0,
            },
        ),
        (
            Shot {
                angle: 0.9,
                power: 0.7,
            },
            Shot {
                angle: 2.2,
                power: 0.9,
            },
        ),
    ];
    let play = || {
        let mut m = Match::new(42, &cfg);
        for (a, b) in shots {
            m.submit(0, a);
            m.submit(1, b);
            m.resolve_turn(&cfg);
        }
        m
    };
    assert_eq!(play(), play());
}
