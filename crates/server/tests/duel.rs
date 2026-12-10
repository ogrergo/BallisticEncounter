//! Deux faux clients WebSocket jouent contre le serveur.

use ballistic_core::{best_shot, Config, Match, Phase};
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
    connect_async(url).await.unwrap().0
}

async fn send(ws: &mut Ws, msg: ClientMsg) {
    ws.send(Message::text(msg.to_json())).await.unwrap();
}

async fn recv(ws: &mut Ws) -> ServerMsg {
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

/// Crée un salon avec A, le fait rejoindre par B ; renvoie la graine.
async fn pair(url: &str) -> (Ws, Ws, u64) {
    let mut a = connect(url).await;
    send(&mut a, ClientMsg::Create).await;
    let ServerMsg::Created { code } = recv(&mut a).await else {
        panic!("Created attendu")
    };
    assert_eq!(code.len(), 4);
    let mut b = connect(url).await;
    // Le code est insensible à la casse.
    send(
        &mut b,
        ClientMsg::Join {
            code: code.to_lowercase(),
        },
    )
    .await;
    let ServerMsg::Start { seed, you: 0 } = recv(&mut a).await else {
        panic!("Start attendu pour A")
    };
    assert_eq!(recv(&mut b).await, ServerMsg::Start { seed, you: 1 });
    (a, b, seed)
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
async fn third_player_is_refused() {
    let url = server(1000).await;
    let mut a = connect(&url).await;
    send(&mut a, ClientMsg::Create).await;
    let ServerMsg::Created { code } = recv(&mut a).await else {
        panic!()
    };
    let mut b = connect(&url).await;
    send(&mut b, ClientMsg::Join { code: code.clone() }).await;
    let mut c = connect(&url).await;
    send(&mut c, ClientMsg::Join { code }).await;
    assert!(matches!(recv(&mut c).await, ServerMsg::Error { .. }));
}

/// Un match complet : à chaque tour, les deux joueurs tirent et reçoivent le
/// même résultat, identique à celui d'un `Match` local avec la même graine.
#[tokio::test]
async fn full_match_matches_local_simulation() {
    // B ne tire jamais : chaque tour part à la fin du chrono.
    let url = server(300).await;
    let (mut a, mut b, seed) = pair(&url).await;
    let cfg = Config::default();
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
        send(&mut a, ClientMsg::Shot { shot }).await;
        assert_eq!(recv(&mut b).await, ServerMsg::OpponentReady);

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
                // Revanche : les deux demandent, un nouveau match commence.
                send(&mut a, ClientMsg::Rematch).await;
                send(&mut b, ClientMsg::Rematch).await;
                assert!(matches!(
                    recv(&mut a).await,
                    ServerMsg::Start { you: 0, .. }
                ));
                assert!(matches!(
                    recv(&mut b).await,
                    ServerMsg::Start { you: 1, .. }
                ));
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
        },
    )
    .await;
    assert_eq!(recv(&mut b).await, ServerMsg::OpponentReady);
    let ServerMsg::Turn { shots, .. } = recv(&mut b).await else {
        panic!("Turn attendu")
    };
    assert!(shots[0].is_some());
    assert!(shots[1].is_none());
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
}
