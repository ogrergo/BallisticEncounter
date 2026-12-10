//! Lance le serveur sur le port `PORT` (9000 par défaut).

use ballistic_server::{app, AppState, Timing};

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(9000);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("port libre");
    eprintln!("Ballistic Encounter : serveur sur le port {port} (WebSocket sur /ws)");
    axum::serve(listener, app(AppState::new(Timing::default())))
        .await
        .expect("serveur");
}
