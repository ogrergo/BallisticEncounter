//! Les sons du jeu. Ici on décide seulement quoi jouer et quand ; le plugin
//! `web/sound.js` fabrique les sons dans le navigateur (aucun fichier audio)
//! et veille à ce qu'ils ne se marchent pas dessus. Rien en version native.

use crate::cave;
use crate::effects::Effects;
use crate::fire;
use crate::hills;
use crate::render::breeze;
use crate::toybox;
use ballistic_core::{
    AnimalKind, Archer, Arrow, ArrowKind, ArrowState, Event, ObstacleLook, World,
};

/// Un son bref. Son nom est celui de la table de `web/sound.js`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// L'arc qui se tend, d'autant plus aigu qu'il est tendu.
    Draw,
    Shot,
    Shotgun,
    /// Une flèche qui frôle un archer.
    Whistle,
    Ground,
    Wood,
    Stone,
    /// Une boule ou un cube qui cogne.
    Thud,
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
            Sound::Whistle => "siffle",
            Sound::Ground => "sol",
            Sound::Wood => "bois",
            Sound::Stone => "pierre",
            Sound::Thud => "cogne",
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

/// On entend siffler une flèche qui passe à moins de ça d'un archer (m).
const WHISTLE: f32 = 5.0;

/// Force des sons qui durent, de 0 (silence) à 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ambience {
    pub leaves: f32,
    pub birds: f32,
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
            // Les coussins du Cube font « boing » aussi.
            if a.kind == ArrowKind::Bouncy
                || toybox::is_here(world)
                || cave::cap_at(world, at).is_some()
            {
                return Some((Sound::Bounce, at.x, a.bounces as f32));
            }
            (Sound::Stone, at)
        }
        Event::HitArcher { at, .. }
        | Event::Crushed { at, .. }
        | Event::Burned { at, .. }
        | Event::Sucked { at, .. } => (Sound::Hurt, at),
        Event::HitAnimal { animal, at, .. } => match world.animals[animal].kind {
            AnimalKind::Bird | AnimalKind::Bat | AnimalKind::Gull => (Sound::BirdHit, at),
            AnimalKind::Mouse => (Sound::Wood, at),
            AnimalKind::Fish => (Sound::Splash, at),
            AnimalKind::Rabbit | AnimalKind::Marmot | AnimalKind::Sheep => (Sound::RabbitHit, at),
        },
        Event::ToyBump { at, .. } => (Sound::Thud, at),
        Event::Slide { at, .. } => (Sound::Stone, at),
        Event::Explosion { at, .. } => (Sound::Explosion, at),
        Event::Lit { at, .. } => (Sound::Ignite, at),
        Event::Splash { at, .. } => (Sound::Splash, at),
        Event::WallBroken { at, .. } | Event::StalactiteBroken { at, .. } => (Sound::WallFalls, at),
        Event::Pushed { .. }
        | Event::BalloonPopped { .. }
        | Event::OutOfBounds { .. }
        | Event::Swallowed { .. } => return None,
    };
    Some((sound, at.x, 0.0))
}

/// Fait siffler les flèches qui arrivent près d'un archer. `before` : les
/// flèches au pas précédent.
pub fn whistles(before: &[Arrow], world: &World) {
    for (was, now) in before.iter().zip(&world.arrows) {
        if grazes(was, now, world) {
            play_at(Sound::Whistle, now.pos.x, 0.0, world);
        }
    }
}

/// Une flèche arrive-t-elle, pendant ce pas, tout près d'un archer autre que
/// son tireur ?
fn grazes(was: &Arrow, now: &Arrow, world: &World) -> bool {
    let near = |(i, archer): (usize, &Archer)| {
        let far = |a: &Arrow| (a.pos - archer.pos).length();
        i != now.owner && archer.is_alive() && far(was) >= WHISTLE && far(now) < WHISTLE
    };
    now.state == ArrowState::Flying && world.archers.iter().enumerate().any(near)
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
    let pulls = |w: &Arrow| w.well && w.state != ArrowState::Gone;
    if world.arrows.iter().any(pulls) {
        a.black_hole = 1.0;
    }
    if !hills::is_here(world) {
        return a;
    }
    let tree = |o: &ballistic_core::Obstacle| o.look == ObstacleLook::Foliage;
    if world.obstacles.iter().any(tree) {
        a.leaves = 0.4 + 0.6 * breeze(world).abs();
    }
    // Les oiseaux se taisent un moment après un tir, et sous la pluie.
    let bird = |a: &ballistic_core::Animal| a.kind == AnimalKind::Bird && a.is_alive();
    if calm > 3.0 && !hills::is_rainy(world) && world.animals.iter().any(bird) {
        a.birds = 1.0;
    }
    a
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::Ambience;

    #[link(wasm_import_module = "env")]
    extern "C" {
        fn sound_play(name: *const u8, len: u32, pan: f32, tone: f32);
        fn sound_ambience(leaves: f32, birds: f32, fire: f32, hole: f32);
        fn sound_muted() -> u32;
        fn sound_set_muted(on: u32);
    }

    pub fn play(name: &str, pan: f32, tone: f32) {
        unsafe { sound_play(name.as_ptr(), name.len() as u32, pan, tone) }
    }

    pub fn ambience(a: Ambience) {
        unsafe { sound_ambience(a.leaves, a.birds, a.fire, a.black_hole) }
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
        2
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

#[cfg(test)]
mod tests {
    use super::*;
    use ballistic_core::{best_shot, Config, Shot};

    /// Combien de fois siffle la flèche de `shot`, tirée par le joueur 0 ?
    fn whistles_of(shot: Shot, world: &World, cfg: &Config) -> usize {
        let mut w = world.clone();
        w.fire(0, shot, cfg);
        let mut count = 0;
        while !w.is_idle() {
            let before = w.arrows.clone();
            w.step(cfg);
            count += usize::from(grazes(&before[0], &w.arrows[0], &w));
        }
        count
    }

    #[test]
    fn an_arrow_whistles_once_near_the_other_archer_only() {
        let cfg = Config::default();
        for seed in 0..5 {
            let world = World::duel(seed, &cfg);
            let good = best_shot(&world, 0, 1, &cfg);
            assert_eq!(whistles_of(good, &world, &cfg), 1, "graine {seed}");
            let short = Shot {
                power: good.power * 0.4,
                ..good
            };
            assert_eq!(whistles_of(short, &world, &cfg), 0, "graine {seed}");
        }
    }
}
