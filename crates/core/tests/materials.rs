//! Matières des obstacles : la flèche tape contre la pierre comme contre
//! une autre flèche (elle repart en tournoyant), et se plante dans le bois.

use ballistic_core::{
    Aabb, ArrowState, Config, Event, Material, Obstacle, ObstacleLook, Shot, Terrain, Vec2, World,
};

fn duel_with(look: ObstacleLook, cfg: &Config) -> World {
    let mut w = World::duel_on(0, Terrain::flat(cfg, 0.0), 10.0, 40.0, cfg);
    w.obstacles.push(Obstacle {
        aabb: Aabb {
            min: Vec2::new(25.0, -0.3),
            max: Vec2::new(26.5, 5.0),
        },
        look,
    });
    w
}

/// Tire avec l'archer 0 et joue la flèche jusqu'au bout. Renvoie le monde,
/// les événements et la flèche juste après son premier choc contre la pierre.
fn shoot(
    look: ObstacleLook,
    angle: f32,
    cfg: &Config,
) -> (World, Vec<Event>, Option<ballistic_core::Arrow>) {
    let mut w = duel_with(look, cfg);
    w.launch(0, Shot { angle, power: 1.0 }, cfg);
    let mut all = Vec::new();
    let mut after = None;
    for _ in 0..60 * 20 {
        let events = w.step(cfg);
        if after.is_none() && events.iter().any(|e| matches!(e, Event::Knock { .. })) {
            after = Some(w.arrows[0]);
        }
        all.extend(events);
        if w.is_idle() {
            break;
        }
    }
    (w, all, after)
}

#[test]
fn materials_of_obstacles() {
    assert_eq!(ObstacleLook::Rock.material(), Material::Stone);
    assert_eq!(ObstacleLook::Wall.material(), Material::Stone);
    assert_eq!(ObstacleLook::Trunk.material(), Material::Wood);
    assert_eq!(ObstacleLook::Foliage.material(), Material::Wood);
    assert_eq!(ObstacleLook::CubeWall.material(), Material::Elastic);
}

#[test]
fn arrow_knocks_off_rock_and_falls_back() {
    let cfg = Config::default();
    let (w, events, after) = shoot(ObstacleLook::Rock, 0.05, &cfg);
    let after = after.unwrap_or_else(|| panic!("pas de choc contre le rocher : {events:?}"));
    assert_eq!(after.state, ArrowState::Falling);
    // Renvoyée vers le tireur, avec de la vitesse : un choc, pas un arrêt net.
    assert!(after.vel.x < -1.0, "{after:?}");
    // Elle finit au sol du côté du tireur, sans toucher l'autre archer.
    let a = w.arrows[0];
    assert_eq!(a.state, ArrowState::Stuck);
    assert!(a.pos.x < 25.0, "{a:?}");
    assert!(a.pos.y < 1.0, "{a:?}");
    assert_eq!(w.archers[1].hp, cfg.archer_hp);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::HitObstacle { .. } if a.pos.y > 1.0)));
}

#[test]
fn glancing_knock_makes_the_arrow_spin() {
    let cfg = Config::default();
    // Tirs presque à plat qui tapent la paroi du rocher en biais.
    let mut spun = false;
    for k in 0..15 {
        let angle = k as f32 * 0.02;
        if let (_, _, Some(after)) = shoot(ObstacleLook::Rock, angle, &cfg) {
            if after.spin.abs() > 2.0 {
                spun = true;
                break;
            }
        }
    }
    assert!(
        spun,
        "un choc en biais contre la pierre doit faire tournoyer"
    );
}

#[test]
fn arrow_plants_in_wood() {
    let cfg = Config::default();
    let (w, events, after) = shoot(ObstacleLook::Trunk, 0.05, &cfg);
    assert!(after.is_none());
    assert!(
        matches!(events.last(), Some(Event::HitObstacle { .. })),
        "{events:?}"
    );
    let a = w.arrows[0];
    assert_eq!(a.state, ArrowState::Stuck);
    assert!((a.pos.x - 25.0).abs() < 0.2, "{a:?}");
}

/// Le fût de la flèche est-il dans la pierre (au-delà de 5 cm du bord) ?
fn shaft_in_stone(a: &ballistic_core::Arrow, stone: &Aabb, cfg: &Config) -> bool {
    let inner = Aabb {
        min: stone.min + Vec2::new(0.05, 0.05),
        max: stone.max - Vec2::new(0.05, 0.05),
    };
    let tail = a.tail(cfg);
    (0..=10).any(|k| inner.contains(tail.lerp(a.pos, k as f32 / 10.0)))
}

/// Tirs en cloche sur le dessus d'un rocher bas : la flèche tape de la
/// pointe, bascule, tape de l'empennage et repart. Tout son fût reste hors
/// de la pierre : avant, seule la pointe touchait, et le reste de la flèche
/// passait à travers le rocher en tournoyant.
#[test]
fn lobbed_arrow_never_goes_through_a_rock() {
    let cfg = Config::default();
    let stone = Aabb {
        min: Vec2::new(25.0, -0.3),
        max: Vec2::new(28.0, 1.5),
    };
    let mut lobs = 0;
    for ai in 0..20 {
        for pi in 0..20 {
            let mut w = World::duel_on(0, Terrain::flat(&cfg, 0.0), 10.0, 40.0, &cfg);
            w.obstacles.push(Obstacle {
                aabb: stone,
                look: ObstacleLook::Rock,
            });
            let shot = Shot {
                angle: 0.9 + ai as f32 * 0.03,
                power: 0.18 + pi as f32 * 0.01,
            };
            w.launch(0, shot, &cfg);
            let mut knocks = 0;
            for _ in 0..60 * 20 {
                let events = w.step(&cfg);
                knocks += events
                    .iter()
                    .filter(|e| matches!(e, Event::Knock { .. }))
                    .count();
                let a = w.arrows[0];
                assert!(
                    a.state == ArrowState::Gone || !shaft_in_stone(&a, &stone, &cfg),
                    "{shot:?} : fût dans la pierre {a:?}"
                );
                if w.is_idle() {
                    break;
                }
            }
            if knocks > 0 {
                lobs += 1;
            }
        }
    }
    assert!(lobs > 20, "trop peu de tirs sur le rocher : {lobs}");
}

/// Une flèche qui tombe à plat sur l'arête d'un rocher tape dessus par le
/// milieu de son fût, au lieu de la traverser.
#[test]
fn flat_falling_arrow_hits_rock_edge_with_its_shaft() {
    let cfg = Config::default();
    let mut w = duel_with(ObstacleLook::Rock, &cfg);
    // Pointe à droite de l'arête (25, 5), empennage à gauche : ni l'une ni
    // l'autre ne touche le dessus du rocher.
    w.arrows.push(ballistic_core::Arrow {
        pos: Vec2::new(25.5, 6.0),
        vel: Vec2::new(0.0, -6.0),
        angle: 0.0,
        state: ArrowState::Falling,
        owner: 0,
        armed: true,
        in_archer: None,
        in_animal: None,
        wet: false,
        sliding: false,
        lit: false,
        kind: ballistic_core::ArrowKind::Normal,
        bounces: 0,
        spin: 0.0,
        age: 0,
        pellet: false,
        well: false,
    });
    let mut knocked = false;
    for _ in 0..60 * 5 {
        let events = w.step(&cfg);
        knocked |= events.iter().any(|e| matches!(e, Event::Knock { .. }));
        if w.is_idle() {
            break;
        }
    }
    assert!(knocked, "la flèche doit taper l'arête");
    let a = w.arrows[0];
    let stone = w.obstacles[0].aabb;
    assert!(!shaft_in_stone(&a, &stone, &cfg), "{a:?}");
}
