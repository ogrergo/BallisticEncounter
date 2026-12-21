//! Deux faux clients WebSocket jouent contre le serveur.

use ballistic_core::{
    best_shot, Character, Config, GameMode, MapKind, Match, Mechanic, Phase, Settings,
};
use ballistic_proto::{ClientMsg, ServerMsg, Shot};
use ballistic_server::{app, AppState, Timing};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Lance un serveur aux durées raccourcies ; renvoie l'URL de la WebSocket.
async fn server(prep_ms: u64) -> String {
    let timing = Timing {
        prep: Duration::from_millis(prep_ms),
        grace: Duration::from_millis(20),
        display_scale: 0.0,
        waiting_timeout: Duration::from_secs(5),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app(AppState::new(timing)))
            .await
            .unwrap()
    });
    format!("ws://{addr}/ws")
}

async fn connect(url: &str) -> Ws {
    connect_async(ballistic_proto::versioned_url(url))
        .await
        .unwrap()
        .0
}

/// Un client d'une autre version (ou sans version : vieille page en cache)
/// est refusé avec un message clair.
#[tokio::test]
async fn another_version_is_refused() {
    let url = server(1000).await;
    for bad in [url.clone(), format!("{url}?v=0000")] {
        let mut ws = connect_async(bad).await.unwrap().0;
        assert_eq!(
            recv(&mut ws).await,
            ServerMsg::Error {
                message: ballistic_proto::VERSION_MISMATCH.into()
            }
        );
    }
}

async fn send(ws: &mut Ws, msg: ClientMsg) {
    ws.send(Message::text(msg.to_json())).await.unwrap();
}

/// Message suivant, graine de carte effacée (tirée au hasard par le
/// serveur) : on vérifie seulement qu'elle est là.
async fn recv(ws: &mut Ws) -> ServerMsg {
    let mut msg = recv_raw(ws).await;
    if let ServerMsg::Start {
        map_seed,
        mechanics,
        ..
    } = &msg
    {
        LAST_MAP_SEED.with(|s| s.set(*map_seed));
        LAST_MECHANICS.with(|s| *s.borrow_mut() = mechanics.clone());
    }
    if let ServerMsg::Room { map_seed, .. } | ServerMsg::Start { map_seed, .. } = &mut msg {
        assert!(map_seed.is_some(), "graine de carte attendue");
        *map_seed = None;
    }
    msg
}

thread_local! {
    /// Graine de carte du dernier `Start` reçu par ce test (un fil par test).
    static LAST_MAP_SEED: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    /// Modificateurs du dernier `Start` reçu par ce test.
    static LAST_MECHANICS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Les réglages `settings` avec la carte du dernier match lancé, pour
/// rejouer le match en local.
fn played(settings: Settings) -> Settings {
    Settings {
        map_seed: LAST_MAP_SEED.with(|s| s.get()),
        ..settings
    }
}

/// Réglages du dernier match lancé, sur cette carte.
fn settings_of(map: &str) -> Settings {
    let mechanics = LAST_MECHANICS.with(|s| s.borrow().clone());
    played(Settings::from_ids(map, &mechanics, None))
}

/// Cases cochées sur la carte `map` en mode `mode` : les modificateurs du
/// mode (aucun pour « custom ») et les options par défaut de la carte.
fn mechanics_of(map: &str, mode: &str) -> Vec<String> {
    let mut settings = Settings::default();
    settings.set_map(MapKind::from_id(map).unwrap());
    for m in Mechanic::MODIFIERS {
        settings.set_modifier(m, false);
    }
    if let Some(mode) = GameMode::from_id(mode) {
        settings.set_mode(mode);
    }
    settings.mods.ids()
}

async fn recv_raw(ws: &mut Ws) -> ServerMsg {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("message attendu")
            .expect("connexion ouverte")
            .unwrap();
        if let Message::Text(t) = frame {
            return ServerMsg::from_json(&t).expect("message valide");
        }
    }
}

/// Salon par défaut (collines, deathmatch, personnage proposé à chaque place).
fn room(ready: &[bool], you: usize) -> ServerMsg {
    room_on("hills", "deathmatch", ready, you)
}

fn room_on(map: &str, mode: &str, ready: &[bool], you: usize) -> ServerMsg {
    ServerMsg::Room {
        mode: mode.into(),
        mechanics: mechanics_of(map, mode),
        players: ready.len() as u8,
        ready: ready.to_vec(),
        you,
        map: map.into(),
        names: (1..=ready.len()).map(|i| format!("Joueur {i}")).collect(),
        map_seed: None,
        characters: (0..ready.len())
            .map(|i| Character::for_slot(i).id().to_string())
            .collect(),
    }
}

/// A crée un salon, B le rejoint : les deux sont dans le salon.
async fn join(url: &str) -> (Ws, Ws) {
    let mut a = connect(url).await;
    send(&mut a, ClientMsg::Create).await;
    let ServerMsg::Created { code } = recv(&mut a).await else {
        panic!("Created attendu")
    };
    assert_eq!(code.len(), 4);
    assert_eq!(recv(&mut a).await, room(&[false], 0));
    let mut b = connect(url).await;
    // Le code est insensible à la casse.
    send(
        &mut b,
        ClientMsg::Join {
            code: code.to_lowercase(),
        },
    )
    .await;
    assert_eq!(recv(&mut a).await, room(&[false, false], 0));
    assert_eq!(recv(&mut b).await, room(&[false, false], 1));
    (a, b)
}

/// Les deux joueurs se disent prêts ; renvoie la graine et le mode.
async fn start(a: &mut Ws, b: &mut Ws) -> (u64, String) {
    let (seed, mode, map) = start_on(a, b).await;
    assert_eq!(map, "hills");
    (seed, mode)
}

/// Comme [`start`], et renvoie aussi la carte.
async fn start_on(a: &mut Ws, b: &mut Ws) -> (u64, String, String) {
    send(a, ClientMsg::Ready { ready: true }).await;
    let _ = recv(a).await;
    let _ = recv(b).await;
    send(b, ClientMsg::Ready { ready: true }).await;
    let _ = recv(a).await;
    let _ = recv(b).await;
    let ServerMsg::Start {
        seed,
        you: 0,
        mode,
        mechanics,
        players: 2,
        map,
        names,
        map_seed: None,
        characters,
    } = recv(a).await
    else {
        panic!("Start attendu pour A")
    };
    assert_eq!(
        recv(b).await,
        ServerMsg::Start {
            seed,
            you: 1,
            mode: mode.clone(),
            mechanics,
            players: 2,
            map: map.clone(),
            names,
            map_seed: None,
            characters,
        }
    );
    (seed, mode, map)
}

/// Salon rejoint puis match lancé avec les réglages par défaut ; renvoie la graine.
async fn pair(url: &str) -> (Ws, Ws, u64) {
    let (mut a, mut b) = join(url).await;
    let (seed, mode) = start(&mut a, &mut b).await;
    assert_eq!(mode, "deathmatch");
    (a, b, seed)
}

/// Les pseudos choisis sont nettoyés, vus de tous dans le salon, et partent
/// dans le `Start`.
#[tokio::test]
async fn names_are_shared_in_the_room() {
    let url = server(2000).await;
    let (mut a, mut b) = join(&url).await;
    send(
        &mut a,
        ClientMsg::SetName {
            name: "  Robin   des Bois de Sherwood ".into(),
        },
    )
    .await;
    let names = |room: ServerMsg| match room {
        ServerMsg::Room { names, .. } => names,
        other => panic!("Room attendu, pas {other:?}"),
    };
    let expected = vec!["Robin des Bois".to_string(), "Joueur 2".to_string()];
    assert_eq!(names(recv(&mut a).await), expected);
    assert_eq!(names(recv(&mut b).await), expected);
    // Un pseudo vide redonne le nom par défaut.
    send(&mut b, ClientMsg::SetName { name: " ".into() }).await;
    assert_eq!(names(recv(&mut a).await), expected);
    assert_eq!(names(recv(&mut b).await), expected);
    send(
        &mut b,
        ClientMsg::SetName {
            name: "Zoé".into()
        },
    )
    .await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    send(&mut a, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    send(&mut b, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    let ServerMsg::Start { names, .. } = recv(&mut b).await else {
        panic!("Start attendu")
    };
    assert_eq!(names, vec!["Robin des Bois", "Zoé"]);
}

/// Le mode choisi par l'un est vu par l'autre, remet « prêt » à zéro, et
/// part dans le `Start`.
#[tokio::test]
async fn the_mode_is_shared_in_the_room() {
    let url = server(1000).await;
    let (mut a, mut b) = join(&url).await;
    send(&mut a, ClientMsg::Ready { ready: true }).await;
    assert_eq!(recv(&mut b).await, room(&[true, false], 1));
    let _ = recv(&mut a).await;

    send(
        &mut b,
        ClientMsg::SetMode {
            id: "balloons".into(),
        },
    )
    .await;
    let balloons = |you| room_on("hills", "balloons", &[false, false], you);
    assert_eq!(recv(&mut a).await, balloons(0));
    assert_eq!(recv(&mut b).await, balloons(1));

    // Décocher les ballons : plus aucun modificateur, mode perso.
    send(
        &mut a,
        ClientMsg::SetMechanic {
            id: "balloons".into(),
            on: false,
        },
    )
    .await;
    let expected = |you| room_on("hills", "custom", &[false, false], you);
    assert_eq!(recv(&mut a).await, expected(0));
    assert_eq!(recv(&mut b).await, expected(1));

    // Le vent est une option : le décocher ne change pas le mode.
    send(
        &mut a,
        ClientMsg::SetMechanic {
            id: "wind".into(),
            on: false,
        },
    )
    .await;
    let no_wind = |you| {
        let mut room = room_on("hills", "custom", &[false, false], you);
        if let ServerMsg::Room { mechanics, .. } = &mut room {
            mechanics.retain(|m| m != "wind");
        }
        room
    };
    assert_eq!(recv(&mut a).await, no_wind(0));
    assert_eq!(recv(&mut b).await, no_wind(1));
    let expected = no_wind;

    // « Perso » garde les cases cochées.
    for msg in [ClientMsg::SetMode {
        id: "custom".into(),
    }] {
        send(&mut a, msg).await;
        assert_eq!(recv(&mut a).await, expected(0));
        assert_eq!(recv(&mut b).await, expected(1));
    }

    // Identifiant inconnu : ignoré.
    send(
        &mut a,
        ClientMsg::SetMode {
            id: "inconnu".into(),
        },
    )
    .await;
    assert_eq!(recv(&mut a).await, expected(0));
    assert_eq!(recv(&mut b).await, expected(1));

    let (seed, mode) = start(&mut a, &mut b).await;
    assert_eq!(mode, "custom");

    // Sans modificateur : 3 PV, un tir au but en enlève un.
    let cfg = settings_of("hills").config_for(2);
    assert_eq!(cfg.archer_hp, 3);
    let local = Match::new(seed, &cfg);
    assert!(matches!(recv(&mut a).await, ServerMsg::Prepare { .. }));
    let _ = recv(&mut b).await;
    let shot: Shot = best_shot(&local.world, 0, 1, &cfg).into();
    send(
        &mut a,
        ClientMsg::Shot {
            shot,
            round: None,
            turn: None,
        },
    )
    .await;
    assert_eq!(recv(&mut b).await, ServerMsg::OpponentReady { player: 0 });
    let ServerMsg::Turn { hp, .. } = recv(&mut a).await else {
        panic!("Turn attendu")
    };
    assert_eq!(hp, vec![3, 2]);
}

/// Chacun choisit son personnage : vu de tous, sans annuler les « prêt »,
/// et il part dans le `Start`.
#[tokio::test]
async fn characters_are_shared_in_the_room() {
    let url = server(1000).await;
    let (mut a, mut b) = join(&url).await;
    send(&mut a, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    send(
        &mut b,
        ClientMsg::SetCharacter {
            id: "wizard".into(),
        },
    )
    .await;
    let ServerMsg::Room {
        characters, ready, ..
    } = recv(&mut a).await
    else {
        panic!("Room attendu")
    };
    assert_eq!(characters, vec!["archer", "wizard"]);
    assert_eq!(ready, vec![true, false]);
    let _ = recv(&mut b).await;
    // Inconnu : ignoré.
    send(&mut b, ClientMsg::SetCharacter { id: "?".into() }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    send(&mut b, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    let ServerMsg::Start { characters, .. } = recv(&mut a).await else {
        panic!("Start attendu")
    };
    assert_eq!(characters, vec!["archer", "wizard"]);
}

/// La carte choisie par l'un est vue par tous, remet « prêt » à zéro, et
/// part dans le `Start`.
#[tokio::test]
async fn the_map_is_shared_in_the_room() {
    let url = server(1000).await;
    let (mut a, mut b) = join(&url).await;
    send(&mut a, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;

    send(&mut b, ClientMsg::SetMap { id: "cube".into() }).await;
    let expected = |you| room_on("cube", "deathmatch", &[false, false], you);
    assert_eq!(recv(&mut a).await, expected(0));
    assert_eq!(recv(&mut b).await, expected(1));

    // Carte inconnue : ignorée.
    send(&mut a, ClientMsg::SetMap { id: "lune".into() }).await;
    assert_eq!(recv(&mut a).await, expected(0));
    assert_eq!(recv(&mut b).await, expected(1));

    let (seed, _, map) = start_on(&mut a, &mut b).await;
    assert_eq!(map, "cube");
    let cfg = settings_of(&map).config_for(2);
    assert_eq!(cfg.map, MapKind::Cube);
    let local = Match::new(seed, &cfg);
    assert_eq!(local.world.terrain.points[0].y, cfg.ground_base);
}

#[tokio::test]
async fn unknown_code_is_an_error() {
    let url = server(1000).await;
    let mut c = connect(&url).await;
    send(
        &mut c,
        ClientMsg::Join {
            code: "ZZZZ".into(),
        },
    )
    .await;
    assert!(matches!(recv(&mut c).await, ServerMsg::Error { .. }));
}

#[tokio::test]
async fn fifth_player_is_refused() {
    let url = server(1000).await;
    let mut a = connect(&url).await;
    send(&mut a, ClientMsg::Create).await;
    let ServerMsg::Created { code } = recv(&mut a).await else {
        panic!()
    };
    let mut others = Vec::new();
    for k in 1..4 {
        let mut c = connect(&url).await;
        send(&mut c, ClientMsg::Join { code: code.clone() }).await;
        let ServerMsg::Room { players, you, .. } = recv(&mut c).await else {
            panic!("Room attendu")
        };
        assert_eq!((players as usize, you), (k + 1, k));
        others.push(c);
    }
    let mut e = connect(&url).await;
    send(&mut e, ClientMsg::Join { code }).await;
    assert!(matches!(recv(&mut e).await, ServerMsg::Error { .. }));
}

/// Trois joueurs : le match part quand les trois sont prêts, chacun reçoit
/// sa place, et un tir est annoncé aux deux autres.
#[tokio::test]
async fn three_players_play_together() {
    let url = server(1000).await;
    let mut a = connect(&url).await;
    send(&mut a, ClientMsg::Create).await;
    let ServerMsg::Created { code } = recv(&mut a).await else {
        panic!()
    };
    let _ = recv(&mut a).await;
    let mut ws = vec![a];
    for _ in 1..3 {
        let mut c = connect(&url).await;
        send(&mut c, ClientMsg::Join { code: code.clone() }).await;
        ws.push(c);
        // Chacun reçoit le nouvel état du salon.
        for w in ws.iter_mut() {
            let _ = recv(w).await;
        }
    }
    for k in 0..3 {
        send(&mut ws[k], ClientMsg::Ready { ready: true }).await;
        for w in ws.iter_mut() {
            let ServerMsg::Room { ready, .. } = recv(w).await else {
                panic!("Room attendu")
            };
            assert_eq!(ready.iter().filter(|&&r| r).count(), k + 1);
        }
    }
    let mut seed = 0;
    for (k, w) in ws.iter_mut().enumerate() {
        let ServerMsg::Start {
            seed: s,
            you,
            players,
            ..
        } = recv(w).await
        else {
            panic!("Start attendu")
        };
        assert_eq!((you, players), (k, 3));
        seed = s;
        assert!(matches!(recv(w).await, ServerMsg::Prepare { .. }));
    }
    let cfg = played(Settings::default()).config_for(3);
    let local = Match::new(seed, &cfg);
    assert_eq!(local.players(), 3);
    let shot: Shot = best_shot(&local.world, 1, 2, &cfg).into();
    send(
        &mut ws[1],
        ClientMsg::Shot {
            shot,
            round: None,
            turn: None,
        },
    )
    .await;
    assert_eq!(
        recv(&mut ws[0]).await,
        ServerMsg::OpponentReady { player: 1 }
    );
    assert_eq!(
        recv(&mut ws[2]).await,
        ServerMsg::OpponentReady { player: 1 }
    );
}

/// Un match complet : à chaque tour, les deux joueurs tirent et reçoivent le
/// même résultat, identique à celui d'un `Match` local avec la même graine.
#[tokio::test]
async fn full_match_matches_local_simulation() {
    // B ne tire jamais : chaque tour part à la fin du chrono. Le chrono
    // laisse à A le temps de calculer son tir (`best_shot`, lent en debug
    // sur une machine de CI chargée) avant qu'il expire.
    let url = server(1000).await;
    let (mut a, mut b, seed) = pair(&url).await;
    let cfg = played(Settings::default()).config_for(2);
    let mut local = Match::new(seed, &cfg);
    for _ in 0..50 {
        let prep = recv(&mut a).await;
        assert_eq!(recv(&mut b).await, prep);
        let ServerMsg::Prepare { round, turn, .. } = prep else {
            panic!("Prepare attendu, reçu {prep:?}")
        };
        assert_eq!((round, turn), (local.round, local.turn));

        // A vise au mieux : il gagne vite.
        let shot: Shot = best_shot(&local.world, 0, 1, &cfg).into();
        send(
            &mut a,
            ClientMsg::Shot {
                shot,
                round: None,
                turn: None,
            },
        )
        .await;
        assert_eq!(recv(&mut b).await, ServerMsg::OpponentReady { player: 0 });

        let turn_a = recv(&mut a).await;
        assert_eq!(recv(&mut b).await, turn_a);
        let ServerMsg::Turn { hp, shots } = turn_a else {
            panic!("Turn attendu")
        };
        assert_eq!(shots, vec![Some(shot), None]);
        local.submit(0, shot.into());
        let result = local.resolve_turn(&cfg).unwrap();
        assert_eq!(hp, result.hp);
        match local.phase {
            Phase::Preparing => {}
            Phase::RoundOver { .. } => local.next_round(&cfg),
            Phase::MatchOver { winner } => {
                assert_eq!(winner, 0);
                // Match fini : tout le monde repasse au salon, sans revanche.
                assert_eq!(recv(&mut a).await, room(&[false, false], 0));
                assert_eq!(recv(&mut b).await, room(&[false, false], 1));
                return;
            }
        }
    }
    panic!("le match ne s'est pas terminé");
}

/// Sans tir avant la fin du chrono, le tour part quand même, sans tir.
#[tokio::test]
async fn timer_resolves_turn_without_shots() {
    let url = server(100).await;
    let (mut a, mut b, _) = pair(&url).await;
    assert!(matches!(recv(&mut a).await, ServerMsg::Prepare { .. }));
    assert!(matches!(recv(&mut b).await, ServerMsg::Prepare { .. }));
    send(
        &mut a,
        ClientMsg::Shot {
            shot: Shot {
                angle: 1.0,
                power: 0.3,
            },
            round: None,
            turn: None,
        },
    )
    .await;
    assert_eq!(recv(&mut b).await, ServerMsg::OpponentReady { player: 0 });
    let ServerMsg::Turn { shots, .. } = recv(&mut b).await else {
        panic!("Turn attendu")
    };
    assert!(shots[0].is_some());
    assert!(shots[1].is_none());
}

/// Un client en retard tire pour un tour déjà joué : son tir est ignoré au
/// lieu de partir au tour suivant (sur une autre carte après une manche).
#[tokio::test]
async fn a_shot_for_an_old_turn_is_ignored() {
    let url = server(150).await;
    let (mut a, mut b, _) = pair(&url).await;
    let shot = Shot {
        angle: 1.0,
        power: 0.3,
    };
    // Tour 0 : personne ne tire, le chrono le joue.
    let ServerMsg::Prepare { round, turn, .. } = recv(&mut a).await else {
        panic!("Prepare attendu")
    };
    assert_eq!((round, turn), (0, 0));
    let _ = recv(&mut b).await;
    assert!(matches!(recv(&mut a).await, ServerMsg::Turn { .. }));
    assert!(matches!(recv(&mut b).await, ServerMsg::Turn { .. }));
    assert!(matches!(
        recv(&mut a).await,
        ServerMsg::Prepare { turn: 1, .. }
    ));
    let _ = recv(&mut b).await;
    // Tour 1 ouvert : A tire en croyant viser le tour 0. Ignoré.
    send(
        &mut a,
        ClientMsg::Shot {
            shot,
            round: Some(0),
            turn: Some(0),
        },
    )
    .await;
    // Puis tire pour le bon tour : celui-là compte.
    send(
        &mut a,
        ClientMsg::Shot {
            shot,
            round: Some(0),
            turn: Some(1),
        },
    )
    .await;
    // B n'apprend qu'un seul tir, celui du tour 1.
    assert_eq!(recv(&mut b).await, ServerMsg::OpponentReady { player: 0 });
    let ServerMsg::Turn { shots, .. } = recv(&mut b).await else {
        panic!("Turn attendu")
    };
    assert_eq!(shots, vec![Some(shot), None]);
}

#[tokio::test]
async fn leaving_notifies_the_opponent() {
    let url = server(1000).await;
    let (mut a, b, _) = pair(&url).await;
    drop(b);
    loop {
        match recv(&mut a).await {
            ServerMsg::OpponentLeft => break,
            ServerMsg::Prepare { .. } => continue,
            other => panic!("reçu {other:?}"),
        }
    }
    // Le salon reste ouvert : A y revient, seul.
    assert_eq!(recv(&mut a).await, room(&[false], 0));
}

/// Menu pause : en plein match, un joueur ramène tout le monde au salon ;
/// les réglages sont gardés et un nouveau match peut partir.
#[tokio::test]
async fn back_to_room_during_the_match() {
    let url = server(1000).await;
    let (mut a, mut b, _) = pair(&url).await;
    send(&mut a, ClientMsg::SetMap { id: "cube".into() }).await;
    assert!(matches!(recv(&mut a).await, ServerMsg::Prepare { .. }));
    assert!(matches!(recv(&mut b).await, ServerMsg::Prepare { .. }));
    send(&mut b, ClientMsg::BackToRoom).await;
    assert_eq!(recv(&mut a).await, room(&[false, false], 0));
    assert_eq!(recv(&mut b).await, room(&[false, false], 1));
    // Un tir en retard est ignoré ; les réglages se changent à nouveau.
    send(
        &mut a,
        ClientMsg::Shot {
            shot: Shot {
                angle: 1.0,
                power: 0.5,
            },
            round: None,
            turn: None,
        },
    )
    .await;
    send(&mut a, ClientMsg::SetMap { id: "cube".into() }).await;
    assert_eq!(
        recv(&mut a).await,
        room_on("cube", "deathmatch", &[false, false], 0)
    );
    assert_eq!(
        recv(&mut b).await,
        room_on("cube", "deathmatch", &[false, false], 1)
    );
    let (_, _, map) = start_on(&mut a, &mut b).await;
    assert_eq!(map, "cube");
}

/// Joue un match où A tire au mieux et B jamais, jusqu'à la victoire de A.
async fn play_until_over(a: &mut Ws, b: &mut Ws, seed: u64, cfg: &Config) {
    let mut local = Match::new(seed, cfg);
    for _ in 0..50 {
        assert!(matches!(recv(a).await, ServerMsg::Prepare { .. }));
        assert!(matches!(recv(b).await, ServerMsg::Prepare { .. }));
        let shot: Shot = best_shot(&local.world, 0, 1, cfg).into();
        send(
            a,
            ClientMsg::Shot {
                shot,
                round: None,
                turn: None,
            },
        )
        .await;
        assert_eq!(recv(b).await, ServerMsg::OpponentReady { player: 0 });
        let _ = recv(a).await;
        let _ = recv(b).await;
        local.submit(0, shot.into());
        local.resolve_turn(cfg).unwrap();
        match local.phase {
            Phase::Preparing => {}
            Phase::RoundOver { .. } => local.next_round(cfg),
            Phase::MatchOver { .. } => return,
        }
    }
    panic!("le match ne s'est pas terminé");
}

/// Match fini : tout le monde repasse au salon de lui-même ; on change la
/// carte et le mode, puis un nouveau match part avec ces réglages.
#[tokio::test]
async fn back_to_room_between_matches() {
    // Chrono assez long pour que A calcule son tir (`best_shot`, lent en
    // debug sur une machine de CI chargée) avant qu'il expire.
    let url = server(1000).await;
    let (mut a, mut b, seed) = pair(&url).await;
    play_until_over(
        &mut a,
        &mut b,
        seed,
        &played(Settings::default()).config_for(2),
    )
    .await;
    assert_eq!(recv(&mut a).await, room(&[false, false], 0));
    assert_eq!(recv(&mut b).await, room(&[false, false], 1));
    // Un vieux « retour au salon » après coup ne change rien.
    send(&mut b, ClientMsg::BackToRoom).await;
    send(&mut a, ClientMsg::SetMap { id: "cube".into() }).await;
    assert_eq!(
        recv(&mut a).await,
        room_on("cube", "deathmatch", &[false, false], 0)
    );
    assert_eq!(
        recv(&mut b).await,
        room_on("cube", "deathmatch", &[false, false], 1)
    );
    send(
        &mut b,
        ClientMsg::SetMode {
            id: "balloons".into(),
        },
    )
    .await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    let (_, mode, map) = start_on(&mut a, &mut b).await;
    assert_eq!((mode.as_str(), map.as_str()), ("balloons", "cube"));
}

/// Match fini : si un joueur part, les autres reviennent au salon au lieu
/// de le voir fermer.
#[tokio::test]
async fn leaving_after_the_match_keeps_the_room() {
    // Chrono assez long pour que A calcule son tir (`best_shot`, lent en
    // debug sur une machine de CI chargée) avant qu'il expire.
    let url = server(1000).await;
    let (mut a, mut b, seed) = pair(&url).await;
    play_until_over(
        &mut a,
        &mut b,
        seed,
        &played(Settings::default()).config_for(2),
    )
    .await;
    assert_eq!(recv(&mut a).await, room(&[false, false], 0));
    drop(b);
    assert_eq!(recv(&mut a).await, room(&[false], 0));
}

/// « Nouvelle carte » tire une autre graine, la même pour tous, annule les
/// « prêt », et la graine du salon part dans le `Start`.
#[tokio::test]
async fn a_new_map_seed_is_shared_and_used_by_the_match() {
    let url = server(2000).await;
    let (mut a, mut b) = join(&url).await;
    send(&mut a, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    send(&mut b, ClientMsg::NewMap).await;
    let (
        ServerMsg::Room {
            map_seed: sa,
            ready,
            ..
        },
        ServerMsg::Room { map_seed: sb, .. },
    ) = (recv_raw(&mut a).await, recv_raw(&mut b).await)
    else {
        panic!("Room attendu")
    };
    assert_eq!(sa, sb);
    assert!(sa.is_some_and(|s| s <= u64::from(u32::MAX)));
    assert_eq!(ready, vec![false, false]);
    send(&mut a, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    send(&mut b, ClientMsg::Ready { ready: true }).await;
    let _ = recv(&mut a).await;
    let _ = recv(&mut b).await;
    let ServerMsg::Start { map_seed, .. } = recv_raw(&mut a).await else {
        panic!("Start attendu")
    };
    assert_eq!(map_seed, sa);
}
