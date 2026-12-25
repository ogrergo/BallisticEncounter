//! La mare et le muret qui casse.

use ballistic_core::{
    Aabb, ArrowKind, ArrowState, Config, Event, MapKind, Obstacle, ObstacleLook, Shot, Terrain,
    Vec2, World, WALL_BREAK_SPEED,
};

/// Deux archers à 40 m, avec un muret de 4,5 m à `x` = 30 (l'archer 0 est en 20).
fn walled() -> (World, Config) {
    let cfg = Config::default();
    let mut w = World::duel_on(1, Terrain::flat(&cfg, 10.0), 20.0, 60.0, &cfg);
    w.obstacles.push(Obstacle {
        aabb: Aabb {
            min: Vec2::new(29.6, 9.7),
            max: Vec2::new(30.4, 14.65),
        },
        look: ObstacleLook::Wall,
    });
    (w, cfg)
}

fn broken(events: &[(u32, Event)]) -> usize {
    let hit = |e: &&(u32, Event)| matches!(e.1, Event::WallBroken { .. });
    events.iter().filter(hit).count()
}

#[test]
fn a_strong_arrow_breaks_the_wall_and_a_weak_one_does_not() {
    let (world, cfg) = walled();
    let full = world.obstacles[0].aabb.max.y;
    let mut w = world.clone();
    let strong = Shot {
        angle: 0.2,
        power: 1.0,
    };
    let result = w.play_turn(&[Some(strong), None], &cfg);
    assert_eq!(broken(&result.events), 1);
    let wall = w.obstacles[0];
    assert_eq!(wall.look, ObstacleLook::BrokenWall);
    assert!(wall.aabb.max.y < full - 1.0 && wall.aabb.max.y > 10.4);
    // La flèche est passée de l'autre côté.
    assert!(w.arrows[0].pos.x > 30.0, "{:?}", w.arrows[0]);
    // Un tir au-dessus de ce qui reste passe.
    let again = w.play_turn(&[Some(strong), None], &cfg);
    assert_eq!(broken(&again.events), 0);
    assert!(w.arrows[1].pos.x > 40.0);

    let mut w = world.clone();
    let weak = Shot {
        angle: 0.3,
        power: 0.25,
    };
    assert!(cfg.arrow_speed(weak.power) < WALL_BREAK_SPEED);
    let result = w.play_turn(&[Some(weak), None], &cfg);
    assert_eq!(broken(&result.events), 0);
    assert_eq!(w.obstacles, world.obstacles);
    assert!(w.arrows[0].pos.x < 30.0);
}

#[test]
fn an_explosion_breaks_the_wall_and_the_turn_ends() {
    let (mut w, cfg) = walled();
    w.arrow_kind = Some(ArrowKind::Explosive);
    let shot = Shot {
        angle: 0.25,
        power: 0.35,
    };
    let result = w.play_turn(&[Some(shot), None], &cfg);
    let blasts = |e: &&(u32, Event)| matches!(e.1, Event::Explosion { .. });
    assert_eq!(result.events.iter().filter(blasts).count(), 1);
    assert!(broken(&result.events) >= 1);
    // Rien ne reste suspendu en l'air là où était le muret.
    assert!(w.is_idle());
    let top = w.obstacles[0].aabb.max.y;
    assert!(w.arrows.iter().all(|a| a.pos.y < top + 0.7));
}

fn with_pond(cfg: &Config) -> impl Iterator<Item = World> + '_ {
    (0..60)
        .map(|seed| World::duel(seed, cfg))
        .filter(|w| w.pond.is_some())
}

#[test]
fn ponds_are_dug_only_on_the_hills_away_from_everything() {
    for map in MapKind::PLAYABLE {
        let cfg = Config {
            map,
            obstacles: 2,
            rock_zones: 3,
            players: 4,
            ..Config::default()
        };
        let found = with_pond(&cfg).count();
        assert_eq!(found > 0, map == MapKind::Hills, "{map:?} : {found}");
        for w in with_pond(&cfg) {
            let p = w.pond.unwrap();
            assert!(p.max_x - p.min_x > 4.0 && p.max_x - p.min_x < 9.5);
            let middle = w.terrain.height_at((p.min_x + p.max_x) / 2.0);
            assert!(p.level - middle > 0.8 && p.level - middle < 2.5);
            assert!(w.archers.iter().all(|a| !p.near(a.pos.x, 4.0)));
            assert!(w
                .obstacles
                .iter()
                // Le feuillage d'un arbre peut passer au-dessus de l'eau.
                .filter(|o| o.look != ObstacleLook::Foliage)
                .all(|o| !p.near(o.aabb.min.x, 0.0) && !p.near(o.aabb.max.x, 0.0)));
            assert!(w
                .animals
                .iter()
                .all(|a| { a.pos.y > p.level + 5.0 || !p.near(a.pos.x, 0.5) }));
        }
    }
    let duels = Config::default();
    let share = with_pond(&duels).count();
    assert!((25..=50).contains(&share), "{share} mares sur 60 manches");
}

/// Un tir de l'archer 0 qui tombe dans la mare.
fn shot_in_pond(w: &World, cfg: &Config) -> Option<Shot> {
    (0..600)
        .map(|i| Shot {
            angle: if w.archers[0].pos.x < w.pond.unwrap().min_x {
                0.6 + (i % 3) as f32 * 0.25
            } else {
                2.5 - (i % 3) as f32 * 0.25
            },
            power: (i / 3) as f32 / 200.0,
        })
        .find(|&shot| {
            let mut w = w.clone();
            let r = w.play_turn(&[Some(shot), None], cfg);
            matches!(r.events[0].1, Event::Splash { .. })
        })
}

#[test]
fn the_pond_swallows_the_power_of_an_arrow() {
    let cfg = Config::default();
    let mut tried = 0;
    for kind in [
        ArrowKind::Normal,
        ArrowKind::Bouncy,
        ArrowKind::Explosive,
        ArrowKind::Teleport,
    ] {
        for mut w in with_pond(&cfg).take(8) {
            w.animals.clear();
            w.arrow_kind = Some(kind);
            let pond = w.pond.unwrap();
            let Some(shot) = shot_in_pond(&w, &cfg) else {
                continue;
            };
            tried += 1;
            let r = w.play_turn(&[Some(shot), None], &cfg);
            assert!(!r
                .events
                .iter()
                .any(|(_, e)| matches!(e, Event::Bounce { .. } | Event::Explosion { .. })));
            let a = w.arrows[0];
            assert_eq!(a.state, ArrowState::Stuck);
            assert!(a.wet && pond.near(a.pos.x, 0.3) && a.pos.y < pond.level + 0.1);
            // Téléporté dans l'eau : il sort sur la rive.
            assert!(!pond.near(w.archers[0].pos.x, 0.0));
            assert_eq!(w.archers[0].pos.y, w.terrain.height_at(w.archers[0].pos.x));
        }
    }
    assert!(tried > 16, "{tried} tirs dans l'eau");
}
