//! Tests des types de carte choisis dans le salon.

use ballistic_core::{
    ArrowState, Config, MapKind, Match, ObstacleLook, Phase, Rules, Shot, World, CUBE_HEIGHT,
};

fn cfg_for(map: MapKind, players: usize) -> Config {
    Rules::default().with_map(map).config_for(players)
}

fn run(world: &mut World, cfg: &Config) {
    for _ in 0..60 * 30 {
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
                    assert!((a.pos.y - w.terrain.height_at(a.pos.x)).abs() < 1e-4);
                    assert!(a.pos.x > 0.0 && a.pos.x < cfg.map_width);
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
