//! Logique du jeu : règles, physique, terrain.
//!
//! Cette crate ne dépend d'aucun moteur graphique, pour pouvoir être testée
//! seule et réutilisée plus tard par le serveur multijoueur.
//!
//! Unités : mètres et secondes, axe X vers la droite, axe Y vers le haut.
//! Tout est déterministe : même graine et mêmes tirs donnent le même résultat.

mod ai;
mod animals;
mod balloons;
mod bodies;
mod cave;
mod characters;
mod config;
mod fire;
mod game;
mod geom;
mod house;
mod ice;
mod maps;
mod modes;
mod planets;
mod pond;
mod rng;
mod rules;
mod terrain;
mod toys;
mod trees;
mod world;

pub use ai::{best_shot, Ai};
pub use animals::{Animal, AnimalKind, AnimalState, MOUSE_BODY, RABBIT_BODY, SHEEP_BODY};
pub use bodies::{Body, Gravity, Shape};
pub use cave::{Mushroom, Stalactite, StalactiteState, SHAKE};
pub use characters::Character;
pub use config::Config;
pub use config::MAX_PLAYERS;
pub use fire::{hash, Fire, TORCH_FLAME, TUFT_STEP};
pub use game::{Match, Phase};
pub use geom::{Aabb, Obb, Vec2};
pub use maps::{MapKind, CUBE_HEIGHT, CUBE_WALL};
pub use modes::{GameMode, Settings};
pub use planets::{Climate, ATMOSPHERE};
pub use pond::Pond;
pub use rng::Rng;
pub use rules::{Mechanic, Rules};
pub use terrain::Terrain;
pub use toys::{Toy, ToyClock, ToyKind, CRUSH_SPEED};
pub use trees::{Branch, Tier, Tree, TreeKind};
pub use world::{
    crescendo_spread, min_archer_gap, Archer, Arrow, ArrowKind, ArrowState, Balloon, BowPose,
    Event, Material, Obstacle, ObstacleLook, Shot, Side, Target, TurnResult, Volley, World,
    BLACK_HOLE_PULL, BLACK_HOLE_REACH, BLACK_HOLE_SWALLOW, EXPLOSION_RADIUS, FIRE_RADIUS,
    SHOTGUN_PELLETS, WALL_BREAK_SPEED,
};
