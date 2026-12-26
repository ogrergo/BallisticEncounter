//! Langue du jeu : français ou anglais.
//!
//! Choisie au menu principal (petits drapeaux en bas), mémorisée dans le
//! navigateur. Les textes du client s'écrivent `tr("français", "english")`.
//! Les noms venant de `ballistic-core` ou du serveur (cartes, mécaniques,
//! flèches, erreurs) restent en français là-bas et sont traduits ici par
//! `tr_fr` : un texte absent du dictionnaire reste en français, donc une
//! nouvelle carte ou mécanique s'affiche quand même.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::net::Net;

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Lit la langue mémorisée (ou celle du navigateur la première fois).
pub fn load() {
    ENGLISH.store(Net::load_english(), Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
    Net::save_english(on);
}

/// Le texte dans la langue choisie.
pub fn tr(fr: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        fr
    }
}

/// Traduit un texte français venu du core ou du serveur.
pub fn tr_fr(fr: &str) -> String {
    if !english() {
        return fr.to_string();
    }
    if let Some(&(_, en)) = DICT.iter().find(|(f, _)| *f == fr) {
        return en.to_string();
    }
    if let Some(n) = fr.strip_prefix("Joueur ") {
        if n.chars().all(|c| c.is_ascii_digit()) {
            return format!("Player {n}");
        }
    }
    if let Some(code) = fr.strip_prefix("Aucun salon ") {
        return format!("No room {code}");
    }
    fr.to_string()
}

/// Textes du core et du serveur, avec leur traduction.
const DICT: &[(&str, &str)] = &[
    // Cartes (core/maps.rs).
    ("Collines", "Hills"),
    ("Montagne", "Mountain"),
    ("Cube", "Cube"),
    ("Planètes", "Planets"),
    ("Îles flottantes", "Floating islands"),
    ("Aléatoire", "Random"),
    ("Boucle", "Loop"),
    ("Grotte", "Cave"),
    (
        "Des collines douces, comme à l'origine",
        "Gentle hills, like the original",
    ),
    (
        "Une montagne entre les archers : tire en cloche",
        "A mountain between the archers: lob your shots",
    ),
    (
        "Murs qui rebondissent, cubes et boules à pousser sur l'autre",
        "Bouncy walls, blocks and balls to push onto the other",
    ),
    (
        "Chaque planète attire les flèches : mets-les en orbite",
        "Each planet pulls arrows in: put them into orbit",
    ),
    (
        "Des îlots en l'air : rien dessous, gare au vide",
        "Islands in the sky: nothing below, mind the void",
    ),
    (
        "Pas de bord : sors à gauche, reviens par la droite",
        "No edges: leave on the left, come back on the right",
    ),
    (
        "Des stalactites à faire tomber, des champignons qui renvoient les flèches",
        "Stalactites to bring down, mushrooms that send arrows back",
    ),
    (
        "Une autre carte au hasard à chaque manche",
        "A different random map every round",
    ),
    // Modes de jeu (core/modes.rs).
    ("Deathmatch", "Deathmatch"),
    ("Ballons", "Balloons"),
    ("Perso", "Custom"),
    // Personnages (core/characters.rs).
    ("Archer", "Archer"),
    ("Rôdeur", "Ranger"),
    ("Chevalier", "Knight"),
    ("Viking", "Viking"),
    ("Sorcier", "Wizard"),
    // Mécaniques (core/rules.rs).
    ("Vent", "Wind"),
    ("Mort subite", "Sudden death"),
    ("Roche", "Rock"),
    ("Obstacles", "Obstacles"),
    ("Deux flèches", "Two arrows"),
    ("Flèche explosive", "Explosive arrow"),
    ("Flèche téléportation", "Teleport arrow"),
    ("Flèche rebondissante", "Bouncy arrow"),
    ("Ballons bonus", "Bonus balloons"),
    ("Flèche shotgun", "Shotgun arrow"),
    ("Crescendo", "Crescendo"),
    ("Flèche trou noir", "Black hole arrow"),
    (
        "Attire et avale les flèches proches",
        "Pulls in and swallows nearby arrows",
    ),
    (
        "+1 flèche tous les 5 tirs (8 max)",
        "+1 arrow every 5 shots (8 max)",
    ),
    ("Change à chaque tour", "Changes every turn"),
    (
        "Les flèches rebondissent sur la roche",
        "Arrows bounce off rock",
    ),
    ("Rochers, murs et arbres", "Rocks, walls and trees"),
    ("1 PV : première touche gagne", "1 HP: first hit wins"),
    (
        "Une 2e flèche part 0,3 s après",
        "A 2nd arrow flies 0.3 s later",
    ),
    (
        "Feu en zone, puis souffle",
        "Fire burns nearby, then a blast pushes",
    ),
    ("Tu apparais où elle se plante", "You appear where it lands"),
    (
        "Rebondit sur sol et obstacles",
        "Bounces off ground and obstacles",
    ),
    ("Perce-les : flèche spéciale", "Pop them: special arrow"),
    ("5 flèches tirées en cône", "5 arrows fired in a cone"),
    // Flèches (core/world.rs).
    ("Normale", "Normal"),
    ("Explosive", "Explosive"),
    ("Téléportation", "Teleport"),
    ("Rebondissante", "Bouncy"),
    ("Shotgun", "Shotgun"),
    ("Trou noir", "Black hole"),
    // Serveur.
    (
        "Version du jeu differente du serveur : recharge la page (ou reessaie dans 5 min)",
        "Game version differs from the server: reload the page (or retry in 5 min)",
    ),
    ("Message illisible", "Unreadable message"),
    ("Message inattendu", "Unexpected message"),
    ("Salon plein", "Room is full"),
    (
        "Partie en cours dans ce salon",
        "A match is under way in this room",
    ),
    ("Place perdue", "Your spot is gone"),
    ("Personne n'a rejoint le salon", "Nobody joined the room"),
];
