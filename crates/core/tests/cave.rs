//! Carte Grotte : stalactites qui tombent, champignons, chauves-souris.

use ballistic_core::{
    best_shot, AnimalKind, ArrowKind, ArrowState, Config, Event, MapKind, ObstacleLook, Shot,
    StalactiteState, Vec2, World,
};

fn cave() -> Config {
    Config {
        map: MapKind::Cave,
        obstacles: 2,
        ..Config::default()
    }
}

/// Des tirs variés, à droite.
fn shots() -> impl Iterator<Item = Shot> {
    (0..28).flat_map(|a| {
        (0..12).map(move |p| Shot {
            angle: 0.1 + a as f32 * 0.05,
            power: 0.34 + p as f32 * 0.06,
        })
    })
}

/// Une manche et un tir du joueur 0 dont un événement convient.
fn find(cfg: &Config, kind: ArrowKind, wanted: impl Fn(&World, &Event) -> bool) -> (World, Shot) {
    for seed in 0..12 {
        let mut world = World::duel(seed, cfg);
        world.arrow_kind = Some(kind);
        for shot in shots() {
            let events = world.clone().play_turn(&[Some(shot), None], cfg).events;
            if events.iter().any(|(_, e)| wanted(&world, e)) {
                return (world, shot);
            }
        }
    }
    panic!("aucun tir ne convient");
}

#[test]
fn a_hit_stalactite_shakes_then_falls_and_breaks() {
    let cfg = cave();
    let broken = |_: &World, e: &Event| matches!(e, Event::StalactiteBroken { .. });
    let (mut w, shot) = find(&cfg, ArrowKind::Normal, broken);
    let before = w.ceiling.clone().unwrap();
    w.fire(0, shot, &cfg);
    let (mut shook, mut fell, mut broke) = (0, 0, None);
    while !w.is_idle() {
        let events = w.step(&cfg);
        for e in events {
            if let Event::StalactiteBroken { stalactite, at } = e {
                broke = Some((stalactite, at));
            }
        }
        let is = |state: fn(StalactiteState) -> bool| w.stalactites.iter().any(|s| state(s.state));
        shook += u32::from(is(|s| matches!(s, StalactiteState::Shaking(_))));
        fell += u32::from(is(|s| s == StalactiteState::Falling));
    }
    let (k, at) = broke.expect("elle se brise");
    assert!(
        shook >= 40 && fell > 30,
        "tremble {shook} pas, tombe {fell}"
    );
    let s = w.stalactites[k];
    assert_eq!(s.state, StalactiteState::Broken);
    assert!(at.y >= w.terrain.height_at(s.x) - 0.5);
    // Le plafond est remonté à cet endroit, et la flèche est par terre.
    let after = w.ceiling.as_ref().unwrap();
    assert!(after.height_at(s.x) > before.height_at(s.x) + 1.0);
    let a = w.arrows[0];
    assert_eq!(a.state, ArrowState::Stuck);
    assert!(a.pos.y < w.terrain.height_at(a.pos.x) + 5.0, "{:?}", a.pos);
}

#[test]
fn a_falling_stalactite_wounds_the_archer_below_once() {
    let cfg = cave();
    let mut wounded = 0;
    for seed in 0..60 {
        let mut w = World::duel(seed, &cfg);
        let Some(k) = (w.stalactites.iter()).position(|s| (20.0..80.0).contains(&s.x)) else {
            continue;
        };
        let s = w.stalactites[k];
        w.archers[1].pos = Vec2::new(s.x, w.terrain.height_at(s.x));
        if (w.mushrooms.iter()).any(|m| (m.foot.x - s.x).abs() < m.radius + 1.0) {
            continue;
        }
        // Une seule stalactite, pour ne compter que celle-là.
        w.stalactites = vec![s];
        w.stalactites[0].state = StalactiteState::Shaking(3);
        let hp = w.archers[1].hp;
        let result = w.play_turn(&[None, None], &cfg);
        let crushed = |e: &&(u32, Event)| matches!(e.1, Event::Crushed { archer: 1, .. });
        assert_eq!(result.events.iter().filter(crushed).count(), 1);
        assert_eq!(result.hp[1], hp - 1);
        wounded += 1;
    }
    assert!(wounded > 30, "{wounded}");
}

#[test]
fn mushrooms_send_back_every_arrow_but_the_explosive_one() {
    let cfg = cave();
    let on_cap = |w: &World, at: Vec2| {
        (w.obstacles.iter()).any(|o| o.look == ObstacleLook::Cap && o.aabb.distance(at) < 0.01)
    };
    for kind in [
        ArrowKind::Normal,
        ArrowKind::Teleport,
        ArrowKind::Bouncy,
        ArrowKind::BlackHole,
    ] {
        let bounce = |w: &World, e: &Event| matches!(*e, Event::Bounce { at, .. } if on_cap(w, at));
        find(&cfg, kind, bounce);
    }
    let blast = |w: &World, e: &Event| matches!(*e, Event::Explosion { at, .. } if on_cap(w, at));
    let (mut w, shot) = find(&cfg, ArrowKind::Explosive, blast);
    let events = w.play_turn(&[Some(shot), None], &cfg).events;
    assert!(!events
        .iter()
        .any(|(_, e)| matches!(e, Event::Bounce { .. })));
}

#[test]
fn only_mushrooms_grow_in_the_cave() {
    let cfg = cave();
    for seed in 0..60 {
        let w = World::duel(seed, &cfg);
        assert_eq!(w.mushrooms.len(), 2, "manche {seed}");
        assert!(w.trees.is_empty());
        for o in &w.obstacles {
            assert!(matches!(o.look, ObstacleLook::Stem | ObstacleLook::Cap));
        }
        for m in &w.mushrooms {
            for a in &w.archers {
                assert!((a.pos.x - m.foot.x).abs() > m.radius + 2.0);
            }
        }
        let none = Config {
            obstacles: 0,
            ..cave()
        };
        assert!(World::duel(seed, &none).mushrooms.is_empty());
    }
}

#[test]
fn bats_sleep_on_the_ceiling_until_an_arrow_comes() {
    let cfg = cave();
    let mut bats = 0;
    for seed in 0..60 {
        let mut w = World::duel(seed, &cfg);
        let vault = w.vault.clone().unwrap();
        bats += w.animals.len();
        for a in &w.animals {
            assert_eq!(a.kind, AnimalKind::Bat);
            let at = a.perched_at().expect("elle dort");
            assert!(vault.height_at(at.x) - at.y < 1.0);
            assert!(at.y < w.ceiling.as_ref().unwrap().height_at(at.x));
        }
        // Sans rien autour, elles dorment toujours.
        for _ in 0..600 {
            w.step(&cfg);
        }
        assert!(w.animals.iter().all(|a| a.perched_at().is_some()));
    }
    assert!(bats > 60 * 2, "{bats}");
    let (mut w, shot) = find(&cfg, ArrowKind::Normal, |w, e| {
        let Event::HitGround { at, .. } = *e else {
            return false;
        };
        let near = |p: Vec2| (p - at).length() < 5.0;
        w.animals.iter().filter_map(|a| a.perched_at()).any(near)
    });
    w.fire(0, shot, &cfg);
    let mut woken = false;
    while !w.is_idle() {
        w.step(&cfg);
        woken |= w.animals.iter().any(|a| a.perched_at().is_none());
    }
    assert!(woken);
}

#[test]
fn the_ai_still_wins_in_the_cave() {
    let cfg = cave();
    let hits = (0..20)
        .filter(|&seed| {
            let mut w = World::duel(seed, &cfg);
            let shot = best_shot(&w, 1, 0, &cfg);
            w.play_turn(&[None, Some(shot)], &cfg).hp[0] < cfg.archer_hp
        })
        .count();
    assert!(hits >= 18, "{hits} touches sur 20");
}
