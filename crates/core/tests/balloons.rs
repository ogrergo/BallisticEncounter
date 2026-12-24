//! Ballons bonus : toujours à l'écran, à égale distance des archers, et un
//! petit déplacement entre deux tours.

use ballistic_core::{Config, MapKind, Mechanic, Rules, World};

fn cfg_for(map: MapKind, players: usize) -> Config {
    let mut rules = Rules::default();
    rules.set(Mechanic::Balloons, true);
    Config {
        map,
        ..rules.config()
    }
    .with_players(players)
}

/// Écart entre l'archer vivant le mieux et le moins bien servi : distance de
/// chacun à son ballon le plus proche.
fn spread(w: &World) -> f32 {
    let nearest: Vec<f32> = w
        .archers
        .iter()
        .filter(|a| a.is_alive())
        .map(|a| {
            w.balloons
                .iter()
                .map(|b| (a.pos - b.pos).length())
                .fold(f32::INFINITY, f32::min)
        })
        .collect();
    nearest.iter().copied().fold(0.0, f32::max) - nearest.iter().copied().fold(f32::MAX, f32::min)
}

fn check_visible(w: &World, cfg: &Config, what: &str) {
    let screen = w.overview(cfg);
    let hud = (screen.max.y - screen.min.y) * 0.12;
    for b in &w.balloons {
        assert!(
            b.pos.x - b.radius > screen.min.x + 3.0
                && b.pos.x + b.radius < screen.max.x - 3.0
                && b.pos.y - b.radius > screen.min.y + 3.0
                && b.pos.y + b.radius < screen.max.y - hud,
            "{what} : ballon {:?} hors de {screen:?}",
            b.pos
        );
        // Ni dans le décor.
        assert!(w.bodies.iter().all(|s| !s.contains(b.pos)), "{what}");
        if w.bodies.is_empty() {
            assert!(b.pos.y - w.terrain.height_at(b.pos.x) > 6.9, "{what}");
        }
    }
}

#[test]
fn balloons_stay_on_screen_and_fair_turn_after_turn() {
    for map in MapKind::PLAYABLE {
        for players in 2..=4 {
            let cfg = cfg_for(map, players);
            for seed in 0..40 {
                let mut w = World::duel(seed, &cfg);
                for turn in 1..=6 {
                    let what = format!("{map:?} à {players}, graine {seed}, tour {turn}");
                    assert_eq!(w.balloons.len(), cfg.balloons as usize);
                    check_visible(&w, &cfg, &what);
                    if players == 2 {
                        for b in &w.balloons {
                            let d = [0, 1].map(|i| (w.archers[i].pos - b.pos).length());
                            assert!((d[0] - d[1]).abs() < 6.0, "{what} : {d:?}");
                            assert!(d[0].min(d[1]) > 7.5, "{what} : {d:?}");
                        }
                    }
                    if turn % 2 == 0 {
                        w.balloons.remove(0);
                    }
                    w.new_turn(turn, &cfg);
                }
            }
        }
    }
}

/// À 3-4 joueurs, les places des archers ne permettent pas toujours l'égalité
/// parfaite : on vérifie qu'on en est presque toujours proche.
#[test]
fn nobody_is_left_out_with_more_players() {
    for map in MapKind::PLAYABLE {
        for players in 3..=4 {
            let cfg = cfg_for(map, players);
            let mut gaps: Vec<f32> = (0..100)
                .map(|seed| spread(&World::duel(seed, &cfg)))
                .collect();
            gaps.sort_by(f32::total_cmp);
            assert!(gaps[90] < 9.0, "{map:?} à {players} : {gaps:?}");
        }
    }
}

#[test]
fn remaining_balloons_drift_a_little_between_turns() {
    for map in MapKind::PLAYABLE {
        let cfg = cfg_for(map, 2);
        for seed in 0..40 {
            let mut w = World::duel(seed, &cfg);
            let popped = w.balloons.remove(0);
            let before = w.balloons.clone();
            w.new_turn(1, &cfg);
            // Le ballon restant garde sa place dans la liste : le client
            // l'anime de l'ancienne à la nouvelle position.
            let moved = (w.balloons[0].pos - before[0].pos).length();
            assert!((0.9..4.1).contains(&moved), "{map:?} {seed} : {moved} m");
            assert_ne!(w.balloons[1].pos, popped.pos);
        }
    }
}
