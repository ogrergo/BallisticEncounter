//! Les poissons volants de la carte Boucle.

use ballistic_core::{Animal, AnimalKind, AnimalState, Config, Event, MapKind, Shot, World};

fn cfg() -> Config {
    Config {
        map: MapKind::Loop,
        ..Config::default()
    }
}

/// Distance d'un poisson à l'îlot le plus proche.
fn shore(w: &World, a: &Animal) -> f32 {
    let far = |b: &ballistic_core::Body| (b.surface(a.pos).0 - a.pos).length();
    w.bodies.iter().map(far).fold(f32::INFINITY, f32::min)
}

#[test]
fn flying_fish_cross_the_edges_and_go_round_the_islands() {
    let cfg = cfg();
    let mut crossed = 0;
    for seed in 0..40 {
        let mut w = World::duel(seed, &cfg);
        let wrap = w.wrap.unwrap();
        assert_eq!(w.animals.len(), 5, "graine {seed}");
        for _ in 0..3000 {
            let before = w.animals.clone();
            w.step(&cfg);
            for (a, b) in before.iter().zip(&w.animals) {
                assert!(wrap.contains(b.pos));
                let step = b.pos - a.pos;
                crossed += usize::from(step.length() > 10.0);
                assert!(wrap.shortest(step).length() < 0.2);
                assert!(shore(&w, b) > 0.35, "graine {seed}");
                for archer in &w.archers {
                    let chest = archer.pos + archer.up;
                    assert!((b.pos - chest).length() > 1.2, "graine {seed}");
                }
            }
        }
    }
    assert!(crossed > 100, "{crossed} passages");
}

/// Un poisson touché arrête la flèche ; il finit sur un îlot, ou sous la
/// carte, et le tour finit toujours.
#[test]
fn a_flying_fish_stops_the_arrow_and_falls_with_it() {
    let cfg = cfg();
    let (mut landed, mut gone, mut shots, mut hits) = (0, 0, 0, 0);
    for seed in 0..30 {
        let world = World::duel(seed, &cfg);
        for i in 0..150 {
            let shot = Shot {
                angle: (i / 6) as f32 * 0.25,
                power: 0.3 + (i % 6) as f32 * 0.14,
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
            assert_eq!(a.kind, AnimalKind::Fish);
            assert_eq!(a.state, AnimalState::Down);
            if w.wrap.unwrap().contains(a.pos) {
                assert!(shore(&w, &a) < 0.5);
                landed += 1;
            } else {
                gone += 1;
            }
            if let Some(arrow) = w.arrows.iter().find(|b| b.in_animal == Some(k)) {
                assert!((arrow.pos - a.pos).length() < 1.0);
            }
        }
    }
    println!("{hits} touchés sur {shots}, {landed} posés, {gone} perdus");
    assert!(landed > 0 && gone > 0);
    assert!(hits * 100 < shots * 20, "{hits} sur {shots}");
}

/// Un tir qui passe près du banc l'éparpille.
#[test]
fn an_arrow_scatters_the_school() {
    let cfg = cfg();
    let mut fled = 0;
    for seed in 0..30 {
        let mut w = World::duel(seed, &cfg);
        let shot = Shot {
            angle: 0.5,
            power: 0.7,
        };
        w.fire(0, shot, &cfg);
        for _ in 0..200 {
            w.step(&cfg);
            fled += w.animals.iter().filter(|a| a.fear > 0).count();
        }
    }
    assert!(fled > 100, "{fled}");
}
