//! Serveur du duel en ligne.
//!
//! - Chaque salon est une tâche tokio qui possède son `Match` et son chrono.
//! - Les connexions lui transmettent les messages des joueurs par un canal.
//! - Le serveur résout les tours lui-même ; il n'envoie le tir de l'adversaire
//!   qu'une fois le tour joué.

mod room;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use ballistic_proto::{ClientMsg, ServerMsg, GAME_VERSION, VERSION_MISMATCH};
use futures_util::{SinkExt, StreamExt};
use room::{Entry, Lobby, RoomEvent};
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

pub use room::Timing;

/// État partagé du serveur.
#[derive(Clone)]
pub struct AppState {
    lobby: Lobby,
    timing: Arc<Timing>,
}

impl AppState {
    pub fn new(timing: Timing) -> Self {
        Self {
            lobby: Lobby::default(),
            timing: Arc::new(timing),
        }
    }
}

/// Routes : `/` répond « ok » (pour l'hébergeur), `/ws` ouvre la WebSocket.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/", get(|| async { "ok" }))
        .route("/ws", get(ws_handler))
        .with_state(state)
}

/// Paramètres de l'adresse de la WebSocket.
#[derive(Deserialize)]
struct Params {
    /// Version du client (`ballistic_proto::GAME_VERSION`).
    v: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(params): Query<Params>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // Une autre version (vieille page en cache, ou serveur pas encore à
    // jour) jouerait d'autres cartes ou d'autres règles sans le savoir : on
    // le dit et on ferme.
    if params.v.as_deref() != Some(GAME_VERSION) {
        return ws.on_upgrade(refuse_version);
    }
    ws.on_upgrade(move |socket| connection(socket, state))
}

/// Répond l'erreur de version à l'ouverture puis à chaque message, sans
/// fermer : une vieille page affiche l'erreur reçue en réponse à `Create`
/// ou `Join`, mais seulement « connexion perdue » si la socket se ferme.
async fn refuse_version(mut socket: WebSocket) {
    let msg = ServerMsg::Error {
        message: VERSION_MISMATCH.into(),
    }
    .to_json();
    if socket
        .send(Message::Text(msg.clone().into()))
        .await
        .is_err()
    {
        return;
    }
    let deadline = tokio::time::sleep(Duration::from_secs(60));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            frame = socket.next() => match frame {
                Some(Ok(Message::Text(_))) => {
                    if socket.send(Message::Text(msg.clone().into())).await.is_err() {
                        return;
                    }
                }
                Some(Ok(_)) => {}
                _ => return,
            },
            _ = &mut deadline => return,
        }
    }
}

/// Durée de vie d'une connexion : on attend `Create` ou `Join`, puis on relaie
/// les messages vers le salon jusqu'à la déconnexion.
///
/// Une coupure de réseau ne ferme pas toujours la socket (Wi-Fi perdu,
/// téléphone en veille) : le serveur envoie donc un ping régulier, auquel le
/// navigateur répond tout seul, même onglet caché. Sans rien recevoir pendant
/// `Timing::silence`, la connexion est tenue pour perdue.
async fn connection(socket: WebSocket, state: AppState) {
    let (mut sink, mut stream) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMsg>();

    // Écriture : tout ce que le salon envoie part sur la socket, plus les
    // signes de vie.
    let heartbeat = state.timing.heartbeat;
    let mut writer = tokio::spawn(async move {
        let mut beat = tokio::time::interval(heartbeat);
        beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            let sent = tokio::select! {
                msg = out_rx.recv() => match msg {
                    Some(msg) => sink.send(Message::Text(msg.to_json().into())).await,
                    None => break,
                },
                _ = beat.tick() => {
                    let alive = ServerMsg::Alive.to_json();
                    match sink.send(Message::Ping(Default::default())).await {
                        Ok(()) => sink.send(Message::Text(alive.into())).await,
                        err => err,
                    }
                }
            };
            if sent.is_err() {
                return;
            }
        }
        let _ = sink.close().await;
    });

    let mut seat: Option<Entry> = None;
    while let Ok(Some(Ok(frame))) = tokio::time::timeout(state.timing.silence, stream.next()).await
    {
        let text = match frame {
            Message::Text(t) => t,
            Message::Close(_) => break,
            _ => continue,
        };
        let Some(msg) = ClientMsg::from_json(&text) else {
            let _ = out_tx.send(ServerMsg::Error {
                message: "Message illisible".into(),
            });
            continue;
        };
        match (&seat, msg) {
            (None, ClientMsg::Create) => {
                seat = Some(state.lobby.create(out_tx.clone(), state.timing.clone()));
            }
            (
                None,
                ClientMsg::Join {
                    code,
                    token,
                    claim,
                    name,
                },
            ) => {
                let code = code.trim().to_uppercase();
                let unknown = || ServerMsg::Error {
                    message: format!("Aucun salon {code}"),
                };
                let Some(room) = state.lobby.get(&code) else {
                    let _ = out_tx.send(unknown());
                    continue;
                };
                let (reply, answer) = oneshot::channel();
                let _ = room.send(RoomEvent::Join {
                    out: out_tx.clone(),
                    token,
                    claim,
                    name,
                    reply,
                });
                match answer.await {
                    Ok(Ok((slot, conn))) => seat = Some(Entry { room, slot, conn }),
                    Ok(Err(message)) => {
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                    Err(_) => {
                        let _ = out_tx.send(unknown());
                    }
                }
            }
            (Some(_), ClientMsg::Leave) => {
                if let Some(entry) = seat.take() {
                    entry.send(ClientMsg::Leave);
                }
            }
            (
                Some(entry),
                msg @ (ClientMsg::Shot { .. }
                | ClientMsg::BackToRoom
                | ClientMsg::SetMode { .. }
                | ClientMsg::SetMechanic { .. }
                | ClientMsg::SetCharacter { .. }
                | ClientMsg::SetMap { .. }
                | ClientMsg::NewMap
                | ClientMsg::SetName { .. }
                | ClientMsg::Ready { .. }),
            ) => entry.send(msg),
            _ => {
                let _ = out_tx.send(ServerMsg::Error {
                    message: "Message inattendu".into(),
                });
            }
        }
    }

    if let Some(entry) = seat {
        entry.lost();
    }
    drop(out_tx);
    // Laisse le temps d'envoyer les derniers messages.
    if tokio::time::timeout(Duration::from_secs(1), &mut writer)
        .await
        .is_err()
    {
        writer.abort();
    }
}
