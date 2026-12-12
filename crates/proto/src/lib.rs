//! Protocole du duel en ligne.
//!
//! Une connexion WebSocket par joueur ; chaque message est un objet JSON
//! étiqueté par `type`. Le serveur fait autorité sur le déroulé (salons,
//! chrono, résolution des tours) ; les clients rejouent la physique à partir de
//! la graine et des tirs, la simulation étant déterministe.

use serde::{Deserialize, Serialize};

/// Un tir, tel qu'il circule sur le réseau.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub angle: f32,
    pub power: f32,
}

impl From<ballistic_core::Shot> for Shot {
    fn from(s: ballistic_core::Shot) -> Self {
        Self {
            angle: s.angle,
            power: s.power,
        }
    }
}

impl From<Shot> for ballistic_core::Shot {
    fn from(s: Shot) -> Self {
        Self {
            angle: s.angle,
            power: s.power,
        }
    }
}

/// Messages du client vers le serveur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMsg {
    /// Créer un salon : le serveur répond `Created`.
    Create,
    /// Rejoindre le salon `code`.
    Join { code: String },
    /// Dans le salon, avant le match : choisir son pseudo (nettoyé par
    /// `clean_name` ; vide = « Joueur N »). Envoyé juste après `Create` ou `Join`.
    SetName { name: String },
    /// Dans le salon, avant le match : activer ou couper une mécanique
    /// (identifiant de `ballistic_core::Mechanic`). Remet « prêt » à zéro.
    SetMechanic { id: String, on: bool },
    /// Dans le salon, avant le match : choisir la carte (identifiant de
    /// `ballistic_core::MapKind`). Remet « prêt » à zéro.
    SetMap { id: String },
    /// Dans le salon : prêt (ou plus) à lancer le match avec ces mécaniques.
    Ready { ready: bool },
    /// Tir du joueur pour le tour en cours (remplace le précédent).
    Shot { shot: Shot },
    /// Demander une revanche une fois le match fini.
    Rematch,
    /// Match fini : ramener tout le monde au salon pour changer la carte et
    /// les mécaniques avant le match suivant. Le serveur renvoie `Room`.
    BackToRoom,
}

/// Messages du serveur vers le client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerMsg {
    /// Salon créé : le code à donner à l'adversaire.
    Created { code: String },
    /// État du salon avant le match, envoyé à chaque changement.
    Room {
        /// Mécaniques activées (identifiants).
        mechanics: Vec<String>,
        /// Joueurs présents (1 à 4).
        players: u8,
        /// Qui est prêt, dans l'ordre des joueurs présents.
        ready: Vec<bool>,
        /// Ta place dans `ready`.
        #[serde(default)]
        you: usize,
        /// Carte choisie (identifiant de `ballistic_core::MapKind`).
        #[serde(default = "hills")]
        map: String,
        /// Pseudos, dans le même ordre que `ready`.
        #[serde(default)]
        names: Vec<String>,
    },
    /// Un match commence. `you` : ton archer, de gauche à droite (0 = le plus à gauche).
    /// `mechanics` : les mécaniques activées pour ce match ; `players` : le nombre d'archers.
    Start {
        seed: u64,
        you: usize,
        #[serde(default)]
        mechanics: Vec<String>,
        #[serde(default = "two")]
        players: usize,
        /// Carte du match.
        #[serde(default = "hills")]
        map: String,
        /// Pseudos des archers, de gauche à droite.
        #[serde(default)]
        names: Vec<String>,
    },
    /// Début d'un tour : il reste `ms` millisecondes pour tirer.
    Prepare { round: u32, turn: u32, ms: u32 },
    /// Un adversaire (le joueur `player`) a tiré, sans dire comment.
    OpponentReady {
        #[serde(default)]
        player: usize,
    },
    /// Le tour est joué : les tirs de chacun (`None` = n'a pas tiré) et les PV après le tour.
    Turn {
        shots: Vec<Option<Shot>>,
        hp: Vec<u8>,
    },
    /// Un adversaire s'est déconnecté pendant le match : le salon est fermé.
    OpponentLeft,
    /// Erreur (code inconnu, salon plein…).
    Error { message: String },
}

fn two() -> usize {
    2
}

/// Carte d'un serveur qui ne connaît pas encore les cartes.
fn hills() -> String {
    "hills".into()
}

/// Longueur maximale d'un pseudo (en caractères).
pub const NAME_MAX: usize = 14;

/// Caractère accepté dans un pseudo : lettres (accents compris), chiffres,
/// espace et quelques signes.
pub fn name_char_ok(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '\'')
}

/// Pseudo nettoyé : caractères acceptés seulement, espaces en trop retirés,
/// `NAME_MAX` caractères au plus. Peut être vide.
pub fn clean_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|&c| name_char_ok(c))
        .take(NAME_MAX * 4)
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    words
        .join(" ")
        .chars()
        .take(NAME_MAX)
        .collect::<String>()
        .trim_end()
        .to_string()
}

impl ClientMsg {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("message sérialisable")
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }
}

impl ServerMsg {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("message sérialisable")
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }
}

/// Durées partagées : le serveur attend que les clients aient fini d'afficher
/// un tour avant d'ouvrir le suivant.
pub mod timing {
    /// Vitesse de lecture du vol des flèches côté client (1 = temps réel).
    pub const FLIGHT_TIME_SCALE: f32 = 1.3;
    /// Pause de résumé après un tour (s).
    pub const RECAP: f32 = 2.0;
    /// Bandeau de fin de manche (s).
    pub const BANNER: f32 = 2.2;
    /// Vue d'ensemble au début d'une manche (s).
    pub const INTRO: f32 = 1.5;
    /// Marge pour la latence après la fin du chrono (s).
    pub const GRACE: f32 = 0.5;

    /// Durée d'affichage d'un tour de `ticks` pas de simulation (s), avant le
    /// tour suivant. `round_over` ajoute le bandeau et l'intro de la manche suivante.
    pub fn turn_display(ticks: u32, dt: f32, round_over: bool) -> f32 {
        let flight = ticks as f32 * dt / FLIGHT_TIME_SCALE;
        let extra = if round_over { BANNER + INTRO } else { RECAP };
        flight + extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip_as_tagged_json() {
        let msg = ClientMsg::Join {
            code: "BCDF".into(),
        };
        assert_eq!(msg.to_json(), r#"{"type":"Join","code":"BCDF"}"#);
        assert_eq!(ClientMsg::from_json(&msg.to_json()), Some(msg));

        let turn = ServerMsg::Turn {
            shots: vec![
                Some(Shot {
                    angle: 0.5,
                    power: 1.0,
                }),
                None,
            ],
            hp: vec![3, 2],
        };
        assert_eq!(ServerMsg::from_json(&turn.to_json()), Some(turn));
        assert_eq!(ServerMsg::from_json("pas du json"), None);

        // Un serveur plus ancien n'envoie pas la carte : collines.
        let old = r#"{"type":"Start","seed":1,"you":0,"mechanics":[],"players":2}"#;
        assert!(matches!(
            ServerMsg::from_json(old),
            Some(ServerMsg::Start { map, .. }) if map == "hills"
        ));
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  Zoé   la brave\t "), "Zoé la brave");
        assert_eq!(clean_name("<b>Bob</b>"), "bBobb");
        assert_eq!(clean_name("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmn");
        assert_eq!(clean_name("abcdefghijklm nop"), "abcdefghijklm");
        assert_eq!(clean_name("   "), "");
    }

    #[test]
    fn old_room_messages_still_parse() {
        let msg = ServerMsg::from_json(
            r#"{"type":"Room","mechanics":[],"players":2,"ready":[false,true],"you":1}"#,
        );
        assert!(matches!(msg, Some(ServerMsg::Room { names, .. }) if names.is_empty()));
    }
}
