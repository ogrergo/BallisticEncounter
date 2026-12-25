//! Les arbres : ce qu'on voit est ce que les flèches touchent.

use ballistic_core::{Config, MapKind, ObstacleLook, TreeKind, World};

fn wooded(cfg: &Config) -> Vec<World> {
    (0..80)
        .map(|seed| World::duel(seed, cfg))
        .filter(|w| !w.trees.is_empty())
        .collect()
}

#[test]
fn the_foliage_stops_arrows_where_it_is_drawn() {
    let cfg = Config {
        obstacles: 2,
        ..Config::default()
    };
    let worlds = wooded(&cfg);
    assert!(worlds.len() > 30);
    for w in &worlds {
        for tree in &w.trees {
            let trunk = w.obstacles[tree.trunk];
            assert_eq!(trunk.look, ObstacleLook::Trunk);
            let rows: Vec<_> = w.obstacles[tree.trunk + 1..]
                .iter()
                .take_while(|o| o.look == ObstacleLook::Foliage)
                .map(|o| o.aabb)
                .collect();
            assert!(rows.len() >= 5, "{} rangs", rows.len());
            // Les rangs se suivent, et le tronc monte jusqu'à eux.
            assert!(rows
                .windows(2)
                .all(|p| (p[0].max.y - p[1].min.y).abs() < 1e-3));
            assert!(trunk.aabb.max.y > rows[0].min.y);
            // Large et étalé, avec de la place pour passer dessous.
            let width = rows.iter().map(|r| r.max.x - r.min.x).fold(0.0, f32::max);
            let height = rows[rows.len() - 1].max.y - rows[0].min.y;
            assert!(width > height * 1.2, "{width} m sur {height} m");
            assert!(rows[0].min.y > tree.foot.y + 1.8);
            // Le milieu de chaque boule est dans un rang, et chaque bord de
            // rang tombe sur le bord du feuillage.
            for (c, r) in tree.crown() {
                assert!(rows.iter().any(|b| b.distance(c) == 0.0));
                assert!(rows.iter().all(|b| {
                    let y = b.center().y - c.y;
                    let half = (r * r - y * y).max(0.0).sqrt();
                    y.abs() >= r || (c.x - half > b.min.x - 0.01 && c.x + half < b.max.x + 0.01)
                }));
            }
        }
    }
}

#[test]
fn trees_leave_room_around_the_archers() {
    for map in [MapKind::Hills, MapKind::Cube] {
        let cfg = Config {
            map,
            obstacles: 2,
            ..Config::default()
        };
        for w in wooded(&cfg) {
            for tree in &w.trees {
                let crown = tree.crown();
                let reach = crown.iter().map(|(c, r)| (c.x - tree.foot.x).abs() + r);
                let reach = reach.fold(0.0, f32::max);
                for a in &w.archers {
                    let gap = (a.pos.x - tree.foot.x).abs() - reach;
                    assert!(gap > 3.0, "{map:?} : feuillage à {gap} m d'un archer");
                }
            }
        }
    }
}

#[test]
fn pines_stand_on_the_mountain_away_from_archers_and_ice() {
    let cfg = Config {
        map: MapKind::Mountain,
        ..Config::default()
    };
    let mut planted = 0;
    for seed in 0..80 {
        let w = World::duel(seed, &cfg);
        planted += w.trees.len();
        for tree in &w.trees {
            assert_eq!(tree.kind, TreeKind::Pine);
            let tiers = tree.tiers();
            let half = tiers[0].half;
            let top = tiers[2].base.y + tiers[2].height;
            let rows: Vec<_> = w.obstacles[tree.trunk + 1..]
                .iter()
                .take_while(|o| o.look == ObstacleLook::Foliage)
                .map(|o| o.aabb)
                .collect();
            assert!(rows.len() >= 5, "{} rangs", rows.len());
            // Les rangs vont du bas à la pointe, sans dépasser le dessin.
            assert!((rows[0].min.y - tiers[0].base.y).abs() < 0.01);
            assert!((rows[rows.len() - 1].max.y - top).abs() < 0.01);
            assert!(rows.iter().all(|r| r.max.x - r.min.x <= 2.0 * half));
            for a in &w.archers {
                assert!((a.pos.x - tree.foot.x).abs() - half > 2.0);
            }
            assert!(!w.on_ice(tree.foot.x), "sapin sur la glace");
        }
    }
    assert!(planted > 80 * 2, "{planted} sapins");
}
