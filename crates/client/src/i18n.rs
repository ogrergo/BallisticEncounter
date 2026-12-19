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
    ("Planetes", "Planets"),
    ("Grosse planete", "Big planet"),
    ("Iles flottantes", "Floating islands"),
    ("Aleatoire", "Random"),
    ("Boucle", "Loop"),
    ("Grotte", "Cave"),
    (
        "Des collines douces, comme a l'origine",
        "Gentle hills, like the original",
    ),
    (
        "Une montagne entre les archers : tire en cloche",
        "A mountain between the archers: lob your shots",
    ),
    (
        "Murs et plafond : les fleches y rebondissent",
        "Walls and ceiling: arrows bounce off them",
    ),
    (
        "Chaque planete attire les fleches, parfois en orbite",
        "Each planet pulls arrows in, sometimes into orbit",
    ),
    (
        "Face a face aux antipodes : fais le tour",
        "Facing off at the antipodes: shoot around",
    ),
    (
        "Des ilots en l'air : rien dessous, gare au vide",
        "Islands in the sky: nothing below, mind the void",
    ),
    (
        "Pas de bord : sors a gauche, reviens par la droite",
        "No edges: leave on the left, come back on the right",
    ),
    (
        "Un plafond a stalactites : les fleches s'y plantent",
        "A ceiling of stalactites: arrows stick into it",
    ),
    (
        "Une autre carte au hasard a chaque manche",
        "A different random map every round",
    ),
    // Modes de jeu (core/modes.rs).
    ("Deathmatch", "Deathmatch"),
    ("Ballons", "Balloons"),
    ("Classique", "Classic"),
    (
        "1 PV chacun, une fleche speciale au hasard par manche",
        "1 HP each, a random special arrow every round",
    ),
    (
        "3 PV, perce les ballons pour gagner des fleches",
        "3 HP, pop balloons to win special arrows",
    ),
    ("3 PV, fleches normales", "3 HP, normal arrows"),
    // Personnages (core/characters.rs).
    ("Archer", "Archer"),
    ("Rodeur", "Ranger"),
    ("Chevalier", "Knight"),
    ("Viking", "Viking"),
    ("Sorcier", "Wizard"),
    // Mécaniques (core/rules.rs).
    ("Vent", "Wind"),
    ("Mort subite", "Sudden death"),
    ("Roche", "Rock"),
    ("Obstacles", "Obstacles"),
    ("Deux fleches", "Two arrows"),
    ("Fleche explosive", "Explosive arrow"),
    ("Fleche teleportation", "Teleport arrow"),
    ("Fleche rebondissante", "Bouncy arrow"),
    ("Ballons bonus", "Bonus balloons"),
    ("Fleche shotgun", "Shotgun arrow"),
    ("Fleche boomerang", "Boomerang arrow"),
    ("Frottement de l'air", "Air drag"),
    ("Change a chaque tour", "Changes every turn"),
    (
        "Les fleches rebondissent sur la roche",
        "Arrows bounce off rock",
    ),
    ("Rochers, murs et arbres", "Rocks, walls and trees"),
    ("1 PV : premiere touche gagne", "1 HP: first hit wins"),
    (
        "Une 2e fleche part 0,3 s apres",
        "A 2nd arrow flies 0.3 s later",
    ),
    (
        "Feu en zone, puis souffle",
        "Fire burns nearby, then a blast pushes",
    ),
    ("Tu apparais ou elle se plante", "You appear where it lands"),
    (
        "Rebondit sur sol et obstacles",
        "Bounces off ground and obstacles",
    ),
    ("Perce-les : fleche speciale", "Pop them: special arrow"),
    ("5 fleches tirees en cone", "5 arrows fired in a cone"),
    (
        "Va, freine et revient vers toi",
        "Flies out, slows down and comes back",
    ),
    ("Les tirs longs ralentissent", "Long shots slow down"),
    // Flèches (core/world.rs).
    ("Normale", "Normal"),
    ("Explosive", "Explosive"),
    ("Teleportation", "Teleport"),
    ("Rebondissante", "Bouncy"),
    ("Shotgun", "Shotgun"),
    ("Boomerang", "Boomerang"),
    // Serveur.
    (
        "Version du jeu differente du serveur : recharge la page (ou reessaie dans 5 min)",
        "Game version differs from the server: reload the page (or retry in 5 min)",
    ),
    ("Message illisible", "Unreadable message"),
    ("Message inattendu", "Unexpected message"),
    ("Salon plein", "Room is full"),
    ("Personne n'a rejoint le salon", "Nobody joined the room"),
];
