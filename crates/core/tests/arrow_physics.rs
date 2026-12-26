//! Chocs physiques entre flèches : rebond, rotation, puis chute.

use ballistic_core::{Arrow, ArrowState, Balloon, Config, Event, Shot, Terrain, Vec2, World};

fn flat_duel(cfg: &Config) -> World {
    World::duel_on(0, Terrain::flat(cfg, 0.0), 20.0, 40.0, cfg)
}

/// Joue les deux tirs pas à pas. Renvoie les flèches juste après le choc
/// (s'il a lieu) et le monde à la fin du tour.
fn play(cfg: &Config, left: f32, right: f32) -> (Option<Vec<Arrow>>, World) {
    let mut w = flat_duel(cfg);
    for (owner, deg) in [(0, left), (1, right)] {
        w.launch(
            owner,
            Shot {
                angle: deg.to_radians(),
                power: 1.0,
            },
            cfg,
        );
    }
    let mut after = None;
    for _ in 0..60 * 20 {
        let events = w.step(cfg);
        if after.is_none()
            && events
                .iter()
                .any(|e| matches!(e, Event::ArrowsCollided { .. }))
        {
            after = Some(w.arrows.clone());
        }
        if w.is_idle() {
            break;
        }
    }
    (after, w)
}

/// Premier couple d'angles (le tir de droite de plus en plus haut) qui
/// se percutent sans être face à face.
fn crossing(cfg: &Config) -> (f32, f32, Vec<Arrow>, World) {
    for left in [2.0, 6.0, 10.0, 14.0] {
        for k in 0..300 {
            let right = 180.0 - k as f32 * 0.1;
            if let (Some(after), w) = play(cfg, left, right) {
                return (left, right, after, w);
            }
        }
    }
    panic!("aucun choc trouvé");
}

#[test]
fn crossing_arrows_bounce_and_spin() {
    let cfg = Config::default();
    let (left, right, after, w) = crossing(&cfg);
    for a in &after {
        assert_eq!(a.state, ArrowState::Falling);
        // Elles gardent de la vitesse au lieu de tomber à la verticale.
        assert!(a.vel.length() > 3.0, "{left} {right} {a:?}");
    }
    assert!(
        after.iter().any(|a| a.spin.abs() > 2.0),
        "un choc en biais doit faire tournoyer : {after:?}"
    );
    assert!(w.arrows.iter().all(|a| a.state == ArrowState::Stuck));
    assert!(w
        .arrows
        .iter()
        .all(|a| a.pos.y >= -0.01 && a.pos.y < 1.5 && a.spin == 0.0));
}

#[test]
fn shock_conserves_momentum() {
    let cfg = Config::default();
    let (left, right, after, _) = crossing(&cfg);
    // Vitesses au pas du choc, sans le choc : même tir, sans chocs physiques
    // ni collision (on tire l'une après l'autre dans deux mondes).
    let alone = |owner: usize, deg: f32| {
        let mut w = flat_duel(&cfg);
        w.launch(
            owner,
            Shot {
                angle: deg.to_radians(),
                power: 1.0,
            },
            &cfg,
        );
        w
    };
    let (mut a, mut b) = (alone(0, left), alone(1, right));
    let tick = {
        let (mut w, mut t) = (flat_duel(&cfg), 0);
        w.launch(
            0,
            Shot {
                angle: left.to_radians(),
                power: 1.0,
            },
            &cfg,
        );
        w.launch(
            1,
            Shot {
                angle: right.to_radians(),
                power: 1.0,
            },
            &cfg,
        );
        loop {
            t += 1;
            if w.step(&cfg)
                .iter()
                .any(|e| matches!(e, Event::ArrowsCollided { .. }))
            {
                break t;
            }
        }
    };
    for _ in 0..tick {
        a.step(&cfg);
        b.step(&cfg);
    }
    let before = a.arrows[0].vel + b.arrows[0].vel;
    let sum = after[0].vel + after[1].vel;
    // Même masse : la somme des vitesses ne change pas (à un pas de gravité près).
    assert!((before - sum).length() < 0.5, "{before:?} -> {sum:?}");
}

#[test]
fn shocks_are_deterministic() {
    let cfg = Config::default();
    let (l, r, _, w1) = crossing(&cfg);
    let (_, w2) = play(&cfg, l, r);
    assert_eq!(w1, w2);
}

/// Flèche qui tournoie après un choc, posée à `pos` avec la vitesse `vel`.
fn tumbling(pos: Vec2, vel: Vec2, angle: f32, spin: f32) -> Arrow {
    Arrow {
        pos,
        vel,
        angle,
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
        spin,
        age: 0,
        pellet: false,
        well: false,
    }
}

/// Après un choc, une flèche reste valide : elle blesse, qu'elle arrive
/// pointe en avant ou de travers.
#[test]
fn deflected_arrow_always_hurts() {
    let cfg = Config::default();
    let hurt = |angle: f32, spin: f32| {
        let mut w = flat_duel(&cfg);
        let at = w.archers[1].pos + Vec2::new(-3.0, 1.0);
        w.arrows
            .push(tumbling(at, Vec2::new(25.0, 3.0), angle, spin));
        w.play_turn(&[None, None], &cfg).hp[1] < 3
    };
    assert!(hurt(0.1, 0.0), "pointe en avant");
    assert!(hurt(1.6, 0.0), "de travers");
    assert!(hurt(2.5, 3.0), "en tournoyant");
}

/// Après un choc, une flèche qui traverse un ballon le perce.
#[test]
fn deflected_arrow_pops_balloons() {
    let cfg = Config::default();
    let mut w = flat_duel(&cfg);
    let at = Vec2::new(30.0, 8.0);
    w.arrows.push(tumbling(at, Vec2::new(10.0, 0.0), 1.6, 5.0));
    w.balloons.push(Balloon {
        pos: at + Vec2::new(1.0, 0.0),
        radius: 0.7,
    });
    let result = w.play_turn(&[None, None], &cfg);
    assert!(w.balloons.is_empty());
    assert!(result
        .events
        .iter()
        .any(|(_, e)| matches!(e, Event::BalloonPopped { .. })));
    assert!(w.archers[0].special.is_some());
}

/// Une flèche qui frôle un ballon le perce ; une flèche qui passe nettement à
/// côté le laisse.
#[test]
fn grazing_arrow_pops_balloons() {
    let cfg = Config::default();
    let popped = |gap: f32| {
        let mut w = flat_duel(&cfg);
        let at = Vec2::new(30.0, 8.0);
        w.arrows.push(tumbling(at, Vec2::new(40.0, 0.0), 0.0, 0.0));
        w.balloons.push(Balloon {
            pos: at + Vec2::new(1.0, 0.7 + gap),
            radius: 0.7,
        });
        w.play_turn(&[None, None], &cfg);
        w.balloons.is_empty()
    };
    assert!(popped(0.1), "frôlé");
    assert!(!popped(0.4), "à côté");
}
