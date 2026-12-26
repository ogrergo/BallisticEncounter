//! Deux faux clients WebSocket jouent contre le serveur.

use ballistic_core::{
    best_shot, Character, Config, GameMode, MapKind, Match, Mechanic, Phase, Settings,
};
use ballistic_proto::{Claim, ClientMsg, Link, PlayedTurn, ServerMsg, Shot};
use ballistic_server::{app, AppState, Timing};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Lance un serveur aux durées raccourcies ; renvoie l'URL de la WebSocket.
async fn server(prep_ms: u64) -> String {
    server_with(timing(prep_ms)).await
}

fn timing(prep_ms: u64) -> Timing {
    Timing {
        prep: Duration::from_millis(prep_ms),
        grace: Duration::from_millis(20),
        display_scale: 0.0,
        waiting_timeout: Duration::from_secs(5),
        away_skip: Duration::from_millis(100),
        ..Timing::default()
    }
}

async fn server_with(timing: Timing) -> String {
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
            match ServerMsg::from_json(&t).expect("message valide") {
                ServerMsg::Alive => {}
                msg => return msg,
            }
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
        away: vec![false; ready.len()],
    }
}

/// Place reçue : code du salon, jeton, et si c'est une ancienne place.
async fn seat(ws: &mut Ws) -> (String, String, bool) {
    match recv(ws).await {
        ServerMsg::Seat {
            code,
            token,
            resumed,
        } => (code, token, resumed),
        other => panic!("Seat attendu, pas {other:?}"),
    }
}

/// Rejoindre en tapant le code, sans ancienne place.
fn join_msg(code: &str) -> ClientMsg {
    claim_msg(code, None, Claim::New, "")
}

fn claim_msg(code: &str, token: Option<&str>, claim: Claim, name: &str) -> ClientMsg {
    ClientMsg::Join {
        code: code.into(),
        token: token.map(Into::into),
        claim,
        name: name.into(),
    }
}

/// A crée un salon, B le rejoint : les deux sont dans le salon.
async fn join(url: &str) -> (Ws, Ws) {
    let mut a = connect(url).await;
    send(&mut a, ClientMsg::Create).await;
    let (code, ..) = seat(&mut a).await;
    assert_eq!(code.len(), 4);
    assert_eq!(recv(&mut a).await, room(&[false], 0));
    let mut b = connect(url).await;
    // Le code est insensible à la casse.
    send(&mut b, join_msg(&code.to_lowercase())).await;
    let _ = seat(&mut b).await;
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
    send(&mut c, join_msg("ZZZZ")).await;
    assert!(matches!(recv(&mut c).await, ServerMsg::Error { .. }));
}

#[tokio::test]
async fn fifth_player_is_refused() {
    let url = server(1000).await;
    let mut a = connect(&url).await;
    send(&mut a, ClientMsg::Create).await;
    let (code, ..) = seat(&mut a).await;
    let mut others = Vec::new();
    for k in 1..4 {
        let mut c = connect(&url).await;
        send(&mut c, join_msg(&code)).await;
        let _ = seat(&mut c).await;
        let ServerMsg::Room { players, you, .. } = recv(&mut c).await else {
            panic!("Room attendu")
        };
        assert_eq!((players as usize, you), (k + 1, k));
        others.push(c);
    }
    let mut e = connect(&url).await;
    send(&mut e, join_msg(&code)).await;
    assert!(matches!(recv(&mut e).await, ServerMsg::Error { .. }));
}

/// Trois joueurs : le match part quand les trois sont prêts, chacun reçoit
/// sa place, et un tir est annoncé aux deux autres.
#[tokio::test]
async fn three_players_play_together() {
    let url = server(1000).await;
    let mut a = connect(&url).await;
    send(&mut a, ClientMsg::Create).await;
    let (code, ..) = seat(&mut a).await;
    let _ = recv(&mut a).await;
    let mut ws = vec![a];
    for _ in 1..3 {
        let mut c = connect(&url).await;
        send(&mut c, join_msg(&code)).await;
        let _ = seat(&mut c).await;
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
    let (mut a, mut b, _) = pair(&url).await;
    send(&mut b, ClientMsg::Leave).await;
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
    send(&mut b, ClientMsg::Leave).await;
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

/// Crée un salon et y assied `names.len()` joueurs. Renvoie le code, les
/// connexions et les jetons ; tous les messages d'arrivée sont lus.
async fn fill(url: &str, names: &[&str]) -> (String, Vec<Ws>, Vec<String>) {
    let (mut all, mut tokens, mut code) = (Vec::new(), Vec::new(), String::new());
    for (k, name) in names.iter().enumerate() {
        let mut ws = connect(url).await;
        let hello = if k == 0 {
            ClientMsg::Create
        } else {
            join_msg(&code)
        };
        send(&mut ws, hello).await;
        let (c, token, resumed) = seat(&mut ws).await;
        assert!(!resumed);
        code = c;
        tokens.push(token);
        all.push(ws);
        everyone(&mut all).await;
        let name = name.to_string();
        send(&mut all[k], ClientMsg::SetName { name }).await;
        everyone(&mut all).await;
    }
    (code, all, tokens)
}

/// Un message pour chacun ; renvoie celui du premier.
async fn everyone(all: &mut [Ws]) -> ServerMsg {
    let mut first = None;
    for ws in all.iter_mut() {
        let msg = recv(ws).await;
        first.get_or_insert(msg);
    }
    first.expect("au moins un joueur")
}

/// Tout le monde est prêt : le match part, premier tour ouvert.
async fn launch(all: &mut [Ws]) {
    for k in 0..all.len() {
        send(&mut all[k], ClientMsg::Ready { ready: true }).await;
        everyone(all).await;
    }
    assert!(matches!(everyone(all).await, ServerMsg::Start { .. }));
    assert!(matches!(everyone(all).await, ServerMsg::Prepare { .. }));
}

/// Pseudos et joueurs coupés d'un état du salon.
fn who(msg: ServerMsg) -> (Vec<String>, Vec<bool>) {
    match msg {
        ServerMsg::Room { names, away, .. } => (names, away),
        other => panic!("Room attendu, pas {other:?}"),
    }
}

fn lob() -> ClientMsg {
    ClientMsg::Shot {
        shot: Shot {
            angle: 1.2,
            power: 0.2,
        },
        round: None,
        turn: None,
    }
}

/// Attend le premier message qui convient.
async fn until<T>(ws: &mut Ws, mut pick: impl FnMut(ServerMsg) -> Option<T>) -> T {
    for _ in 0..100 {
        if let Some(found) = pick(recv(ws).await) {
            return found;
        }
    }
    panic!("message attendu jamais reçu");
}

/// Au salon, un joueur coupé garde sa place (marqué absent) et la retrouve
/// avec son pseudo et son personnage : jamais en double.
#[tokio::test]
async fn a_lost_player_gets_the_same_seat_back_in_the_room() {
    let url = server(1000).await;
    let (code, mut all, tokens) = fill(&url, &["Ana", "Zoé"]).await;
    let names = vec!["Ana".to_string(), "Zoé".to_string()];
    let id = "viking".to_string();
    send(&mut all[1], ClientMsg::SetCharacter { id }).await;
    everyone(&mut all).await;
    drop(all.pop());
    assert_eq!(
        who(recv(&mut all[0]).await),
        (names.clone(), vec![false, true])
    );
    // Reconnexion de la page, onglet rouvert, ou code retapé (avec le jeton,
    // ou avec le même pseudo depuis un autre appareil).
    for (token, claim, name) in [
        (Some(&tokens[1]), Claim::Back, ""),
        (Some(&tokens[1]), Claim::Reload, ""),
        (Some(&tokens[1]), Claim::Reopen, ""),
        (Some(&tokens[1]), Claim::New, "Zoé"),
        (None, Claim::New, " Zoé "),
    ] {
        let mut b = connect(&url).await;
        send(
            &mut b,
            claim_msg(&code, token.map(String::as_str), claim, name),
        )
        .await;
        assert!(seat(&mut b).await.2, "{claim:?} : ancienne place attendue");
        let ServerMsg::Room {
            names: seen,
            characters,
            you,
            ..
        } = recv(&mut b).await
        else {
            panic!("Room attendu")
        };
        assert_eq!((&seen, you), (&names, 1));
        assert_eq!(characters[1], "viking");
        assert_eq!(
            who(recv(&mut all[0]).await),
            (names.clone(), vec![false, false])
        );
        drop(b);
        assert_eq!(who(recv(&mut all[0]).await).1, vec![false, true]);
    }
}

/// La page se reconnecte avant que le serveur ait vu la coupure : elle prend
/// la place, et la fin de l'ancienne connexion n'y change rien.
#[tokio::test]
async fn reconnecting_before_the_loss_is_seen_replaces_the_old_connection() {
    let url = server(1000).await;
    let (code, mut all, tokens) = fill(&url, &["Ana", "Zoé"]).await;
    let mut old = all.pop().unwrap();
    // Un autre onglet ne vole pas la place d'un joueur connecté.
    let mut tab = connect(&url).await;
    send(
        &mut tab,
        claim_msg(&code, Some(&tokens[1]), Claim::Reopen, ""),
    )
    .await;
    assert!(matches!(recv(&mut tab).await, ServerMsg::Error { .. }));
    let mut b = connect(&url).await;
    send(&mut b, claim_msg(&code, Some(&tokens[1]), Claim::Back, "")).await;
    assert!(seat(&mut b).await.2);
    assert_eq!(recv(&mut old).await, ServerMsg::Replaced);
    all.push(b);
    assert_eq!(who(everyone(&mut all).await).1, vec![false, false]);
    // L'ancienne parle encore, puis se ferme : sans effet.
    send(&mut old, ClientMsg::Leave).await;
    drop(old);
    send(&mut all[1], ClientMsg::Ready { ready: true }).await;
    let ServerMsg::Room { ready, away, .. } = everyone(&mut all).await else {
        panic!("Room attendu")
    };
    assert_eq!((ready, away), (vec![false, true], vec![false, false]));
}

/// Le scénario de Louis : un joueur est coupé en plein match, l'autre ramène
/// tout le monde au salon, le premier revient. Il n'y est qu'une fois.
#[tokio::test]
async fn back_to_room_while_a_player_is_away_keeps_one_seat() {
    let url = server(5000).await;
    let (code, mut all, tokens) = fill(&url, &["Ana", "Zoé"]).await;
    launch(&mut all).await;
    drop(all.pop());
    assert_eq!(
        recv(&mut all[0]).await,
        ServerMsg::Links {
            links: vec![Link::Online, Link::Away]
        }
    );
    send(&mut all[0], ClientMsg::BackToRoom).await;
    assert_eq!(who(recv(&mut all[0]).await).1, vec![false, true]);
    // Seul connecté, il ne peut pas lancer sans l'autre.
    send(&mut all[0], ClientMsg::Ready { ready: true }).await;
    assert!(matches!(recv(&mut all[0]).await, ServerMsg::Room { .. }));
    let mut b = connect(&url).await;
    send(&mut b, claim_msg(&code, Some(&tokens[1]), Claim::Back, "")).await;
    assert!(seat(&mut b).await.2);
    all.push(b);
    let (names, away) = who(everyone(&mut all).await);
    assert_eq!(names, vec!["Ana", "Zoé"]);
    assert_eq!(away, vec![false, false]);
}

/// Coupé en plein match, un joueur reçoit de quoi le rejouer : les tours
/// joués, le tour ouvert et le même `Start`. Il peut tirer aussitôt.
#[tokio::test]
async fn a_lost_player_rejoins_the_match() {
    let url = server(3000).await;
    let (code, mut all, tokens) = fill(&url, &["Ana", "Zoé"]).await;
    launch(&mut all).await;
    drop(all.pop());
    assert!(matches!(recv(&mut all[0]).await, ServerMsg::Links { .. }));
    // Le premier tour part sans lui, bien avant la fin du chrono.
    let before = std::time::Instant::now();
    send(&mut all[0], lob()).await;
    let ServerMsg::Turn { shots, hp } = recv(&mut all[0]).await else {
        panic!("Turn attendu")
    };
    assert!(before.elapsed() < Duration::from_millis(1500));
    assert!(shots[0].is_some() && shots[1].is_none());
    // La flèche a pu toucher (carte et flèche spéciale au hasard) : le tour
    // suivant est alors le premier de la manche d'après.
    let ServerMsg::Prepare { round, turn, .. } = recv(&mut all[0]).await else {
        panic!("Prepare attendu")
    };
    assert!(matches!((round, turn), (0, 1) | (1, 0)));

    let mut b = connect(&url).await;
    send(
        &mut b,
        claim_msg(&code, Some(&tokens[1]), Claim::Reload, ""),
    )
    .await;
    assert!(seat(&mut b).await.2);
    let ServerMsg::Resume { turns, open } = recv(&mut b).await else {
        panic!("Resume attendu")
    };
    assert_eq!(
        turns,
        vec![PlayedTurn {
            round: 0,
            turn: 0,
            shots,
            hp
        }]
    );
    let open = open.expect("tour ouvert");
    assert_eq!((open.round, open.turn), (round, turn));
    assert!(open.ms > 1000 && open.ms <= 3000);
    assert!(matches!(
        recv(&mut b).await,
        ServerMsg::Start {
            you: 1,
            players: 2,
            ..
        }
    ));
    all.push(b);
    assert_eq!(
        everyone(&mut all).await,
        ServerMsg::Links {
            links: vec![Link::Online; 2]
        }
    );
    send(&mut all[1], lob()).await;
    assert_eq!(
        recv(&mut all[0]).await,
        ServerMsg::OpponentReady { player: 1 }
    );
    send(&mut all[0], lob()).await;
    let fired = until(&mut all[0], |m| match m {
        ServerMsg::Turn { shots, .. } => Some(shots),
        _ => None,
    })
    .await;
    assert!(fired.iter().all(Option::is_some));
}

/// Trois joueurs : un départ n'arrête plus le match des deux autres, et on
/// ne s'invite pas en plein match.
#[tokio::test]
async fn the_match_goes_on_when_one_of_three_leaves() {
    let url = server(3000).await;
    let (code, mut all, _) = fill(&url, &["Ana", "Zoé", "Max"]).await;
    launch(&mut all).await;
    let mut gone = all.remove(1);
    send(&mut gone, ClientMsg::Leave).await;
    let links = vec![Link::Online, Link::Left, Link::Online];
    assert_eq!(everyone(&mut all).await, ServerMsg::Links { links });
    let mut d = connect(&url).await;
    send(&mut d, join_msg(&code)).await;
    assert_eq!(
        recv(&mut d).await,
        ServerMsg::Error {
            message: "Partie en cours dans ce salon".into()
        }
    );
    // Le tour part dès que les deux restants ont tiré.
    send(&mut all[0], lob()).await;
    send(&mut all[1], lob()).await;
    let shots = until(&mut all[0], |m| match m {
        ServerMsg::Turn { shots, .. } => Some(shots),
        _ => None,
    })
    .await;
    let fired: Vec<bool> = shots.iter().map(Option::is_some).collect();
    assert_eq!(fired, vec![true, false, true]);
    // Le deuxième départ, lui, l'arrête : le dernier revient au salon.
    send(&mut all[1], ClientMsg::Leave).await;
    until(&mut all[0], |m| {
        (m == ServerMsg::OpponentLeft).then_some(())
    })
    .await;
    assert_eq!(who(recv(&mut all[0]).await).0, vec!["Ana"]);
}

/// Une place n'est gardée qu'un temps : passé ce délai, le salon l'oublie,
/// et la page qui revient s'assied à une nouvelle place.
#[tokio::test]
async fn an_empty_seat_is_freed_after_a_while() {
    let url = server_with(Timing {
        hold_room: Duration::from_millis(200),
        hold_match: Duration::from_millis(200),
        ..timing(5000)
    })
    .await;
    let (code, mut all, tokens) = fill(&url, &["Ana", "Zoé"]).await;
    drop(all.pop());
    assert_eq!(who(recv(&mut all[0]).await).1, vec![false, true]);
    assert_eq!(who(recv(&mut all[0]).await).0, vec!["Ana"]);
    let mut b = connect(&url).await;
    send(
        &mut b,
        claim_msg(&code, Some(&tokens[1]), Claim::Reload, ""),
    )
    .await;
    assert!(matches!(recv(&mut b).await, ServerMsg::Error { .. }));
    send(&mut b, claim_msg(&code, Some(&tokens[1]), Claim::Back, "")).await;
    assert!(!seat(&mut b).await.2, "nouvelle place attendue");
    all.push(b);
    assert_eq!(who(everyone(&mut all).await).0.len(), 2);
    // En match : l'adversaire absent trop longtemps, retour au salon.
    launch(&mut all).await;
    drop(all.pop());
    until(&mut all[0], |m| {
        (m == ServerMsg::OpponentLeft).then_some(())
    })
    .await;
    assert_eq!(who(recv(&mut all[0]).await).0, vec!["Ana"]);
}

/// Tout le monde est coupé en même temps : le match attend, et le premier
/// revenu a tout son temps.
#[tokio::test]
async fn the_match_waits_when_everyone_is_away() {
    let url = server(400).await;
    let (code, mut all, tokens) = fill(&url, &["Ana", "Zoé"]).await;
    launch(&mut all).await;
    all.clear();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let mut a = connect(&url).await;
    send(&mut a, claim_msg(&code, Some(&tokens[0]), Claim::Back, "")).await;
    assert!(seat(&mut a).await.2);
    let ServerMsg::Resume { turns, open } = recv(&mut a).await else {
        panic!("Resume attendu")
    };
    assert!(turns.is_empty(), "aucun tour ne s'est joué sans personne");
    assert!(open.is_some_and(|o| o.ms > 300));
}

/// Réseau coupé sans que la socket se ferme (Wi-Fi perdu) : le serveur le
/// voit à l'absence de réponse aux pings.
#[tokio::test]
async fn a_silent_connection_is_lost() {
    let url = server_with(Timing {
        heartbeat: Duration::from_millis(50),
        silence: Duration::from_millis(400),
        ..timing(5000)
    })
    .await;
    let (_, mut all, _) = fill(&url, &["Ana", "Zoé"]).await;
    // B garde sa socket ouverte mais ne répond plus ; A lit, donc répond.
    let _silent = all.pop();
    assert_eq!(who(recv(&mut all[0]).await).1, vec![false, true]);
    // A, connecté et muet lui aussi mais vivant, est toujours là.
    let still = tokio::time::timeout(Duration::from_millis(900), recv(&mut all[0])).await;
    assert!(still.is_err(), "reçu {still:?}");
}
