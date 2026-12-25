//! Les plaques de glace de la carte Montagne, une sur chaque versant.
//!
//! Une flèche qui arrive en biais ne s'y plante pas : elle glisse le long de
//! la pente, puis repart au bout de la plaque. Elle blesse toujours. Une
//! explosive y explose et une rebondissante y rebondit.

use crate::geom::Vec2;
use crate::{Arrow, ArrowKind, ArrowState, Config, Event, Rng, World};

/// Où commence et finit une plaque, à partir du sommet, en largeurs de la
/// montagne (voir `Terrain::add_peak`) : là où la pente est la plus raide.
const START: (f32, f32) = (0.65, 0.95);
const END: (f32, f32) = (1.55, 1.85);
/// Une flèche qui arrive trop droit sur la glace s'y plante : il lui faut au
/// moins cette part de sa vitesse le long de la pente, et cette vitesse (m/s).
const GRAZING: f32 = 0.35;
const MIN_SPEED: f32 = 3.0;
/// Vitesse perdue en glissant (par seconde).
const DRAG: f32 = 0.25;
/// Elle glisse à cette hauteur au-dessus du sol (m).
const ABOVE: f32 = 0.03;
/// Au bout de la plaque, elle décolle de la pente : vitesse fixe (m/s), et
/// part de celle qu'elle a.
const LIFT: f32 = 1.5;
const LIFT_SHARE: f32 = 0.12;
/// Écart entre une plaque et un archer (m).
const ARCHER_GAP: f32 = 3.0;

impl Arrow {
    /// Est-elle en train de glisser sur la glace ?
    pub fn is_sliding(&self) -> bool {
        self.sliding && self.state == ArrowState::Flying
    }
}

impl World {
    /// Vrai si l'abscisse `x` est sur une plaque de glace.
    pub fn on_ice(&self, x: f32) -> bool {
        self.ice.iter().any(|&(a, b)| x >= a && x <= b)
    }

    /// Une plaque de chaque côté de chaque sommet (abscisse et largeur).
    pub(crate) fn place_ice(&mut self, peaks: &[(f32, f32)], seed: u64) {
        let mut rng = Rng::new(seed ^ 0x1CE0_51DE_77A3_0B25);
        for &(x, spread) in peaks {
            for side in [-1.0, 1.0] {
                let a = x + side * spread * rng.range(START.0, START.1);
                let b = x + side * spread * rng.range(END.0, END.1);
                self.ice.push((a.min(b), a.max(b)));
            }
        }
    }

    /// Enlève les plaques où il y a déjà un archer, un obstacle ou de la roche.
    pub(crate) fn clear_ice(&mut self) {
        let mut ice = core::mem::take(&mut self.ice);
        ice.retain(|&(a, b)| {
            let free = |lo: f32, hi: f32| hi < a || lo > b;
            self.rock_zones.iter().all(|&(lo, hi)| free(lo, hi))
                && (self.obstacles.iter()).all(|o| free(o.aabb.min.x, o.aabb.max.x))
                && (self.archers.iter()).all(|k| free(k.pos.x - ARCHER_GAP, k.pos.x + ARCHER_GAP))
        });
        self.ice = ice;
    }

    /// Direction de la pente en `x` (unitaire, vers la droite).
    fn slope(&self, x: f32) -> Vec2 {
        let ground = |x: f32| self.terrain.height_at(x);
        Vec2::new(0.1, ground(x + 0.05) - ground(x - 0.05)).normalized()
    }

    /// La flèche `i`, de vitesse `vel`, touche le sol en `at` : se met-elle à
    /// glisser ?
    pub(crate) fn start_slide(&mut self, i: usize, vel: Vec2, at: Vec2) -> bool {
        let old = self.arrows[i];
        let slides = !matches!(old.kind, ArrowKind::Explosive | ArrowKind::Bouncy);
        if !slides || old.state != ArrowState::Flying || !self.on_ice(at.x) {
            return false;
        }
        let along = self.slope(at.x);
        let speed = vel.dot(along);
        if speed.abs() < (vel.length() * GRAZING).max(MIN_SPEED) {
            return false;
        }
        let arrow = &mut self.arrows[i];
        arrow.pos = at + Vec2::new(0.0, ABOVE);
        arrow.vel = along * speed;
        arrow.angle = arrow.vel.angle();
        arrow.sliding = true;
        arrow.armed = true;
        true
    }

    /// Vitesse et place d'une flèche qui glisse, un pas plus tard ; `acc` est
    /// ce qu'elle subirait en vol.
    pub(crate) fn slide_move(&self, arrow: &Arrow, acc: Vec2, cfg: &Config) -> (Vec2, Vec2) {
        let along = self.slope(arrow.pos.x);
        let speed = (arrow.vel + acc * cfg.dt).dot(along) * (1.0 - DRAG * cfg.dt);
        let vel = along * speed;
        let x = arrow.pos.x + vel.x * cfg.dt;
        (vel, Vec2::new(x, self.terrain.height_at(x) + ABOVE))
    }

    /// La flèche `i`, qui glisse, a avancé jusqu'à `pos` sans rien toucher.
    /// Au bout de la plaque, elle repart en l'air. Si elle allait
    /// redescendre en arrière, elle s'arrête là, couchée. Renvoie vrai si
    /// elle s'est arrêtée.
    pub(crate) fn end_slide(
        &mut self,
        i: usize,
        vel: Vec2,
        pos: Vec2,
        cfg: &Config,
        events: &mut Vec<Event>,
    ) -> bool {
        let old = self.arrows[i];
        if vel.dot(old.vel) <= 0.0 {
            self.arrows[i].sliding = false;
            let up = self.slope(old.pos.x).perp();
            self.lay_flat(i, old.pos, up, cfg);
            if old.kind == ArrowKind::Teleport {
                self.pending_teleport[old.owner] = Some(old.pos);
            }
            events.push(Event::HitGround {
                arrow: i,
                at: old.pos,
            });
            return true;
        }
        if !self.on_ice(pos.x) {
            let up = self.slope(pos.x).perp();
            let arrow = &mut self.arrows[i];
            arrow.sliding = false;
            arrow.pos = pos + up * 0.05;
            arrow.vel = vel + up * (LIFT + LIFT_SHARE * vel.length());
            arrow.angle = arrow.vel.angle();
        }
        false
    }
}
