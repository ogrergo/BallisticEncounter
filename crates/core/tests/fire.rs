//! Le feu : torches, herbe et arbres qui brûlent.

use ballistic_core::{
    Aabb, ArrowKind, ArrowState, Config, Event, MapKind, Obstacle, ObstacleLook, Shot, Terrain,
    Vec2, World, TORCH_FLAME,
};

/// Deux archers à 40 m sur un sol plat ; l'archer 0 est en 20.
fn field() -> (World, Config) {
    let cfg = Config::default();
    let w = World::duel_on(3, Terrain::flat(&cfg, 10.0), 20.0, 60.0, &cfg);
    (w, cfg)
}

/// Un arbre dont le tronc est en `x`.
fn tree(w: &mut World, x: f32) {
    for (half, lo, hi, look) in [
        (0.25, 9.7, 13.0, ObstacleLook::Trunk),
        (1.6, 12.8, 15.3, ObstacleLook::Foliage),
    ] {
        w.obstacles.push(Obstacle {
            aabb: Aabb {
                min: Vec2::new(x - half, lo),
                max: Vec2::new(x + half, hi),
            },
            look,
        });
    }
}

/// Pose une torche sur le trajet de `shot`, à 3 m de l'archer 0.
fn light(w: &mut World, shot: Shot, cfg: &Config) {
    let path = w.predict(0, shot, cfg);
    let p = path
        .iter()
        .find(|p| p.x > w.archers[0].pos.x + 3.0)
        .unwrap();
    w.fire.torches.push(*p - Vec2::new(0.0, TORCH_FLAME));
}

fn lit(events: &[(u32, Event)]) -> bool {
    events.iter().any(|(_, e)| matches!(e, Event::Lit { .. }))
}

const FLAT: Shot = Shot {
    angle: 0.25,
    power: 0.5,
};

#[test]
fn a_torch_lights_the_arrow_and_the_grass_burns_up_to_the_gaps() {
    let (mut w, cfg) = field();
    let dark = w.clone().play_turn(&[Some(FLAT), None], &cfg);
    assert!(!lit(&dark.events));
    light(&mut w, FLAT, &cfg);
    let mut seen = false;
    for seed in 0..20 {
        let mut w = World { seed, ..w.clone() };
        let result = w.play_turn(&[Some(FLAT), None], &cfg);
        assert!(lit(&result.events) && w.arrows[0].lit);
        // Le trajet est le même que sans la torche.
        assert_eq!(result.hp, dark.hp);
        for &(i, since) in &w.fire.grass {
            seen = true;
            // Tout le groupe brûle, et le feu n'a pas sauté de trou.
            for j in [i - 1, i + 1] {
                let burnt = w.fire.grass.iter().find(|g| g.0 == j);
                assert_eq!(w.tuft(j).is_some(), burnt.is_some());
                assert!(burnt.is_none_or(|b| b.1.abs_diff(since) < 120));
            }
        }
    }
    assert!(seen);
}

#[test]
fn a_burning_arrow_hurts_like_a_normal_one() {
    let (w, cfg) = field();
    let shot = (0..400)
        .map(|i| Shot {
            angle: 0.1 + 0.002 * i as f32,
            power: 0.6,
        })
        .find(|&s| w.clone().play_turn(&[Some(s), None], &cfg).hp[1] < cfg.archer_hp)
        .unwrap();
    let mut w = w;
    light(&mut w, shot, &cfg);
    let result = w.play_turn(&[Some(shot), None], &cfg);
    assert!(lit(&result.events));
    assert_eq!(result.hp[1], cfg.archer_hp - 1);
}

#[test]
fn a_burnt_tree_lets_arrows_through() {
    let (mut w, cfg) = field();
    w.seed = 0;
    w.map = MapKind::Cave; // Sans herbe : seul l'arbre brûle.
    tree(&mut w, 40.0);
    // Un tir qui finit dans le feuillage.
    let shot = (0..300)
        .map(|i| Shot {
            angle: 0.1 + 0.002 * i as f32,
            power: 0.7,
        })
        .find(|&s| {
            let mut w = w.clone();
            w.play_turn(&[Some(s), None], &cfg);
            w.arrows[0].pos.y > 13.5 && w.obstacles[1].aabb.distance(w.arrows[0].pos) < 0.05
        })
        .unwrap();
    light(&mut w, shot, &cfg);
    let result = w.play_turn(&[Some(shot), None], &cfg);
    assert!(lit(&result.events));
    assert_eq!(w.obstacles[1].look, ObstacleLook::BurntFoliage);
    assert_eq!(w.obstacles[0].look, ObstacleLook::Trunk);
    // La flèche est tombée avec le feuillage, et le tour l'a attendue.
    assert!(w.arrows[0].state == ArrowState::Stuck && w.arrows[0].pos.y < 13.1);
    w.fire.torches.clear();
    w.play_turn(&[Some(shot), None], &cfg);
    assert!(w.arrows[1].pos.x > 42.0, "{:?}", w.arrows[1]);
}

#[test]
fn an_explosion_sets_fire_and_water_puts_the_arrow_out() {
    let (mut w, cfg) = field();
    w.arrow_kind = Some(ArrowKind::Explosive);
    let burnt = (0..20).any(|seed| {
        let mut w = World { seed, ..w.clone() };
        w.play_turn(&[Some(FLAT), None], &cfg);
        !w.fire.grass.is_empty()
    });
    assert!(burnt);

    let mut wet = 0;
    for seed in 0..200 {
        let mut w = World::duel(seed, &cfg);
        let Some(pond) = w.pond else { continue };
        for i in 0..40 {
            let shot = Shot {
                angle: 1.0,
                power: i as f32 / 40.0,
            };
            let end = *w.predict(0, shot, &cfg).last().unwrap();
            if pond.near(end.x, -1.0) && end.y < pond.level {
                w.fire = Default::default();
                light(&mut w, shot, &cfg);
                let r = w.play_turn(&[Some(shot), None], &cfg);
                assert!(!w.arrows[0].lit && w.fire.grass.is_empty(), "graine {seed}");
                wet += u32::from(lit(&r.events));
                break;
            }
        }
    }
    assert!(wet > 5, "{wet}");
}

#[test]
fn torches_stand_in_front_of_every_archer_or_of_none() {
    let mut with = 0;
    for players in [2, 4] {
        let cfg = Config {
            obstacles: 2,
            ..Config::default().with_players(players)
        };
        for seed in 0..200 {
            let w = World::duel(seed, &cfg);
            let torches = &w.fire.torches;
            assert!(torches.len() <= players);
            with += u32::from(!torches.is_empty());
            for t in torches {
                assert!(!w.pond.is_some_and(|p| p.near(t.x, 0.9)));
                assert!(w.archers.iter().all(|a| (a.pos.x - t.x).abs() > 3.0));
            }
        }
    }
    assert!((200..330).contains(&with), "{with}");
}

#[test]
fn the_house_loses_its_roof_and_keeps_its_walls() {
    let (mut w, cfg) = field();
    w.map = MapKind::Cave; // Sans herbe.
    w.build_house(40.0);
    let shot = |y: f32, w: &World| {
        (0..400)
            .map(|i| Shot {
                angle: 0.05 + 0.002 * i as f32,
                power: 0.7,
            })
            .find(|&s| {
                let end = *w.predict(0, s, &cfg).last().unwrap();
                (end.y - y).abs() < 0.2 && (end.x - 40.0).abs() < 2.0
            })
            .unwrap()
    };
    // Une flèche éteinte se plante dans le toit sans le brûler.
    let high = shot(12.8, &w);
    w.play_turn(&[Some(high), None], &cfg);
    assert!(w.fire.trees.is_empty() && w.arrows[0].pos.y > 12.0);
    // Une flèche en feu dans le mur brûle la maison ; l'autre tombe.
    let low = shot(11.0, &w);
    light(&mut w, low, &cfg);
    let result = w.play_turn(&[Some(low), None], &cfg);
    assert!(lit(&result.events));
    let looks = |look| w.obstacles.iter().filter(|o| o.look == look).count();
    assert_eq!(looks(ObstacleLook::House), 1);
    assert_eq!(looks(ObstacleLook::Thatch), 0);
    assert_eq!(looks(ObstacleLook::BurntThatch), 7);
    assert_eq!(w.fire.trees.len(), 1);
    assert!(w.arrows[0].state == ArrowState::Stuck && w.arrows[0].pos.y < 12.0);
    // La place du toit est libre.
    w.fire.torches.clear();
    w.play_turn(&[Some(high), None], &cfg);
    assert!(w.arrows[2].pos.x > 41.0, "{:?}", w.arrows[2]);
}

#[test]
fn houses_stand_on_flat_ground_away_from_everything() {
    let cfg = Config {
        obstacles: 2,
        ..Config::default()
    };
    let mut houses = 0;
    for seed in 0..300 {
        let w = World::duel(seed, &cfg);
        let Some(k) = (w.obstacles.iter()).position(|o| o.look == ObstacleLook::House) else {
            continue;
        };
        houses += 1;
        let walls = w.obstacles[k].aabb;
        assert!(!w
            .pond
            .is_some_and(|p| p.near(walls.min.x, 0.0) || p.near(walls.max.x, 0.0)));
        for a in &w.archers {
            assert!((a.pos.x - walls.center().x).abs() >= 8.0);
        }
        // Le sol ne monte jamais jusqu'au toit.
        for x in [walls.min.x, walls.max.x] {
            assert!(w.terrain.height_at(x) < walls.max.y - 0.7);
        }
    }
    assert!((100..180).contains(&houses), "{houses}");
}
