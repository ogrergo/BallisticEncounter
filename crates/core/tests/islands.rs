//! Les mouettes de la carte Îles flottantes.

use ballistic_core::{Animal, AnimalKind, AnimalState, Config, Event, MapKind, Shot, World};

fn cfg() -> Config {
    Config {
        map: MapKind::Islands,
        ..Config::default()
    }
}

/// Distance de `p` à l'île la plus proche.
fn shore(w: &World, p: ballistic_core::Vec2) -> f32 {
    let far = |b: &ballistic_core::Body| (b.surface(p).0 - p).length();
    w.bodies.iter().map(far).fold(f32::INFINITY, f32::min)
}

#[test]
fn seagulls_glide_between_the_islands() {
    let cfg = cfg();
    let mut count = 0;
    for seed in 0..60 {
        let w = World::duel(seed, &cfg);
        count += w.animals.len();
        for a in &w.animals {
            assert_eq!(a.kind, AnimalKind::Gull);
            for tick in 0..600 {
                let p = a.center(tick, 0.0);
                assert!((a.center(tick + 1, 0.0) - p).length() < 0.15);
                assert!(shore(&w, p) > 0.9, "graine {seed}");
                for archer in &w.archers {
                    assert!((archer.pos - p).length() > 4.5, "graine {seed}");
                }
            }
        }
    }
    println!("{count} mouettes en 60 manches");
    assert!(count >= 150, "{count}");
}

/// Une mouette touchée arrête la flèche ; elle tombe sur une île ou dans le
/// vide, et le tour finit.
#[test]
fn a_seagull_stops_the_arrow_and_falls_with_it() {
    let cfg = cfg();
    let (mut landed, mut gone, mut hits, mut shots) = (0, 0, 0, 0);
    let fell = |a: &Animal, w: &World| a.pos.y < w.bounds.unwrap().min.y;
    for seed in 0..40 {
        let world = World::duel(seed, &cfg);
        for i in 0..120 {
            let shot = Shot {
                angle: (i / 8) as f32 * 0.09,
                power: 0.3 + (i % 8) as f32 * 0.1,
            };
            let mut w = world.clone();
            let result = w.play_turn(&[Some(shot), None], &cfg);
            shots += 1;
            let hit = result.events.iter().find_map(|(_, e)| match e {
                Event::HitAnimal { animal, .. } => Some(*animal),
                _ => None,
            });
            let Some(k) = hit else { continue };
            hits += 1;
            let a = w.animals[k];
            assert_eq!(a.state, AnimalState::Down);
            assert!(w.arrows.iter().any(|b| b.in_animal == Some(k)));
            if fell(&a, &w) {
                gone += 1;
            } else {
                assert!(shore(&w, a.pos) < 0.5);
                landed += 1;
            }
        }
    }
    println!("{hits} touchées sur {shots}, {landed} posées, {gone} perdues");
    assert!(landed > 0 && gone > 0);
    assert!(hits * 100 < shots * 20, "{hits} sur {shots}");
}
