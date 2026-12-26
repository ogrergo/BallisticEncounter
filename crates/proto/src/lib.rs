//! Protocole du duel en ligne.
//!
//! Une connexion WebSocket par joueur ; chaque message est un objet JSON
//! étiqueté par `type`. Le serveur fait autorité sur le déroulé (salons,
//! chrono, résolution des tours) ; les clients rejouent la physique à partir de
//! la graine et des tirs, la simulation étant déterministe.

use serde::{Deserialize, Serialize};

/// Version du jeu (empreinte des règles et du protocole, voir `build.rs`).
/// Le client la met dans l'adresse de la WebSocket (`?v=...`) ; le serveur
/// refuse une autre version.
pub const GAME_VERSION: &str = env!("BALLISTIC_GAME_VERSION");

/// Message d'erreur envoyé à un client d'une autre version.
pub const VERSION_MISMATCH: &str =
    "Version du jeu differente du serveur : recharge la page (ou reessaie dans 5 min)";

/// Adresse de la WebSocket avec la version du client.
pub fn versioned_url(url: &str) -> String {
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}v={GAME_VERSION}")
}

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

/// Comment on rejoint un salon (voir `ClientMsg::Join`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Claim {
    /// Code tapé par le joueur : son ancienne place si elle est déconnectée,
    /// sinon une nouvelle.
    #[default]
    New,
    /// Reconnexion d'une page encore ouverte : son ancienne place, même si le
    /// serveur n'a pas encore vu la coupure ; si elle est perdue, une nouvelle.
    Back,
    /// Page rechargée : son ancienne place ou rien.
    Reload,
    /// Page rouverte dans un autre onglet : son ancienne place si elle est
    /// déconnectée (l'autre onglet joue peut-être encore), ou rien.
    Reopen,
}

/// Lien d'un joueur du match avec le serveur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Link {
    #[default]
    Online,
    /// Connexion perdue : sa place est gardée, il peut revenir.
    Away,
    /// Parti pour de bon : son archer reste, mais ne tire plus.
    Left,
}

/// Un tour déjà joué, pour rattraper le match après une coupure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayedTurn {
    pub round: u32,
    pub turn: u32,
    /// Comme dans `ServerMsg::Turn`.
    pub shots: Vec<Option<Shot>>,
    pub hp: Vec<u8>,
}

/// Le tour ouvert, vu par un joueur qui revient.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OpenTurn {
    pub round: u32,
    pub turn: u32,
    /// Temps qu'il reste pour tirer (ms).
    pub ms: u32,
}

/// Messages du client vers le serveur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMsg {
    /// Créer un salon : le serveur répond `Seat`, puis `Room`.
    Create,
    /// Rejoindre le salon `code`, ou y reprendre sa place après une coupure.
    /// Le serveur répond `Seat` puis l'état du salon ou du match, ou `Error`.
    Join {
        code: String,
        /// Jeton de la place qu'on avait dans ce salon, si on en avait une.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token: Option<String>,
        #[serde(default)]
        claim: Claim,
        /// Pseudo : sans jeton, on reprend la place déconnectée qui a le même.
        #[serde(default)]
        name: String,
    },
    /// Quitter le salon pour de bon : la place est libérée tout de suite (une
    /// simple coupure la garde un moment).
    Leave,
    /// Dans le salon, avant le match : choisir son pseudo (nettoyé par
    /// `clean_name` ; vide = « Joueur N »). Envoyé juste après `Create` ou `Join`.
    SetName { name: String },
    /// Dans le salon, avant le match : choisir le mode de jeu (identifiant
    /// de `ballistic_core::GameMode`), qui coche ses modificateurs. Remet
    /// « prêt » à zéro.
    SetMode { id: String },
    /// Dans le salon, avant le match : cocher ou décocher un modificateur
    /// ou une option (identifiant de `ballistic_core::Mechanic`, parmi
    /// `Mechanic::MODIFIERS` et `Mechanic::OPTIONS`). Remet « prêt » à zéro.
    SetMechanic { id: String, on: bool },
    /// Dans le salon, avant le match : choisir son personnage (identifiant
    /// de `ballistic_core::Character`). Ne touche pas aux « prêt ».
    SetCharacter { id: String },
    /// Dans le salon, avant le match : choisir la carte (identifiant de
    /// `ballistic_core::MapKind`). Remet « prêt » à zéro.
    SetMap { id: String },
    /// Dans le salon, avant le match : tirer une nouvelle carte (nouvelle
    /// graine, même type). Remet « prêt » à zéro.
    NewMap,
    /// Dans le salon : prêt (ou plus) à lancer le match avec ces réglages.
    Ready { ready: bool },
    /// Tir du joueur pour le tour en cours (remplace le précédent).
    /// `round` et `turn` : le tour visé (ceux du `Prepare`). Un tir pour un
    /// tour déjà joué est ignoré, au lieu de partir au tour suivant sur une
    /// autre carte. Absents (vieux client) : tir pour le tour en cours.
    Shot {
        shot: Shot,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        round: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        turn: Option<u32>,
    },
    /// Pendant le match (menu pause) : ramener tout le monde au salon (le
    /// match s'arrête). Le serveur renvoie `Room`. À la fin d'un match, le
    /// serveur repasse en salon de lui-même.
    BackToRoom,
}

/// Messages du serveur vers le client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerMsg {
    /// Une place dans le salon `code`. Le client garde le jeton pour la
    /// reprendre après une coupure. `resumed` : c'est son ancienne place
    /// (pseudo et personnage compris), sinon une nouvelle.
    Seat {
        code: String,
        token: String,
        #[serde(default)]
        resumed: bool,
    },
    /// Signe de vie régulier : sans lui, le client sait que la connexion est
    /// coupée même si le navigateur ne dit rien (`web/net.js` le garde pour lui).
    Alive,
    /// La place est reprise par une autre page : celle-ci ne doit pas se
    /// reconnecter.
    Replaced,
    /// État du salon avant le match, envoyé à chaque changement (et à la
    /// fin d'un match : tout le monde repasse au salon).
    Room {
        /// Mode de jeu (identifiant de `ballistic_core::GameMode`), d'après
        /// les modificateurs.
        #[serde(default)]
        mode: String,
        /// Modificateurs cochés (identifiants de `ballistic_core::Mechanic`).
        #[serde(default)]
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
        /// Graine de la carte choisie (même carte à chaque manche).
        #[serde(default)]
        map_seed: Option<u64>,
        /// Personnages (identifiants de `ballistic_core::Character`), dans
        /// le même ordre que `ready`.
        #[serde(default)]
        characters: Vec<String>,
        /// Joueurs déconnectés dont la place est gardée, dans le même ordre.
        #[serde(default)]
        away: Vec<bool>,
    },
    /// À un joueur qui revient en plein match, juste avant le `Start` de ce
    /// match : les tours déjà joués et le tour ouvert (`None` : les autres
    /// regardent encore le dernier).
    Resume {
        turns: Vec<PlayedTurn>,
        open: Option<OpenTurn>,
    },
    /// Qui est connecté, dans l'ordre des archers. Envoyé pendant le match à
    /// chaque changement.
    Links { links: Vec<Link> },
    /// Un match commence. `you` : ton archer, de gauche à droite (0 = le plus à gauche).
    /// `mode` : le mode de jeu ; `players` : le nombre d'archers.
    Start {
        seed: u64,
        you: usize,
        #[serde(default)]
        mode: String,
        /// Modificateurs du match (identifiants de `ballistic_core::Mechanic`).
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
        /// Graine de la carte choisie dans le salon (`None` : une nouvelle
        /// carte à chaque manche).
        #[serde(default)]
        map_seed: Option<u64>,
        /// Personnages des archers, de gauche à droite.
        #[serde(default)]
        characters: Vec<String>,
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
    /// Il ne reste qu'un joueur dans le match : le match s'arrête et un
    /// `Room` suit, qui le ramène au salon.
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
    /// Temps de vol simulé (s) après lequel la lecture accélère : une flèche
    /// en orbite ne fait pas attendre une minute.
    pub const FAST_AFTER: f32 = 10.0;
    /// Gain de vitesse de lecture par seconde de vol simulée au-delà de
    /// `FAST_AFTER` : ×1 à 10 s, ×4 à 20 s, ×16 à 60 s (fois `FLIGHT_TIME_SCALE`).
    pub const FAST_RAMP: f32 = 0.3;
    /// Pause de résumé après un tour (s).
    pub const RECAP: f32 = 2.0;
    /// Vue d'ensemble avant la visée, à partir du deuxième tour, quand il y a
    /// des ballons : on voit où ils sont et où ils se déplacent (s).
    pub const BALLOONS: f32 = 1.6;
    /// Bandeau de fin de manche (s).
    pub const BANNER: f32 = 2.2;
    /// Vue d'ensemble au début d'une manche (s).
    pub const INTRO: f32 = 1.5;
    /// Marge pour la latence après la fin du chrono (s).
    pub const GRACE: f32 = 0.5;

    /// Durée d'affichage d'un tour de `ticks` pas de simulation (s), avant le
    /// tour suivant. `round_over` ajoute le bandeau et l'intro de la manche suivante,
    /// `balloons` le passage qui montre les ballons (l'intro les montre déjà).
    pub fn turn_display(ticks: u32, dt: f32, round_over: bool, balloons: bool) -> f32 {
        let flight = flight_display(ticks as f32 * dt);
        let extra = match (round_over, balloons) {
            (true, _) => BANNER + INTRO,
            (false, true) => RECAP + BALLOONS,
            (false, false) => RECAP,
        };
        flight + extra
    }

    /// Durée d'affichage (s) de `sim` secondes de vol simulé : lecture à
    /// vitesse constante jusqu'à `FAST_AFTER`, puis de plus en plus vite.
    pub fn flight_display(sim: f32) -> f32 {
        let slow = sim.min(FAST_AFTER);
        let fast = (sim - FAST_AFTER).max(0.0);
        (slow + (FAST_RAMP * fast).ln_1p() / FAST_RAMP) / FLIGHT_TIME_SCALE
    }

    /// Inverse de `flight_display` : temps de vol simulé (s) à montrer après
    /// `shown` secondes d'affichage.
    pub fn flight_sim_at(shown: f32) -> f32 {
        let t = shown * FLIGHT_TIME_SCALE;
        if t <= FAST_AFTER {
            t
        } else {
            FAST_AFTER + (FAST_RAMP * (t - FAST_AFTER)).exp_m1() / FAST_RAMP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_flights_play_faster() {
        use timing::*;
        // Temps réel (fois l'échelle) jusqu'à 10 s, puis accéléré.
        assert!((flight_display(8.0) - 8.0 / FLIGHT_TIME_SCALE).abs() < 1e-4);
        for sim in [0.0, 5.0, 10.0, 12.0, 30.0, 60.0] {
            assert!(
                (flight_sim_at(flight_display(sim)) - sim).abs() < 1e-2,
                "{sim}"
            );
        }
        // Une minute de vol s'affiche en moins de 15 s.
        assert!(flight_display(60.0) < 15.0);
        assert!(flight_display(20.0) - flight_display(10.0) < 10.0 / FLIGHT_TIME_SCALE / 2.0);
    }

    #[test]
    fn messages_round_trip_as_tagged_json() {
        let msg = ClientMsg::Join {
            code: "BCDF".into(),
            token: Some("12ab".into()),
            claim: Claim::Back,
            name: "Zoé".into(),
        };
        // `web/net.js` écrit ce message lui-même pour se reconnecter.
        assert_eq!(
            msg.to_json(),
            r#"{"type":"Join","code":"BCDF","token":"12ab","claim":"Back","name":"Zoé"}"#
        );
        assert_eq!(ClientMsg::from_json(&msg.to_json()), Some(msg));
        // Et il reconnaît ceux-là.
        assert_eq!(ServerMsg::Alive.to_json(), r#"{"type":"Alive"}"#);
        assert_eq!(ServerMsg::Replaced.to_json(), r#"{"type":"Replaced"}"#);
        assert_eq!(ClientMsg::Leave.to_json(), r#"{"type":"Leave"}"#);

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
        let old = r#"{"type":"Start","seed":1,"you":0,"players":2}"#;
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
        let msg =
            ServerMsg::from_json(r#"{"type":"Room","players":2,"ready":[false,true],"you":1}"#);
        assert!(matches!(msg, Some(ServerMsg::Room { names, .. }) if names.is_empty()));
    }
}
