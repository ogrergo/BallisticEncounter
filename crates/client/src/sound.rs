//! Les sons du jeu. Ici on décide seulement quoi jouer et quand ; le plugin
//! `web/sound.js` fabrique les sons dans le navigateur (aucun fichier audio)
//! et veille à ce qu'ils ne se marchent pas dessus. Rien en version native.

use crate::effects::Effects;
use crate::fire;
use crate::hills;
use crate::render::breeze;
use ballistic_core::{AnimalKind, Archer, ArrowKind, ArrowState, Event, ObstacleLook, World};

/// Un son bref. Son nom est celui de la table de `web/sound.js`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// L'arc qui se tend, d'autant plus aigu qu'il est tendu.
    Draw,
    Shot,
    Shotgun,
    Ground,
    Wood,
    Stone,
    WallFalls,
    Splash,
    Hurt,
    Explosion,
    /// De plus en plus aigu à chaque rebond.
    Bounce,
    Teleport,
    TakeOff,
    BirdHit,
    RabbitHit,
    Ignite,
    Round,
    Victory,
}

impl Sound {
    fn name(self) -> &'static str {
        match self {
            Sound::Draw => "corde",
            Sound::Shot => "tir",
            Sound::Shotgun => "shotgun",
            Sound::Ground => "sol",
            Sound::Wood => "bois",
            Sound::Stone => "pierre",
            Sound::WallFalls => "muret",
            Sound::Splash => "plouf",
            Sound::Hurt => "touche",
            Sound::Explosion => "boum",
            Sound::Bounce => "boing",
            Sound::Teleport => "teleport",
            Sound::TakeOff => "envol",
            Sound::BirdHit => "couic",
            Sound::RabbitHit => "pouic",
            Sound::Ignite => "allume",
            Sound::Round => "manche",
            Sound::Victory => "victoire",
        }
    }
}

/// Force des sons qui durent, de 0 (silence) à 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ambience {
    pub wind: f32,
    pub leaves: f32,
    pub birds: f32,
    pub rain: f32,
    pub fire: f32,
    pub black_hole: f32,
}

/// Joue un son au milieu ; `tone` ne sert qu'aux sons qui montent.
pub fn play(sound: Sound, tone: f32) {
    imp::play(sound.name(), 0.0, tone);
}

/// Joue un son à l'abscisse `x` de la carte : un peu à gauche ou à droite.
fn play_at(sound: Sound, x: f32, tone: f32, world: &World) {
    let (lo, hi) = (world.terrain.min_x(), world.terrain.max_x());
    let side = (x - lo) / (hi - lo).max(1.0) * 2.0 - 1.0;
    imp::play(sound.name(), side.clamp(-1.0, 1.0) * 0.6, tone);
}

/// Les sons d'ambiance de cette image. À appeler à chaque image, même pour le
/// silence.
pub fn ambience(a: Ambience) {
    imp::ambience(a);
}

pub fn muted() -> bool {
    imp::muted()
}

pub fn set_muted(on: bool) {
    imp::set_muted(on);
}

/// Des flèches partent, à partir de l'indice `first`.
pub fn shot(world: &World, first: usize) {
    if let Some(a) = world.arrows.get(first) {
        let sound = if a.kind == ArrowKind::Shotgun {
            Sound::Shotgun
        } else {
            Sound::Shot
        };
        play_at(sound, a.pos.x, 0.0, world);
    }
}

/// Le son d'un événement de la simulation, s'il en a un.
pub fn event(event: &Event, world: &World) {
    let Some((sound, x, tone)) = heard(event, world) else {
        return;
    };
    play_at(sound, x, tone, world);
}

fn heard(event: &Event, world: &World) -> Option<(Sound, f32, f32)> {
    let (sound, at) = match *event {
        Event::HitGround { at, .. } => (Sound::Ground, at),
        Event::HitTarget { at, .. }
        | Event::HitObstacle { at, .. }
        | Event::HitArrow { at, .. } => (Sound::Wood, at),
        Event::ArrowsCollided { at, .. } | Event::Knock { at, .. } => (Sound::Stone, at),
        Event::Bounce { arrow, at } => {
            let a = &world.arrows[arrow];
            if a.kind == ArrowKind::Bouncy {
                return Some((Sound::Bounce, at.x, a.bounces as f32));
            }
            (Sound::Stone, at)
        }
        Event::HitArcher { at, .. } | Event::Burned { at, .. } | Event::Sucked { at, .. } => {
            (Sound::Hurt, at)
        }
        Event::HitAnimal { animal, at, .. } => match world.animals[animal].kind {
            AnimalKind::Bird => (Sound::BirdHit, at),
            AnimalKind::Rabbit => (Sound::RabbitHit, at),
        },
        Event::Explosion { at, .. } => (Sound::Explosion, at),
        Event::Lit { at, .. } => (Sound::Ignite, at),
        Event::Splash { at, .. } => (Sound::Splash, at),
        Event::WallBroken { at, .. } => (Sound::WallFalls, at),
        Event::Pushed { .. }
        | Event::BalloonPopped { .. }
        | Event::OutOfBounds { .. }
        | Event::Swallowed { .. } => return None,
    };
    Some((sound, at.x, 0.0))
}

/// Un oiseau posé vient-il de s'envoler, entre deux pas ?
pub fn take_offs(before: &[ballistic_core::Animal], world: &World) {
    for (was, now) in before.iter().zip(&world.animals) {
        if now.is_alive() && was.perched_at().is_some() && now.perched_at().is_none() {
            play_at(Sound::TakeOff, now.center(world.tick, 0.0).x, 0.0, world);
        }
    }
}

/// Fin du tour : un archer a-t-il changé de place ?
pub fn teleports(before: &[Archer], world: &World) {
    for (was, now) in before.iter().zip(&world.archers) {
        if (was.pos - now.pos).length() > 0.5 {
            play_at(Sound::Teleport, now.pos.x, 0.0, world);
        }
    }
}

/// L'ambiance d'une partie, `calm` secondes après le dernier tir.
pub fn surroundings(world: &World, effects: &Effects, calm: f32) -> Ambience {
    let burning = |ages: usize| (ages as f32 * 0.15 + 0.4).min(1.0);
    let grass = effects.grass_fires(world);
    let grass = grass.filter(|f| f.1 > 0.0 && f.1 < fire::GRASS_TIME);
    let trees = effects.tree_fires(world);
    let trees = trees.filter(|f| f.1 > 0.0 && f.1 < fire::LEAVES_TIME);
    let fires = grass.count() + 2 * trees.count();
    let mut a = Ambience {
        fire: if fires > 0 { burning(fires) } else { 0.0 },
        ..Ambience::default()
    };
    let pulls = |w: &ballistic_core::Arrow| w.well && w.state != ArrowState::Gone;
    if world.arrows.iter().any(pulls) {
        a.black_hole = 1.0;
    }
    if !hills::is_here(world) {
        return a;
    }
    a.wind = 0.4 + 0.6 * breeze(world).abs();
    let tree = |o: &ballistic_core::Obstacle| o.look == ObstacleLook::Foliage;
    if world.obstacles.iter().any(tree) {
        a.leaves = a.wind;
    }
    if hills::is_rainy(world) {
        a.rain = 1.0;
    } else {
        let bird = |a: &ballistic_core::Animal| a.kind == AnimalKind::Bird && a.is_alive();
        // Ils se taisent un moment après un tir.
        if calm > 3.0 && world.animals.iter().any(bird) {
            a.birds = 1.0;
        }
    }
    a
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::Ambience;

    #[link(wasm_import_module = "env")]
    extern "C" {
        fn sound_play(name: *const u8, len: u32, pan: f32, tone: f32);
        fn sound_ambience(wind: f32, leaves: f32, birds: f32, rain: f32, fire: f32, hole: f32);
        fn sound_muted() -> u32;
        fn sound_set_muted(on: u32);
    }

    pub fn play(name: &str, pan: f32, tone: f32) {
        unsafe { sound_play(name.as_ptr(), name.len() as u32, pan, tone) }
    }

    pub fn ambience(a: Ambience) {
        unsafe { sound_ambience(a.wind, a.leaves, a.birds, a.rain, a.fire, a.black_hole) }
    }

    pub fn muted() -> bool {
        unsafe { sound_muted() != 0 }
    }

    pub fn set_muted(on: bool) {
        unsafe { sound_set_muted(u32::from(on)) }
    }

    /// Version attendue par `web/sound.js` (vérifiée au chargement par gl.js).
    #[no_mangle]
    pub extern "C" fn ballistic_sound_crate_version() -> u32 {
        1
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::Ambience;

    pub fn play(_name: &str, _pan: f32, _tone: f32) {}
    pub fn ambience(_a: Ambience) {}
    pub fn muted() -> bool {
        false
    }
    pub fn set_muted(_on: bool) {}
}
