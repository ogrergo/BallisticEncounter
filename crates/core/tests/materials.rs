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
